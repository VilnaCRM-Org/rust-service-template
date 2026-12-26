//! The composition root: the only place where adapters meet use cases (AD-04).
//!
//! [`Adapters`] holds every driven port; [`router`] registers the handlers and builds the
//! application from it, so a test replaces any port by assigning a field or calling
//! [`Adapters::with_probe`].

use std::sync::Arc;

use axum::Router;
use health_check_application::HealthCheckState;
use health_check_application::HealthService;
use health_check_domain::HealthProbe;
use health_check_infrastructure::{CacheProbe, KafkaProbe, PostgresProbe};
use shared_application::flags::{DefaultFlags, FlagEvaluator};
use shared_domain::port::messaging::MessagePublisher;
use shared_domain::port::sampling::OutboxBacklogProbe;
use shared_domain::{Clock, CommandBus, EventBus, QueryBus, UuidGenerator};
use shared_infrastructure::bus::{
    DuplicateHandler, InMemoryCommandBus, InMemoryEventBus, InMemoryQueryBus,
};
use shared_infrastructure::cache::MokaCache;
use shared_infrastructure::clock::SystemClock;
use shared_infrastructure::flags::OfrepFeatureFlags;
use shared_infrastructure::id::UuidV7Generator;
use shared_infrastructure::kafka::{BrokerMonitor, BrokerState, KrafkaPublisher};
use shared_infrastructure::persistence::connect_lazy;
use shared_infrastructure::persistence::outbox::PgOutboxStore;
use shared_infrastructure::telemetry::prometheus::PrometheusMetrics;
use some_module_application::http::SomeModuleState;
use some_module_application::{
    AuditExampleApiResourceCreated, CreateExampleApiResourceHandler, EventRoute,
    GetExampleApiResourceHandler, ListExampleApiResourcesHandler, PublishExampleApiResourceCreated,
};
use some_module_domain::{ExampleApiResourceOutbox, ExampleApiResourceRepository};
use some_module_infrastructure::PgExampleApiResourceRepository;

use crate::config::{Config, Messaging};
use crate::graphql::schema;
use crate::http::AppState;
use crate::http::router::assemble;
use crate::http::trace_context::RequestTraceContext;

/// Every driven port of the application.
#[derive(Debug)]
pub struct Adapters {
    /// Repository of the example context.
    pub repository: Arc<dyn ExampleApiResourceRepository>,
    /// Health probes in the order database, cache and, when requests publish to Kafka directly,
    /// the message broker.
    pub probes: Vec<Arc<dyn HealthProbe>>,
    /// Bus the command handlers publish domain events to.
    pub event_bus: Arc<dyn EventBus>,
    /// Source of the current time.
    pub clock: Arc<dyn Clock>,
    /// Source of identifiers.
    pub uuid_generator: Arc<dyn UuidGenerator>,
    /// Registry of the metrics that the management listener exposes.
    pub metrics: Arc<PrometheusMetrics>,
    /// Where an event is stored with the change that raised it; `None` with the outbox off.
    pub outbox: Option<(Arc<dyn ExampleApiResourceOutbox>, EventRoute)>,
    /// The feature flags.
    pub flags: Arc<dyn FlagEvaluator>,
    /// What `serve` runs beside the listeners.
    pub background: Background,
}

/// The tasks of `serve` that are not requests.
#[derive(Debug, Default)]
pub struct Background {
    /// Keeps the state the broker probe reads; `None` without that probe.
    pub monitor: Option<BrokerMonitor>,
    /// The backlog behind the outbox gauges; `None` with the outbox off.
    pub outbox_backlog: Option<Arc<dyn OutboxBacklogProbe>>,
}

/// What publishing to Kafka directly adds to the wiring.
#[derive(Default)]
struct Events {
    publisher: Option<Arc<dyn MessagePublisher>>,
    probe: Option<Arc<dyn HealthProbe>>,
    monitor: Option<BrokerMonitor>,
}

/// The broker side of `serve`: empty without Kafka, and with the outbox on, because then only the
/// relay talks to the brokers and an outage must not take the API out of rotation. Nothing is
/// contacted here.
fn broker(messaging: &Messaging) -> Events {
    let Some(settings) = messaging
        .kafka
        .as_ref()
        .filter(|_| !messaging.outbox_enabled)
    else {
        return Events::default();
    };
    let state = Arc::new(BrokerState::new(messaging.broker_state_window));
    let publisher = KrafkaPublisher::new(settings.clone()).noting(Arc::clone(&state));
    Events {
        publisher: Some(Arc::new(publisher)),
        monitor: Some(BrokerMonitor::new(settings.clone(), Arc::clone(&state))),
        probe: Some(Arc::new(KafkaProbe::new(state))),
    }
}

/// The route of the events of the example context: the events topic and the trace of the request.
fn event_route(messaging: &Messaging) -> EventRoute {
    EventRoute {
        topic: messaging.events_topic.clone(),
        trace: Arc::new(RequestTraceContext),
    }
}

/// The application could not be wired.
#[derive(Debug, thiserror::Error)]
pub enum BootstrapError {
    /// The database settings are invalid.
    #[error("invalid database settings")]
    Database(#[from] sqlx::Error),
    /// A message has two handlers.
    #[error(transparent)]
    DuplicateHandler(#[from] DuplicateHandler),
}

impl Adapters {
    /// The production wiring: a lazy connection pool, an in-process cache behind the cache
    /// probe and the in-process event bus.
    ///
    /// With the outbox on, events are stored with their change and only the relay publishes them;
    /// with it off and Kafka configured, a subscriber publishes them directly. Nothing here
    /// waits for a dependency.
    ///
    /// # Errors
    ///
    /// Returns [`BootstrapError::Database`] when the database URL cannot be parsed.
    pub async fn connect(config: &Config) -> Result<Self, BootstrapError> {
        let pool = connect_lazy(&config.database)?;
        let cache = Arc::new(MokaCache::new());
        let repository = Arc::new(PgExampleApiResourceRepository::new(pool.clone()));
        let messaging = &config.messaging;
        let events = broker(messaging);
        let mut probes: Vec<Arc<dyn HealthProbe>> = vec![
            Arc::new(PostgresProbe::new(pool.clone())),
            Arc::new(CacheProbe::new(cache)),
        ];
        probes.extend(events.probe);
        let outbox = messaging.outbox_enabled.then(|| {
            let store: Arc<dyn ExampleApiResourceOutbox> =
                Arc::<PgExampleApiResourceRepository>::clone(&repository);
            (store, event_route(messaging))
        });
        let outbox_backlog = messaging
            .outbox_enabled
            .then(|| -> Arc<dyn OutboxBacklogProbe> { Arc::new(PgOutboxStore::new(pool)) });
        let direct = events.publisher.map(|publisher| {
            PublishExampleApiResourceCreated::new(publisher, event_route(messaging))
        });
        Ok(Self {
            repository,
            probes,
            event_bus: event_bus(direct),
            clock: Arc::new(SystemClock),
            uuid_generator: Arc::new(UuidV7Generator),
            metrics: Arc::new(PrometheusMetrics::new(config.build.clone())),
            outbox,
            flags: flags(config).await,
            background: Background {
                monitor: events.monitor,
                outbox_backlog,
            },
        })
    }

    /// Replaces the probe of the same dependency; the order and the other probes are kept.
    #[must_use]
    pub fn with_probe(mut self, probe: Arc<dyn HealthProbe>) -> Self {
        let dependency = probe.dependency();
        let position = self
            .probes
            .iter()
            .position(|slot| slot.dependency() == dependency);
        if let Some(slot) = position.and_then(|index| self.probes.get_mut(index)) {
            *slot = probe;
        }
        self
    }

    /// Takes the background tasks out, so that the rest can be handed to the router.
    #[must_use]
    pub fn split_background(mut self) -> (Self, Background) {
        let background = std::mem::take(&mut self.background);
        (self, background)
    }
}

/// The flag relay, or every flag at its default without one.
async fn flags(config: &Config) -> Arc<dyn FlagEvaluator> {
    if config.flags.ofrep_url.is_none() {
        return Arc::new(DefaultFlags);
    }
    Arc::new(OfrepFeatureFlags::new(&config.flags).await)
}

/// The in-process event bus with every subscriber registered; `direct` publishes to Kafka.
#[must_use]
pub fn event_bus(direct: Option<PublishExampleApiResourceCreated>) -> Arc<dyn EventBus> {
    let bus = InMemoryEventBus::new().subscribe(AuditExampleApiResourceCreated);
    Arc::new(match direct {
        Some(publisher) => bus.subscribe(publisher),
        None => bus,
    })
}

/// Registers the command handlers of the example context.
fn register_commands(
    bus: InMemoryCommandBus,
    create: CreateExampleApiResourceHandler,
) -> Result<InMemoryCommandBus, BootstrapError> {
    Ok(bus.register(create)?)
}

/// Registers the query handlers of the example context.
fn register_queries(
    bus: InMemoryQueryBus,
    repository: &Arc<dyn ExampleApiResourceRepository>,
) -> Result<InMemoryQueryBus, BootstrapError> {
    let get = GetExampleApiResourceHandler::new(Arc::clone(repository));
    let list = ListExampleApiResourcesHandler::new(Arc::clone(repository));
    Ok(bus.register(get)?.register(list)?)
}

/// Registers every handler, builds the command and query buses, the state, the `GraphQL` schema
/// and the router with its middleware.
///
/// # Errors
///
/// Returns [`BootstrapError::DuplicateHandler`] when a message has two handlers.
pub fn router(adapters: Adapters, config: &Config) -> Result<Router, BootstrapError> {
    let create = CreateExampleApiResourceHandler::new(
        Arc::clone(&adapters.repository),
        adapters.event_bus,
        adapters.clock,
        Arc::clone(&adapters.uuid_generator),
    )
    .with_flags(adapters.flags);
    let create = match adapters.outbox {
        Some((outbox, route)) => create.with_outbox(outbox, route),
        None => create,
    };
    let command_bus = register_commands(InMemoryCommandBus::new(), create)?;
    let query_bus = register_queries(InMemoryQueryBus::new(), &adapters.repository)?;
    let commands: Arc<dyn CommandBus> = Arc::new(command_bus);
    let queries: Arc<dyn QueryBus> = Arc::new(query_bus);
    let some_module = SomeModuleState {
        command_bus: commands,
        query_bus: queries,
        uuid_generator: adapters.uuid_generator,
    };
    let service = HealthService::new(adapters.probes, config.health_probe_timeout);
    let health_check = HealthCheckState {
        service: Arc::new(service),
    };
    let schema = schema::builder().data(some_module.clone()).finish();
    let state = AppState {
        health_check,
        some_module,
    };
    Ok(assemble(state, schema, config, adapters.metrics))
}

#[cfg(test)]
mod tests;

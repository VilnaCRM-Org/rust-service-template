//! Creates an `ExampleApiResource`.

use std::any::Any;
use std::sync::Arc;

use shared_application::flags::{DefaultFlags, Flag, FlagEvaluator};
use shared_domain::port::outbox::OutboxMessage;
use shared_domain::{
    AggregateRoot as _, Clock, Command, CommandHandler, DomainEvent, EventBus, SubscriberFailure,
    Uuid, UuidGenerator,
};
use shared_logging::{Dependency, DependencyFailure, log_failure};
use some_module_domain::{
    ExampleApiResource, ExampleApiResourceCreated, ExampleApiResourceDescription,
    ExampleApiResourceId, ExampleApiResourceName, ExampleApiResourceOutbox,
    ExampleApiResourceRepository, RepositoryError,
};

use crate::error::ExampleApiResourceError;
use crate::event_message::EventRoute;

/// The example flag, off by default: while it is on, white space around the name is removed
/// before the name is checked. It shows how new behaviour ships dark.
pub const TRIM_NAME_FLAG: Flag = Flag::off("example-api-resource.trim-name");

/// Creates a resource with an identifier chosen by the caller.
#[derive(Debug, Clone)]
pub struct CreateExampleApiResource {
    /// Identifier of the new resource.
    pub id: Uuid,
    /// Name of the new resource.
    pub name: String,
    /// Description of the new resource.
    pub description: String,
}

impl Command for CreateExampleApiResource {
    type Error = ExampleApiResourceError;
    const NAME: &'static str = "CreateExampleApiResource";
}

/// Handles [`CreateExampleApiResource`].
#[derive(Debug)]
pub struct CreateExampleApiResourceHandler {
    repository: Arc<dyn ExampleApiResourceRepository>,
    event_bus: Arc<dyn EventBus>,
    clock: Arc<dyn Clock>,
    uuid_generator: Arc<dyn UuidGenerator>,
    outbox: Option<(Arc<dyn ExampleApiResourceOutbox>, EventRoute)>,
    flags: Arc<dyn FlagEvaluator>,
}

impl CreateExampleApiResourceHandler {
    /// A handler over its four ports, with the outbox off and every flag at its default.
    #[must_use]
    pub fn new(
        repository: Arc<dyn ExampleApiResourceRepository>,
        event_bus: Arc<dyn EventBus>,
        clock: Arc<dyn Clock>,
        uuid_generator: Arc<dyn UuidGenerator>,
    ) -> Self {
        Self {
            repository,
            event_bus,
            clock,
            uuid_generator,
            outbox: None,
            flags: Arc::new(DefaultFlags),
        }
    }

    /// The same handler storing each event in the outbox with its resource. The composition root
    /// then must not wire the direct publisher.
    #[must_use]
    pub fn with_outbox(
        mut self,
        outbox: Arc<dyn ExampleApiResourceOutbox>,
        route: EventRoute,
    ) -> Self {
        self.outbox = Some((outbox, route));
        self
    }

    /// The same handler asking `flags`.
    #[must_use]
    pub fn with_flags(mut self, flags: Arc<dyn FlagEvaluator>) -> Self {
        self.flags = flags;
        self
    }

    async fn create(
        &self,
        command: CreateExampleApiResource,
    ) -> Result<(), ExampleApiResourceError> {
        let command = self.normalize(command).await;
        let mut resource = self.build(command)?;
        let events = resource.pull_domain_events();
        self.store(&resource, &events).await?;
        self.publish(events).await;
        Ok(())
    }

    async fn normalize(&self, command: CreateExampleApiResource) -> CreateExampleApiResource {
        if !TRIM_NAME_FLAG.is_on(self.flags.as_ref()).await {
            return command;
        }
        CreateExampleApiResource {
            name: command.name.trim().to_owned(),
            ..command
        }
    }

    fn build(
        &self,
        command: CreateExampleApiResource,
    ) -> Result<ExampleApiResource, ExampleApiResourceError> {
        let name = ExampleApiResourceName::new(command.name)?;
        let description = ExampleApiResourceDescription::new(command.description)?;
        Ok(ExampleApiResource::create(
            ExampleApiResourceId::new(command.id),
            name,
            description,
            self.uuid_generator.generate(),
            self.clock.now(),
        ))
    }

    async fn store(
        &self,
        resource: &ExampleApiResource,
        events: &[Box<dyn DomainEvent>],
    ) -> Result<(), ExampleApiResourceError> {
        let saved = match &self.outbox {
            Some((outbox, route)) => {
                let messages = messages(route, events)?;
                outbox.save_with_messages(resource, &messages).await
            }
            None => self.repository.save(resource).await,
        };
        match saved {
            Ok(()) => Ok(()),
            Err(RepositoryError::AlreadyExists) => {
                Err(ExampleApiResourceError::AlreadyExists(resource.id()))
            }
            Err(other) => Err(ExampleApiResourceError::storage(other)),
        }
    }

    /// Publishes the recorded events; a failure is logged per subscriber and never fails the
    /// command, because the resource is already stored.
    async fn publish(&self, events: Vec<Box<dyn DomainEvent>>) {
        if let Err(error) = self.event_bus.publish(events).await {
            for failure in &error.failures {
                log_publication_failure(failure);
            }
        }
    }
}

/// The outbox messages of the events that leave the service.
fn messages(
    route: &EventRoute,
    events: &[Box<dyn DomainEvent>],
) -> Result<Vec<OutboxMessage>, ExampleApiResourceError> {
    events
        .iter()
        .filter_map(|event| {
            let any: &dyn Any = event.as_ref();
            any.downcast_ref::<ExampleApiResourceCreated>()
        })
        .map(|event| {
            route
                .created(event)
                .map_err(ExampleApiResourceError::unpublishable)
        })
        .collect()
}

#[async_trait::async_trait]
impl CommandHandler<CreateExampleApiResource> for CreateExampleApiResourceHandler {
    async fn handle(
        &self,
        command: CreateExampleApiResource,
    ) -> Result<(), ExampleApiResourceError> {
        self.create(command).await
    }
}

fn log_publication_failure(refusal: &SubscriberFailure) {
    let failure =
        DependencyFailure::caused_by("event.publish", Dependency::Process, &*refusal.source);
    log_failure!(ERROR, failure, "event publication failed"; event_name = refusal.event_name, event_id = %refusal.event_id);
}

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use health_check_domain::{Dependency, HealthProbe};
use health_check_infrastructure::CacheProbe;
use http_body_util::BodyExt as _;
use serde_json::Value;
use shared_domain::EventBus;
use shared_infrastructure::bus::{InMemoryCommandBus, InMemoryQueryBus};
use some_module_application::{CreateExampleApiResourceHandler, GetExampleApiResourceHandler};
use some_module_domain::ExampleApiResourceRepository;
use test_support::bus::RecordingEventBus;
use test_support::cache::StubCache;
use test_support::clock::FixedClock;
use test_support::id::SequenceUuidGenerator;
use test_support::log::LogRecorder;
use test_support::probe::StubProbe;
use test_support::repository::InMemoryExampleApiResourceRepository;
use tower::ServiceExt as _;

use super::{
    Adapters, Background, BootstrapError, event_bus, register_commands, register_queries, router,
};
use crate::cli::ServeArgs;
use crate::config::Config;

const FIRST_ID: &str = "00000000-0000-7000-8000-000000000001";

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

fn config(app_env: &str) -> Config {
    let mut args = ServeArgs {
        app_env: Some(app_env.to_owned()),
        ..ServeArgs::default()
    };
    args.database.url = Some("postgres://app:unused@127.0.0.1:1/app".to_owned().into());
    Config::from_args(args).unwrap()
}

fn healthy_probes() -> Vec<Arc<dyn HealthProbe>> {
    vec![
        Arc::new(StubProbe::healthy(Dependency::Database)),
        Arc::new(StubProbe::healthy(Dependency::Cache)),
    ]
}

fn adapters() -> Adapters {
    Adapters {
        repository: Arc::new(InMemoryExampleApiResourceRepository::new()),
        probes: healthy_probes(),
        event_bus: event_bus(None),
        clock: Arc::new(FixedClock::at(SystemTime::UNIX_EPOCH)),
        uuid_generator: Arc::new(SequenceUuidGenerator::starting_at(1)),
        metrics: Arc::default(),
        outbox: None,
        flags: Arc::new(shared_application::flags::DefaultFlags),
        background: Background::default(),
    }
}

fn app(adapters: Adapters) -> Router {
    router(adapters, &config("test")).unwrap()
}

async fn send(app: &Router, request: Request<Body>) -> Answer {
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    Answer {
        status: parts.status,
        headers: parts.headers,
        body: String::from_utf8(bytes.to_vec()).unwrap(),
    }
}

fn get(path: &str) -> Request<Body> {
    Request::get(path).body(Body::empty()).unwrap()
}

fn post(path: &str, body: &str) -> Request<Body> {
    Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

fn create() -> Request<Body> {
    post(
        "/api/example_api_resources",
        r#"{"name":"Name","description":"Description"}"#,
    )
}

fn graphql(query: &str) -> Request<Body> {
    post(
        "/api/graphql",
        &serde_json::json!({ "query": query }).to_string(),
    )
}

#[tokio::test]
async fn every_handler_subscriber_and_probe_is_registered() {
    let app = app(adapters());

    let created = send(&app, create()).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let id = created.json()["id"].as_str().unwrap().to_owned();
    let one = send(&app, get(&format!("/api/example_api_resources/{id}"))).await;
    assert_eq!(one.status, StatusCode::OK);
    assert_eq!(one.json()["name"], "Name");
    let list = send(&app, get("/api/example_api_resources")).await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.json().as_array().unwrap().len(), 1);

    let mutation = graphql(
        r#"mutation { createExampleApiResource(input: {name: "G", description: "D"}) { id name } }"#,
    );
    let query_one = graphql(&format!(
        r#"{{ exampleApiResource(id: "{id}") {{ id name }} }}"#
    ));
    let query_list = graphql("{ exampleApiResources { id name } }");
    for request in [mutation, query_one, query_list] {
        let answer = send(&app, request).await;
        assert_eq!(answer.status, StatusCode::OK);
        assert!(answer.json().get("errors").is_none(), "{}", answer.body);
    }

    let health = send(&app, get("/api/health")).await;
    assert_eq!(health.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_created_resource_is_audited_by_the_registered_subscriber() {
    let (recorder, _guard) = LogRecorder::install();
    let app = app(adapters());

    let created = send(&app, create()).await;

    assert_eq!(created.status, StatusCode::CREATED);
    let audit: Vec<_> = recorder
        .lines()
        .into_iter()
        .filter(|line| line.target == "audit")
        .collect();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].field("aggregate_id"), Some(FIRST_ID));
}

#[tokio::test]
async fn a_replaced_repository_serves_the_requests() {
    let failing = Adapters {
        repository: Arc::new(InMemoryExampleApiResourceRepository::failing()),
        ..adapters()
    };

    let answer = send(&app(failing), create()).await;

    assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn a_replaced_probe_decides_the_health_answer() {
    let probe = Arc::new(StubProbe::failing(Dependency::Database));

    let answer = send(&app(adapters().with_probe(probe)), get("/api/health")).await;

    assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        answer.body.contains("Database is not available"),
        "{}",
        answer.body
    );
    assert!(
        !answer.body.contains("Cache is not working"),
        "{}",
        answer.body
    );
}

#[tokio::test]
async fn a_failing_cache_behind_the_cache_probe_is_reported() {
    let probe = Arc::new(CacheProbe::new(Arc::new(StubCache::failing())));

    let answer = send(&app(adapters().with_probe(probe)), get("/api/health")).await;

    assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        answer.body.contains("Cache is not working"),
        "{}",
        answer.body
    );
    assert!(
        !answer.body.contains("Database is not available"),
        "{}",
        answer.body
    );
}

#[tokio::test]
async fn a_replaced_event_bus_receives_the_event() {
    let recording = Arc::new(RecordingEventBus::new());
    let port: Arc<dyn EventBus> = Arc::<RecordingEventBus>::clone(&recording);
    let recorded = Adapters {
        event_bus: port,
        ..adapters()
    };

    let answer = send(&app(recorded), create()).await;

    assert_eq!(answer.status, StatusCode::CREATED);
    let published = recording.published();
    assert_eq!(published.len(), 1);
    assert_eq!(published[0].aggregate_id.to_string(), FIRST_ID);
}

#[tokio::test]
async fn a_failing_event_bus_does_not_fail_the_create_request() {
    let replaced = Adapters {
        event_bus: Arc::new(RecordingEventBus::failing()),
        ..adapters()
    };

    let answer = send(&app(replaced), create()).await;

    assert_eq!(answer.status, StatusCode::CREATED);
    assert_eq!(answer.json()["id"], FIRST_ID);
}

#[tokio::test]
async fn a_replaced_clock_stamps_the_event() {
    let (recorder, _guard) = LogRecorder::install();
    let moment = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(1_700_000_000))
        .unwrap();
    let replaced = Adapters {
        clock: Arc::new(FixedClock::at(moment)),
        ..adapters()
    };

    let answer = send(&app(replaced), create()).await;

    assert_eq!(answer.status, StatusCode::CREATED);
    let lines = recorder.lines();
    let audit = lines.iter().find(|line| line.target == "audit").unwrap();
    assert_eq!(
        audit.field("occurred_at"),
        Some("2023-11-14T22:13:20.000000Z")
    );
}

#[tokio::test]
async fn a_replaced_uuid_generator_chooses_the_identifier() {
    let replaced = Adapters {
        uuid_generator: Arc::new(SequenceUuidGenerator::starting_at(42)),
        ..adapters()
    };

    let answer = send(&app(replaced), create()).await;

    assert_eq!(answer.status, StatusCode::CREATED);
    assert_eq!(answer.json()["id"], "00000000-0000-7000-8000-00000000002a");
    assert_eq!(
        answer.headers[header::LOCATION],
        "/api/example_api_resources/00000000-0000-7000-8000-00000000002a"
    );
}

#[tokio::test]
async fn with_probe_keeps_the_order_and_the_other_probes() {
    let adapters = adapters().with_probe(Arc::new(StubProbe::failing(Dependency::Cache)));

    let dependencies: Vec<_> = adapters
        .probes
        .iter()
        .map(|probe| probe.dependency())
        .collect();
    assert_eq!(dependencies, [Dependency::Database, Dependency::Cache]);
    let outcomes: Vec<_> = {
        let mut outcomes = Vec::new();
        for probe in &adapters.probes {
            outcomes.push(probe.check().await.is_ok());
        }
        outcomes
    };
    assert_eq!(outcomes, [true, false]);
}

#[test]
fn with_probe_ignores_a_dependency_without_a_probe() {
    let adapters = adapters().with_probe(Arc::new(StubProbe::failing(Dependency::MessageBroker)));

    let dependencies: Vec<_> = adapters
        .probes
        .iter()
        .map(|probe| probe.dependency())
        .collect();
    assert_eq!(dependencies, [Dependency::Database, Dependency::Cache]);
}

fn create_handler(
    repository: &Arc<dyn ExampleApiResourceRepository>,
) -> CreateExampleApiResourceHandler {
    CreateExampleApiResourceHandler::new(
        Arc::clone(repository),
        event_bus(None),
        Arc::new(FixedClock::at(SystemTime::UNIX_EPOCH)),
        Arc::new(SequenceUuidGenerator::starting_at(1)),
    )
}

fn repository() -> Arc<dyn ExampleApiResourceRepository> {
    Arc::new(InMemoryExampleApiResourceRepository::new())
}

#[test]
fn a_second_command_handler_is_a_duplicate_that_names_the_message() {
    let repository = repository();
    let bus = register_commands(InMemoryCommandBus::new(), create_handler(&repository)).unwrap();

    let error = register_commands(bus, create_handler(&repository)).unwrap_err();

    assert!(
        matches!(error, BootstrapError::DuplicateHandler(_)),
        "{error:?}"
    );
    assert!(
        error.to_string().contains("CreateExampleApiResource"),
        "{error}"
    );
}

#[test]
fn a_second_query_handler_is_a_duplicate_that_names_the_message() {
    let repository = repository();
    let bus = InMemoryQueryBus::new()
        .register(GetExampleApiResourceHandler::new(Arc::clone(&repository)))
        .unwrap();

    let error = register_queries(bus, &repository).unwrap_err();

    assert!(
        matches!(error, BootstrapError::DuplicateHandler(_)),
        "{error:?}"
    );
    assert!(
        error.to_string().contains("GetExampleApiResource"),
        "{error}"
    );
}

#[test]
fn the_database_error_keeps_its_message_and_source() {
    let source = sqlx::Error::Configuration("bad url".into());

    let error = BootstrapError::from(source);

    assert_eq!(error.to_string(), "invalid database settings");
    assert!(std::error::Error::source(&error).is_some());
}

fn kafka_config(change: fn(&mut ServeArgs)) -> Config {
    let mut args = ServeArgs {
        app_env: Some("test".to_owned()),
        ..ServeArgs::default()
    };
    args.database.url = Some("postgres://app:unused@127.0.0.1:1/app".to_owned().into());
    args.kafka.bootstrap_servers = Some("127.0.0.1:1".to_owned());
    change(&mut args);
    Config::from_args(args).unwrap()
}

fn dependencies(adapters: &Adapters) -> Vec<Dependency> {
    adapters
        .probes
        .iter()
        .map(|probe| probe.dependency())
        .collect()
}

#[tokio::test]
async fn without_brokers_there_is_no_client_and_no_probe() {
    let adapters = Adapters::connect(&config("test")).await.unwrap();

    assert_eq!(
        dependencies(&adapters),
        [Dependency::Database, Dependency::Cache]
    );
    assert!(adapters.outbox.is_none());
    assert!(adapters.background.monitor.is_none());
    assert!(adapters.background.outbox_backlog.is_none());
}

#[tokio::test]
async fn brokers_add_a_probe_and_the_task_that_feeds_it() {
    let adapters = Adapters::connect(&kafka_config(|_args| {})).await.unwrap();

    assert_eq!(
        dependencies(&adapters),
        [
            Dependency::Database,
            Dependency::Cache,
            Dependency::MessageBroker,
        ]
    );
    assert!(adapters.background.monitor.is_some());
    assert!(adapters.outbox.is_none());
}

#[tokio::test]
async fn the_outbox_takes_the_events_and_reports_its_backlog() {
    let config = kafka_config(|args| {
        args.worker.outbox_enabled = Some("true".to_owned());
        args.kafka.events_topic = Some("orders.events.v1".to_owned());
    });

    let adapters = Adapters::connect(&config).await.unwrap();

    let (_outbox, route) = adapters.outbox.as_ref().unwrap();
    assert_eq!(route.topic, "orders.events.v1");
    assert!(adapters.background.outbox_backlog.is_some());
}

#[tokio::test]
async fn with_the_outbox_on_the_brokers_do_not_decide_the_health_answer() {
    let config = kafka_config(|args| args.worker.outbox_enabled = Some("true".to_owned()));

    let adapters = Adapters::connect(&config).await.unwrap();

    assert_eq!(
        dependencies(&adapters),
        [Dependency::Database, Dependency::Cache]
    );
    assert!(adapters.background.monitor.is_none());
}

#[tokio::test]
async fn the_outbox_works_without_brokers() {
    let mut args = ServeArgs::default();
    args.database.url = Some("postgres://app:unused@127.0.0.1:1/app".to_owned().into());
    args.worker.outbox_enabled = Some("true".to_owned());
    args.flags.ofrep_url = Some("http://127.0.0.1:1".to_owned());
    let config = Config::from_args(args).unwrap();

    let adapters = Adapters::connect(&config).await.unwrap();

    assert!(adapters.outbox.is_some());
    assert!(adapters.background.monitor.is_none());
}

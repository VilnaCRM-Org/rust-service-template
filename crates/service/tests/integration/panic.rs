//! The production telemetry on a captured writer with an application whose probe panics.
//!
//! The test installs the global subscriber and the panic hook, so it relies on nextest giving
//! every test its own process.

use std::io;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::response::Response;
use clap::Parser as _;
use health_check_domain::{Dependency, HealthProbe};
use http_body_util::BodyExt as _;
use serde_json::Value;
use service::bootstrap::{Adapters, Background, event_bus, router};
use service::cli::{Cli, Command};
use service::config::Config;
use service::telemetry;
use shared_domain::BoxError;
use test_support::clock::FixedClock;
use test_support::id::SequenceUuidGenerator;
use test_support::repository::InMemoryExampleApiResourceRepository;
use tower::ServiceExt as _;

use crate::log_markers::{Marker, leaks, unclear};
use crate::support::json_lines;

const REQUEST_ID: &str = "0190f2a8-7b3c-4d4e-8f10-1234567890ab";

/// An in-memory log sink that the test reads back.
#[derive(Debug, Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .map_err(|_poisoned| io::ErrorKind::Other)?
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A probe that panics inside a span of its own, nested in the span of the request: with a fixed
/// text, or with a text that holds this value.
#[derive(Debug)]
struct PanickingInNestedSpan(Option<&'static str>);

#[async_trait]
impl HealthProbe for PanickingInNestedSpan {
    fn dependency(&self) -> Dependency {
        Dependency::Database
    }

    async fn check(&self) -> Result<(), BoxError> {
        tracing::info_span!("probe.check").in_scope(|| {
            self.0.map_or_else(
                || panic!("stub probe panic"),
                |value| panic!("no mail to {value}"),
            )
        })
    }
}

fn config() -> Config {
    let Command::Serve(mut args) = Cli::parse_from(["service", "serve"]).command else {
        panic!("`serve` arguments expected");
    };
    args.database.url = Some("postgres://app:unused@127.0.0.1:1/app".to_owned().into());
    Config::from_args(args).unwrap()
}

/// Asks the health of a service whose probe panics, with `value` in the text of the panic, and
/// returns the answer and the log.
async fn ask_a_panicking_service(value: Option<&'static str>) -> (Response, Vec<Value>) {
    let output = Captured::default();
    let sink = output.clone();
    telemetry::init("info", move || sink.clone()).unwrap();
    let adapters = Adapters {
        repository: Arc::new(InMemoryExampleApiResourceRepository::new()),
        probes: vec![Arc::new(PanickingInNestedSpan(value))],
        event_bus: event_bus(None),
        clock: Arc::new(FixedClock::at(SystemTime::UNIX_EPOCH)),
        uuid_generator: Arc::new(SequenceUuidGenerator::starting_at(1)),
        metrics: Arc::default(),
        outbox: None,
        flags: Arc::new(shared_application::flags::DefaultFlags),
        background: Background::default(),
    };
    let request = Request::get("/api/health")
        .header("x-request-id", REQUEST_ID)
        .body(Body::empty())
        .unwrap();
    let response = router(adapters, &config())
        .unwrap()
        .oneshot(request)
        .await
        .unwrap();
    let captured = String::from_utf8(output.0.lock().unwrap().clone()).unwrap();
    (response, json_lines(&captured))
}

#[tokio::test]
async fn a_panic_is_one_json_line_with_the_request_id_and_a_500_problem() {
    let (response, lines) = ask_a_panicking_service(None).await;

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        response.headers()["content-type"],
        "application/problem+json"
    );
    assert_eq!(response.headers()["x-request-id"], REQUEST_ID);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let problem: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(problem["status"], 500);
    let messages: Vec<&str> = lines
        .iter()
        .map(|line| line["message"].as_str().unwrap())
        .collect();
    assert_eq!(messages, ["panic", "request failed", "request completed"]);
    assert!(
        lines.iter().all(|line| line["request_id"] == REQUEST_ID),
        "{lines:?}"
    );
    // The panic entry is written inside the nested span and still names the request.
    assert_eq!(lines[0]["span"]["name"], "probe.check");
    assert_eq!(lines[0]["level"], "ERROR");
    assert_eq!(lines[0]["panic"], "stub probe panic");
    assert_eq!(lines[0]["operation"], "process.panic");
    assert_eq!(unclear(&lines), Vec::<String>::new());
}

#[tokio::test]
async fn a_value_in_the_text_of_a_panic_is_not_logged() {
    let marker = Marker("name", "Zephyrine Quillfeather-7f3a");

    let (response, lines) = ask_a_panicking_service(Some(marker.1)).await;

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(lines[0]["message"], "panic");
    assert!(
        lines[0]["panic.location"]
            .as_str()
            .unwrap()
            .contains("panic.rs:"),
        "{lines:?}"
    );
    assert_eq!(leaks(&[marker], &lines), Vec::<String>::new());
    assert_eq!(unclear(&lines), Vec::<String>::new());
}

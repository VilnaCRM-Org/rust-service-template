//! Nothing a client sends and no credential of the service reaches the log of the real binary, and
//! every failure says what was done, with which dependency and why it failed.
//!
//! Every value that must stay out of the log is a marker of `log_markers`. The tests drive success,
//! refusals of the client, failures of every dependency and every command. A panic of a request is
//! driven in `panic.rs`, because no request can make the binary panic.

use std::sync::LazyLock;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use sqlx::PgPool;

use crate::log_markers::{Marker, failures, leaks, unclear};
use crate::support::{
    Finished, Scratch, Server, database_url, json_lines, serve, silent_listener, stack_with,
    stderr, stdout, variable, worker,
};

const E_MAIL: &str = "zephyrine.o'quill+7f3a@marker-mail.example";
const NAME: &str = "Zephyrine Quillfeather-7f3a";
const PHONE: &str = "+380671234987";
const PASSWORD: &str = "Tr0ub4dor-7f3a-marker";
/// A token of made-up parts. It is put together here, so that no file holds a whole token.
static BEARER: LazyLock<String> = LazyLock::new(|| {
    [
        r#"{"alg":"EdDSA"}"#,
        r#"{"sub":"7f3a-marker"}"#,
        "signature-7f3a",
    ]
    .map(|part| URL_SAFE_NO_PAD.encode(part))
    .join(".")
});
const COOKIE: &str = "s%3A7f3amarkersessionid.Q0xyZr";
const USER_AGENT: &str = "MarkerBrowser/7f3a (X11; Linux x86_64) Marker/1.0";
const QUERY: &str = "7f3a-marker-query-value";
const ADDRESS: &str = "198.51.100.173";
const DATABASE_PASSWORD: &str = "db-7f3a-marker-pass";
const BROKER_PASSWORD: &str = "broker-7f3a-marker-pass";

fn markers() -> [Marker; 11] {
    [
        Marker("e-mail", E_MAIL),
        Marker("name", NAME),
        Marker("phone number", PHONE),
        Marker("password", PASSWORD),
        Marker("bearer token", BEARER.as_str()),
        Marker("cookie", COOKIE),
        Marker("user agent", USER_AGENT),
        Marker("query value", QUERY),
        Marker("client address", ADDRESS),
        Marker("database password", DATABASE_PASSWORD),
        Marker("broker password", BROKER_PASSWORD),
    ]
}

const RESOURCES: &str = "/api/example_api_resources";

/// Fails with one sentence per leak and per failure that says too little.
fn assert_safe_and_clear(lines: &[Value]) {
    assert!(!lines.is_empty(), "nothing was logged");
    assert_eq!(leaks(&markers(), lines), Vec::<String>::new());
    assert_eq!(unclear(lines), Vec::<String>::new());
}

/// Fails when no failure of `lines` has the operation (or one that starts with it), the dependency
/// and the kind.
fn assert_failed(lines: &[Value], expected: (&str, &str, &str)) {
    let found = failures(lines);
    let (operation, dependency, kind) = expected;
    assert!(
        found.iter().any(|failure| failure.0.starts_with(operation)
            && (failure.1, failure.2) == (dependency, kind)),
        "{expected:?} is not in {found:?}"
    );
}

/// The lines of a server that ended well and wrote nothing beside its log.
fn ended(finished: Finished) -> Vec<Value> {
    assert_eq!(finished.code, Some(0));
    assert_eq!(finished.stderr, "");
    finished.lines
}

/// Sends one request with a marker in every header that names a person or a credential.
fn send(server: &Server, method: &str, path: &str, body: &str) -> u16 {
    let headers = [
        ("content-type", "application/json"),
        ("authorization", &format!("Bearer {}", *BEARER)),
        ("cookie", &format!("session={COOKIE}")),
        ("user-agent", USER_AGENT),
        ("x-forwarded-for", ADDRESS),
        ("forwarded", &format!("for={ADDRESS}")),
        ("referer", &format!("https://marker.example/?q={QUERY}")),
    ];
    server.request(method, path, &headers, body).status
}

/// A body with every personal value.
fn person(name: &str) -> String {
    let description = format!("{E_MAIL} {PHONE} {PASSWORD}");
    serde_json::json!({ "name": name, "description": description }).to_string()
}

/// Requests that the service refuses: unknown routes and members, invalid values and texts.
fn send_refused(server: &Server) -> Vec<u16> {
    let query = format!("?email={}&q={QUERY}", E_MAIL.replace('+', "%2B"));
    [
        (QUERY, "/ping".to_owned(), String::new()),
        ("GET", format!("/{QUERY}/{E_MAIL}"), String::new()),
        ("GET", format!("{RESOURCES}/{QUERY}{query}"), String::new()),
        (
            "GET",
            format!("{RESOURCES}{query}&page={PASSWORD}"),
            String::new(),
        ),
        ("POST", RESOURCES.to_owned(), person(&NAME.repeat(20))),
        (
            "POST",
            RESOURCES.to_owned(),
            format!("{{\"{PASSWORD}\": \"{E_MAIL}\""),
        ),
        (
            "POST",
            RESOURCES.to_owned(),
            format!("{{\"name\": {{\"{NAME}\": 1}}}}"),
        ),
        ("DELETE", format!("{RESOURCES}{query}"), String::new()),
        (
            "POST",
            "/api/graphql".to_owned(),
            format!("{{\"query\": \"{{ {PASSWORD} }}\"}}"),
        ),
    ]
    .iter()
    .map(|(method, path, body)| send(server, method, path, body))
    .collect()
}

#[sqlx::test(migrator = "shared_infrastructure::persistence::MIGRATOR")]
async fn requests_that_succeed_or_are_refused_show_nothing_of_the_client(pool: PgPool) {
    let url = database_url(&pool).await;
    let owned = stack_with(&url);
    let variables: Vec<_> = owned
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let server = serve(&Scratch::new(), &variables);

    let created = send(&server, "POST", RESOURCES, &person(NAME));
    let listed = send(&server, "GET", &format!("{RESOURCES}?q={QUERY}"), "");
    let refused = send_refused(&server);

    assert_eq!(created, 201);
    assert!(listed < 500, "{listed}");
    assert!(refused.iter().all(|status| *status < 500), "{refused:?}");
    assert!(
        refused.contains(&404) && refused.contains(&422),
        "{refused:?}"
    );
    assert_safe_and_clear(&ended(server.terminate()));
}

/// The variables of a service whose every dependency is away and whose URLs hold passwords.
fn dead_stack(database: &str) -> Vec<(&'static str, &str)> {
    vec![
        ("DATABASE_URL", database),
        ("DATABASE_ACQUIRE_TIMEOUT", "500ms"),
        ("KAFKA_BOOTSTRAP_SERVERS", "127.0.0.1:1"),
        ("KAFKA_SECURITY_PROTOCOL", "sasl_plaintext"),
        ("KAFKA_SASL_MECHANISM", "PLAIN"),
        ("KAFKA_SASL_USERNAME", "marker"),
        ("KAFKA_SASL_PASSWORD", BROKER_PASSWORD),
        ("KAFKA_DELIVERY_TIMEOUT_MS", "1000"),
        ("KAFKA_CONSUMER_GROUP", "it-leaks"),
        ("OUTBOX_ENABLED", "true"),
        ("WORKER_HEARTBEAT_FILE", "beat"),
        ("OUTBOX_POLL_INTERVAL_MS", "100"),
        ("FEATURE_FLAGS_OFREP_URL", "http://127.0.0.1:1"),
        ("FEATURE_FLAGS_TIMEOUT", "100ms"),
        ("APP_ENV", "test"),
    ]
}

fn dead_database() -> String {
    format!("postgres://app:{DATABASE_PASSWORD}@127.0.0.1:1/app")
}

#[test]
fn a_request_without_any_dependency_names_the_cause_and_no_secret() {
    let database = dead_database();
    let mut variables = dead_stack(&database);
    // Without the outbox the service itself talks to the broker.
    variables.retain(|(name, _)| *name != "OUTBOX_ENABLED");
    let server = serve(&Scratch::new(), &variables);

    let created = send(&server, "POST", RESOURCES, &person(NAME));
    let health = send(&server, "GET", &format!("/api/health?q={QUERY}"), "");
    let refused = send_refused(&server);

    let lines = ended(server.terminate());
    assert_eq!((created, health), (500, 500), "{refused:?}");
    assert_safe_and_clear(&lines);
    // The pool tries again until its limit, so a database that refuses is a timeout of the pool.
    assert_failed(&lines, ("request.handle", "process", "timeout"));
    assert_failed(&lines, ("health.probe", "database", "timeout"));
    assert_failed(&lines, ("kafka.", "message_broker", "connection_refused"));
    assert_failed(&lines, ("flags.evaluate", "feature_flags", "unavailable"));
}

#[test]
fn a_database_that_never_answers_is_a_timeout() {
    let silent = silent_listener();
    let port = silent.local_addr().unwrap().port();
    let database = format!("postgres://app:{DATABASE_PASSWORD}@127.0.0.1:{port}/app");
    let server = serve(&Scratch::new(), &dead_stack(&database));

    let created = send(&server, "POST", RESOURCES, &person(NAME));

    let lines = ended(server.terminate());
    assert_eq!(created, 500);
    assert_safe_and_clear(&lines);
    assert_failed(&lines, ("request.handle", "process", "timeout"));
}

/// The URL of the test database with the marker as the password.
fn wrong_password(url: &str) -> String {
    let (_, place) = url.rsplit_once('@').unwrap();
    format!("postgres://app:{DATABASE_PASSWORD}@{place}")
}

#[sqlx::test(migrations = false)]
async fn a_database_that_refuses_the_password_is_an_authentication_failure(pool: PgPool) {
    let database = wrong_password(&database_url(&pool).await);
    let server = serve(
        &Scratch::new(),
        &[
            ("DATABASE_URL", &database),
            ("DATABASE_ACQUIRE_TIMEOUT", "30s"),
            ("HEALTH_PROBE_TIMEOUT", "40s"),
            ("HTTP_REQUEST_TIMEOUT", "60s"),
        ],
    );

    let created = send(&server, "POST", RESOURCES, &person(NAME));

    let lines = ended(server.terminate());
    assert_eq!(created, 500);
    assert_safe_and_clear(&lines);
    assert_failed(&lines, ("request.handle", "process", "authentication"));
    assert!(lines.iter().any(|line| line["error.code"] == "28P01"));
}

/// Runs a worker without any dependency until it logged `message`, and returns its log.
fn dead_worker(command: &str, message: &str) -> Vec<Value> {
    let database = dead_database();
    let mut worker = worker(&Scratch::new(), command, &dead_stack(&database));
    worker.read_until(message);
    ended(worker.terminate())
}

#[test]
fn a_relay_without_any_dependency_names_the_cause_and_no_secret() {
    let lines = dead_worker("outbox-relay", "the outbox could not be read or written");

    assert_safe_and_clear(&lines);
    assert_failed(&lines, ("outbox.access", "database", "timeout"));
}

#[test]
fn a_consumer_without_any_dependency_names_the_cause_and_no_secret() {
    let lines = dead_worker("consume", "kafka call failed");

    assert_safe_and_clear(&lines);
    assert_failed(&lines, ("kafka.", "message_broker", "connection_refused"));
}

#[test]
fn a_broker_that_refuses_the_password_is_an_authentication_failure() {
    let (servers, authority) = (
        variable("KAFKA_SASL_SSL_BOOTSTRAP_SERVERS"),
        variable("KAFKA_TLS_CA_FILE"),
    );
    let database = dead_database();
    let mut variables = dead_stack(&database);
    variables.retain(|(name, _)| !name.starts_with("KAFKA") || *name == "KAFKA_CONSUMER_GROUP");
    variables.extend([
        ("KAFKA_BOOTSTRAP_SERVERS", servers.as_str()),
        ("KAFKA_SECURITY_PROTOCOL", "sasl_ssl"),
        ("KAFKA_SASL_MECHANISM", "SCRAM-SHA-512"),
        ("KAFKA_SASL_USERNAME", "app"),
        ("KAFKA_SASL_PASSWORD", BROKER_PASSWORD),
        ("KAFKA_TLS_CA_FILE", authority.as_str()),
    ]);
    let mut worker = worker(&Scratch::new(), "consume", &variables);
    worker.read_until("kafka call failed");

    let lines = ended(worker.terminate());

    assert_safe_and_clear(&lines);
    assert_failed(&lines, ("kafka.", "message_broker", "authentication"));
}

/// Runs a command that must fail and returns its log. Standard output must show no marker either.
fn failed_command(arguments: &[&str], variables: &[(&str, &str)]) -> Vec<Value> {
    let output = Scratch::new().run(arguments, variables);
    assert!(!output.status.success());
    let printed = Value::String(stdout(&output));
    assert_eq!(leaks(&markers(), &[printed]), Vec::<String>::new());
    [stdout(&output), stderr(&output)]
        .iter()
        .flat_map(|text| json_lines(text))
        .collect()
}

#[test]
fn a_command_without_its_dependency_names_the_cause_and_no_secret() {
    let database = dead_database();
    let mut variables = dead_stack(&database);
    variables.push(("DATABASE_WAIT_TIMEOUT", "1s"));

    let migrate = failed_command(&["migrate"], &variables);
    let redrive = failed_command(&["redrive", "--dry-run"], &variables);

    assert_safe_and_clear(&migrate);
    assert_failed(
        &migrate,
        ("database.connect", "database", "connection_refused"),
    );
    assert_failed(
        &migrate,
        ("database.migrate", "database", "connection_refused"),
    );
    assert_safe_and_clear(&redrive);
    assert_failed(
        &redrive,
        ("kafka.offsets", "message_broker", "connection_refused"),
    );
}

#[test]
fn a_configuration_or_a_command_line_that_is_refused_is_never_echoed() {
    let database = format!("mysql://{NAME}:{DATABASE_PASSWORD}@db/app");
    let relay = format!("http://user:{PASSWORD}@relay");
    let variables = [
        ("DATABASE_URL", database.as_str()),
        ("APP_PORT", PHONE),
        ("LOG_LEVEL", "debug"),
        ("FEATURE_FLAGS_OFREP_URL", relay.as_str()),
        ("KAFKA_SASL_PASSWORD", BROKER_PASSWORD),
    ];
    let option = format!("--app-port={PHONE}");
    let unknown = format!("--{PASSWORD}={E_MAIL}");

    for arguments in [
        &["serve"][..],
        &["check-config"],
        &["outbox-relay"],
        &["migrate"],
        &["serve", &option],
    ] {
        let lines = failed_command(arguments, &variables);
        assert_safe_and_clear(&lines);
        assert_failed(&lines, ("configuration.load", "process", "configuration"));
    }
    let usage = failed_command(&["migrate", "--database-max-connections", &unknown], &[]);
    assert_safe_and_clear(&usage);
    assert_failed(&usage, ("command.parse", "process", "configuration"));
}

/// The proof that the checks above can fail: a request id that is a UUID is logged as it arrives,
/// so a marker that is sent as one must be found in the log of the real binary.
#[test]
fn a_value_that_the_binary_does_log_is_reported_as_a_leak() {
    let leaked = "7f3a7f3a-7f3a-4f3a-8f3a-7f3a7f3a7f3a";
    let database = dead_database();
    let server = serve(&Scratch::new(), &dead_stack(&database));
    let _answer = server.request("GET", "/ping", &[("x-request-id", leaked)], "");

    let found = leaks(&[Marker("request id", leaked)], &ended(server.terminate()));

    assert_eq!(
        found,
        ["the request id leaks as text in String(\"request completed\")"]
    );
}

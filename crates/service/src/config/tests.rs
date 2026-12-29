use rstest::rstest;

use super::*;
use crate::cli::{FlagsArgs, KafkaArgs, WorkerArgs};

fn valid() -> ServeArgs {
    ServeArgs {
        database: DatabaseArgs {
            url: Some("postgres://app:secret@localhost:5432/app".to_owned().into()),
            ..DatabaseArgs::default()
        },
        ..ServeArgs::default()
    }
}

fn some(value: &str) -> Option<String> {
    Option::from(value.to_owned())
}

fn problems(args: ServeArgs) -> Vec<(&'static str, String)> {
    Config::from_args(args)
        .unwrap_err()
        .problems()
        .iter()
        .map(|problem| (problem.variable, problem.reason.clone()))
        .collect()
}

fn variables(args: ServeArgs) -> Vec<&'static str> {
    problems(args)
        .into_iter()
        .map(|(variable, _reason)| variable)
        .collect()
}

#[test]
fn the_defaults_are_the_documented_ones() {
    let config = Config::from_args(valid()).unwrap();

    assert_eq!(config.app_env, AppEnv::Prod);
    assert_eq!(config.host, IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    assert_eq!(config.port, 8081);
    assert_eq!(config.management_port, 9090);
    assert_eq!(config.build.version, "unknown");
    assert_eq!(config.build.revision, "unknown");
    assert_eq!(config.log_level, "info");
    assert_eq!(
        config.database.url.expose(),
        "postgres://app:secret@localhost:5432/app"
    );
    assert_eq!(config.database.max_connections, 10);
    assert_eq!(config.database.acquire_timeout, Duration::from_secs(2));
    assert_eq!(config.database.statement_timeout, Duration::from_secs(5));
    assert_eq!(config.health_probe_timeout, Duration::from_secs(3));
    assert_eq!(config.request_timeout, Duration::from_secs(10));
    assert_eq!(config.max_body_bytes, 65_536);
    assert_eq!(config.shutdown_grace_period, Duration::from_secs(10));
}

#[test]
fn every_variable_accepts_a_valid_value() {
    let args = ServeArgs {
        app_env: some("dev"),
        app_host: some("127.0.0.1"),
        app_port: some("9000"),
        management_port: some("9001"),
        service_version: some("1.2.3"),
        service_revision: some("abc123"),
        log_level: some("service=debug,warn"),
        database: DatabaseArgs {
            url: some("postgresql://u:p@db:5433/name").map(Sensitive::from),
            max_connections: some("25"),
            acquire_timeout: some("1s"),
            statement_timeout: some("750ms"),
        },
        health_probe_timeout: some("4s"),
        http_request_timeout: some("1m"),
        http_max_body_bytes: some("2048"),
        shutdown_grace_period: some("15s"),
        kafka: KafkaArgs::default(),
        worker: WorkerArgs::default(),
        flags: FlagsArgs::default(),
    };

    let config = Config::from_args(args).unwrap();

    assert_eq!(config.app_env, AppEnv::Dev);
    assert_eq!(config.host, IpAddr::from([127, 0, 0, 1]));
    assert_eq!(config.port, 9000);
    assert_eq!(config.management_port, 9001);
    assert_eq!(config.build.version, "1.2.3");
    assert_eq!(config.build.revision, "abc123");
    assert_eq!(config.log_level, "service=debug,warn");
    assert_eq!(
        config.database.url.expose(),
        "postgresql://u:p@db:5433/name"
    );
    assert_eq!(config.database.max_connections, 25);
    assert_eq!(config.database.acquire_timeout, Duration::from_secs(1));
    assert_eq!(
        config.database.statement_timeout,
        Duration::from_millis(750)
    );
    assert_eq!(config.health_probe_timeout, Duration::from_secs(4));
    assert_eq!(config.request_timeout, Duration::from_secs(60));
    assert_eq!(config.max_body_bytes, 2048);
    assert_eq!(config.shutdown_grace_period, Duration::from_secs(15));
}

#[rstest]
#[case("dev", AppEnv::Dev)]
#[case("test", AppEnv::Test)]
#[case("prod", AppEnv::Prod)]
fn app_env_accepts_its_three_values(#[case] raw: &str, #[case] expected: AppEnv) {
    let args = ServeArgs {
        app_env: some(raw),
        ..valid()
    };

    assert_eq!(Config::from_args(args).unwrap().app_env, expected);
}

#[rstest]
#[case("staging")]
#[case("")]
#[case("Dev")]
fn app_env_rejects_anything_else(#[case] raw: &str) {
    let args = ServeArgs {
        app_env: some(raw),
        ..valid()
    };

    assert_eq!(
        problems(args),
        [("APP_ENV", "must be one of dev, test, prod".to_owned())]
    );
}

#[rstest]
#[case("::1")]
#[case("10.1.2.3")]
fn app_host_accepts_ip_addresses(#[case] raw: &str) {
    let args = ServeArgs {
        app_host: some(raw),
        ..valid()
    };

    assert_eq!(
        Config::from_args(args).unwrap().host,
        raw.parse::<IpAddr>().unwrap()
    );
}

#[rstest]
#[case("localhost")]
#[case("")]
#[case("256.1.1.1")]
fn app_host_rejects_what_is_not_an_ip_address(#[case] raw: &str) {
    let args = ServeArgs {
        app_host: some(raw),
        ..valid()
    };

    assert_eq!(
        problems(args),
        [("APP_HOST", "must be an IP address".to_owned())]
    );
}

#[rstest]
#[case("0", 0)]
#[case("65535", 65535)]
fn app_port_accepts_the_whole_range(#[case] raw: &str, #[case] expected: u16) {
    let args = ServeArgs {
        app_port: some(raw),
        ..valid()
    };

    assert_eq!(Config::from_args(args).unwrap().port, expected);
}

#[rstest]
#[case("65536")]
#[case("99999")]
#[case("-1")]
#[case("eighty")]
#[case("")]
fn app_port_rejects_the_rest(#[case] raw: &str) {
    let args = ServeArgs {
        app_port: some(raw),
        ..valid()
    };

    assert_eq!(
        problems(args),
        [("APP_PORT", "must be an integer from 0 to 65535".to_owned())]
    );
}

#[rstest]
#[case("prod", "info")]
#[case("prod", "warn,service=error")]
#[case("dev", "debug")]
#[case("dev", "warn,service=trace")]
fn log_level_accepts_filter_directives(#[case] app_env: &str, #[case] raw: &str) {
    let args = ServeArgs {
        app_env: some(app_env),
        log_level: some(raw),
        ..valid()
    };

    assert_eq!(Config::from_args(args).unwrap().log_level, raw);
}

#[rstest]
#[case("service=loud")]
#[case("info,=debug")]
#[case("debug")]
#[case("warn,service=trace")]
fn log_level_rejects_invalid_directives(#[case] raw: &str) {
    let args = ServeArgs {
        log_level: some(raw),
        ..valid()
    };

    assert_eq!(variables(args), ["LOG_LEVEL"]);
}

#[test]
fn the_database_url_is_required() {
    let args = ServeArgs {
        database: DatabaseArgs::default(),
        ..valid()
    };

    assert_eq!(problems(args), [("DATABASE_URL", "is required".to_owned())]);
}

#[test]
fn a_blank_required_variable_is_reported_as_empty() {
    let args = ServeArgs {
        database: DatabaseArgs {
            url: some("  ").map(Sensitive::from),
            ..valid().database
        },
        ..valid()
    };

    assert_eq!(
        problems(args),
        [("DATABASE_URL", "must not be empty".to_owned())]
    );
}

#[rstest]
#[case("mysql://user:hunter2@h/db")]
#[case("not a url")]
#[case("http://localhost/db")]
#[case("")]
fn the_database_url_must_be_a_postgres_url_and_is_never_echoed(#[case] raw: &str) {
    let args = ServeArgs {
        database: DatabaseArgs {
            url: some(raw).map(Sensitive::from),
            ..DatabaseArgs::default()
        },
        ..valid()
    };

    let found = problems(args);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "DATABASE_URL");
    assert!(!found[0].1.contains("hunter2"));
}

#[rstest]
#[case("1", 1)]
#[case("100", 100)]
fn database_max_connections_accepts_its_bounds(#[case] raw: &str, #[case] expected: u32) {
    let args = ServeArgs {
        database: DatabaseArgs {
            max_connections: some(raw),
            ..valid().database
        },
        ..valid()
    };

    assert_eq!(
        Config::from_args(args).unwrap().database.max_connections,
        expected
    );
}

#[rstest]
#[case("0")]
#[case("101")]
#[case("-1")]
#[case("many")]
fn database_max_connections_rejects_values_outside_the_range(#[case] raw: &str) {
    let args = ServeArgs {
        database: DatabaseArgs {
            max_connections: some(raw),
            ..valid().database
        },
        ..valid()
    };

    assert_eq!(
        problems(args),
        [(
            "DATABASE_MAX_CONNECTIONS",
            "must be an integer from 1 to 100".to_owned()
        )]
    );
}

#[test]
fn an_unparsable_duration_names_its_variable() {
    let args = ServeArgs {
        database: DatabaseArgs {
            acquire_timeout: some("soon"),
            statement_timeout: some("5"),
            ..valid().database
        },
        health_probe_timeout: some("fast"),
        http_request_timeout: some("1 fortnight"),
        shutdown_grace_period: some("later"),
        ..valid()
    };

    let found = problems(args);

    assert_eq!(
        found
            .iter()
            .map(|(variable, _)| *variable)
            .collect::<Vec<_>>(),
        [
            "DATABASE_ACQUIRE_TIMEOUT",
            "DATABASE_STATEMENT_TIMEOUT",
            "HEALTH_PROBE_TIMEOUT",
            "HTTP_REQUEST_TIMEOUT",
            "SHUTDOWN_GRACE_PERIOD",
        ]
    );
    assert!(
        found
            .iter()
            .all(|(_, reason)| reason == "must be a duration such as 500ms, 2s or 1m")
    );
}

#[test]
fn the_migrate_wait_timeout_defaults_to_thirty_seconds() {
    let args = MigrateArgs {
        database: valid().database,
        wait_timeout: None,
        action: None,
    };

    let settings = MigrateSettings::from_args(&args).unwrap();

    assert_eq!(settings.wait_timeout, Duration::from_secs(30));
    assert_eq!(
        settings.database.url.expose(),
        "postgres://app:secret@localhost:5432/app"
    );
}

#[rstest]
#[case("1024", 1024)]
#[case("10485760", 10_485_760)]
fn http_max_body_bytes_accepts_its_bounds(#[case] raw: &str, #[case] expected: usize) {
    let args = ServeArgs {
        http_max_body_bytes: some(raw),
        ..valid()
    };

    assert_eq!(Config::from_args(args).unwrap().max_body_bytes, expected);
}

#[rstest]
#[case("1023")]
#[case("10485761")]
#[case("big")]
fn http_max_body_bytes_rejects_values_outside_the_range(#[case] raw: &str) {
    let args = ServeArgs {
        http_max_body_bytes: some(raw),
        ..valid()
    };

    assert_eq!(
        problems(args),
        [(
            "HTTP_MAX_BODY_BYTES",
            "must be an integer from 1024 to 10485760".to_owned()
        )]
    );
}

fn timeouts(acquire: &str, probe: &str, request: &str) -> ServeArgs {
    ServeArgs {
        database: DatabaseArgs {
            acquire_timeout: some(acquire),
            ..valid().database
        },
        health_probe_timeout: some(probe),
        http_request_timeout: some(request),
        ..valid()
    }
}

#[test]
fn the_probe_timeout_may_equal_the_acquire_timeout() {
    assert!(Config::from_args(timeouts("3s", "3s", "4s")).is_ok());
}

#[test]
fn the_probe_timeout_below_the_acquire_timeout_is_reported() {
    assert_eq!(
        problems(timeouts("4s", "3s", "10s")),
        [(
            "HEALTH_PROBE_TIMEOUT",
            "must not be shorter than DATABASE_ACQUIRE_TIMEOUT".to_owned()
        )]
    );
}

#[test]
fn the_request_timeout_must_exceed_the_probe_timeout() {
    assert_eq!(
        problems(timeouts("2s", "3s", "3s")),
        [(
            "HTTP_REQUEST_TIMEOUT",
            "must be longer than HEALTH_PROBE_TIMEOUT".to_owned()
        )]
    );
    assert!(Config::from_args(timeouts("2s", "3s", "3001ms")).is_ok());
}

#[rstest]
#[case::zero("0s")]
#[case::bare_zero("0")]
#[case::below_a_millisecond("500us")]
#[case::above_the_range("30d")]
#[case::just_above_the_range("24d 1s")]
fn a_statement_timeout_outside_one_millisecond_to_24_days_is_rejected(#[case] value: &str) {
    let args = ServeArgs {
        database: DatabaseArgs {
            statement_timeout: some(value),
            ..valid().database
        },
        ..valid()
    };

    assert_eq!(
        problems(args),
        [(
            "DATABASE_STATEMENT_TIMEOUT",
            "must be a duration from 1ms to 24d".to_owned()
        )]
    );
}

#[rstest]
#[case::lower_bound("1ms", Duration::from_millis(1))]
#[case::upper_bound("24d", Duration::from_hours(24 * 24))]
#[case::default_like("5s", Duration::from_secs(5))]
fn a_statement_timeout_inside_the_range_is_accepted(
    #[case] value: &str,
    #[case] expected: Duration,
) {
    let args = ServeArgs {
        database: DatabaseArgs {
            statement_timeout: some(value),
            ..valid().database
        },
        ..valid()
    };

    let config = Config::from_args(args).unwrap();

    assert_eq!(config.database.statement_timeout, expected);
}

#[test]
fn a_timeout_above_its_prd_ceiling_is_accepted() {
    let args = ServeArgs {
        database: DatabaseArgs {
            acquire_timeout: some("1m"),
            statement_timeout: some("10m"),
            ..valid().database
        },
        health_probe_timeout: some("2m"),
        http_request_timeout: some("5m"),
        shutdown_grace_period: some("10m"),
        http_max_body_bytes: some("10485760"),
        ..valid()
    };

    let config = Config::from_args(args).unwrap();

    assert_eq!(config.database.acquire_timeout, Duration::from_secs(60));
    assert_eq!(config.health_probe_timeout, Duration::from_secs(120));
    assert_eq!(config.shutdown_grace_period, Duration::from_secs(600));
}

#[test]
fn a_rule_between_two_variables_is_skipped_when_one_of_them_is_invalid() {
    let args = ServeArgs {
        health_probe_timeout: some("soon"),
        http_request_timeout: some("1s"),
        ..valid()
    };

    assert_eq!(variables(args), ["HEALTH_PROBE_TIMEOUT"]);
}

#[test]
fn every_problem_is_reported_in_one_run_in_the_order_of_the_table() {
    let args = ServeArgs {
        app_env: some("staging"),
        app_port: some("99999"),
        database: DatabaseArgs {
            url: some("mysql://user:hunter2@h/db").map(Sensitive::from),
            ..DatabaseArgs::default()
        },
        http_max_body_bytes: some("1"),
        ..ServeArgs::default()
    };

    let errors = Config::from_args(args).unwrap_err();

    assert_eq!(
        errors
            .problems()
            .iter()
            .map(|problem| problem.variable)
            .collect::<Vec<_>>(),
        ["APP_ENV", "APP_PORT", "DATABASE_URL", "HTTP_MAX_BODY_BYTES"]
    );
    assert_eq!(
        errors.to_string(),
        "the configuration is invalid (4 problem(s))"
    );
    assert!(
        errors
            .problems()
            .iter()
            .all(|problem| !problem.reason.contains("hunter2"))
    );
}

#[test]
fn the_two_listeners_need_different_ports_unless_the_system_picks_them() {
    let same = ServeArgs {
        app_port: some("9090"),
        ..valid()
    };
    let any = ServeArgs {
        app_port: some("0"),
        management_port: some("0"),
        ..valid()
    };

    assert_eq!(variables(same), ["MANAGEMENT_PORT"]);
    assert!(Config::from_args(any).is_ok());
}

fn version_of(raw: &str) -> Option<String> {
    let args = ServeArgs {
        service_version: some(raw),
        ..valid()
    };
    Config::from_args(args)
        .ok()
        .map(|config| config.build.version)
}

#[test]
fn a_build_label_is_short_and_plain() {
    let plain = "v1.2.3-rc.1+b:5/x@y_z";
    let longest = "a".repeat(128);

    assert_eq!(version_of("").as_deref(), Some("unknown"));
    assert_eq!(version_of(plain).as_deref(), Some(plain));
    assert_eq!(version_of(&longest), Some(longest.clone()));
    assert_eq!(version_of(&"a".repeat(129)), None);
}

type Mutator = fn(&mut ServeArgs);

/// One row per variable of `ServeArgs`: the variable, a way to make it the only problem, and the
/// variable that the problem names.
const FIELDS: [(&str, Mutator, &str); 40] = [
    (
        "MANAGEMENT_PORT",
        |a| a.management_port = some("x"),
        "MANAGEMENT_PORT",
    ),
    (
        "SERVICE_VERSION",
        |a| a.service_version = some("one two"),
        "SERVICE_VERSION",
    ),
    (
        "SERVICE_REVISION",
        |a| a.service_revision = some("a\"b"),
        "SERVICE_REVISION",
    ),
    ("APP_ENV", |a| a.app_env = some("x"), "APP_ENV"),
    ("APP_HOST", |a| a.app_host = some("x"), "APP_HOST"),
    ("APP_PORT", |a| a.app_port = some("x"), "APP_PORT"),
    ("LOG_LEVEL", |a| a.log_level = some("x=y"), "LOG_LEVEL"),
    ("DATABASE_URL", |a| a.database.url = None, "DATABASE_URL"),
    (
        "DATABASE_MAX_CONNECTIONS",
        |a| a.database.max_connections = some("x"),
        "DATABASE_MAX_CONNECTIONS",
    ),
    (
        "DATABASE_ACQUIRE_TIMEOUT",
        |a| a.database.acquire_timeout = some("x"),
        "DATABASE_ACQUIRE_TIMEOUT",
    ),
    (
        "DATABASE_STATEMENT_TIMEOUT",
        |a| a.database.statement_timeout = some("x"),
        "DATABASE_STATEMENT_TIMEOUT",
    ),
    (
        "HEALTH_PROBE_TIMEOUT",
        |a| a.health_probe_timeout = some("x"),
        "HEALTH_PROBE_TIMEOUT",
    ),
    (
        "HTTP_REQUEST_TIMEOUT",
        |a| a.http_request_timeout = some("x"),
        "HTTP_REQUEST_TIMEOUT",
    ),
    (
        "HTTP_MAX_BODY_BYTES",
        |a| a.http_max_body_bytes = some("x"),
        "HTTP_MAX_BODY_BYTES",
    ),
    (
        "SHUTDOWN_GRACE_PERIOD",
        |a| a.shutdown_grace_period = some("x"),
        "SHUTDOWN_GRACE_PERIOD",
    ),
    (
        "KAFKA_BOOTSTRAP_SERVERS",
        |a| a.kafka.bootstrap_servers = some("x"),
        "KAFKA_BOOTSTRAP_SERVERS",
    ),
    (
        "KAFKA_CLIENT_ID",
        |a| {
            a.kafka.bootstrap_servers = some("k:9092");
            a.kafka.security_protocol = some("ssl");
            a.kafka.client_id = some(" ");
        },
        "KAFKA_CLIENT_ID",
    ),
    (
        "KAFKA_SECURITY_PROTOCOL",
        |a| a.kafka.security_protocol = some("x"),
        "KAFKA_SECURITY_PROTOCOL",
    ),
    (
        "KAFKA_SASL_MECHANISM",
        |a| {
            a.kafka.bootstrap_servers = some("k:9092");
            a.kafka.security_protocol = some("sasl_ssl");
            a.kafka.sasl_username = some("user");
            a.kafka.sasl_password = Some("pass".to_owned().into());
        },
        "KAFKA_SASL_MECHANISM",
    ),
    (
        "KAFKA_SASL_USERNAME",
        |a| {
            a.kafka.bootstrap_servers = some("k:9092");
            a.kafka.security_protocol = some("sasl_ssl");
            a.kafka.sasl_mechanism = some("plain");
            a.kafka.sasl_password = Some("pass".to_owned().into());
        },
        "KAFKA_SASL_USERNAME",
    ),
    (
        "KAFKA_SASL_PASSWORD",
        |a| {
            a.kafka.bootstrap_servers = some("k:9092");
            a.kafka.security_protocol = some("sasl_ssl");
            a.kafka.sasl_mechanism = some("plain");
            a.kafka.sasl_username = some("user");
        },
        "KAFKA_SASL_PASSWORD",
    ),
    (
        "KAFKA_TLS_CA_FILE",
        |a| a.kafka.tls_ca_file = some("/nonexistent/ca.pem"),
        "KAFKA_TLS_CA_FILE",
    ),
    (
        "KAFKA_EVENTS_TOPIC",
        |a| a.kafka.events_topic = some(""),
        "KAFKA_EVENTS_TOPIC",
    ),
    (
        "KAFKA_CONSUMER_GROUP",
        |a| a.kafka.consumer_group = some(""),
        "KAFKA_CONSUMER_GROUP",
    ),
    (
        "KAFKA_DELIVERY_TIMEOUT_MS",
        |a| a.kafka.delivery_timeout = some("x"),
        "KAFKA_DELIVERY_TIMEOUT_MS",
    ),
    (
        "KAFKA_RETRY_DELAY_MS",
        |a| a.kafka.retry_delay = some("x"),
        "KAFKA_RETRY_DELAY_MS",
    ),
    (
        "KAFKA_BROKER_STATE_WINDOW",
        |a| a.kafka.broker_state_window = some("x"),
        "KAFKA_BROKER_STATE_WINDOW",
    ),
    (
        "CONSUMER_MAX_ATTEMPTS",
        |a| a.worker.consumer_max_attempts = some("x"),
        "CONSUMER_MAX_ATTEMPTS",
    ),
    (
        "CONSUMER_POLL_WAIT_MS",
        |a| a.worker.consumer_poll_wait = some("x"),
        "CONSUMER_POLL_WAIT_MS",
    ),
    (
        "PROCESSED_MESSAGE_TTL_SECONDS",
        |a| a.worker.processed_ttl = some("x"),
        "PROCESSED_MESSAGE_TTL_SECONDS",
    ),
    (
        "PROCESSED_MESSAGE_LEASE_SECONDS",
        |a| a.worker.processed_lease = some("x"),
        "PROCESSED_MESSAGE_LEASE_SECONDS",
    ),
    (
        "OUTBOX_ENABLED",
        |a| a.worker.outbox_enabled = some("x"),
        "OUTBOX_ENABLED",
    ),
    (
        "OUTBOX_BATCH_SIZE",
        |a| a.worker.outbox_batch_size = some("x"),
        "OUTBOX_BATCH_SIZE",
    ),
    (
        "OUTBOX_POLL_INTERVAL_MS",
        |a| a.worker.outbox_poll_interval = some("x"),
        "OUTBOX_POLL_INTERVAL_MS",
    ),
    (
        "OUTBOX_LEASE_MS",
        |a| a.worker.outbox_lease = some("x"),
        "OUTBOX_LEASE_MS",
    ),
    (
        "OUTBOX_PUBLISHED_RETENTION_DAYS",
        |a| a.worker.outbox_retention_days = some("x"),
        "OUTBOX_PUBLISHED_RETENTION_DAYS",
    ),
    (
        "WORKER_HEARTBEAT_FILE",
        |a| a.worker.heartbeat_file = some(""),
        "WORKER_HEARTBEAT_FILE",
    ),
    (
        "WORKER_HEARTBEAT_MAX_AGE_SECONDS",
        |a| a.worker.heartbeat_max_age = some("x"),
        "WORKER_HEARTBEAT_MAX_AGE_SECONDS",
    ),
    (
        "FEATURE_FLAGS_OFREP_URL",
        |a| a.flags.ofrep_url = some("x"),
        "FEATURE_FLAGS_OFREP_URL",
    ),
    (
        "FEATURE_FLAGS_TIMEOUT",
        |a| a.flags.timeout = some("x"),
        "FEATURE_FLAGS_TIMEOUT",
    ),
];

#[test]
fn every_field_of_serve_args_is_consumed_by_from_args() {
    use clap::{Args as _, Command};

    let declared: Vec<String> = ServeArgs::augment_args(Command::new("serve"))
        .get_arguments()
        .filter_map(|argument| argument.get_env())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let mut tested: Vec<&str> = FIELDS.iter().map(|(variable, _, _)| *variable).collect();
    tested.sort_unstable();
    let mut declared: Vec<&str> = declared.iter().map(String::as_str).collect();
    declared.sort_unstable();
    assert_eq!(declared, tested);

    for (variable, mutate, reported) in FIELDS {
        let mut args = valid();
        mutate(&mut args);
        assert_eq!(variables(args), [reported], "{variable} is not consumed");
    }
}

/// The consumer waits between two polls, so a longer delay would cost it its partitions.
#[test]
fn the_retry_delay_stays_within_the_poll_interval() {
    let with = |raw: &str| {
        let mut args = valid();
        args.kafka.retry_delay = some(raw);
        args
    };

    assert!(Config::from_args(with("300000")).is_ok());
    assert_eq!(variables(with("300001")), ["KAFKA_RETRY_DELAY_MS"]);
}

#[test]
fn a_processed_message_is_remembered_longer_than_it_is_held() {
    let with = |ttl: &str| {
        let mut args = valid();
        args.worker.processed_lease = some("60");
        args.worker.processed_ttl = some(ttl);
        args
    };

    assert!(Config::from_args(with("61")).is_ok());
    assert_eq!(variables(with("60")), ["PROCESSED_MESSAGE_TTL_SECONDS"]);
}

/// Without the outbox a request waits for the publish, which must be able to fail in time.
#[rstest]
#[case::no_outbox("false", "localhost:9092", "10000", &["HTTP_REQUEST_TIMEOUT"])]
#[case::outbox("true", "localhost:9092", "10000", &[])]
#[case::no_kafka("false", "", "10000", &[])]
#[case::short_enough("false", "localhost:9092", "9999", &[])]
fn a_publish_in_the_request_ends_before_the_request_does(
    #[case] outbox: &str,
    #[case] servers: &str,
    #[case] delivery: &str,
    #[case] named: &[&str],
) {
    let mut args = valid();
    args.app_env = some("dev");
    args.worker.outbox_enabled = some(outbox);
    args.kafka.bootstrap_servers = some(servers);
    args.kafka.delivery_timeout = some(delivery);

    let problems = Config::from_args(args)
        .err()
        .map_or_default(|errors| errors.problems().to_vec());

    let reported: Vec<_> = problems.iter().map(|problem| problem.variable).collect();
    assert_eq!(reported, named);
}

#[test]
fn a_flag_lookup_ends_before_the_request_does() {
    let with = |flags: &str| {
        let mut args = valid();
        args.flags.timeout = some(flags);
        args
    };

    assert!(Config::from_args(with("9999ms")).is_ok());
    assert_eq!(variables(with("10s")), ["HTTP_REQUEST_TIMEOUT"]);
}

#[rstest]
#[case::plain("http://relay")]
#[case::port_and_path("https://relay.flags:1031/base")]
#[case::ipv6("http://[::1]:1031")]
fn a_relay_url_with_a_host_is_accepted(#[case] raw: &str) {
    let mut args = valid();
    args.flags.ofrep_url = some(raw);

    let config = Config::from_args(args).unwrap();

    assert_eq!(config.flags.ofrep_url.as_deref(), Some(raw));
}

#[rstest]
#[case::other_scheme("ftp://relay")]
#[case::no_scheme("relay:1031")]
#[case::no_host("http://")]
#[case::port_only("http://:1031")]
#[case::port_text("http://relay:port")]
#[case::port_too_large("http://relay:70000")]
#[case::port_zero("http://relay:0")]
#[case::port_empty("http://relay:")]
#[case::user("http://ana@relay")]
#[case::user_and_password("https://ana:hunter2@relay")]
#[case::space("http://re lay")]
fn a_relay_url_that_cannot_work_is_refused_without_being_shown(#[case] raw: &str) {
    let mut args = valid();
    args.flags.ofrep_url = some(raw);

    assert_eq!(
        problems(args),
        [(
            "FEATURE_FLAGS_OFREP_URL",
            "must be an http:// or https:// URL with a host, a valid port and no user".to_owned()
        )]
    );
}

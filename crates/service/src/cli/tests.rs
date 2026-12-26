use clap::error::ErrorKind;
use clap::{Arg, CommandFactory as _};
use rstest::rstest;

use super::*;

fn parse(arguments: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("service").chain(arguments.iter().copied()))
}

fn serve_arguments() -> Vec<Arg> {
    ServeArgs::augment_args(clap::Command::new("serve"))
        .get_arguments()
        .cloned()
        .collect()
}

fn subcommand_help(name: &str) -> String {
    let mut command = Cli::command();
    command
        .find_subcommand_mut(name)
        .unwrap()
        .render_long_help()
        .to_string()
}

#[test]
fn serve_takes_every_setting_as_a_flag() {
    let cli = parse(&[
        "serve",
        "--app-env",
        "dev",
        "--app-host",
        "127.0.0.1",
        "--app-port",
        "9000",
        "--management-port",
        "9001",
        "--service-version",
        "1.2.3",
        "--service-revision",
        "abc",
        "--log-level",
        "debug",
        "--database-url",
        "postgres://u@h/d",
        "--database-max-connections",
        "7",
        "--database-acquire-timeout",
        "1s",
        "--database-statement-timeout",
        "2s",
        "--health-probe-timeout",
        "4s",
        "--http-request-timeout",
        "5s",
        "--http-max-body-bytes",
        "2048",
        "--shutdown-grace-period",
        "6s",
    ])
    .unwrap();

    let Command::Serve(args) = cli.command else {
        panic!("expected serve");
    };
    assert_eq!(args.app_env.as_deref(), Some("dev"));
    assert_eq!(args.app_host.as_deref(), Some("127.0.0.1"));
    assert_eq!(args.app_port.as_deref(), Some("9000"));
    assert_eq!(args.log_level.as_deref(), Some("debug"));
    assert_eq!(args.database.url.as_deref(), Some("postgres://u@h/d"));
    assert_eq!(args.database.max_connections.as_deref(), Some("7"));
    assert_eq!(args.database.acquire_timeout.as_deref(), Some("1s"));
    assert_eq!(args.database.statement_timeout.as_deref(), Some("2s"));
    assert_eq!(args.health_probe_timeout.as_deref(), Some("4s"));
    assert_eq!(args.http_request_timeout.as_deref(), Some("5s"));
    assert_eq!(args.http_max_body_bytes.as_deref(), Some("2048"));
    assert_eq!(args.shutdown_grace_period.as_deref(), Some("6s"));
}

#[test]
fn check_config_takes_the_arguments_of_serve() {
    let cli = parse(&["check-config", "--app-port", "9000"]).unwrap();

    let Command::CheckConfig(args) = cli.command else {
        panic!("expected check-config");
    };
    assert_eq!(args.app_port.as_deref(), Some("9000"));
}

#[test]
fn migrate_applies_by_default_and_reverts_on_request() {
    let apply = parse(&["migrate", "--wait-timeout", "5s", "--database-url", "u"]).unwrap();
    let revert = parse(&["migrate", "revert"]).unwrap();

    let Command::Migrate(apply) = apply.command else {
        panic!("expected migrate");
    };
    assert_eq!(apply.action, None);
    assert_eq!(apply.wait_timeout.as_deref(), Some("5s"));
    assert_eq!(apply.database.url.as_deref(), Some("u"));
    let Command::Migrate(revert) = revert.command else {
        panic!("expected migrate");
    };
    assert_eq!(revert.action, Some(MigrateAction::Revert));
}

#[rstest]
#[case("openapi-export")]
#[case("graphql-export")]
fn the_exports_take_an_optional_output_path(#[case] name: &str) {
    let to_stdout = parse(&[name]).unwrap();
    let to_file = parse(&[name, "--output", "out.txt"]).unwrap();

    let (Command::OpenapiExport(stdout) | Command::GraphqlExport(stdout)) = to_stdout.command
    else {
        panic!("expected an export");
    };
    let (Command::OpenapiExport(file) | Command::GraphqlExport(file)) = to_file.command else {
        panic!("expected an export");
    };
    assert_eq!(stdout.output, None);
    assert_eq!(file.output, Some(PathBuf::from("out.txt")));
}

#[test]
fn the_export_commands_are_told_apart() {
    assert!(matches!(
        parse(&["openapi-export"]).unwrap().command,
        Command::OpenapiExport(_)
    ));
    assert!(matches!(
        parse(&["graphql-export"]).unwrap().command,
        Command::GraphqlExport(_)
    ));
}

#[test]
fn healthcheck_takes_a_port_and_a_host() {
    let cli = parse(&["healthcheck", "--port", "9100", "--host", "10.0.3.7"]).unwrap();

    let Command::Healthcheck(args) = cli.command else {
        panic!("expected healthcheck");
    };
    assert_eq!(args.port.as_deref(), Some("9100"));
    assert_eq!(args.host.as_deref(), Some("10.0.3.7"));
}

#[rstest]
#[case("outbox-relay")]
#[case("consume")]
fn the_workers_take_the_arguments_of_serve(#[case] name: &str) {
    let cli = parse(&[name, "--kafka-bootstrap-servers", "k:9092"]).unwrap();

    let (Command::OutboxRelay(args) | Command::Consume(args)) = cli.command else {
        panic!("expected a worker");
    };
    assert_eq!(args.kafka.bootstrap_servers.as_deref(), Some("k:9092"));
}

#[test]
fn redrive_takes_its_options_and_the_arguments_of_serve() {
    let cli = parse(&[
        "redrive",
        "--topic",
        "t",
        "--limit",
        "5",
        "--dry-run",
        "--from-oldest",
        "--kafka-consumer-group",
        "g",
    ])
    .unwrap();

    let Command::Redrive(args) = cli.command else {
        panic!("expected redrive");
    };
    assert_eq!(args.topic.as_deref(), Some("t"));
    assert_eq!(args.limit, 5);
    assert!(args.dry_run && args.from_oldest);
    assert_eq!(args.service.kafka.consumer_group.as_deref(), Some("g"));
}

#[test]
fn redrive_takes_one_hundred_messages_by_default_and_never_none() {
    let cli = parse(&["redrive"]).unwrap();
    let none = parse(&["redrive", "--limit", "0"]).unwrap_err();

    let Command::Redrive(args) = cli.command else {
        panic!("expected redrive");
    };
    assert_eq!((args.limit, args.dry_run, args.topic), (100, false, None));
    assert_eq!(none.kind(), ErrorKind::ValueValidation);
}

#[test]
fn the_password_of_the_brokers_is_never_shown() {
    let cli = parse(&["serve", "--kafka-sasl-password", "topsecret"]).unwrap();

    let Command::Serve(args) = cli.command else {
        panic!("expected serve");
    };
    assert_eq!(
        args.kafka.sasl_password.as_ref().unwrap().expose(),
        "topsecret"
    );
    assert!(!format!("{args:?}").contains("topsecret"));
}

#[test]
fn healthcheck_takes_the_heartbeat_of_a_worker() {
    let cli = parse(&[
        "healthcheck",
        "--worker",
        "--heartbeat-file",
        "/tmp/beat",
        "--heartbeat-max-age",
        "5",
    ])
    .unwrap();

    let Command::Healthcheck(args) = cli.command else {
        panic!("expected healthcheck");
    };
    assert!(args.worker);
    assert_eq!(args.heartbeat_file.as_deref(), Some("/tmp/beat"));
    assert_eq!(args.heartbeat_max_age.as_deref(), Some("5"));
}

#[rstest]
#[case(&["frobnicate"], ErrorKind::InvalidSubcommand)]
#[case(&["serve", "--frobnicate"], ErrorKind::UnknownArgument)]
#[case(&["--frobnicate"], ErrorKind::UnknownArgument)]
#[case(&[], ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand)]
fn a_usage_error_has_exit_status_2(#[case] arguments: &[&str], #[case] kind: ErrorKind) {
    let error = parse(arguments).unwrap_err();

    assert_eq!(error.kind(), kind);
    assert_eq!(error.exit_code(), 2);
}

#[rstest]
#[case("--help")]
#[case("--version")]
fn help_and_version_are_not_failures(#[case] flag: &str) {
    let error = parse(&[flag]).unwrap_err();

    assert_eq!(error.exit_code(), 0);
    assert!(!error.use_stderr());
}

#[test]
fn the_version_is_the_package_version() {
    let error = parse(&["--version"]).unwrap_err();

    assert_eq!(
        error.to_string().trim(),
        format!("service {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn every_setting_is_bound_to_a_variable_whose_value_is_never_printed() {
    let arguments = serve_arguments();

    assert!(
        arguments
            .iter()
            .all(|argument| argument.get_env().is_some())
    );
    assert!(arguments.iter().all(Arg::is_hide_env_values_set));
}

#[test]
fn serve_declares_exactly_the_variables_of_the_configuration_table() {
    let mut variables: Vec<String> = serve_arguments()
        .iter()
        .filter_map(|argument| argument.get_env())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    variables.sort();

    let mut expected = vec![
        "APP_ENV",
        "APP_HOST",
        "APP_PORT",
        "MANAGEMENT_PORT",
        "SERVICE_REVISION",
        "SERVICE_VERSION",
        "DATABASE_ACQUIRE_TIMEOUT",
        "DATABASE_MAX_CONNECTIONS",
        "DATABASE_STATEMENT_TIMEOUT",
        "DATABASE_URL",
        "HEALTH_PROBE_TIMEOUT",
        "HTTP_MAX_BODY_BYTES",
        "HTTP_REQUEST_TIMEOUT",
        "LOG_LEVEL",
        "SHUTDOWN_GRACE_PERIOD",
        "KAFKA_BOOTSTRAP_SERVERS",
        "KAFKA_CLIENT_ID",
        "KAFKA_SECURITY_PROTOCOL",
        "KAFKA_SASL_MECHANISM",
        "KAFKA_SASL_USERNAME",
        "KAFKA_SASL_PASSWORD",
        "KAFKA_TLS_CA_FILE",
        "KAFKA_EVENTS_TOPIC",
        "KAFKA_CONSUMER_GROUP",
        "KAFKA_DELIVERY_TIMEOUT_MS",
        "KAFKA_RETRY_DELAY_MS",
        "KAFKA_BROKER_STATE_WINDOW",
        "CONSUMER_MAX_ATTEMPTS",
        "CONSUMER_POLL_WAIT_MS",
        "PROCESSED_MESSAGE_TTL_SECONDS",
        "PROCESSED_MESSAGE_LEASE_SECONDS",
        "OUTBOX_ENABLED",
        "OUTBOX_BATCH_SIZE",
        "OUTBOX_POLL_INTERVAL_MS",
        "OUTBOX_LEASE_MS",
        "OUTBOX_PUBLISHED_RETENTION_DAYS",
        "WORKER_HEARTBEAT_FILE",
        "WORKER_HEARTBEAT_MAX_AGE_SECONDS",
        "FEATURE_FLAGS_OFREP_URL",
        "FEATURE_FLAGS_TIMEOUT",
    ];
    expected.sort_unstable();
    assert_eq!(variables, expected);
}

#[test]
fn no_setting_is_hidden_from_the_help() {
    assert!(serve_arguments().iter().all(|a| !a.is_hide_set()));
}

#[test]
fn the_serve_help_lists_every_variable() {
    let help = subcommand_help("serve");

    for argument in &serve_arguments() {
        let flag = format!("--{}", argument.get_long().unwrap());
        assert!(help.contains(&flag), "{flag} is missing");
        let variable = argument.get_env().unwrap().to_string_lossy();
        assert!(help.contains(&format!("[env: {variable}]")));
    }
}

#[test]
fn the_migrate_and_healthcheck_settings_are_bound_to_their_variables() {
    let migrate = Cli::command();
    let migrate = migrate.find_subcommand("migrate").unwrap();
    let healthcheck = Cli::command();
    let healthcheck = healthcheck.find_subcommand("healthcheck").unwrap();

    let wait = migrate
        .get_arguments()
        .find(|argument| argument.get_id() == "wait_timeout")
        .unwrap();
    let port = healthcheck
        .get_arguments()
        .find(|argument| argument.get_id() == "port")
        .unwrap();
    assert_eq!(wait.get_env().unwrap(), "DATABASE_WAIT_TIMEOUT");
    assert!(wait.is_hide_env_values_set());
    let host = healthcheck
        .get_arguments()
        .find(|argument| argument.get_id() == "host")
        .unwrap();
    assert_eq!(port.get_env().unwrap(), "APP_PORT");
    assert!(port.is_hide_env_values_set());
    assert_eq!(host.get_env().unwrap(), "APP_HOST");
    assert!(host.is_hide_env_values_set());
}

#[test]
fn a_secret_is_never_printed() {
    let secret: Secret = "hunter2".parse().unwrap();

    assert_eq!(format!("{secret:?}"), "Secret(***)");
    assert_eq!(secret.expose(), "hunter2");
}

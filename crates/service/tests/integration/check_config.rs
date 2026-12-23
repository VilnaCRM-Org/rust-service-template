use std::fs::File;
use std::process::Stdio;

use rstest::rstest;

use crate::support::{Scratch, VALID_ENVIRONMENT, stderr, stdout};

const FULL_ENVIRONMENT: [(&str, &str); 15] = [
    ("MANAGEMENT_PORT", "0"),
    ("SERVICE_VERSION", "1.2.3"),
    ("SERVICE_REVISION", "abc123"),
    ("APP_ENV", "dev"),
    ("APP_HOST", "127.0.0.1"),
    ("APP_PORT", "0"),
    ("LOG_LEVEL", "debug"),
    (
        "DATABASE_URL",
        "postgres://app:local-dev-only@127.0.0.1:5432/app",
    ),
    ("DATABASE_MAX_CONNECTIONS", "5"),
    ("DATABASE_ACQUIRE_TIMEOUT", "1s"),
    ("DATABASE_STATEMENT_TIMEOUT", "2s"),
    ("HEALTH_PROBE_TIMEOUT", "2s"),
    ("HTTP_REQUEST_TIMEOUT", "5s"),
    ("HTTP_MAX_BODY_BYTES", "2048"),
    ("SHUTDOWN_GRACE_PERIOD", "3s"),
];

#[test]
fn a_valid_environment_exits_0_and_prints_configuration_ok() {
    let scratch = Scratch::new();

    let output = scratch.run(&["check-config"], &VALID_ENVIRONMENT);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "configuration OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn every_variable_of_the_table_is_accepted_together() {
    let scratch = Scratch::new();

    let output = scratch.run(&["check-config"], &FULL_ENVIRONMENT);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "configuration OK\n");
}

#[test]
fn variables_of_the_removed_cloud_broker_have_no_effect() {
    let scratch = Scratch::new();
    let variables = [
        VALID_ENVIRONMENT[0],
        ("AWS_ACCESS_KEY_ID", "key"),
        ("AWS_ENDPOINT_URL", "not a url"),
    ];

    let output = scratch.run(&["check-config"], &variables);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "configuration OK\n");
}

#[test]
fn flags_replace_variables() {
    let scratch = Scratch::new();

    let output = scratch.run(&["check-config", "--database-url", "postgres://u@h/d"], &[]);

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn every_invalid_or_missing_variable_is_named_in_one_run_without_its_value() {
    let scratch = Scratch::new();

    let output = scratch.run(
        &["check-config"],
        &[
            ("DATABASE_URL", "mysql://user:hunter2@h/db"),
            ("APP_PORT", "99999"),
            ("APP_ENV", "staging"),
        ],
    );

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    let errors = stderr(&output);
    let lines: Vec<&str> = errors.lines().collect();
    assert_eq!(lines.len(), 3, "{errors}");
    assert!(lines[0].starts_with("APP_ENV: "));
    assert!(lines[1].starts_with("APP_PORT: "));
    assert!(lines[2].starts_with("DATABASE_URL: "));
    assert!(!errors.contains("hunter2"));
    assert!(!errors.contains("99999"));
    assert!(!errors.contains("staging"));
}

#[rstest]
#[case("0")]
#[case("500us")]
#[case("30d")]
fn a_statement_timeout_outside_its_range_is_rejected(#[case] value: &str) {
    let scratch = Scratch::new();
    let variables = [VALID_ENVIRONMENT[0], ("DATABASE_STATEMENT_TIMEOUT", value)];

    let output = scratch.run(&["check-config"], &variables);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "DATABASE_STATEMENT_TIMEOUT: must be a duration from 1ms to 24d\n"
    );
}

#[test]
fn the_help_lists_every_flag_and_never_a_value() {
    let scratch = Scratch::new();
    let variables = [
        ("DATABASE_URL", "postgres://u:topsecret@h/db"),
        ("APP_PORT", "4242"),
    ];

    let serve = scratch.run(&["serve", "--help"], &variables);
    let root = scratch.run(&["--help"], &variables);

    for output in [&serve, &root] {
        assert_eq!(output.status.code(), Some(0));
        let text = stdout(output);
        assert!(!text.contains("topsecret"));
        assert!(!text.contains("4242"));
    }
    let help = stdout(&serve);
    for flag in [
        "--app-env",
        "--app-host",
        "--app-port",
        "--management-port",
        "--service-version",
        "--service-revision",
        "--log-level",
        "--database-url",
        "--database-max-connections",
        "--database-acquire-timeout",
        "--database-statement-timeout",
        "--health-probe-timeout",
        "--http-request-timeout",
        "--http-max-body-bytes",
        "--shutdown-grace-period",
    ] {
        assert!(help.contains(flag), "{flag} is missing from the help");
    }
    assert!(help.contains("[env: DATABASE_URL]"));
    assert!(stdout(&root).contains("check-config"));
}

#[test]
fn the_version_is_the_package_version() {
    let scratch = Scratch::new();

    let output = scratch.run(&["--version"], &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        format!("service {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[rstest]
#[case(&["frobnicate"])]
#[case(&["check-config", "--frobnicate"])]
#[case(&[])]
fn a_usage_error_exits_2_with_the_text_on_stderr(#[case] arguments: &[&str]) {
    let scratch = Scratch::new();

    let output = scratch.run(arguments, &VALID_ENVIRONMENT);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    assert!(stderr(&output).contains("Usage:"));
}

#[test]
fn the_env_file_of_the_working_directory_is_loaded() {
    let scratch = Scratch::new();
    scratch.write(
        ".env",
        "DB_USER=u\nDATABASE_URL=postgres://${DB_USER}:p@h/d\n",
    );

    let output = scratch.run(&["check-config"], &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "configuration OK\n");
}

#[test]
fn the_process_environment_wins_over_the_env_file() {
    let scratch = Scratch::new();
    scratch.write(".env", "APP_PORT=9000\n");

    let invalid_in_the_process = scratch.run(
        &["check-config"],
        &[VALID_ENVIRONMENT[0], ("APP_PORT", "not-a-port")],
    );
    scratch.write(".env", "APP_PORT=not-a-port\n");
    let valid_in_the_process = scratch.run(
        &["check-config"],
        &[VALID_ENVIRONMENT[0], ("APP_PORT", "9001")],
    );

    assert_eq!(invalid_in_the_process.status.code(), Some(2));
    assert!(stderr(&invalid_in_the_process).starts_with("APP_PORT: "));
    assert_eq!(valid_in_the_process.status.code(), Some(0));
}

#[test]
fn a_directory_without_an_env_file_has_no_configuration() {
    let scratch = Scratch::new();
    assert!(!scratch.path().join(".env").exists());

    let output = scratch.run(&["check-config"], &[]);

    assert_eq!(output.status.code(), Some(2));
    let errors = stderr(&output);
    assert_eq!(errors, "DATABASE_URL: is required\n");
}

#[test]
fn a_failed_write_of_the_success_line_exits_1() {
    let scratch = Scratch::new();
    let mut command = scratch.service(&["check-config"], &VALID_ENVIRONMENT);
    command.stdout(Stdio::from(
        File::options().write(true).open("/dev/full").unwrap(),
    ));

    let output = command.output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("error: "));
}

#[test]
fn a_failed_write_of_a_problem_line_exits_1() {
    let scratch = Scratch::new();
    let mut command = scratch.service(&["check-config"], &[]);
    command.stderr(Stdio::from(
        File::options().write(true).open("/dev/full").unwrap(),
    ));

    let output = command.output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
}

#[test]
fn a_failed_write_of_the_help_exits_1() {
    let scratch = Scratch::new();
    let mut command = scratch.service(&["--help"], &[]);
    command.stdout(Stdio::from(
        File::options().write(true).open("/dev/full").unwrap(),
    ));

    let output = command.output().unwrap();

    assert_eq!(output.status.code(), Some(1));
}

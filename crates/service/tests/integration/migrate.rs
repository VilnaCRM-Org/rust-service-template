//! `service migrate` and `service migrate revert` against a database of its own.

use std::fs::File;
use std::process::{Output, Stdio};
use std::time::Duration;

use serde_json::Value;
use sqlx::PgPool;
use tokio::time::Instant;

use crate::support::{
    DEAD_DATABASE_URL, Scratch, database_url, entries, problems, silent_listener, stderr, stdout,
};

const TABLE_EXISTS: &str = "SELECT to_regclass('example_api_resources') IS NOT NULL";
const OUTBOX_EXISTS: &str = "SELECT to_regclass('outbox_messages') IS NOT NULL";
const LOG_EXISTS: &str = "SELECT to_regclass('processed_messages') IS NOT NULL";
/// The migrations, newest first: the order in which `revert` takes them back.
const VERSIONS: [&str; 3] = ["20261224000001", "20261224000000", "20261110000000"];
/// What a process start and the output handling may add to a wait that is bounded by its timeout.
const MARGIN: Duration = Duration::from_millis(700);

async fn table_exists(pool: &PgPool) -> bool {
    exists(pool, TABLE_EXISTS).await
}

async fn exists(pool: &PgPool, query: &'static str) -> bool {
    sqlx::query_scalar(query).fetch_one(pool).await.unwrap()
}

/// The message of the one entry of a migration that succeeded, with its number.
fn done(output: &Output) -> String {
    let entries = entries(output);
    assert_eq!(stdout(output), "");
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0]["level"], "INFO");
    let message = entries[0]["message"].as_str().unwrap();
    ["count", "version"]
        .iter()
        .filter_map(|name| entries[0][name].as_i64())
        .fold(message.to_owned(), |text, value| format!("{text}: {value}"))
}

/// Checks that `lines` are one entry per failed attempt and then the failure of the command.
fn assert_waited_then_failed(lines: &[Value], attempts: usize, kind: &str) {
    assert_eq!(lines.len(), attempts.saturating_add(1), "{lines:?}");
    for (line, number) in lines.iter().zip(1..=attempts) {
        assert_eq!(line["message"], "waiting for database", "{line}");
        assert_eq!(line["operation"], "database.connect", "{line}");
        assert_eq!(line["dependency"], "database", "{line}");
        assert_eq!(line["error.kind"], kind, "{line}");
        assert_eq!(line["attempt"], number, "{line}");
        assert!(line["duration_ms"].is_u64(), "{line}");
    }
    let last = &lines[attempts];
    assert_eq!(last["message"], "command failed", "{last}");
    assert_eq!(last["operation"], "database.migrate", "{last}");
    assert_eq!(last["error.kind"], kind, "{last}");
}

#[sqlx::test(migrations = false)]
async fn migrate_applies_once_and_changes_nothing_the_second_time(pool: PgPool) {
    let url = database_url(&pool).await;
    let scratch = Scratch::new();

    let first = scratch.run(&["migrate"], &[("DATABASE_URL", &url)]);
    let table_after_first = table_exists(&pool).await;
    let second = scratch.run(&["migrate"], &[("DATABASE_URL", &url)]);

    assert!(first.status.success());
    assert_eq!(done(&first), "applied the pending migrations: 3");
    assert!(table_after_first);
    assert!(second.status.success());
    assert_eq!(done(&second), "applied the pending migrations: 0");
    assert!(table_exists(&pool).await);
}

#[sqlx::test(migrations = false)]
async fn revert_takes_one_migration_at_a_time_and_migrate_applies_them_again(pool: PgPool) {
    let url = database_url(&pool).await;
    let scratch = Scratch::new();
    let variables = [("DATABASE_URL", url.as_str())];
    assert!(scratch.run(&["migrate"], &variables).status.success());

    let first = scratch.run(&["migrate", "revert"], &variables);
    let after_first = (
        exists(&pool, LOG_EXISTS).await,
        exists(&pool, OUTBOX_EXISTS).await,
        table_exists(&pool).await,
    );
    let second = scratch.run(&["migrate", "revert"], &variables);
    let third = scratch.run(&["migrate", "revert"], &variables);
    let table_after_third = table_exists(&pool).await;
    let fourth = scratch.run(&["migrate", "revert"], &variables);
    let again = scratch.run(&["migrate"], &variables);

    for (output, version) in [&first, &second, &third].into_iter().zip(VERSIONS) {
        assert!(output.status.success());
        assert_eq!(done(output), format!("reverted the migration: {version}"));
    }
    assert_eq!(after_first, (false, true, true));
    assert!(!table_after_third);
    assert!(fourth.status.success());
    assert_eq!(done(&fourth), "nothing to revert");
    assert!(again.status.success());
    assert_eq!(done(&again), "applied the pending migrations: 3");
    assert!(table_exists(&pool).await);
}

#[sqlx::test(migrations = false)]
async fn revert_on_a_database_that_was_never_migrated_has_nothing_to_revert(pool: PgPool) {
    let url = database_url(&pool).await;

    let output = Scratch::new().run(&["migrate", "revert"], &[("DATABASE_URL", &url)]);

    assert!(output.status.success());
    assert_eq!(done(&output), "nothing to revert");
    assert!(!table_exists(&pool).await);
}

#[test]
fn an_unreachable_database_is_retried_once_per_second_and_then_fails() {
    let scratch = Scratch::new();
    let started = Instant::now();

    let output = scratch.run(
        &["migrate"],
        &[
            ("DATABASE_URL", DEAD_DATABASE_URL),
            ("DATABASE_WAIT_TIMEOUT", "2s"),
        ],
    );

    let elapsed = started.elapsed();
    let lines = entries(&output);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_waited_then_failed(&lines, 2, "connection_refused");
    assert!(
        !stderr(&output).contains("unused"),
        "the password is not printed: {lines:?}"
    );
    assert!(elapsed >= Duration::from_secs(1), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(2) + MARGIN, "{elapsed:?}");
}

#[test]
fn a_wait_shorter_than_a_second_still_makes_one_attempt() {
    let output = Scratch::new().run(
        &["migrate", "revert"],
        &[
            ("DATABASE_URL", DEAD_DATABASE_URL),
            ("DATABASE_WAIT_TIMEOUT", "100ms"),
        ],
    );

    assert_eq!(output.status.code(), Some(1));
    assert_waited_then_failed(&entries(&output), 1, "connection_refused");
}

#[test]
fn a_database_that_accepts_but_never_answers_is_a_failed_attempt_after_the_acquire_timeout() {
    let (log, status, _elapsed) = migrate_against_a_silent_database("1s", "300ms");

    assert_eq!(status, Some(1));
    assert_waited_then_failed(&log, 1, "timeout");
}

/// Runs `service migrate` against a listener that never answers, and returns the log, the status
/// and the time the whole command took.
fn migrate_against_a_silent_database(
    wait: &str,
    acquire: &str,
) -> (Vec<Value>, Option<i32>, Duration) {
    let listener = silent_listener();
    let url = format!(
        "postgres://app:unused@127.0.0.1:{}/app",
        listener.local_addr().unwrap().port()
    );
    let started = Instant::now();

    let output = Scratch::new().run(
        &["migrate"],
        &[
            ("DATABASE_URL", &url),
            ("DATABASE_WAIT_TIMEOUT", wait),
            ("DATABASE_ACQUIRE_TIMEOUT", acquire),
        ],
    );

    (entries(&output), output.status.code(), started.elapsed())
}

#[test]
fn an_attempt_is_cut_at_the_time_left_of_the_wait() {
    // An attempt that is not cut would last the whole acquire timeout of 10 s, far past the bound.
    let (log, status, elapsed) = migrate_against_a_silent_database("1500ms", "10s");

    assert_eq!(status, Some(1));
    assert_waited_then_failed(&log, 1, "timeout");
    assert!(elapsed >= Duration::from_millis(1500), "{elapsed:?}");
    assert!(
        elapsed < Duration::from_millis(1500) + MARGIN,
        "the attempt ran past the timeout: {elapsed:?}"
    );
}

#[test]
fn the_whole_wait_ends_within_the_timeout_and_no_attempt_starts_after_it() {
    let (log, status, elapsed) = migrate_against_a_silent_database("2500ms", "2s");

    assert_eq!(status, Some(1));
    assert_waited_then_failed(&log, 1, "timeout");
    assert!(elapsed >= Duration::from_millis(2500), "{elapsed:?}");
    assert!(
        elapsed < Duration::from_millis(2500) + MARGIN,
        "the wait ran past the timeout: {elapsed:?}"
    );
}

#[test]
fn a_silent_database_is_attempted_again_while_time_is_left() {
    let (log, status, elapsed) = migrate_against_a_silent_database("3s", "1s");

    assert_eq!(status, Some(1));
    assert_waited_then_failed(&log, 2, "timeout");
    assert!(
        elapsed < Duration::from_secs(3) + MARGIN,
        "the wait ran past the timeout: {elapsed:?}"
    );
}

#[test]
fn a_missing_database_url_is_named_and_rejected() {
    let output = Scratch::new().run(&["migrate"], &[]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        problems(&entries(&output)),
        [("DATABASE_URL", "is required")]
    );
}

#[test]
fn an_invalid_wait_timeout_is_named_and_rejected() {
    let output = Scratch::new().run(
        &["migrate", "revert"],
        &[
            ("DATABASE_URL", DEAD_DATABASE_URL),
            ("DATABASE_WAIT_TIMEOUT", "soon"),
        ],
    );

    assert_eq!(output.status.code(), Some(2));
    let log = stderr(&output);
    assert_eq!(problems(&entries(&output))[0].0, "DATABASE_WAIT_TIMEOUT");
    assert!(!log.contains("soon"), "the value is not echoed: {log}");
}

#[test]
fn a_log_that_cannot_be_written_changes_no_exit_status() {
    let scratch = Scratch::new();
    let mut command = scratch.service(&["migrate"], &[]);
    command.stderr(Stdio::from(
        File::options().write(true).open("/dev/full").unwrap(),
    ));

    let status = command.status().unwrap();

    assert_eq!(status.code(), Some(2));
}

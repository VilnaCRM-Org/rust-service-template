//! `service migrate` and `service migrate revert`: wait for the database, then apply every pending
//! migration or revert the most recently applied one. It runs as a Job, so everything it says is a
//! log entry.

use std::error::Error;
use std::io;
use std::process::ExitCode;
use std::time::Duration;

use shared_infrastructure::persistence::{MIGRATOR, connect_lazy};
use shared_logging::{Dependency, DependencyFailure, log_failure};
use sqlx::migrate::Migrate as _;
use sqlx::{ConnectOptions as _, PgPool};
use tokio::time::Instant;

use crate::cli::{MigrateAction, MigrateArgs};
use crate::command::{self, serve};
use crate::config::MigrateSettings;
use crate::telemetry;

/// Pause between two attempts to reach the database.
const ATTEMPT_INTERVAL: Duration = Duration::from_secs(1);

/// Applies the pending migrations or, with the action `revert`, reverts the most recent one.
///
/// The entry is `applied the pending migrations` with their `count`, `reverted the migration` with
/// its `version`, or `nothing to revert`.
///
/// Returns 0 on success, 1 when the database stays unreachable or a migration fails (the entry
/// `command failed` says why) and 2 for an invalid configuration, which is one entry
/// `invalid configuration` per problem.
pub fn run(args: &MigrateArgs) -> ExitCode {
    telemetry::init_command();
    let settings = match MigrateSettings::from_args(args) {
        Ok(settings) => settings,
        Err(errors) => return serve::report(&errors),
    };
    match execute(&settings, args.action) {
        Ok(done) => {
            log_done(done);
            ExitCode::SUCCESS
        }
        Err(error) => command::failure("database.migrate", Dependency::Database, &*error),
    }
}

/// What the command did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Done {
    /// So many migrations were pending.
    Applied(usize),
    /// The migration of this version is not applied any more.
    Reverted(i64),
    /// No migration was applied.
    Nothing,
}

fn log_done(done: Done) {
    let message = match done {
        Done::Applied(_) => "applied the pending migrations",
        Done::Reverted(_) => "reverted the migration",
        Done::Nothing => "nothing to revert",
    };
    let (count, version) = match done {
        Done::Applied(count) => (Some(count), None),
        Done::Reverted(version) => (None, Some(version)),
        Done::Nothing => (None, None),
    };
    tracing::info!(count, version, "{message}");
}

/// Waits for the database, does the action and says what was done.
fn execute(
    settings: &MigrateSettings,
    action: Option<MigrateAction>,
) -> Result<Done, Box<dyn Error>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let pool = connect_lazy(&settings.database)?;
            let wait = Wait {
                attempts: u32::try_from(settings.wait_timeout.as_secs())
                    .unwrap_or(u32::MAX)
                    .max(1),
                timeout: settings.wait_timeout,
                limit: settings.database.acquire_timeout,
            };
            wait_for_database(&pool, wait).await?;
            Ok(match action {
                None => Done::Applied(apply(&pool).await?),
                Some(MigrateAction::Revert) => {
                    revert(&pool).await?.map_or(Done::Nothing, Done::Reverted)
                }
            })
        })
}

/// Tries to open a connection, one attempt per second, until the wait timeout has elapsed, and
/// logs every failed attempt. The error of the last attempt is returned.
///
/// The timeout is a deadline measured from the first attempt: an attempt is limited to the time
/// left, and no attempt starts once the deadline has passed. A wait shorter than a second still
/// makes one attempt. An attempt is one connection, not a pool acquisition: a pool retries until
/// its own timeout, so the attempts would no longer be a second apart. Each attempt lasts at most
/// `Wait::limit`.
async fn wait_for_database(pool: &PgPool, wait: Wait) -> Result<(), sqlx::Error> {
    let started = Instant::now();
    for number in 1..wait.attempts {
        let limit = wait.limit.min(time_left(started, wait.timeout));
        let Err(error) = attempt(pool, limit, number).await else {
            return Ok(());
        };
        tokio::time::sleep(ATTEMPT_INTERVAL.min(time_left(started, wait.timeout))).await;
        if time_left(started, wait.timeout).is_zero() {
            return Err(error);
        }
    }
    let limit = wait.limit.min(time_left(started, wait.timeout));
    attempt(pool, limit, wait.attempts).await
}

fn time_left(started: Instant, timeout: Duration) -> Duration {
    timeout.saturating_sub(started.elapsed())
}

#[derive(Clone, Copy)]
struct Wait {
    /// The most attempts that fit into `timeout`, one per second, and at least one.
    attempts: u32,
    timeout: Duration,
    limit: Duration,
}

async fn attempt(pool: &PgPool, limit: Duration, number: u32) -> Result<(), sqlx::Error> {
    let started = Instant::now();
    let options = pool.connect_options();
    let connected = tokio::time::timeout(limit, options.connect())
        .await
        .unwrap_or_else(|_elapsed| Err(timed_out()));
    connected.map(drop).inspect_err(|error| {
        log_waiting(error, started.elapsed(), number);
    })
}

fn timed_out() -> sqlx::Error {
    sqlx::Error::Io(io::Error::new(
        io::ErrorKind::TimedOut,
        "the connection attempt timed out",
    ))
}

fn log_waiting(error: &sqlx::Error, waited: Duration, number: u32) {
    let failure = DependencyFailure::caused_by("database.connect", Dependency::Database, error)
        .after(waited)
        .on_attempt(number);
    log_failure!(WARN, failure, "waiting for database");
}

/// Applies every pending migration and returns how many were applied.
async fn apply(pool: &PgPool) -> Result<usize, Box<dyn Error>> {
    let mut connection = pool.acquire().await?;
    connection
        .ensure_migrations_table(&MIGRATOR.table_name)
        .await?;
    let before = connection
        .list_applied_migrations(&MIGRATOR.table_name)
        .await?
        .len();
    MIGRATOR.run(&mut *connection).await?;
    let after = connection
        .list_applied_migrations(&MIGRATOR.table_name)
        .await?
        .len();
    Ok(after.saturating_sub(before))
}

/// Reverts the most recently applied migration and returns its version, or `None` when no
/// migration is applied.
async fn revert(pool: &PgPool) -> Result<Option<i64>, Box<dyn Error>> {
    let mut connection = pool.acquire().await?;
    connection
        .ensure_migrations_table(&MIGRATOR.table_name)
        .await?;
    let applied = connection
        .list_applied_migrations(&MIGRATOR.table_name)
        .await?;
    let Some(latest) = applied.last() else {
        return Ok(None);
    };
    // `undo` reverts every applied version above its target; the latest is the highest applied.
    MIGRATOR
        .undo(&mut *connection, latest.version.saturating_sub(1))
        .await?;
    Ok(Some(latest.version))
}

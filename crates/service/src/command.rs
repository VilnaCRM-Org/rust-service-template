//! The commands of the service binary and the dispatch from the parsed command line to them.
//!
//! Standard output holds the result of a command: a document, a report or `configuration OK`. What
//! goes wrong is a JSON log entry on standard error, or on standard output for a server.

use std::convert::Infallible;
use std::io::Write;
use std::process::ExitCode;

use clap::error::{ContextKind, ContextValue};
use shared_logging::{Dependency, DependencyFailure, ErrorKind, log_failure};

use crate::cli::{Command, ServeArgs};
use crate::config::Config;
use crate::graphql::schema;
use crate::openapi;
use crate::telemetry;

pub mod check_config;
pub mod consume;
pub mod export;
pub mod healthcheck;
pub mod migrate;
pub mod outbox_relay;
pub mod redrive;
pub mod serve;
pub mod worker;

/// Exit status of a command that failed while running.
const FAILURE: u8 = 1;

/// Exit status of a command that was rejected: an invalid configuration or a usage error.
pub(crate) const REJECTED: u8 = 2;

/// Runs the parsed command and returns its exit status.
pub fn run(command: Command, stdout: &mut dyn Write) -> ExitCode {
    match command {
        Command::CheckConfig(args) => check_config::run(args, stdout),
        Command::Serve(args) => start_service(args),
        Command::Migrate(args) => migrate::run(&args),
        Command::OpenapiExport(args) => export::run(openapi::yaml, &args, stdout),
        Command::GraphqlExport(args) => {
            export::run(|| Ok::<_, Infallible>(schema::sdl()), &args, stdout)
        }
        Command::Healthcheck(args) => healthcheck::run(&args),
        Command::OutboxRelay(args) => outbox_relay::run(args),
        Command::Consume(args) => consume::run(args),
        Command::Redrive(args) => redrive::run(args, stdout),
    }
}

/// Answers a command line that names no command to run and returns the exit status.
///
/// Help and version requests are not failures: clap prints them to standard output and the status
/// is 0. Everything else is the entry `the command line is not valid` with status 2. The entry names
/// the argument and never its value.
pub fn usage_error(error: &clap::Error, stdout: &mut dyn Write) -> ExitCode {
    telemetry::init_command();
    if error.use_stderr() {
        log_usage(error.kind(), argument(error));
        return ExitCode::from(REJECTED);
    }
    write!(stdout, "{}", error.render()).map_or_else(
        |unwritten| failure("command.help", Dependency::FileSystem, &unwritten),
        |()| ExitCode::SUCCESS,
    )
}

/// The argument that clap refused. An argument or a command that does not exist is not named: what
/// stands in its place may be a value.
fn argument(error: &clap::Error) -> &str {
    if matches!(
        error.kind(),
        clap::error::ErrorKind::UnknownArgument | clap::error::ErrorKind::InvalidSubcommand
    ) {
        return "unknown";
    }
    match error.get(ContextKind::InvalidArg) {
        Some(ContextValue::String(name)) => name.as_str(),
        _ => "none",
    }
}

fn log_usage(reason: clap::error::ErrorKind, argument: &str) {
    let failure = DependencyFailure::of_kind(
        "command.parse",
        Dependency::Process,
        ErrorKind::Configuration,
    );
    log_failure!(ERROR, failure, "the command line is not valid"; %reason, argument);
}

/// Writes the entry `command failed` and returns the exit status of a failure.
pub(crate) fn failure(
    operation: &'static str,
    dependency: Dependency,
    error: &(dyn std::error::Error + 'static),
) -> ExitCode {
    let failure = DependencyFailure::caused_by(operation, dependency, error);
    log_failure!(ERROR, failure, "command failed");
    ExitCode::from(FAILURE)
}

/// Starts the service, or reports the invalid configuration as JSON log entries.
fn start_service(args: ServeArgs) -> ExitCode {
    match Config::from_args(args) {
        Ok(config) => serve::run(&config),
        Err(errors) => serve::reject(&errors),
    }
}

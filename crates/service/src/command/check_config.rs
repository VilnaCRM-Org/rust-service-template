//! `service check-config`: validates the configuration of `serve` without opening a socket or
//! contacting a dependency.

use std::io::Write;
use std::process::ExitCode;

use shared_logging::Dependency;

use crate::cli::ServeArgs;
use crate::command::{self, serve};
use crate::config::Config;
use crate::telemetry;

/// Prints `configuration OK` and returns 0, or writes one entry `invalid configuration` per problem
/// and returns 2. A failed write is the entry `command failed` with status 1.
pub fn run(args: ServeArgs, stdout: &mut dyn Write) -> ExitCode {
    telemetry::init_command();
    match Config::from_args(args) {
        Ok(_valid) => writeln!(stdout, "configuration OK").map_or_else(
            |error| command::failure("configuration.report", Dependency::FileSystem, &error),
            |()| ExitCode::SUCCESS,
        ),
        Err(errors) => serve::report(&errors),
    }
}

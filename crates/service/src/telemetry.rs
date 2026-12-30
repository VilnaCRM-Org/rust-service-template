//! Logging: the JSON subscriber and the panic hook (AD-13).

use shared_domain::BoxError;
use shared_logging::format::level_filter;
use shared_logging::{JsonLines, failure, panic};
use tracing::Subscriber;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::fmt::format::JsonFields;
use tracing_subscriber::util::SubscriberInitExt as _;

pub mod client_errors;
pub mod fields;
pub mod identity;

use identity::{Origin, service_name};

/// The repository of the service, whose name is the field `service` of every line.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Level filter of a command that has no `LOG_LEVEL`, and of the report of an invalid
/// configuration.
const DEFAULT_LEVEL: &str = "info,sqlx=warn";

/// The entries of a client library that repeat a failure which the service logs itself, with its
/// operation and its cause.
const SAID_TWICE: &str = "open_feature_ofrep=off";

/// The JSON subscriber that [`init`] installs, for a caller that scopes it to a future.
///
/// # Errors
///
/// Returns an error when the directives are invalid, or switch on `debug` or `trace` outside
/// `APP_ENV=dev`.
pub fn subscriber<W>(directives: &str, writer: W) -> Result<impl Subscriber + Send + Sync, BoxError>
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let origin = Origin::from_environment();
    let filter =
        level_filter(directives, origin.is_development())?.add_directive(SAID_TWICE.parse()?);
    Ok(tracing_subscriber::fmt()
        .log_internal_errors(false)
        .event_format(JsonLines::new(
            origin.identity(service_name(REPOSITORY)),
            fields::SERVICE,
        ))
        .fmt_fields(JsonFields::new())
        .with_env_filter(filter)
        .with_writer(writer)
        .finish())
}

/// Installs the JSON subscriber on `writer`, the classifier of the client errors and the panic
/// hook that writes the `panic` entry.
///
/// Every line is one JSON object of `shared_logging`: only listed fields, every text scrubbed, the
/// innermost span as `span`, every open span as `spans`, and the `request_id` of the request on the
/// top level.
///
/// The level filter takes `tracing_subscriber::EnvFilter` directives.
///
/// # Errors
///
/// Returns an error when the directives are refused or a subscriber is already installed.
pub fn init<W>(directives: &str, writer: W) -> Result<(), BoxError>
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    subscriber(directives, writer)?.try_init()?;
    failure::install_classifier(client_errors::classify);
    panic::install_hook();
    Ok(())
}

/// Starts the log of a command that is no server. It goes to standard error, because standard
/// output may hold the result of the command. A log that is already there stays.
pub fn init_command() {
    let _already_installed = init(DEFAULT_LEVEL, std::io::stderr);
}

/// Starts the log of a server whose configuration cannot be used, `LOG_LEVEL` included.
pub(crate) fn init_server() {
    let _already_installed = init(DEFAULT_LEVEL, std::io::stdout);
}

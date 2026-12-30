//! Typed configuration of the service, parsed and validated from the command-line arguments.
//!
//! [`Config::from_args`] collects every problem instead of stopping at the first one. A problem
//! names the environment variable and a reason that never contains a value, so a secret that is
//! malformed is not echoed.

use std::fmt::Display;
use std::net::{IpAddr, Ipv4Addr};
use std::ops::RangeInclusive;
use std::str::FromStr;
use std::time::Duration;

use axum::http::Uri;
use shared_infrastructure::flags::FlagsSettings;
use shared_infrastructure::persistence::{
    MAX_STATEMENT_TIMEOUT, MIN_STATEMENT_TIMEOUT, PostgresSettings,
};
use shared_infrastructure::telemetry::prometheus::BuildInfo;
use shared_logging::Sensitive;
use shared_logging::format::level_filter;
use sqlx::postgres::PgConnectOptions;

use crate::cli::{DatabaseArgs, FlagsArgs, MigrateArgs, ServeArgs};

pub mod messaging;

pub use messaging::Messaging;

/// Deployment environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    /// Local development: the GraphQL explorer is served.
    Dev,
    /// Automated tests.
    Test,
    /// Production.
    Prod,
}

/// One invalid or missing variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigProblem {
    /// Name of the environment variable.
    pub variable: &'static str,
    /// What is wrong with it; never contains the value.
    pub reason: String,
}

/// Every problem of a configuration.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the configuration is invalid ({} problem(s))", .0.len())]
pub struct ConfigErrors(Vec<ConfigProblem>);

impl ConfigErrors {
    /// The problem of a worker command without brokers.
    #[must_use]
    pub fn kafka_required() -> Self {
        Self(vec![ConfigProblem {
            variable: "KAFKA_BOOTSTRAP_SERVERS",
            reason: "is required by this command".to_owned(),
        }])
    }

    /// The problems in the order of the variables of the configuration table; the rules that
    /// relate two variables come last.
    #[must_use]
    pub fn problems(&self) -> &[ConfigProblem] {
        &self.0
    }
}

/// The validated configuration of `serve` and `check-config`.
#[derive(Debug, Clone)]
pub struct Config {
    /// Deployment environment.
    pub app_env: AppEnv,
    /// Address to listen on.
    pub host: IpAddr,
    /// Port to listen on; 0 selects any free port.
    pub port: u16,
    /// Port of the management listener (`/metrics`), on the same address; 0 selects any free port.
    pub management_port: u16,
    /// Version and revision of the build, as `service_build_info` shows them.
    pub build: BuildInfo,
    /// `tracing` filter directives.
    pub log_level: String,
    /// PostgreSQL pool settings.
    pub database: PostgresSettings,
    /// Timeout of one health probe.
    pub health_probe_timeout: Duration,
    /// Budget of one HTTP request.
    pub request_timeout: Duration,
    /// Largest accepted request body in bytes.
    pub max_body_bytes: usize,
    /// Time the in-flight requests get to finish after a termination signal.
    pub shutdown_grace_period: Duration,
    /// Kafka, the outbox and the workers.
    pub messaging: Messaging,
    /// The feature-flag relay.
    pub flags: FlagsSettings,
}

impl Config {
    /// Parses and validates every setting, including the rules between settings.
    ///
    /// # Errors
    ///
    /// Returns every problem found, each naming its environment variable.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the arguments are handed over to the configuration (AD-07)"
    )]
    pub fn from_args(args: ServeArgs) -> Result<Self, ConfigErrors> {
        let mut collector = Collector::default();
        let server = server(&mut collector, &args);
        let database = database(&mut collector, &args.database);
        let limits = limits(&mut collector, &args);
        let messaging = messaging::messaging(
            &mut collector,
            server.as_ref().map(|server| server.app_env),
            &args.kafka,
            &args.worker,
        );
        let flags = flags(&mut collector, &args.flags);
        collector.cross_field_rules(
            database.as_ref().map(|settings| settings.acquire_timeout),
            limits.as_ref().map(|limits| limits.health_probe_timeout),
            limits.as_ref().map(|limits| limits.request_timeout),
        );
        collector.request_waits(
            limits.as_ref().map(|limits| limits.request_timeout),
            messaging.as_ref(),
            flags.as_ref().map(|flags| flags.timeout),
        );
        match (server, database, limits, messaging, flags) {
            (Some(server), Some(database), Some(limits), Some(messaging), Some(flags))
                if collector.problems.is_empty() =>
            {
                Ok(Self {
                    app_env: server.app_env,
                    host: server.host,
                    port: server.port,
                    management_port: server.management_port,
                    build: server.build,
                    log_level: server.log_level,
                    database,
                    health_probe_timeout: limits.health_probe_timeout,
                    request_timeout: limits.request_timeout,
                    max_body_bytes: limits.max_body_bytes,
                    shutdown_grace_period: limits.shutdown_grace_period,
                    messaging,
                    flags,
                })
            }
            _ => Err(ConfigErrors(collector.problems)),
        }
    }
}

/// The settings of `migrate` and `migrate revert`: the database and how long to wait for it.
#[derive(Debug, Clone)]
pub struct MigrateSettings {
    /// The PostgreSQL pool.
    pub database: PostgresSettings,
    /// How long to wait for the database, one attempt per second.
    pub wait_timeout: Duration,
}

impl MigrateSettings {
    /// Parses and validates the database variables and `DATABASE_WAIT_TIMEOUT`.
    ///
    /// # Errors
    ///
    /// Returns every problem found, each naming its environment variable.
    pub fn from_args(args: &MigrateArgs) -> Result<Self, ConfigErrors> {
        let mut collector = Collector::default();
        let database = database(&mut collector, &args.database);
        let wait = collector.collect(
            "DATABASE_WAIT_TIMEOUT",
            duration(args.wait_timeout.as_deref(), Duration::from_secs(30)),
        );
        match (database, wait) {
            (Some(database), Some(wait_timeout)) => Ok(Self {
                database,
                wait_timeout,
            }),
            _ => Err(ConfigErrors(collector.problems)),
        }
    }
}

struct Server {
    app_env: AppEnv,
    host: IpAddr,
    port: u16,
    management_port: u16,
    build: BuildInfo,
    log_level: String,
}

struct Limits {
    health_probe_timeout: Duration,
    request_timeout: Duration,
    max_body_bytes: usize,
    shutdown_grace_period: Duration,
}

type Parsed<T> = Result<T, String>;

/// Gathers the problems of all variables.
#[derive(Default)]
struct Collector {
    problems: Vec<ConfigProblem>,
}

impl Collector {
    fn collect<T>(&mut self, variable: &'static str, outcome: Parsed<T>) -> Option<T> {
        outcome
            .map_err(|reason| self.problems.push(ConfigProblem { variable, reason }))
            .ok()
    }

    fn cross_field_rules(
        &mut self,
        acquire: Option<Duration>,
        probe: Option<Duration>,
        request: Option<Duration>,
    ) {
        self.at_least(
            "HEALTH_PROBE_TIMEOUT",
            probe,
            "DATABASE_ACQUIRE_TIMEOUT",
            acquire,
        );
        self.longer_than(
            "HTTP_REQUEST_TIMEOUT",
            request,
            "HEALTH_PROBE_TIMEOUT",
            probe,
        );
    }

    /// What a request waits for must give up before the request does: a flag lookup, and the
    /// publish of an event when no outbox takes it.
    fn request_waits(
        &mut self,
        request: Option<Duration>,
        messaging: Option<&Messaging>,
        flags: Option<Duration>,
    ) {
        let delivery = messaging
            .filter(|messaging| !messaging.outbox_enabled)
            .and_then(|messaging| messaging.kafka.as_ref())
            .map(|kafka| kafka.request_timeout);
        self.longer_than(
            "HTTP_REQUEST_TIMEOUT",
            request,
            "KAFKA_DELIVERY_TIMEOUT_MS",
            delivery,
        );
        self.longer_than(
            "HTTP_REQUEST_TIMEOUT",
            request,
            "FEATURE_FLAGS_TIMEOUT",
            flags,
        );
    }

    fn problem(&mut self, variable: &'static str, reason: &str) {
        self.problems.push(ConfigProblem {
            variable,
            reason: reason.to_owned(),
        });
    }

    /// Two listeners cannot share a port; 0 lets the system pick two different ones.
    fn separate_ports(&mut self, public: u16, management: u16) {
        if management != 0 && public == management {
            self.problems.push(ConfigProblem {
                variable: "MANAGEMENT_PORT",
                reason: "must differ from APP_PORT".to_owned(),
            });
        }
    }

    fn at_least(
        &mut self,
        variable: &'static str,
        value: Option<Duration>,
        other_name: &str,
        other: Option<Duration>,
    ) {
        if let (Some(value), Some(other)) = (value, other)
            && value < other
        {
            self.problems.push(ConfigProblem {
                variable,
                reason: format!("must not be shorter than {other_name}"),
            });
        }
    }

    fn longer_than(
        &mut self,
        variable: &'static str,
        value: Option<Duration>,
        other_name: &str,
        other: Option<Duration>,
    ) {
        if let (Some(value), Some(other)) = (value, other)
            && value <= other
        {
            self.problems.push(ConfigProblem {
                variable,
                reason: format!("must be longer than {other_name}"),
            });
        }
    }
}

fn server(collector: &mut Collector, args: &ServeArgs) -> Option<Server> {
    let app_env = collector.collect("APP_ENV", app_env(args.app_env.as_deref()));
    let host = collector.collect("APP_HOST", host(args.app_host.as_deref()));
    let port = collector.collect("APP_PORT", port(args.app_port.as_deref()));
    let management_port = collector.collect(
        "MANAGEMENT_PORT",
        management_port(args.management_port.as_deref()),
    );
    if let (Some(public), Some(management)) = (port, management_port) {
        collector.separate_ports(public, management);
    }
    let version = collector.collect(
        "SERVICE_VERSION",
        build_label(args.service_version.as_deref()),
    );
    let revision = collector.collect(
        "SERVICE_REVISION",
        build_label(args.service_revision.as_deref()),
    );
    let log_level = collector.collect("LOG_LEVEL", log_level(args.log_level.as_deref(), app_env));
    Some(Server {
        app_env: app_env?,
        host: host?,
        port: port?,
        management_port: management_port?,
        build: BuildInfo {
            version: version?,
            revision: revision?,
        },
        log_level: log_level?,
    })
}

fn database(collector: &mut Collector, args: &DatabaseArgs) -> Option<PostgresSettings> {
    let url = collector.collect("DATABASE_URL", database_url(args.url.as_ref()));
    let max_connections = collector.collect(
        "DATABASE_MAX_CONNECTIONS",
        bounded(args.max_connections.as_deref(), 10, 1..=100),
    );
    let acquire = collector.collect(
        "DATABASE_ACQUIRE_TIMEOUT",
        duration(args.acquire_timeout.as_deref(), Duration::from_secs(2)),
    );
    let statement = collector.collect(
        "DATABASE_STATEMENT_TIMEOUT",
        statement_timeout(args.statement_timeout.as_deref()),
    );
    Some(PostgresSettings {
        url: url?,
        max_connections: max_connections?,
        acquire_timeout: acquire?,
        statement_timeout: statement?,
    })
}

fn limits(collector: &mut Collector, args: &ServeArgs) -> Option<Limits> {
    let probe = collector.collect(
        "HEALTH_PROBE_TIMEOUT",
        duration(args.health_probe_timeout.as_deref(), Duration::from_secs(3)),
    );
    let request = collector.collect(
        "HTTP_REQUEST_TIMEOUT",
        duration(
            args.http_request_timeout.as_deref(),
            Duration::from_secs(10),
        ),
    );
    let body = collector.collect(
        "HTTP_MAX_BODY_BYTES",
        bounded(
            args.http_max_body_bytes.as_deref(),
            65_536,
            1_024..=10_485_760,
        ),
    );
    let grace = collector.collect(
        "SHUTDOWN_GRACE_PERIOD",
        duration(
            args.shutdown_grace_period.as_deref(),
            Duration::from_secs(10),
        ),
    );
    Some(Limits {
        health_probe_timeout: probe?,
        request_timeout: request?,
        max_body_bytes: body?,
        shutdown_grace_period: grace?,
    })
}

/// Unset and empty both switch the relay off.
fn flags(collector: &mut Collector, args: &FlagsArgs) -> Option<FlagsSettings> {
    let url = collector.collect(
        "FEATURE_FLAGS_OFREP_URL",
        ofrep_url(args.ofrep_url.as_deref()),
    );
    let timeout = collector.collect(
        "FEATURE_FLAGS_TIMEOUT",
        duration(args.timeout.as_deref(), Duration::from_millis(200)),
    );
    Some(FlagsSettings {
        ofrep_url: url?,
        timeout: timeout?,
        targeting_key: env!("CARGO_PKG_NAME").to_owned(),
    })
}

/// The value can name an internal host, so no problem repeats it. A user or password in it would
/// travel into logs and error texts of the client.
fn ofrep_url(raw: Option<&str>) -> Parsed<Option<String>> {
    let Some(url) = raw.filter(|url| !url.is_empty()) else {
        return Ok(None);
    };
    if url.parse::<Uri>().is_ok_and(|parsed| is_relay(&parsed)) {
        Ok(Some(url.to_owned()))
    } else {
        Err("must be an http:// or https:// URL with a host, a valid port and no user".to_owned())
    }
}

/// An HTTP URL whose authority is a host, or a host and a usable port.
fn is_relay(url: &Uri) -> bool {
    let http = matches!(url.scheme_str(), Some("http" | "https"));
    let addressed = url.authority().is_some_and(|authority| {
        let port = authority.port_u16().is_some_and(|port| port > 0);
        !authority.as_str().contains('@')
            && !authority.host().is_empty()
            && (port || authority.as_str() == authority.host())
    });
    http && addressed
}

fn app_env(raw: Option<&str>) -> Parsed<AppEnv> {
    match raw {
        None | Some("prod") => Ok(AppEnv::Prod),
        Some("dev") => Ok(AppEnv::Dev),
        Some("test") => Ok(AppEnv::Test),
        Some(_) => Err("must be one of dev, test, prod".to_owned()),
    }
}

fn host(raw: Option<&str>) -> Parsed<IpAddr> {
    parsed(
        raw,
        IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        "must be an IP address",
    )
}

fn port(raw: Option<&str>) -> Parsed<u16> {
    parsed(raw, 8081, "must be an integer from 0 to 65535")
}

fn management_port(raw: Option<&str>) -> Parsed<u16> {
    parsed(raw, 9090, "must be an integer from 0 to 65535")
}

/// A version or revision: the characters a build argument of the publish workflow may have.
/// Unset and empty read as `unknown`.
fn build_label(raw: Option<&str>) -> Parsed<String> {
    let value = raw.filter(|value| !value.is_empty()).unwrap_or("unknown");
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"._:/@+-".contains(&byte);
    if value.len() <= 128 && value.bytes().all(allowed) {
        Ok(value.to_owned())
    } else {
        Err("must be at most 128 letters, digits or ._:/@+- characters".to_owned())
    }
}

/// `debug` and `trace` print what a request holds, so only `APP_ENV=dev` admits them.
fn log_level(raw: Option<&str>, app_env: Option<AppEnv>) -> Parsed<String> {
    let directives = raw.unwrap_or("info");
    level_filter(directives, app_env == Some(AppEnv::Dev))
        .map(|_filter| directives.to_owned())
        .map_err(|refusal| refusal.to_string())
}

fn database_url(raw: Option<&Sensitive<String>>) -> Parsed<Sensitive<String>> {
    let url = required(raw.map(|url| url.expose().as_str()))?;
    let scheme_ok = url.starts_with("postgres://") || url.starts_with("postgresql://");
    if scheme_ok && PgConnectOptions::from_str(&url).is_ok() {
        Ok(url.into())
    } else {
        Err("must be a postgres:// or postgresql:// URL".to_owned())
    }
}

fn required(raw: Option<&str>) -> Parsed<String> {
    match raw {
        None => Err("is required".to_owned()),
        Some(value) if value.trim().is_empty() => Err("must not be empty".to_owned()),
        Some(value) => Ok(value.to_owned()),
    }
}

fn duration(raw: Option<&str>, default: Duration) -> Parsed<Duration> {
    raw.map_or(Ok(default), |value| {
        humantime::parse_duration(value)
            .map_err(|_error| "must be a duration such as 500ms, 2s or 1m".to_owned())
    })
}

/// `DATABASE_STATEMENT_TIMEOUT`: PostgreSQL reads 0 as "no timeout" and refuses more than about
/// 24.8 days, so the value must lie between 1 millisecond and 24 days.
fn statement_timeout(raw: Option<&str>) -> Parsed<Duration> {
    let value = duration(raw, Duration::from_secs(5))?;
    if (MIN_STATEMENT_TIMEOUT..=MAX_STATEMENT_TIMEOUT).contains(&value) {
        Ok(value)
    } else {
        Err("must be a duration from 1ms to 24d".to_owned())
    }
}

fn parsed<T: FromStr>(raw: Option<&str>, default: T, reason: &str) -> Parsed<T> {
    raw.map_or(Ok(default), |value| {
        value.parse().map_err(|_error| reason.to_owned())
    })
}

fn bounded<T>(raw: Option<&str>, default: T, bounds: RangeInclusive<T>) -> Parsed<T>
where
    T: FromStr + PartialOrd + Display,
{
    let reason = format!(
        "must be an integer from {} to {}",
        bounds.start(),
        bounds.end()
    );
    let value = parsed(raw, default, &reason)?;
    if bounds.contains(&value) {
        Ok(value)
    } else {
        Err(reason)
    }
}

#[cfg(test)]
mod tests;

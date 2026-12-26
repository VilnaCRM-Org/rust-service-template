//! The command line of the service binary.
//!
//! Every setting is an `Option<String>` bound to its environment variable, so clap never rejects a
//! value: [`crate::config::Config::from_args`] parses and validates all of them and names the
//! variable of every problem. `--help` names each variable and never prints a value.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// Service binary of the template: serves the API and runs the maintenance commands.
#[derive(Debug, Parser)]
#[command(name = "service", version, about)]
pub struct Cli {
    /// The command to run.
    #[command(subcommand)]
    pub command: Command,
}

/// The commands of the binary.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Validate the configuration, start logging, serve until SIGTERM or SIGINT, then drain.
    Serve(ServeArgs),
    /// Wait for the database and apply the pending migrations, or revert the last one.
    Migrate(MigrateArgs),
    /// Validate the configuration of `serve` without opening a socket or contacting a dependency.
    CheckConfig(ServeArgs),
    /// Write the REST API contract (YAML) to a file or to standard output.
    OpenapiExport(ExportArgs),
    /// Write the GraphQL schema (SDL) to a file or to standard output.
    GraphqlExport(ExportArgs),
    /// Ask a running service whether it is alive (on the loopback interface or the `APP_HOST` address).
    Healthcheck(HealthcheckArgs),
    /// Publish the pending outbox rows to Kafka until SIGTERM or SIGINT.
    OutboxRelay(ServeArgs),
    /// Consume the events topic until SIGTERM or SIGINT.
    Consume(ServeArgs),
    /// List the dead letters of the events topic, or publish them again.
    Redrive(RedriveArgs),
}

/// What `service migrate` does besides applying the pending migrations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum MigrateAction {
    /// Revert the most recently applied migration.
    Revert,
}

/// Settings of the PostgreSQL pool.
#[derive(Debug, Clone, Default, Args)]
pub struct DatabaseArgs {
    /// `postgres://` or `postgresql://` URL of the database (required).
    #[arg(long = "database-url", env = "DATABASE_URL", hide_env_values = true)]
    pub url: Option<String>,
    /// Upper bound of open connections, 1 to 100 (default 10).
    #[arg(
        long = "database-max-connections",
        env = "DATABASE_MAX_CONNECTIONS",
        hide_env_values = true
    )]
    pub max_connections: Option<String>,
    /// How long a caller waits for a free connection (default 2s).
    #[arg(
        long = "database-acquire-timeout",
        env = "DATABASE_ACQUIRE_TIMEOUT",
        hide_env_values = true
    )]
    pub acquire_timeout: Option<String>,
    /// `statement_timeout` of every connection (default 5s).
    #[arg(
        long = "database-statement-timeout",
        env = "DATABASE_STATEMENT_TIMEOUT",
        hide_env_values = true
    )]
    pub statement_timeout: Option<String>,
}

/// A value that is never printed.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    /// The value.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret(***)")
    }
}

impl std::str::FromStr for Secret {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(Self(value.to_owned()))
    }
}

/// Settings of the connection to Kafka and of its topics.
#[derive(Debug, Clone, Default, Args)]
pub struct KafkaArgs {
    /// `host:port` list of the brokers; unset switches Kafka off.
    #[arg(
        long = "kafka-bootstrap-servers",
        env = "KAFKA_BOOTSTRAP_SERVERS",
        hide_env_values = true
    )]
    pub bootstrap_servers: Option<String>,
    /// Client id presented to the brokers (default `service`).
    #[arg(
        long = "kafka-client-id",
        env = "KAFKA_CLIENT_ID",
        hide_env_values = true
    )]
    pub client_id: Option<String>,
    /// `plaintext`, `ssl`, `sasl_plaintext` or `sasl_ssl` (default `plaintext`).
    #[arg(
        long = "kafka-security-protocol",
        env = "KAFKA_SECURITY_PROTOCOL",
        hide_env_values = true
    )]
    pub security_protocol: Option<String>,
    /// `PLAIN`, `SCRAM-SHA-256` or `SCRAM-SHA-512` with a SASL protocol.
    #[arg(
        long = "kafka-sasl-mechanism",
        env = "KAFKA_SASL_MECHANISM",
        hide_env_values = true
    )]
    pub sasl_mechanism: Option<String>,
    /// SASL user name.
    #[arg(
        long = "kafka-sasl-username",
        env = "KAFKA_SASL_USERNAME",
        hide_env_values = true
    )]
    pub sasl_username: Option<String>,
    /// SASL password.
    #[arg(
        long = "kafka-sasl-password",
        env = "KAFKA_SASL_PASSWORD",
        hide_env_values = true
    )]
    pub sasl_password: Option<Secret>,
    /// PEM file of the only authority to trust (default: the public roots).
    #[arg(
        long = "kafka-tls-ca-file",
        env = "KAFKA_TLS_CA_FILE",
        hide_env_values = true
    )]
    pub tls_ca_file: Option<String>,
    /// Topic of the domain events (default `service.events.v1`).
    #[arg(
        long = "kafka-events-topic",
        env = "KAFKA_EVENTS_TOPIC",
        hide_env_values = true
    )]
    pub events_topic: Option<String>,
    /// Consumer group of `consume` (default `service`).
    #[arg(
        long = "kafka-consumer-group",
        env = "KAFKA_CONSUMER_GROUP",
        hide_env_values = true
    )]
    pub consumer_group: Option<String>,
    /// Milliseconds to acknowledge a produced message (default 5000).
    #[arg(
        long = "kafka-delivery-timeout-ms",
        env = "KAFKA_DELIVERY_TIMEOUT_MS",
        hide_env_values = true
    )]
    pub delivery_timeout: Option<String>,
    /// Milliseconds before a failed message is retried (default 60000).
    #[arg(
        long = "kafka-retry-delay-ms",
        env = "KAFKA_RETRY_DELAY_MS",
        hide_env_values = true
    )]
    pub retry_delay: Option<String>,
    /// How long one answer of the brokers keeps the health probe up (default 30s). Not used
    /// with the outbox on.
    #[arg(
        long = "kafka-broker-state-window",
        env = "KAFKA_BROKER_STATE_WINDOW",
        hide_env_values = true
    )]
    pub broker_state_window: Option<String>,
}

/// Settings of the outbox, the consumer and the worker heartbeat.
#[derive(Debug, Clone, Default, Args)]
pub struct WorkerArgs {
    /// Attempts before a message goes to the dead-letter topic (default 3).
    #[arg(
        long = "consumer-max-attempts",
        env = "CONSUMER_MAX_ATTEMPTS",
        hide_env_values = true
    )]
    pub consumer_max_attempts: Option<String>,
    /// Milliseconds one poll waits for records (default 1000).
    #[arg(
        long = "consumer-poll-wait-ms",
        env = "CONSUMER_POLL_WAIT_MS",
        hide_env_values = true
    )]
    pub consumer_poll_wait: Option<String>,
    /// Seconds a processed message is remembered (default 604800).
    #[arg(
        long = "processed-message-ttl-seconds",
        env = "PROCESSED_MESSAGE_TTL_SECONDS",
        hide_env_values = true
    )]
    pub processed_ttl: Option<String>,
    /// Seconds a message is leased to one consumer (default 300).
    #[arg(
        long = "processed-message-lease-seconds",
        env = "PROCESSED_MESSAGE_LEASE_SECONDS",
        hide_env_values = true
    )]
    pub processed_lease: Option<String>,
    /// Store events in the outbox with their change: `true` or `false` (default `false`).
    #[arg(
        long = "outbox-enabled",
        env = "OUTBOX_ENABLED",
        hide_env_values = true
    )]
    pub outbox_enabled: Option<String>,
    /// Rows the relay publishes per round (default 100).
    #[arg(
        long = "outbox-batch-size",
        env = "OUTBOX_BATCH_SIZE",
        hide_env_values = true
    )]
    pub outbox_batch_size: Option<String>,
    /// Milliseconds the relay waits when it has nothing to do (default 1000).
    #[arg(
        long = "outbox-poll-interval-ms",
        env = "OUTBOX_POLL_INTERVAL_MS",
        hide_env_values = true
    )]
    pub outbox_poll_interval: Option<String>,
    /// Milliseconds the relay holds claimed rows (default 30000).
    #[arg(
        long = "outbox-lease-ms",
        env = "OUTBOX_LEASE_MS",
        hide_env_values = true
    )]
    pub outbox_lease: Option<String>,
    /// Days a published outbox row is kept (default 14).
    #[arg(
        long = "outbox-published-retention-days",
        env = "OUTBOX_PUBLISHED_RETENTION_DAYS",
        hide_env_values = true
    )]
    pub outbox_retention_days: Option<String>,
    /// File a worker touches once per round (default `/tmp/service-worker.heartbeat`).
    #[arg(
        long = "worker-heartbeat-file",
        env = "WORKER_HEARTBEAT_FILE",
        hide_env_values = true
    )]
    pub heartbeat_file: Option<String>,
    /// Seconds after which the heartbeat is stale (default 60).
    #[arg(
        long = "worker-heartbeat-max-age-seconds",
        env = "WORKER_HEARTBEAT_MAX_AGE_SECONDS",
        hide_env_values = true
    )]
    pub heartbeat_max_age: Option<String>,
}

/// Settings of the feature flags.
#[derive(Debug, Clone, Default, Args)]
pub struct FlagsArgs {
    /// Base URL of the OFREP flag relay; unset gives every flag its default.
    #[arg(
        long = "feature-flags-ofrep-url",
        env = "FEATURE_FLAGS_OFREP_URL",
        hide_env_values = true
    )]
    pub ofrep_url: Option<String>,
    /// Timeout of one flag evaluation (default 200ms).
    #[arg(
        long = "feature-flags-timeout",
        env = "FEATURE_FLAGS_TIMEOUT",
        hide_env_values = true
    )]
    pub timeout: Option<String>,
}

/// Settings of `serve` and `check-config`: every service variable.
#[derive(Debug, Clone, Default, Args)]
pub struct ServeArgs {
    /// Deployment environment: `dev`, `test` or `prod` (default `prod`).
    #[arg(long = "app-env", env = "APP_ENV", hide_env_values = true)]
    pub app_env: Option<String>,
    /// IP address to listen on (default `0.0.0.0`).
    #[arg(long = "app-host", env = "APP_HOST", hide_env_values = true)]
    pub app_host: Option<String>,
    /// TCP port to listen on, 0 to 65535; 0 selects any free port (default 8081).
    #[arg(long = "app-port", env = "APP_PORT", hide_env_values = true)]
    pub app_port: Option<String>,
    /// TCP port of `/metrics`, 0 to 65535, different from `APP_PORT` (default 9090).
    #[arg(
        long = "management-port",
        env = "MANAGEMENT_PORT",
        hide_env_values = true
    )]
    pub management_port: Option<String>,
    /// Version of the build shown by the metrics (default `unknown`).
    #[arg(
        long = "service-version",
        env = "SERVICE_VERSION",
        hide_env_values = true
    )]
    pub service_version: Option<String>,
    /// Source revision of the build shown by the metrics (default `unknown`).
    #[arg(
        long = "service-revision",
        env = "SERVICE_REVISION",
        hide_env_values = true
    )]
    pub service_revision: Option<String>,
    /// `tracing` filter directives of the log output (default `info`).
    #[arg(long = "log-level", env = "LOG_LEVEL", hide_env_values = true)]
    pub log_level: Option<String>,
    /// Settings of the PostgreSQL pool.
    #[command(flatten)]
    pub database: DatabaseArgs,
    /// Timeout of one health probe (default 3s).
    #[arg(
        long = "health-probe-timeout",
        env = "HEALTH_PROBE_TIMEOUT",
        hide_env_values = true
    )]
    pub health_probe_timeout: Option<String>,
    /// Budget of one HTTP request (default 10s).
    #[arg(
        long = "http-request-timeout",
        env = "HTTP_REQUEST_TIMEOUT",
        hide_env_values = true
    )]
    pub http_request_timeout: Option<String>,
    /// Largest accepted request body in bytes, 1024 to 10485760 (default 65536).
    #[arg(
        long = "http-max-body-bytes",
        env = "HTTP_MAX_BODY_BYTES",
        hide_env_values = true
    )]
    pub http_max_body_bytes: Option<String>,
    /// How long in-flight requests may finish after a termination signal (default 10s).
    #[arg(
        long = "shutdown-grace-period",
        env = "SHUTDOWN_GRACE_PERIOD",
        hide_env_values = true
    )]
    pub shutdown_grace_period: Option<String>,
    /// Settings of Kafka.
    #[command(flatten)]
    pub kafka: KafkaArgs,
    /// Settings of the outbox and the workers.
    #[command(flatten)]
    pub worker: WorkerArgs,
    /// Settings of the feature flags.
    #[command(flatten)]
    pub flags: FlagsArgs,
}

/// Settings of `migrate` and `migrate revert`.
#[derive(Debug, Clone, Args)]
pub struct MigrateArgs {
    /// Settings of the PostgreSQL pool.
    #[command(flatten)]
    pub database: DatabaseArgs,
    /// How long to wait for the database, one attempt per second (default 30s).
    #[arg(
        long = "wait-timeout",
        env = "DATABASE_WAIT_TIMEOUT",
        hide_env_values = true
    )]
    pub wait_timeout: Option<String>,
    /// Revert instead of apply.
    #[command(subcommand)]
    pub action: Option<MigrateAction>,
}

/// Arguments of `openapi-export` and `graphql-export`.
#[derive(Debug, Clone, Args)]
pub struct ExportArgs {
    /// File to write; standard output when absent.
    #[arg(long)]
    pub output: Option<PathBuf>,
}

/// Arguments of `redrive`.
#[derive(Debug, Clone, Args)]
pub struct RedriveArgs {
    /// The topic whose dead letters are read (default `KAFKA_EVENTS_TOPIC`).
    #[arg(long)]
    pub topic: Option<String>,
    /// The most messages one run takes.
    #[arg(long, default_value = "100", value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: u32,
    /// Only list the messages; nothing is published or committed.
    #[arg(long)]
    pub dry_run: bool,
    /// Start at the oldest record when the redrive group holds no committed offset.
    #[arg(long)]
    pub from_oldest: bool,
    /// The settings of the service.
    #[command(flatten)]
    pub service: ServeArgs,
}

/// Arguments of `healthcheck`.
#[derive(Debug, Clone, Args)]
pub struct HealthcheckArgs {
    /// TCP port of the service (default 8081).
    #[arg(long = "port", env = "APP_PORT", hide_env_values = true)]
    pub port: Option<String>,
    /// IP address the service listens on; the loopback interface is probed when it is an
    /// unspecified address such as `0.0.0.0` (default `127.0.0.1`).
    #[arg(long = "host", env = "APP_HOST", hide_env_values = true)]
    pub host: Option<String>,
    /// Check the heartbeat of a worker process instead of the HTTP listener.
    #[arg(long)]
    pub worker: bool,
    /// Heartbeat file of the worker (default `/tmp/service-worker.heartbeat`).
    #[arg(
        long = "heartbeat-file",
        env = "WORKER_HEARTBEAT_FILE",
        hide_env_values = true
    )]
    pub heartbeat_file: Option<String>,
    /// Seconds after which the heartbeat is stale (default 60).
    #[arg(
        long = "heartbeat-max-age",
        env = "WORKER_HEARTBEAT_MAX_AGE_SECONDS",
        hide_env_values = true
    )]
    pub heartbeat_max_age: Option<String>,
}

#[cfg(test)]
mod tests;

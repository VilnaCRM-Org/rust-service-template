//! Kafka, the outbox, the consumer and the worker heartbeat.
//!
//! Kafka is optional: without `KAFKA_BOOTSTRAP_SERVERS` no client is built. Every variable is
//! still validated, so a typo shows before the brokers are switched on.

use std::path::{Path, PathBuf};
use std::time::Duration;

use shared_application::consumer::RetryPolicy;
use shared_application::outbox::RelaySettings;
use shared_infrastructure::kafka::{KafkaSecurity, KafkaSettings, SaslCredentials, SaslMechanism};
use shared_infrastructure::persistence::outbox::OutboxLease;
use shared_infrastructure::persistence::processed_messages::ProcessedWindow;

use super::{AppEnv, Collector, Parsed, bounded, duration};
use crate::cli::{KafkaArgs, WorkerArgs};

/// Heartbeat file of a worker when `WORKER_HEARTBEAT_FILE` is not set.
pub(crate) const DEFAULT_HEARTBEAT_FILE: &str = "/tmp/service-worker.heartbeat";

/// Seconds after which a heartbeat is stale when `WORKER_HEARTBEAT_MAX_AGE_SECONDS` is not set.
pub(crate) const DEFAULT_HEARTBEAT_MAX_AGE_SECONDS: u64 = 60;

/// The longest wait before a retry: the consumer waits between two polls, and both this wait and
/// the handling of a batch must fit into the poll interval of the group (10 minutes).
const MAX_RETRY_DELAY_MS: u64 = 300_000;

const SECONDS_PER_DAY: u64 = 86_400;

/// How events travel.
#[derive(Debug, Clone)]
pub struct Messaging {
    /// The connection to Kafka; `None` without `KAFKA_BOOTSTRAP_SERVERS`.
    pub kafka: Option<KafkaSettings>,
    /// Topic of the domain events.
    pub events_topic: String,
    /// Consumer group of `service consume`.
    pub consumer_group: String,
    /// Whether an event is stored in the outbox with the change that raised it.
    pub outbox_enabled: bool,
    /// How long one answer of the brokers keeps the health probe up.
    pub broker_state_window: Duration,
    /// Attempts and delay of a failed message.
    pub retry: RetryPolicy,
    /// How long one poll of the consumer waits.
    pub poll_wait: Duration,
    /// Lease and memory of a processed message.
    pub processed: ProcessedWindow,
    /// Batch and pause of the relay.
    pub relay: RelaySettings,
    /// How long the relay holds the rows it claimed.
    pub outbox_lease: OutboxLease,
    /// How long a published outbox row is kept.
    pub published_retention: Duration,
    /// File the worker loop touches once per round.
    pub heartbeat_file: PathBuf,
}

pub(super) fn messaging(
    collector: &mut Collector,
    app_env: Option<AppEnv>,
    kafka: &KafkaArgs,
    worker: &WorkerArgs,
) -> Option<Messaging> {
    let ca_file = collector.collect(
        "KAFKA_TLS_CA_FILE",
        ca_file(kafka.tls_ca_file.as_deref()).map(CaFile),
    );
    let delivery = collector.collect(
        "KAFKA_DELIVERY_TIMEOUT_MS",
        millis(kafka.delivery_timeout.as_deref(), 5_000, 1..=300_000),
    );
    let client = client(collector, app_env, kafka, delivery, ca_file);
    let names = names(collector, kafka);
    let consumer = consumer(collector, kafka, worker);
    let outbox = outbox(collector, worker, delivery);
    let names = names?;
    let consumer = consumer?;
    let outbox = outbox?;
    Some(Messaging {
        kafka: client?.settings(),
        events_topic: names.events_topic,
        consumer_group: names.consumer_group,
        broker_state_window: names.broker_state_window,
        retry: consumer.retry,
        poll_wait: consumer.poll_wait,
        processed: consumer.processed,
        heartbeat_file: consumer.heartbeat_file,
        outbox_enabled: outbox.enabled,
        relay: outbox.relay,
        outbox_lease: outbox.lease,
        published_retention: outbox.retention,
    })
}

struct Names {
    events_topic: String,
    consumer_group: String,
    broker_state_window: Duration,
}

struct Consumer {
    retry: RetryPolicy,
    poll_wait: Duration,
    processed: ProcessedWindow,
    heartbeat_file: PathBuf,
}

/// The checked value of `KAFKA_TLS_CA_FILE`.
struct CaFile(Option<String>);

/// Whether the brokers are configured.
enum Client {
    Off,
    On(KafkaSettings),
}

impl Client {
    fn settings(self) -> Option<KafkaSettings> {
        match self {
            Self::Off => None,
            Self::On(settings) => Some(settings),
        }
    }
}

struct Outbox {
    enabled: bool,
    relay: RelaySettings,
    lease: OutboxLease,
    retention: Duration,
}

/// The topic, the group and how long a broker answer counts.
fn names(collector: &mut Collector, kafka: &KafkaArgs) -> Option<Names> {
    let topic = collector.collect(
        "KAFKA_EVENTS_TOPIC",
        text(kafka.events_topic.as_deref(), "service.events.v1"),
    );
    let group = collector.collect(
        "KAFKA_CONSUMER_GROUP",
        text(kafka.consumer_group.as_deref(), "service"),
    );
    let window = collector.collect(
        "KAFKA_BROKER_STATE_WINDOW",
        broker_state_window(kafka.broker_state_window.as_deref()),
    );
    Some(Names {
        events_topic: topic?,
        consumer_group: group?,
        broker_state_window: window?,
    })
}

/// The pacing of the consumer and its heartbeat.
fn consumer(collector: &mut Collector, kafka: &KafkaArgs, worker: &WorkerArgs) -> Option<Consumer> {
    let attempts = collector.collect(
        "CONSUMER_MAX_ATTEMPTS",
        bounded(worker.consumer_max_attempts.as_deref(), 3, 1..=20),
    );
    let delay = collector.collect(
        "KAFKA_RETRY_DELAY_MS",
        millis(kafka.retry_delay.as_deref(), 60_000, 1..=MAX_RETRY_DELAY_MS),
    );
    let wait = collector.collect(
        "CONSUMER_POLL_WAIT_MS",
        millis(worker.consumer_poll_wait.as_deref(), 1_000, 10..=60_000),
    );
    let retention = collector.collect(
        "PROCESSED_MESSAGE_TTL_SECONDS",
        seconds(worker.processed_ttl.as_deref(), 604_800, 1..=31_536_000),
    );
    let lease = collector.collect(
        "PROCESSED_MESSAGE_LEASE_SECONDS",
        seconds(worker.processed_lease.as_deref(), 300, 1..=86_400),
    );
    // A shorter memory would forget a message while its worker still holds it.
    collector.longer_than(
        "PROCESSED_MESSAGE_TTL_SECONDS",
        retention,
        "PROCESSED_MESSAGE_LEASE_SECONDS",
        lease,
    );
    let heartbeat = collector.collect(
        "WORKER_HEARTBEAT_FILE",
        text(worker.heartbeat_file.as_deref(), DEFAULT_HEARTBEAT_FILE),
    );
    // Only `healthcheck --worker` reads the age; `check-config` still rejects a bad value.
    collector.collect(
        "WORKER_HEARTBEAT_MAX_AGE_SECONDS",
        seconds(
            worker.heartbeat_max_age.as_deref(),
            DEFAULT_HEARTBEAT_MAX_AGE_SECONDS,
            1..=3600,
        ),
    );
    Some(Consumer {
        retry: RetryPolicy {
            max_attempts: attempts?,
            delay: delay?,
        },
        poll_wait: wait?,
        processed: ProcessedWindow {
            lease: lease?,
            retention: retention?,
        },
        heartbeat_file: PathBuf::from(heartbeat?),
    })
}

/// The writer switch and the relay. The lease must outlive one publish, or a second relay would
/// take rows that are still on their way.
fn outbox(
    collector: &mut Collector,
    worker: &WorkerArgs,
    delivery: Option<Duration>,
) -> Option<Outbox> {
    let enabled = collector.collect("OUTBOX_ENABLED", flag(worker.outbox_enabled.as_deref()));
    let batch = collector.collect(
        "OUTBOX_BATCH_SIZE",
        bounded(worker.outbox_batch_size.as_deref(), 100, 1..=1000),
    );
    let idle = collector.collect(
        "OUTBOX_POLL_INTERVAL_MS",
        millis(worker.outbox_poll_interval.as_deref(), 1_000, 10..=60_000),
    );
    let lease = collector.collect(
        "OUTBOX_LEASE_MS",
        millis(worker.outbox_lease.as_deref(), 30_000, 1..=3_600_000),
    );
    let days = collector.collect(
        "OUTBOX_PUBLISHED_RETENTION_DAYS",
        bounded(worker.outbox_retention_days.as_deref(), 14_u64, 1..=365),
    );
    if let (Some(lease), Some(delivery)) = (lease, delivery) {
        collector.longer_than(
            "OUTBOX_LEASE_MS",
            Some(lease),
            "KAFKA_DELIVERY_TIMEOUT_MS",
            Some(delivery),
        );
    }
    Some(Outbox {
        enabled: enabled?,
        relay: RelaySettings {
            batch: batch?,
            idle: idle?,
        },
        lease: OutboxLease {
            duration: lease?,
            publish_timeout: delivery?,
        },
        retention: Duration::from_secs(days?.saturating_mul(SECONDS_PER_DAY)),
    })
}

/// The connection settings; `None` is a problem.
fn client(
    collector: &mut Collector,
    app_env: Option<AppEnv>,
    args: &KafkaArgs,
    delivery: Option<Duration>,
    ca_file: Option<CaFile>,
) -> Option<Client> {
    let servers = collector.collect(
        "KAFKA_BOOTSTRAP_SERVERS",
        bootstrap_servers(args.bootstrap_servers.as_deref()),
    );
    let client_id = collector.collect(
        "KAFKA_CLIENT_ID",
        text(args.client_id.as_deref(), "service"),
    );
    let protocol = collector.collect(
        "KAFKA_SECURITY_PROTOCOL",
        protocol(args.security_protocol.as_deref()),
    );
    let Some(servers) = servers? else {
        return Some(Client::Off);
    };
    let protocol = protocol?;
    if app_env == Some(AppEnv::Prod) && !protocol.encrypted() {
        collector.problem(
            "KAFKA_SECURITY_PROTOCOL",
            "must be ssl or sasl_ssl in prod: the brokers are never reached in cleartext",
        );
    }
    let security = security(collector, protocol, args);
    Some(Client::On(KafkaSettings {
        bootstrap_servers: servers,
        client_id: client_id?,
        security: security?,
        request_timeout: delivery?,
        tls_ca_file: ca_file?.0,
    }))
}

/// The value of `KAFKA_SECURITY_PROTOCOL`.
#[derive(Clone, Copy)]
enum Protocol {
    Plaintext,
    Ssl,
    SaslPlaintext,
    SaslSsl,
}

impl Protocol {
    const fn encrypted(self) -> bool {
        matches!(self, Self::Ssl | Self::SaslSsl)
    }
}

fn protocol(raw: Option<&str>) -> Parsed<Protocol> {
    match raw {
        None | Some("plaintext") => Ok(Protocol::Plaintext),
        Some("ssl") => Ok(Protocol::Ssl),
        Some("sasl_plaintext") => Ok(Protocol::SaslPlaintext),
        Some("sasl_ssl") => Ok(Protocol::SaslSsl),
        Some(_) => Err("must be one of plaintext, ssl, sasl_plaintext, sasl_ssl".to_owned()),
    }
}

fn security(
    collector: &mut Collector,
    protocol: Protocol,
    args: &KafkaArgs,
) -> Option<KafkaSecurity> {
    match protocol {
        Protocol::Plaintext => Some(KafkaSecurity::Plaintext),
        Protocol::Ssl => Some(KafkaSecurity::Ssl),
        Protocol::SaslPlaintext => credentials(collector, args).map(KafkaSecurity::SaslPlaintext),
        Protocol::SaslSsl => credentials(collector, args).map(KafkaSecurity::SaslSsl),
    }
}

/// Every missing SASL value is named; none is ever echoed.
fn credentials(collector: &mut Collector, args: &KafkaArgs) -> Option<SaslCredentials> {
    let mechanism = collector.collect(
        "KAFKA_SASL_MECHANISM",
        mechanism(args.sasl_mechanism.as_deref()),
    );
    let username = collector.collect(
        "KAFKA_SASL_USERNAME",
        sasl_value(args.sasl_username.as_deref()),
    );
    let password = collector.collect(
        "KAFKA_SASL_PASSWORD",
        sasl_value(
            args.sasl_password
                .as_ref()
                .map(|password| password.expose().as_str()),
        ),
    );
    Some(SaslCredentials {
        mechanism: mechanism?,
        username: username?,
        password: password?.into(),
    })
}

fn mechanism(raw: Option<&str>) -> Parsed<SaslMechanism> {
    match raw.map(str::to_ascii_uppercase).as_deref() {
        Some("PLAIN") => Ok(SaslMechanism::Plain),
        Some("SCRAM-SHA-256") => Ok(SaslMechanism::ScramSha256),
        Some("SCRAM-SHA-512") => Ok(SaslMechanism::ScramSha512),
        _ => Err("must be PLAIN, SCRAM-SHA-256 or SCRAM-SHA-512 with a SASL protocol".to_owned()),
    }
}

fn sasl_value(raw: Option<&str>) -> Parsed<String> {
    raw.filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "must be set with a SASL protocol".to_owned())
}

/// A CA file that is not there would only show up as a failed handshake much later.
fn ca_file(raw: Option<&str>) -> Parsed<Option<String>> {
    match raw.filter(|path| !path.is_empty()) {
        None => Ok(None),
        Some(path) if Path::new(path).is_file() => Ok(Some(path.to_owned())),
        Some(_) => Err("must name an existing file".to_owned()),
    }
}

/// Unset and empty both mean that Kafka is off.
fn bootstrap_servers(raw: Option<&str>) -> Parsed<Option<String>> {
    let Some(value) = raw.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let server = |item: &str| {
        item.trim()
            .rsplit_once(':')
            .is_some_and(|(host, port)| !host.is_empty() && port.parse::<u16>().is_ok())
    };
    if value.split(',').all(server) {
        Ok(Some(value.to_owned()))
    } else {
        Err("must be a comma-separated list of host:port".to_owned())
    }
}

fn text(raw: Option<&str>, default: &str) -> Parsed<String> {
    let value = raw.unwrap_or(default);
    if value.trim().is_empty() {
        Err("must not be empty".to_owned())
    } else {
        Ok(value.to_owned())
    }
}

fn flag(raw: Option<&str>) -> Parsed<bool> {
    match raw {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(_) => Err("must be true or false".to_owned()),
    }
}

fn millis(
    raw: Option<&str>,
    default: u64,
    bounds: std::ops::RangeInclusive<u64>,
) -> Parsed<Duration> {
    bounded(raw, default, bounds).map(Duration::from_millis)
}

fn seconds(
    raw: Option<&str>,
    default: u64,
    bounds: std::ops::RangeInclusive<u64>,
) -> Parsed<Duration> {
    bounded(raw, default, bounds).map(Duration::from_secs)
}

fn broker_state_window(raw: Option<&str>) -> Parsed<Duration> {
    let window = duration(raw, Duration::from_secs(30))?;
    if (Duration::from_secs(1)..=Duration::from_secs(600)).contains(&window) {
        Ok(window)
    } else {
        Err("must be a duration from 1s to 10m".to_owned())
    }
}

#[cfg(test)]
mod tests;

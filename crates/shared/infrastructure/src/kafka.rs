//! The Kafka adapters: the connection settings, how a client is built from them and the producer.
//!
//! A failed call is logged once, here, with the scrubbed error of the client: the port's error does
//! not carry it. That error is [`MessagingError::Rejected`] for a record the broker refuses,
//! [`MessagingError::Unreadable`] for a batch that cannot be read and
//! [`MessagingError::Unavailable`] for everything else.

pub mod backlog;
pub mod consumer;
pub mod health;
pub mod metadata;
pub mod producer;
pub mod redrive;

#[cfg(test)]
pub(crate) mod tests;

use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use krafka::auth::{AuthConfig, TlsConfig};
use krafka::error::ErrorCode;
use krafka::{Kafka, KafkaBuilder, KrafkaError};
use shared_domain::port::messaging::MessagingError;
use shared_logging::{Dependency, DependencyFailure, ErrorKind, Sensitive, log_failure};
use tokio::time::error::Elapsed;

pub use backlog::{BacklogTarget, KrafkaBacklog};
pub use consumer::{KrafkaSource, SourceConfig};
pub use health::{BrokerMonitor, BrokerState};
pub use metadata::KrafkaMetadata;
pub use producer::KrafkaPublisher;
pub use redrive::dead_letter_source;

/// How long a handle may answer a metadata request from its cache.
const METADATA_MAX_AGE: Duration = Duration::from_secs(5);

/// The SASL mechanism of `KAFKA_SASL_MECHANISM`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaslMechanism {
    /// `PLAIN`.
    Plain,
    /// `SCRAM-SHA-256`.
    ScramSha256,
    /// `SCRAM-SHA-512`.
    ScramSha512,
}

/// The SASL credentials of a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaslCredentials {
    /// The mechanism.
    pub mechanism: SaslMechanism,
    /// The user name.
    pub username: String,
    /// The password.
    pub password: Sensitive<String>,
}

/// The security protocol of `KAFKA_SECURITY_PROTOCOL`, with the credentials of the SASL ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KafkaSecurity {
    /// `plaintext`.
    Plaintext,
    /// `ssl`.
    Ssl,
    /// `sasl_plaintext`.
    SaslPlaintext(SaslCredentials),
    /// `sasl_ssl`.
    SaslSsl(SaslCredentials),
}

/// The connection settings of every Kafka client of the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KafkaSettings {
    /// `host:port` entries joined with `,`.
    pub bootstrap_servers: String,
    /// The client id of every connection.
    pub client_id: String,
    /// The security protocol and its credentials.
    pub security: KafkaSecurity,
    /// How long a produced message may take to be acknowledged, and how long a request may take.
    pub request_timeout: Duration,
    /// PEM file of the certificate authority that signed the brokers. When set, only this
    /// authority is trusted; when `None`, the public roots are.
    pub tls_ca_file: Option<String>,
}

/// What a failed client call means for the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    /// The TLS handshake failed.
    Tls,
    /// The broker refused the credentials.
    Credentials,
    /// The call did not end within its limit.
    Timeout,
    /// The broker refused the record itself.
    Rejected,
    /// A record batch at the position of a consumer cannot be decoded.
    Undecodable,
    /// Any other failure of the broker or the connection.
    Broker,
}

impl Reason {
    /// The field `error.kind` when the error of the client says nothing about it.
    const fn kind(self) -> ErrorKind {
        match self {
            Self::Tls => ErrorKind::Tls,
            Self::Credentials => ErrorKind::Authentication,
            Self::Timeout => ErrorKind::Timeout,
            Self::Rejected => ErrorKind::Rejected,
            Self::Undecodable => ErrorKind::InvalidData,
            Self::Broker => ErrorKind::Unavailable,
        }
    }

    /// The port's error for the reason.
    const fn answer(self) -> MessagingError {
        match self {
            Self::Rejected => MessagingError::Rejected,
            Self::Undecodable => MessagingError::Unreadable,
            Self::Tls | Self::Credentials | Self::Timeout | Self::Broker => {
                MessagingError::Unavailable
            }
        }
    }

    /// The reason that a client error means.
    fn of(error: &KrafkaError) -> Self {
        if let KrafkaError::Auth { message, .. } = error {
            return of_authentication(message);
        }
        if matches!(error, KrafkaError::Timeout { .. }) {
            return Self::Timeout;
        }
        of_refusal(error).unwrap_or(Self::Broker)
    }
}

/// A failed client call: what it means and the error to log.
#[derive(Debug)]
pub(crate) struct Failure {
    pub(crate) reason: Reason,
    error: Option<Box<dyn Error + Send + Sync>>,
}

/// The start of the message of a failed TLS handshake (`KrafkaError::Auth`, whose other messages
/// are failed SASL exchanges).
const TLS_HANDSHAKE_FAILED: &str = "TLS handshake failed";

/// The start of the message of a batch that is corrupt or decompresses above the limit.
const UNDECODABLE_BATCH: &str = "undecodable record batch";

impl Failure {
    /// The failure of an answer that leaves out what was asked for.
    pub(crate) const fn unanswered() -> Self {
        Self {
            reason: Reason::Broker,
            error: None,
        }
    }

    /// Logs the failure of `operation` and answers the port's error.
    pub(crate) fn log(self, operation: &'static str) -> MessagingError {
        let kind = self.reason.kind();
        let failure = self.error.map_or_else(
            || DependencyFailure::of_kind(operation, Dependency::MessageBroker, kind),
            |error| {
                DependencyFailure::caused_by(operation, Dependency::MessageBroker, &*error)
                    .or_kind(kind)
            },
        );
        log_failure!(WARN, failure, "kafka call failed");
        self.reason.answer()
    }
}

/// Whether the TLS handshake or the SASL exchange failed.
fn of_authentication(message: &str) -> Reason {
    if message.contains(TLS_HANDSHAKE_FAILED) {
        Reason::Tls
    } else {
        Reason::Credentials
    }
}

/// The reason of a record or of a batch that is itself the reason.
fn of_refusal(error: &KrafkaError) -> Option<Reason> {
    if matches!(error, KrafkaError::Broker { code, .. } if refuses_the_record(*code)) {
        return Some(Reason::Rejected);
    }
    matches!(error, KrafkaError::Protocol { message, .. } if message.starts_with(UNDECODABLE_BATCH))
        .then_some(Reason::Undecodable)
}

/// Whether the broker's code says that this record can never be written.
const fn refuses_the_record(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::CorruptMessage
            | ErrorCode::MessageTooLarge
            | ErrorCode::RecordListTooLarge
            | ErrorCode::InvalidRecord
    )
}

impl From<KrafkaError> for Failure {
    fn from(error: KrafkaError) -> Self {
        Self {
            reason: Reason::of(&error),
            error: Some(Box::new(error)),
        }
    }
}

/// The failure of a call whose limit elapsed.
pub(crate) fn timed_out(elapsed: Elapsed) -> Failure {
    Failure {
        reason: Reason::Timeout,
        error: Some(Box::new(elapsed)),
    }
}

/// Makes the builder of every new handle: its bootstrap servers and its transport.
type Handles = Arc<dyn Fn() -> KafkaBuilder + Send + Sync>;

/// What the adapters share: the settings and how to start a handle.
#[derive(Clone)]
pub(crate) struct Connector {
    pub(crate) settings: Arc<KafkaSettings>,
    handles: Handles,
}

impl fmt::Debug for Connector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Connector")
            .field("client_id", &self.settings.client_id)
            .finish_non_exhaustive()
    }
}

impl Connector {
    /// The connector of the brokers of the bootstrap servers.
    pub(crate) fn new(settings: KafkaSettings) -> Self {
        let bootstrap_servers = settings.bootstrap_servers.clone();
        Self::with_builder(settings, move || Kafka::builder(bootstrap_servers.as_str()))
    }

    /// The connector of the handles that `builder` starts: an in-process test broker hands out
    /// builders of its own transport. Every other setting of a handle comes from `settings`.
    pub(crate) fn with_builder<B>(settings: KafkaSettings, builder: B) -> Self
    where
        B: Fn() -> KafkaBuilder + Send + Sync + 'static,
    {
        Self {
            settings: Arc::new(settings),
            handles: Arc::new(builder),
        }
    }

    /// A new handle with the client id, the security and the time-outs of the settings.
    pub(crate) async fn connect(&self) -> Result<Kafka, Failure> {
        let settings = &self.settings;
        let connect = (self.handles)()
            .client_id(settings.client_id.as_str())
            .metadata_max_age(METADATA_MAX_AGE)
            .security(auth_config(settings))
            .request_timeout(settings.request_timeout)
            .connect_timeout(settings.request_timeout)
            .connect();
        tokio::time::timeout(settings.request_timeout, connect)
            .await
            .map_err(timed_out)?
            .map_err(Failure::from)
    }
}

/// The security configuration of the client for the settings.
fn auth_config(settings: &KafkaSettings) -> AuthConfig {
    match &settings.security {
        KafkaSecurity::Plaintext => AuthConfig::plaintext(),
        KafkaSecurity::Ssl => AuthConfig::ssl(tls_config(settings)),
        KafkaSecurity::SaslPlaintext(credentials) => sasl(credentials),
        KafkaSecurity::SaslSsl(credentials) => sasl(credentials).with_tls(tls_config(settings)),
    }
}

/// The TLS configuration: the CA file of the settings alone, or the public roots.
fn tls_config(settings: &KafkaSettings) -> TlsConfig {
    let tls = TlsConfig::new();
    match settings.tls_ca_file.as_deref() {
        Some(path) => tls.with_ca_cert(path),
        None => tls,
    }
}

/// The SASL configuration over cleartext for `credentials`.
fn sasl(credentials: &SaslCredentials) -> AuthConfig {
    let (username, password) = (
        credentials.username.as_str(),
        credentials.password.expose().as_str(),
    );
    match credentials.mechanism {
        SaslMechanism::Plain => AuthConfig::sasl_plain(username, password),
        SaslMechanism::ScramSha256 => AuthConfig::sasl_scram_sha256(username, password),
        SaslMechanism::ScramSha512 => AuthConfig::sasl_scram_sha512(username, password),
    }
}

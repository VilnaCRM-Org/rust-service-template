//! Tests of the connection settings, with the in-memory broker of the client.

use std::sync::Arc;
use std::time::Duration;

use krafka::KrafkaError;
use krafka::error::ErrorCode;
use krafka::testing::FakeBroker;
use rstest::rstest;
use test_support::log::LogRecorder;

use super::*;

/// Topic that the test broker holds with one partition.
pub(crate) const TOPIC: &str = "service.events.v1";

/// Time-out of every client call of these tests.
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

/// The limit of every awaited call of a test.
const TEST_LIMIT: Duration = Duration::from_secs(60);

/// The settings of the adapters of these tests.
pub(crate) fn settings(security: KafkaSecurity) -> KafkaSettings {
    KafkaSettings {
        bootstrap_servers: "localhost:9092".to_owned(),
        client_id: "service".to_owned(),
        security,
        request_timeout: REQUEST_TIMEOUT,
        tls_ca_file: None,
    }
}

/// Awaits `future` within [`TEST_LIMIT`].
pub(crate) async fn bounded_test<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(TEST_LIMIT, future)
        .await
        .expect("the call must end on its own")
}

/// An in-memory broker of one node that holds the topics of the tests with one partition each.
pub(crate) struct Broker {
    pub(crate) fake: Arc<FakeBroker>,
}

impl Broker {
    pub(crate) fn start(topics: &[&str]) -> Self {
        let fake = FakeBroker::start_in_memory(1);
        for topic in topics {
            assert!(fake.create_topic(topic, 1));
        }
        Self {
            fake: Arc::new(fake),
        }
    }

    /// The connector of the plaintext test settings on this broker.
    pub(crate) fn connector(&self) -> Connector {
        let fake = Arc::clone(&self.fake);
        Connector::with_builder(settings(KafkaSecurity::Plaintext), move || fake.kafka())
    }
}

fn credentials(mechanism: SaslMechanism) -> SaslCredentials {
    SaslCredentials {
        mechanism,
        username: "writer".to_owned(),
        password: "not-a-real-pass".to_owned().into(),
    }
}

#[test]
fn the_debug_output_of_credentials_hides_the_password() {
    let shown = format!("{:?}", credentials(SaslMechanism::Plain));

    assert!(shown.contains("writer"));
    assert!(shown.contains("[REDACTED]"));
    assert!(!shown.contains("not-a-real-pass"));
}

#[test]
fn a_connector_shows_no_secret_in_its_debug_output() {
    let connector = Connector::new(settings(KafkaSecurity::SaslSsl(credentials(
        SaslMechanism::ScramSha512,
    ))));

    let shown = format!("{connector:?}");

    assert!(shown.contains("service"));
    assert!(!shown.contains("not-a-real-pass"));
}

#[rstest]
#[case::plaintext(
    KafkaSecurity::Plaintext,
    "security_protocol: Plaintext, sasl_mechanism: None, plain_credentials: None, scram_credentials: None"
)]
#[case::ssl(
    KafkaSecurity::Ssl,
    "security_protocol: Ssl, sasl_mechanism: None, plain_credentials: None"
)]
#[case::plain(
    KafkaSecurity::SaslPlaintext(credentials(SaslMechanism::Plain)),
    "security_protocol: SaslPlaintext, sasl_mechanism: Some(Plain), plain_credentials: Some(PlainCredentials { username: \"writer\""
)]
#[case::scram_256(
    KafkaSecurity::SaslPlaintext(credentials(SaslMechanism::ScramSha256)),
    "security_protocol: SaslPlaintext, sasl_mechanism: Some(ScramSha256), plain_credentials: None, scram_credentials: Some(ScramCredentials { username: \"writer\""
)]
#[case::scram_512(
    KafkaSecurity::SaslSsl(credentials(SaslMechanism::ScramSha512)),
    "security_protocol: SaslSsl, sasl_mechanism: Some(ScramSha512), plain_credentials: None, scram_credentials: Some(ScramCredentials { username: \"writer\""
)]
fn every_security_protocol_has_the_client_configuration_of_its_mechanism(
    #[case] security: KafkaSecurity,
    #[case] expected: &str,
) {
    let shown = format!("{:?}", auth_config(&settings(security.clone())));

    assert!(shown.contains(expected), "{shown}");
    assert_eq!(
        shown.contains("tls_config: Some"),
        matches!(security, KafkaSecurity::Ssl | KafkaSecurity::SaslSsl(_)),
        "{shown}"
    );
    assert!(!shown.contains("not-a-real-pass"));
}

#[rstest]
#[case::ssl(KafkaSecurity::Ssl)]
#[case::sasl_ssl(KafkaSecurity::SaslSsl(credentials(SaslMechanism::ScramSha512)))]
fn a_ca_file_is_the_only_trusted_authority_of_a_tls_connection(#[case] security: KafkaSecurity) {
    let with_ca = KafkaSettings {
        tls_ca_file: Some("/etc/kafka-ca/ca.crt".to_owned()),
        ..settings(security)
    };

    let shown = format!("{:?}", auth_config(&with_ca));

    assert!(shown.contains("/etc/kafka-ca/ca.crt"), "{shown}");
}

#[rstest]
#[case::corrupt(ErrorCode::CorruptMessage)]
#[case::too_large(ErrorCode::MessageTooLarge)]
#[case::list_too_large(ErrorCode::RecordListTooLarge)]
#[case::invalid(ErrorCode::InvalidRecord)]
fn a_record_the_broker_refuses_is_rejected_not_unavailable(#[case] code: ErrorCode) {
    let failure = Failure::from(KrafkaError::broker(code, "refused"));

    assert_eq!(failure.reason, Reason::Rejected);
    assert_eq!(failure.log("kafka.publish"), MessagingError::Rejected);
}

#[test]
fn a_client_error_is_classified_by_what_failed() {
    let tls = KrafkaError::auth("TLS handshake failed: unknown issuer");
    let credentials = KrafkaError::auth("SASL authentication failed");
    let timeout = KrafkaError::Timeout {
        operation: "metadata".to_owned(),
    };
    let other = KrafkaError::config("bad");
    let authorization = KrafkaError::broker(ErrorCode::TopicAuthorizationFailed, "no");

    assert_eq!(Reason::of(&tls), Reason::Tls);
    assert_eq!(Reason::of(&credentials), Reason::Credentials);
    assert_eq!(Reason::of(&timeout), Reason::Timeout);
    assert_eq!(Reason::of(&other), Reason::Broker);
    assert_eq!(Reason::of(&authorization), Reason::Broker);
}

#[rstest]
#[case(Reason::Tls, "tls")]
#[case(Reason::Credentials, "authentication")]
#[case(Reason::Timeout, "timeout")]
#[case(Reason::Broker, "unavailable")]
#[case(Reason::Rejected, "rejected")]
#[case(Reason::Undecodable, "invalid_data")]
fn a_failure_is_logged_with_its_cause_and_a_fixed_kind(#[case] reason: Reason, #[case] kind: &str) {
    let (recorder, _guard) = LogRecorder::install();
    let failure = Failure {
        reason,
        error: Some("broker kafka-0 said no to admin@example.com".into()),
    };

    let answer = failure.log("kafka.publish");

    let lines = recorder.lines();
    assert_eq!(answer, reason.answer());
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].field("operation"), Some("kafka.publish"));
    assert_eq!(lines[0].field("dependency"), Some("message_broker"));
    assert_eq!(lines[0].field("error.kind"), Some(kind));
    assert_eq!(
        lines[0].field("error"),
        Some("broker kafka-0 said no to [REDACTED]")
    );
}

#[test]
fn an_answer_that_is_missing_is_logged_without_an_error() {
    let (recorder, _guard) = LogRecorder::install();

    let answer = Failure::unanswered().log("kafka.offsets");

    let lines = recorder.lines();
    assert_eq!(answer, MessagingError::Unavailable);
    assert_eq!(lines[0].field("error.kind"), Some("unavailable"));
    assert_eq!(lines[0].field("error"), None);
}

#[test]
fn a_batch_that_cannot_be_read_is_told_apart_from_a_broker_that_is_away() {
    assert_eq!(Reason::Undecodable.answer(), MessagingError::Unreadable);
    assert_eq!(Reason::Broker.answer(), MessagingError::Unavailable);
}

#[tokio::test]
async fn a_connection_to_the_test_broker_is_made_with_the_settings() {
    let broker = Broker::start(&[TOPIC]);

    let connected = bounded_test(broker.connector().connect()).await;

    assert!(connected.is_ok());
    drop(connected);
}

#[tokio::test(start_paused = true)]
#[expect(
    clippy::disallowed_methods,
    reason = "the test needs an address that accepts and never answers"
)]
async fn a_connection_to_a_silent_address_ends_within_the_request_timeout() {
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = silent.local_addr().unwrap();
    let connector = Connector::new(KafkaSettings {
        bootstrap_servers: address.to_string(),
        ..settings(KafkaSecurity::Plaintext)
    });

    let failure = bounded_test(connector.connect()).await.unwrap_err();

    assert!(matches!(failure.reason, Reason::Timeout | Reason::Broker));
    drop(silent);
}

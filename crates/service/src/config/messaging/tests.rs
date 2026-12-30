use rstest::rstest;
use shared_infrastructure::kafka::{KafkaSecurity, SaslMechanism};

use super::*;
use crate::cli::ServeArgs;
use crate::config::Config;

fn some(value: &str) -> Option<String> {
    Option::from(value.to_owned())
}

fn valid() -> ServeArgs {
    let mut args = ServeArgs::default();
    args.database.url = Some("postgres://app:unused@127.0.0.1:1/app".to_owned().into());
    args
}

fn with_brokers(protocol: &str) -> ServeArgs {
    let mut args = valid();
    args.app_env = some("test");
    args.kafka.bootstrap_servers = some("a:9092,b:9093");
    args.kafka.security_protocol = some(protocol);
    args.kafka.sasl_mechanism = some("scram-sha-256");
    args.kafka.sasl_username = some("user");
    args.kafka.sasl_password = Some("topsecret".to_owned().into());
    args
}

fn variables(args: ServeArgs) -> Vec<&'static str> {
    Config::from_args(args)
        .unwrap_err()
        .problems()
        .iter()
        .map(|problem| problem.variable)
        .collect()
}

#[test]
fn the_defaults_leave_kafka_and_the_outbox_off() {
    let messaging = Config::from_args(valid()).unwrap().messaging;

    assert!(messaging.kafka.is_none());
    assert!(!messaging.outbox_enabled);
    assert_eq!(messaging.events_topic, "service.events.v1");
    assert_eq!(messaging.consumer_group, "service");
    assert_eq!(messaging.broker_state_window, Duration::from_secs(30));
    assert_eq!(messaging.retry.max_attempts, 3);
    assert_eq!(messaging.retry.delay, Duration::from_secs(60));
    assert_eq!(messaging.poll_wait, Duration::from_secs(1));
    assert_eq!(messaging.processed.lease, Duration::from_secs(300));
    assert_eq!(messaging.processed.retention, Duration::from_hours(168));
    assert_eq!(messaging.relay.batch, 100);
    assert_eq!(messaging.relay.idle, Duration::from_secs(1));
    assert_eq!(messaging.outbox_lease.duration, Duration::from_secs(30));
    assert_eq!(
        messaging.outbox_lease.publish_timeout,
        Duration::from_secs(5)
    );
    assert_eq!(messaging.published_retention, Duration::from_hours(14 * 24));
    assert_eq!(
        messaging.heartbeat_file,
        PathBuf::from("/tmp/service-worker.heartbeat")
    );
}

#[test]
fn an_empty_server_list_is_the_same_as_none() {
    let mut args = valid();
    args.kafka.bootstrap_servers = some("");

    assert!(Config::from_args(args).unwrap().messaging.kafka.is_none());
}

#[rstest]
#[case("plaintext")]
#[case("ssl")]
#[case("sasl_plaintext")]
#[case("sasl_ssl")]
fn the_connection_follows_the_protocol(#[case] protocol: &str) {
    let mut args = with_brokers(protocol);
    let ca = std::env::current_exe().unwrap();
    args.kafka.tls_ca_file = some(ca.to_str().unwrap());

    let kafka = Config::from_args(args).unwrap().messaging.kafka.unwrap();

    assert_eq!(kafka.bootstrap_servers, "a:9092,b:9093");
    assert_eq!(kafka.client_id, "service");
    assert_eq!(kafka.request_timeout, Duration::from_secs(5));
    assert_eq!(kafka.tls_ca_file.as_deref(), ca.to_str());
    match (protocol, kafka.security) {
        ("plaintext", KafkaSecurity::Plaintext) | ("ssl", KafkaSecurity::Ssl) => {}
        ("sasl_plaintext", KafkaSecurity::SaslPlaintext(sasl))
        | ("sasl_ssl", KafkaSecurity::SaslSsl(sasl)) => {
            assert!(matches!(sasl.mechanism, SaslMechanism::ScramSha256));
            assert_eq!(sasl.username, "user");
            assert_eq!(sasl.password.expose(), "topsecret");
        }
        (_, security) => panic!("{protocol} gave {security:?}"),
    }
}

#[rstest]
#[case("PLAIN")]
#[case("Scram-Sha-512")]
fn the_mechanism_is_read_without_case(#[case] mechanism: &str) {
    let mut args = with_brokers("sasl_ssl");
    args.kafka.sasl_mechanism = some(mechanism);

    assert!(Config::from_args(args).is_ok());
}

#[rstest]
#[case("plaintext", false)]
#[case("sasl_plaintext", false)]
#[case("ssl", true)]
#[case("sasl_ssl", true)]
fn production_never_reaches_the_brokers_in_cleartext(
    #[case] protocol: &str,
    #[case] accepted: bool,
) {
    let mut args = with_brokers(protocol);
    args.app_env = some("prod");

    let outcome = Config::from_args(args);

    assert_eq!(outcome.is_ok(), accepted);
}

#[rstest]
#[case("kafka")]
#[case(":9092")]
#[case("kafka:x")]
#[case("kafka:9092,")]
fn a_server_is_a_host_and_a_port(#[case] servers: &str) {
    let mut args = with_brokers("ssl");
    args.kafka.bootstrap_servers = some(servers);

    assert_eq!(variables(args), ["KAFKA_BOOTSTRAP_SERVERS"]);
}

#[test]
fn the_lease_of_the_relay_outlives_a_publish() {
    let mut args = valid();
    args.kafka.delivery_timeout = some("2000");
    args.worker.outbox_lease = some("2000");

    assert_eq!(variables(args), ["OUTBOX_LEASE_MS"]);
}

#[rstest]
#[case("999ms")]
#[case("11m")]
fn the_window_of_the_broker_probe_has_bounds(#[case] window: &str) {
    let mut args = valid();
    args.kafka.broker_state_window = some(window);

    assert_eq!(variables(args), ["KAFKA_BROKER_STATE_WINDOW"]);
}

#[rstest]
#[case("true", true)]
#[case("false", false)]
fn the_outbox_switch_is_a_flag(#[case] raw: &str, #[case] expected: bool) {
    let mut args = valid();
    args.worker.outbox_enabled = some(raw);

    let config = Config::from_args(args).unwrap();

    assert_eq!(config.messaging.outbox_enabled, expected);
}

#[rstest]
#[case("", None)]
#[case("http://flags:1031", Some("http://flags:1031"))]
#[case("https://flags/api", Some("https://flags/api"))]
fn the_flag_relay_is_an_http_url_or_off(#[case] raw: &str, #[case] expected: Option<&str>) {
    let mut args = valid();
    args.flags.ofrep_url = some(raw);

    let flags = Config::from_args(args).unwrap().flags;

    assert_eq!(flags.ofrep_url.as_deref(), expected);
    assert_eq!(flags.timeout, Duration::from_millis(200));
}

#[rstest]
#[case("flags:1031")]
#[case("http://")]
#[case("https:///path")]
fn anything_else_is_not_a_flag_relay(#[case] raw: &str) {
    let mut args = valid();
    args.flags.ofrep_url = some(raw);

    assert_eq!(variables(args), ["FEATURE_FLAGS_OFREP_URL"]);
}

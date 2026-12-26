//! The test broker, its topics and the doubles of the flow tests.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use shared_application::consumer::{ConsumedMessage, HandlerError, MessageHandler};
use shared_domain::UuidGenerator as _;
use shared_domain::port::consumption::{IncomingRecord, MessageSource as _};
use shared_domain::port::messaging::{MessagePublisher, MessagingError, OutgoingRecord};
use shared_infrastructure::id::UuidV7Generator;
use shared_infrastructure::kafka::{
    KafkaSecurity, KafkaSettings, KrafkaPublisher, KrafkaSource, SourceConfig,
};
use tokio::sync::Notify;
use tokio::time::Instant;

#[expect(
    clippy::disallowed_methods,
    reason = "the test stack is described by the environment"
)]
fn env(name: &str) -> String {
    std::env::var(name)
        .unwrap_or_else(|_| panic!("{name} is not set; run the tests through `make`"))
}

pub(crate) fn kafka_settings() -> KafkaSettings {
    KafkaSettings {
        bootstrap_servers: env("KAFKA_BOOTSTRAP_SERVERS"),
        client_id: "integration".to_owned(),
        security: KafkaSecurity::Plaintext,
        request_timeout: Duration::from_secs(10),
        tls_ca_file: None,
    }
}

pub(crate) fn publisher() -> Arc<KrafkaPublisher> {
    Arc::new(KrafkaPublisher::new(kafka_settings()))
}

/// The events topic of one test with its retry and dead-letter topics; the service never creates
/// topics itself.
pub(crate) async fn topics() -> String {
    let topic = format!("flow-{}", UuidV7Generator.generate().as_uuid().simple());
    let client = krafka::Kafka::builder(env("KAFKA_BOOTSTRAP_SERVERS").as_str())
        .connect()
        .await
        .unwrap();
    let wanted = [
        topic.clone(),
        format!("{topic}.retry"),
        format!("{topic}.dlq"),
    ]
    .map(|name| krafka::admin::NewTopic::new(name, 1, 1).unwrap());
    let created = client
        .admin()
        .create_topics(wanted, krafka::admin::CreateTopicsOptions::default())
        .await
        .unwrap();
    assert!(created.values().all(Result::is_ok), "{created:?}");
    drop(client);
    topic
}

pub(crate) fn source(group: &str, topics: &[String]) -> Arc<KrafkaSource> {
    Arc::new(KrafkaSource::new(
        kafka_settings(),
        SourceConfig {
            group: group.to_owned(),
            topics: topics.to_vec(),
            max_records: 100,
        },
    ))
}

/// Reads `count` records with a group of its own, from the start of the topic.
pub(crate) async fn read(topic: &str, count: usize) -> Vec<IncomingRecord> {
    let reader = source(
        &format!("reader-{}", UuidV7Generator.generate()),
        &[topic.to_owned()],
    );
    let deadline = Instant::now().checked_add(Duration::from_secs(60)).unwrap();
    let mut records = Vec::new();
    while records.len() < count {
        assert!(
            Instant::now() < deadline,
            "only {} records arrived",
            records.len()
        );
        records.extend(reader.poll(Duration::from_millis(500)).await.unwrap());
    }
    drop(reader);
    records
}

/// Answers the calls in turn with the scripted outcomes, then succeeds; counts every call.
#[derive(Debug, Default)]
pub(crate) struct Scripted {
    script: Mutex<Vec<Result<(), HandlerError>>>,
    pub(crate) calls: AtomicUsize,
}

impl Scripted {
    pub(crate) fn new(script: Vec<Result<(), HandlerError>>) -> Arc<Self> {
        Arc::new(Self {
            script: Mutex::new(script),
            calls: AtomicUsize::new(0),
        })
    }

    pub(crate) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait::async_trait]
impl MessageHandler for Scripted {
    async fn handle(&self, _message: &ConsumedMessage) -> Result<(), HandlerError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut script = self.script.lock().unwrap();
        if script.is_empty() {
            Ok(())
        } else {
            script.remove(0)
        }
    }
}

/// Publishes to the broker and then never returns: a relay that dies before it marks the row.
#[derive(Debug)]
pub(crate) struct DiesAfterPublishing {
    pub(crate) inner: Arc<KrafkaPublisher>,
    pub(crate) published: Notify,
}

#[async_trait::async_trait]
impl MessagePublisher for DiesAfterPublishing {
    async fn publish(&self, record: OutgoingRecord) -> Result<(), MessagingError> {
        self.inner.publish(record).await?;
        self.published.notify_one();
        std::future::pending().await
    }
}

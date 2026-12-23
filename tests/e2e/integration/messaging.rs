//! Outbox to consumer over the real broker.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use shared_application::consumer::{
    ConsumedMessage, ConsumerPorts, ConsumerSettings, HandlerError, HandlerRegistry,
    MessageConsumer, MessageHandler, RedriveRequest, RetryPolicy, redrive,
};
use shared_domain::port::consumption::MessageSource;
use shared_domain::port::messaging::{
    Heartbeat, MessagePublisher as _, NoTraceContext, OutgoingRecord,
};
use shared_domain::port::outbox::{OutboxMessage, OutboxStore as _};
use shared_domain::{Clock, NoMetrics, Uuid};
use shared_infrastructure::kafka::redrive::dead_letter_source;
use shared_infrastructure::persistence::MIGRATOR;
use shared_infrastructure::persistence::outbox::{PgOutboxStore, append};
use shared_infrastructure::persistence::processed_messages::{
    PgProcessedMessages, ProcessedWindow,
};
use some_module_application::{EventRoute, LogExampleApiResourceCreated};
use some_module_domain::ExampleApiResourceCreated;
use sqlx::PgPool;
use test_support::clock::FixedClock;
use test_support::log::LogRecorder;
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::support::{self, DiesAfterPublishing, Scripted};

const TYPE: &str = "example_api_resource.created";

#[derive(Debug)]
struct Beats;

impl Heartbeat for Beats {
    fn beat(&self) {}
}

fn created(number: u128) -> ExampleApiResourceCreated {
    let id = Uuid::from_uuid(uuid::Uuid::from_u128(number));
    ExampleApiResourceCreated {
        event_id: id,
        aggregate_id: id,
        occurred_at: SystemTime::UNIX_EPOCH,
    }
}

fn message(topic: &str, number: u128) -> OutboxMessage {
    EventRoute {
        topic: topic.to_owned(),
        trace: Arc::new(NoTraceContext),
    }
    .created(&created(number))
    .unwrap()
}

async fn seed(pool: &PgPool, messages: &[OutboxMessage]) {
    let mut work = pool.begin().await.unwrap();
    append(&mut work, messages).await.unwrap();
    work.commit().await.unwrap();
}

fn consumer<H: MessageHandler + 'static>(
    pool: &PgPool,
    topic: &str,
    handler: Arc<H>,
) -> MessageConsumer {
    let topics = [topic.to_owned(), format!("{topic}.retry")];
    let source: Arc<dyn MessageSource> = support::source(&format!("{topic}-group"), &topics);
    let clock: Arc<dyn Clock> = Arc::new(FixedClock::at(SystemTime::UNIX_EPOCH));
    MessageConsumer::new(
        ConsumerPorts {
            source,
            publisher: support::publisher(),
            processed: Arc::new(PgProcessedMessages::new(
                pool.clone(),
                ProcessedWindow {
                    lease: Duration::from_mins(1),
                    retention: Duration::from_hours(1),
                },
            )),
            heartbeat: Arc::new(Beats),
            handlers: Arc::new(HandlerRegistry::default().register(TYPE, handler).unwrap()),
            metrics: Arc::new(NoMetrics),
            clock,
        },
        ConsumerSettings {
            policy: RetryPolicy {
                max_attempts: 3,
                delay: Duration::from_millis(100),
            },
            poll_wait: Duration::from_millis(500),
        },
    )
}

/// Runs rounds until the consumer handled `records` records.
async fn consume(consumer: &MessageConsumer, records: usize) {
    let deadline = Instant::now().checked_add(Duration::from_secs(60)).unwrap();
    let mut handled = 0_usize;
    while handled < records {
        assert!(Instant::now() < deadline, "only {handled} records handled");
        handled = handled.saturating_add(consumer.run_once().await.unwrap());
    }
}

fn transient() -> Result<(), HandlerError> {
    Err(HandlerError::Transient("not yet".to_owned()))
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_relayed_example_event_is_consumed_by_the_example_handler(pool: PgPool) {
    let topic = support::topics().await;
    seed(&pool, &[message(&topic, 1)]).await;
    PgOutboxStore::new(pool.clone())
        .relay_batch(10, support::publisher().as_ref())
        .await
        .unwrap();
    let (recorder, _guard) = LogRecorder::install();

    consume(
        &consumer(&pool, &topic, Arc::new(LogExampleApiResourceCreated)),
        1,
    )
    .await;

    let audited = recorder
        .lines()
        .into_iter()
        .filter(|line| line.message == "integration event consumed")
        .count();
    assert_eq!(audited, 1);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_relay_that_dies_before_marking_publishes_again_and_the_consumer_applies_once(
    pool: PgPool,
) {
    let topic = support::topics().await;
    seed(&pool, &[message(&topic, 1)]).await;
    let dying = Arc::new(DiesAfterPublishing {
        inner: support::publisher(),
        published: Notify::new(),
    });
    let first = {
        let (store, publisher) = (PgOutboxStore::new(pool.clone()), Arc::clone(&dying));
        tokio::spawn(async move { store.relay_batch(10, publisher.as_ref()).await })
    };
    dying.published.notified().await;
    first.abort();
    sqlx::query("UPDATE outbox_messages SET claimed_until = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();

    let again = PgOutboxStore::new(pool.clone())
        .relay_batch(10, support::publisher().as_ref())
        .await
        .unwrap();
    let handler = Scripted::new(Vec::new());
    consume(&consumer(&pool, &topic, Arc::clone(&handler)), 2).await;

    assert_eq!(again.published, 1);
    let records = support::read(&topic, 2).await;
    assert_eq!(records[0].payload, records[1].payload);
    assert_eq!(handler.calls(), 1);
    drop(dying);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_transient_failure_goes_through_the_retry_topic_until_it_works(pool: PgPool) {
    let topic = support::topics().await;
    seed(&pool, &[message(&topic, 1)]).await;
    PgOutboxStore::new(pool.clone())
        .relay_batch(10, support::publisher().as_ref())
        .await
        .unwrap();
    let handler = Scripted::new(vec![transient(), transient()]);

    consume(&consumer(&pool, &topic, Arc::clone(&handler)), 3).await;

    assert_eq!(handler.calls(), 3);
    let retried = support::read(&format!("{topic}.retry"), 2).await;
    assert_eq!(retried[1].header("x-attempts"), Some(b"2".as_slice()));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn an_exhausted_message_is_parked_and_a_redrive_applies_it(pool: PgPool) {
    let topic = support::topics().await;
    seed(&pool, &[message(&topic, 1)]).await;
    PgOutboxStore::new(pool.clone())
        .relay_batch(10, support::publisher().as_ref())
        .await
        .unwrap();
    let handler = Scripted::new(vec![transient(), transient(), transient()]);
    let worker = consumer(&pool, &topic, Arc::clone(&handler));
    consume(&worker, 3).await;
    let dead = format!("{topic}.dlq");
    let parked = support::read(&dead, 1).await;

    let report = redrive(
        &dead_letter_source(
            support::kafka_settings(),
            &format!("{topic}-redrive"),
            &dead,
        ),
        support::publisher().as_ref(),
        RedriveRequest {
            limit: 10,
            dry_run: false,
            from_oldest: true,
        },
    )
    .await
    .unwrap();
    consume(&worker, 1).await;

    assert_eq!(parked[0].header("x-attempts"), Some(b"3".as_slice()));
    assert_eq!(
        parked[0].header("x-error-class"),
        Some(b"transient".as_slice())
    );
    assert_eq!(report.republished, 1);
    assert_eq!(handler.calls(), 4);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_permanent_failure_and_a_record_that_is_no_envelope_are_parked_at_once(pool: PgPool) {
    let topic = support::topics().await;
    let broken = OutboxMessage {
        payload: "not json".to_owned(),
        ..message(&topic, 2)
    };
    seed(&pool, &[message(&topic, 1), broken]).await;
    PgOutboxStore::new(pool.clone())
        .relay_batch(10, support::publisher().as_ref())
        .await
        .unwrap();
    let handler = Scripted::new(vec![Err(HandlerError::Permanent("never".to_owned()))]);

    consume(&consumer(&pool, &topic, Arc::clone(&handler)), 2).await;

    let parked = support::read(&format!("{topic}.dlq"), 2).await;
    let classes: Vec<_> = parked
        .iter()
        .map(|record| record.header("x-error-class").unwrap().to_vec())
        .collect();
    assert_eq!(handler.calls(), 1);
    assert_eq!(classes, [b"permanent".to_vec(), b"invalid".to_vec()]);
}

/// The consumer parks a bad record again at once; the redrive must not take that copy too.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_redrive_beside_a_running_consumer_takes_a_bad_record_once(pool: PgPool) {
    let topic = support::topics().await;
    let broken = OutgoingRecord {
        payload: b"not json".to_vec(),
        ..message(&topic, 1).into_record()
    };
    let worker = consumer(&pool, &topic, Arc::new(LogExampleApiResourceCreated));
    let running = tokio::spawn(async move { worker.run(std::future::pending()).await });
    support::publisher().publish(broken).await.unwrap();
    let dead = format!("{topic}.dlq");
    support::read(&dead, 1).await;

    let report = redrive(
        &dead_letter_source(
            support::kafka_settings(),
            &format!("{topic}-redrive"),
            &dead,
        ),
        support::publisher().as_ref(),
        RedriveRequest {
            limit: 100,
            dry_run: false,
            from_oldest: true,
        },
    )
    .await
    .unwrap();
    running.abort();

    assert_eq!((report.entries.len(), report.republished), (1, 1));
}

/// A handler that says when it started and returns when it is told to.
#[derive(Debug, Default)]
struct Held {
    started: Notify,
    released: Notify,
}

#[async_trait::async_trait]
impl MessageHandler for Held {
    async fn handle(&self, _message: &ConsumedMessage) -> Result<(), HandlerError> {
        self.started.notify_one();
        self.released.notified().await;
        Ok(())
    }
}

/// The stop that SIGTERM completes arrives while a message is handled: the handler finishes, the
/// offset is committed and the loop ends without an error, so the process exits 0.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_stop_during_handling_commits_the_message_and_ends_the_loop(pool: PgPool) {
    let topic = support::topics().await;
    let publisher = support::publisher();
    publisher
        .publish(message(&topic, 1).into_record())
        .await
        .unwrap();
    let held = Arc::new(Held::default());
    let stop = Arc::new(Notify::new());
    let worker = consumer(&pool, &topic, Arc::clone(&held));
    let running = {
        let stop = Arc::clone(&stop);
        tokio::spawn(async move { worker.run(stop.notified()).await })
    };

    tokio::time::timeout(Duration::from_secs(60), held.started.notified())
        .await
        .unwrap();
    stop.notify_one();
    held.released.notify_one();
    let ended = running.await.unwrap();
    publisher
        .publish(message(&topic, 2).into_record())
        .await
        .unwrap();
    let next = support::source(&format!("{topic}-group"), std::slice::from_ref(&topic));
    let deadline = Instant::now().checked_add(Duration::from_secs(60)).unwrap();
    let mut delivered = Vec::new();
    while delivered.is_empty() {
        assert!(Instant::now() < deadline, "nothing arrived");
        delivered = next.poll(Duration::from_millis(500)).await.unwrap();
    }
    drop(next);
    drop(publisher);

    assert_eq!(ended, Ok(()));
    assert_eq!(
        delivered[0].key,
        Some(Uuid::from_uuid(uuid::Uuid::from_u128(2)).to_string())
    );
}

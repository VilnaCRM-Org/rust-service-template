use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use shared_domain::port::messaging::{
    MessagePublisher, MessagingError, NoTraceContext, OutgoingRecord,
};
use shared_domain::{DomainEventSubscriber as _, Uuid};
use some_module_domain::ExampleApiResourceCreated;

use super::PublishExampleApiResourceCreated;
use crate::event_message::EventRoute;

#[derive(Debug, Default)]
struct Publisher {
    published: Mutex<Vec<OutgoingRecord>>,
    fail: bool,
}

#[async_trait::async_trait]
impl MessagePublisher for Publisher {
    async fn publish(&self, record: OutgoingRecord) -> Result<(), MessagingError> {
        if self.fail {
            return Err(MessagingError::Unavailable);
        }
        self.published.lock().unwrap().push(record);
        Ok(())
    }
}

fn event(at: SystemTime) -> ExampleApiResourceCreated {
    ExampleApiResourceCreated {
        event_id: Uuid::parse("0194f3c2-7b1e-7c3a-9d52-4a1f6e8b2c10").unwrap(),
        aggregate_id: Uuid::parse("8f14e45f-ceea-467f-a8f4-3d1b5c4e1a2b").unwrap(),
        occurred_at: at,
    }
}

fn subscriber(publisher: &Arc<Publisher>) -> PublishExampleApiResourceCreated {
    PublishExampleApiResourceCreated::new(
        Arc::<Publisher>::clone(publisher),
        EventRoute {
            topic: "topic".to_owned(),
            trace: Arc::new(NoTraceContext),
        },
    )
}

#[tokio::test]
async fn one_record_is_published_with_the_resource_as_key() {
    let publisher = Arc::new(Publisher::default());

    subscriber(&publisher)
        .handle(&event(SystemTime::UNIX_EPOCH))
        .await
        .unwrap();

    let records = publisher.published.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].key.as_deref(),
        Some("8f14e45f-ceea-467f-a8f4-3d1b5c4e1a2b")
    );
    assert_eq!(records[0].topic, "topic");
}

#[tokio::test]
async fn a_broker_that_is_down_is_reported_to_the_bus() {
    let publisher = Arc::new(Publisher {
        fail: true,
        ..Publisher::default()
    });

    let error = subscriber(&publisher)
        .handle(&event(SystemTime::UNIX_EPOCH))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the message broker is unavailable");
}

#[tokio::test]
async fn an_event_that_cannot_be_written_publishes_nothing() {
    let publisher = Arc::new(Publisher::default());
    let early = SystemTime::UNIX_EPOCH
        .checked_sub(std::time::Duration::from_secs(1))
        .unwrap();

    let result = subscriber(&publisher).handle(&event(early)).await;

    assert!(result.is_err());
    assert_eq!(publisher.published.lock().unwrap().len(), 0);
}

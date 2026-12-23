use shared_application::consumer::{ConsumedMessage, MessageHandler as _};
use shared_domain::Uuid;
use shared_domain::port::consumption::MessageKey;
use test_support::log::LogRecorder;

use super::LogExampleApiResourceCreated;

#[tokio::test]
async fn a_consumed_message_is_logged_by_its_event_id() {
    let (recorder, _guard) = LogRecorder::install();
    let message = ConsumedMessage {
        key: MessageKey {
            event_id: Uuid::parse("0194f3c2-7b1e-7c3a-9d52-4a1f6e8b2c10").unwrap(),
            event_type: "example_api_resource.created".to_owned(),
        },
        topic: "topic".to_owned(),
        envelope: serde_json::json!({}),
    };

    LogExampleApiResourceCreated.handle(&message).await.unwrap();

    let lines = recorder.lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].message, "integration event consumed");
    assert_eq!(
        lines[0].field("event_id"),
        Some("0194f3c2-7b1e-7c3a-9d52-4a1f6e8b2c10")
    );
}

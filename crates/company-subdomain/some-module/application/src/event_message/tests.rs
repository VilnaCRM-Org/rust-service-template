use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use shared_domain::Uuid;
use shared_domain::port::messaging::{NoTraceContext, TraceContext};
use some_module_domain::ExampleApiResourceCreated;

use super::EventRoute;

#[derive(Debug)]
struct Traced;

impl TraceContext for Traced {
    fn trace_parent(&self) -> Option<String> {
        Some("00-trace".to_owned())
    }
}

fn event() -> ExampleApiResourceCreated {
    ExampleApiResourceCreated {
        event_id: Uuid::parse("0194f3c2-7b1e-7c3a-9d52-4a1f6e8b2c10").unwrap(),
        aggregate_id: Uuid::parse("8f14e45f-ceea-467f-a8f4-3d1b5c4e1a2b").unwrap(),
        occurred_at: SystemTime::UNIX_EPOCH
            .checked_add(Duration::from_secs(1_700_000_000))
            .unwrap(),
    }
}

fn route(trace: Arc<dyn TraceContext>) -> EventRoute {
    EventRoute {
        topic: "service.events.v1".to_owned(),
        trace,
    }
}

#[test]
fn a_created_event_becomes_an_envelope_keyed_by_the_resource() {
    let message = route(Arc::new(Traced)).created(&event()).unwrap();

    assert_eq!(
        serde_json::from_str::<Value>(&message.payload).unwrap(),
        json!({
            "id": "0194f3c2-7b1e-7c3a-9d52-4a1f6e8b2c10",
            "type": "example_api_resource.created",
            "occurredAt": "2023-11-14T22:13:20Z",
            "data": {"id": "8f14e45f-ceea-467f-a8f4-3d1b5c4e1a2b"},
        })
    );
    assert_eq!(
        Uuid::parse(&message.key),
        Uuid::parse("8f14e45f-ceea-467f-a8f4-3d1b5c4e1a2b")
    );
    assert_eq!(message.topic, "service.events.v1");
    assert_eq!(message.trace_parent.as_deref(), Some("00-trace"));
}

#[test]
fn without_a_trace_the_message_carries_none() {
    let message = route(Arc::new(NoTraceContext)).created(&event()).unwrap();

    assert_eq!(message.trace_parent, None);
}

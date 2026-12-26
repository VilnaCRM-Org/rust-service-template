//! The message that a domain event of this context becomes on the events topic.

use std::sync::Arc;

use serde_json::json;
use shared_application::outbox::{EnvelopeError, event_message};
use shared_domain::DomainEvent as _;
use shared_domain::port::messaging::TraceContext;
use shared_domain::port::outbox::OutboxMessage;
use some_module_domain::ExampleApiResourceCreated;

/// Where the events of the context go and which trace they carry.
#[derive(Debug, Clone)]
pub struct EventRoute {
    /// The events topic.
    pub topic: String,
    /// The trace context of the request that raised the event.
    pub trace: Arc<dyn TraceContext>,
}

impl EventRoute {
    /// The envelope of `event`; `data` names the resource and holds nothing else.
    ///
    /// # Errors
    ///
    /// [`EnvelopeError`] when the envelope cannot be built.
    pub fn created(
        &self,
        event: &ExampleApiResourceCreated,
    ) -> Result<OutboxMessage, EnvelopeError> {
        let data = json!({ "id": event.aggregate_id().to_string() });
        event_message(&self.topic, event, &data, self.trace.trace_parent())
    }
}

#[cfg(test)]
mod tests;

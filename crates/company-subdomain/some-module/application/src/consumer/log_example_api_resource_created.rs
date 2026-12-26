//! The example consumer handler: an audit line for every created resource.
//!
//! Delivery is at least once. The processed-message log stops most second deliveries, and the line
//! is keyed by the event id, so one that slips through repeats a line and changes nothing.

use shared_application::consumer::{ConsumedMessage, HandlerError, MessageHandler};

/// Logs consumed `example_api_resource.created` messages on the `audit` target.
#[derive(Debug, Clone, Copy, Default)]
pub struct LogExampleApiResourceCreated;

#[async_trait::async_trait]
impl MessageHandler for LogExampleApiResourceCreated {
    async fn handle(&self, message: &ConsumedMessage) -> Result<(), HandlerError> {
        log_message(message);
        Ok(())
    }
}

fn log_message(message: &ConsumedMessage) {
    tracing::info!(target: "audit", event_name = %message.key.event_type, event_id = %message.key.event_id, "integration event consumed");
}

#[cfg(test)]
mod tests;

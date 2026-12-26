//! Publishes the event of a created resource straight to the broker.
//!
//! This is at-most-once: a broker that is down loses the event, and the failure is logged by the
//! bus. It is wired only while the outbox is off; with the outbox on, the relay is the one
//! publisher of the event.

use std::sync::Arc;

use shared_domain::port::messaging::MessagePublisher;
use shared_domain::{BoxError, DomainEventSubscriber};
use some_module_domain::ExampleApiResourceCreated;

use crate::event_message::EventRoute;

/// Publishes `ExampleApiResourceCreated` events.
#[derive(Debug, Clone)]
pub struct PublishExampleApiResourceCreated {
    publisher: Arc<dyn MessagePublisher>,
    route: EventRoute,
}

impl PublishExampleApiResourceCreated {
    /// A subscriber that publishes through `publisher` along `route`.
    #[must_use]
    pub const fn new(publisher: Arc<dyn MessagePublisher>, route: EventRoute) -> Self {
        Self { publisher, route }
    }

    async fn publish(&self, event: &ExampleApiResourceCreated) -> Result<(), BoxError> {
        let message = self.route.created(event)?;
        self.publisher.publish(message.into_record()).await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl DomainEventSubscriber<ExampleApiResourceCreated> for PublishExampleApiResourceCreated {
    async fn handle(&self, event: &ExampleApiResourceCreated) -> Result<(), BoxError> {
        self.publish(event).await
    }
}

#[cfg(test)]
mod tests;

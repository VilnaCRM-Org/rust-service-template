//! Port of the write that saves a resource and the events it raised together.

use shared_domain::port::outbox::OutboxMessage;

use crate::aggregate::ExampleApiResource;
use crate::repository::RepositoryError;

/// Saves a resource and its outbox rows in one transaction.
#[async_trait::async_trait]
pub trait ExampleApiResourceOutbox: std::fmt::Debug + Send + Sync {
    /// Inserts a new resource and appends `messages`; both exist afterwards, or neither does.
    ///
    /// # Errors
    ///
    /// [`RepositoryError::AlreadyExists`] when the identifier is stored, and
    /// [`RepositoryError::Unavailable`] when the storage fails or a message cannot be appended.
    async fn save_with_messages(
        &self,
        resource: &ExampleApiResource,
        messages: &[OutboxMessage],
    ) -> Result<(), RepositoryError>;
}

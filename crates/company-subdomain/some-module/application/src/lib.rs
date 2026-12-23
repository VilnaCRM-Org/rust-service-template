//! Example bounded context, application layer: the command and query handlers, the event
//! subscriber, the application errors and the HTTP and GraphQL adapters of the example resource.
//!
//! The use-case modules (`command`, `query`, `subscriber`, `error`) must not import `axum`,
//! `utoipa` or `async_graphql`; only `http` and `graphql` may.

pub mod command;
pub mod consumer;
pub mod error;
pub mod event_message;
pub mod graphql;
pub mod http;
pub mod query;
pub mod subscriber;

pub use command::create_example_api_resource::{
    CreateExampleApiResource, CreateExampleApiResourceHandler, TRIM_NAME_FLAG,
};
pub use consumer::log_example_api_resource_created::LogExampleApiResourceCreated;
pub use error::ExampleApiResourceError;
pub use event_message::EventRoute;
pub use query::ExampleApiResourceView;
pub use query::get_example_api_resource::{GetExampleApiResource, GetExampleApiResourceHandler};
pub use query::list_example_api_resources::{
    ListExampleApiResources, ListExampleApiResourcesHandler,
};
pub use subscriber::audit_example_api_resource_created::AuditExampleApiResourceCreated;
pub use subscriber::publish_example_api_resource_created::PublishExampleApiResourceCreated;

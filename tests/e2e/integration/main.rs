//! The life of an event from the outbox to the consumer: relay, broker, consumer, retry and
//! dead-letter topics, and redrive, against real PostgreSQL and Kafka.

#[cfg(test)]
mod messaging;
#[cfg(test)]
mod support;

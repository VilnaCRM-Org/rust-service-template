# 0014. Kafka through krafka, a transactional outbox and an idempotent consumer

Planning decisions: the messaging decisions of the deployment contract (Kafka replaces the removed queue client).

## Context

Events have to reach other services through the platform's Kafka. A command saves an aggregate and raises an event, and a broker can be down at that moment. The client has to build into the static runtime image without a C library of its own.

## Decision

- The client is `krafka`, pinned to one exact version, with the `rustls-aws-lc-rs` feature and no default features. It is written in Rust, so the image needs no `librdkafka` and no OpenSSL. The brokers' private certificate authority is read from the file named by `KAFKA_TLS_CA_FILE`; when it is set, only that authority is trusted.
- Kafka is optional. Without `KAFKA_BOOTSTRAP_SERVERS` no client is built. The service never creates topics: they are provisioned with the cluster, together with their `.retry` and `.dlq` topics.
- A record value is the envelope `{"id","type","occurredAt","data"}` of `contracts/event-envelope/`, at most 64 KiB, and the record key is the aggregate id. The size is checked when the event is built and again when it is appended.
- Direct publishing (the outbox off) is at most once. With the outbox on, the repository writes the aggregate and the event in one transaction and nothing publishes directly; `outbox-relay` publishes later, in order per key, at least once.
- The consumer is a process of its own. A table of processed `(event id, type)` pairs makes a second delivery a no-op. A transient failure goes through the retry topic, a permanent one or an exhausted one to the dead-letter topic, and `redrive` brings dead letters back.
- The readiness probe reads what a background metadata request last saw and never calls the brokers itself. It is registered only with the outbox off. With the outbox on, `serve` never talks to the brokers: requests keep working during an outage, so the outage must not take every instance out of rotation at once.

## Consequences

Subscribers of the events must accept a repeated record. A row the broker refuses is tried again forever and holds back only the later rows of its own key; an operator removes it (see the runbook). The relay removes old published rows and the consumer removes expired entries of the processed-message log, in bounded batches.

Alternatives rejected: `rdkafka` (a C library in the build and in the image), publishing from inside the request with retries (loses events on a crash and ties the response to the broker), and parking refused rows in the outbox after a number of attempts (more columns and a second operator path for a case the size check already prevents).

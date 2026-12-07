# Architecture: the Kubernetes deploy contract of rust-service-template

Issue #13 (E12) with the template slices of E6 and E24. Current state and target state of this repository, the decisions behind the target, and the contracts that other repositories must honour. The org architecture is `specs/issue-307-k8s-native-platform/architecture.md` (ADR-1 to ADR-26) in VilnaCRM-Org/bootstrap-infrastructure#311; the ADRs of this document are numbered AD-1 to AD-20 and refine it.

## Tech Stack

- Rust toolchain 1.99.1 (`rust-toolchain.toml`), edition 2024.
- Crates already in `[workspace.dependencies]` and kept: axum, tokio, tower, tower-http, tracing, tracing-subscriber, serde, serde_json, sqlx (postgres, migrate, uuid), uuid (v7), async-trait, thiserror, clap, humantime, futures-util, moka, utoipa, utoipa-axum, async-graphql.
- Crates removed: aws-config, aws-sdk-sqs, aws-smithy-mocks.
- Crates added: krafka (exact pin, `default-features = false`, feature `rustls-aws-lc-rs`, the version notification-service pins, re-verified by the spike of Story 12.2), prometheus-client (version fixed by the spike of Story 12.3), uuid with the `v4` feature (trace-id generation, Story 12.3); dev only: jsonschema (envelope conformance).

## Constraints

(a) Commit convention: commit each story with the hooks active as `<type>(#13): story N.M <title>` (type one of feat, fix, refactor, build, chore, ci, docs, style, perf, test). Stay on the branch the plugin checked out and never commit on `main`; never push, the plugin command pushes; never bypass a hook.

(b) Story dispatch: a story whose `Depends on:` stories are done is independent.
When the rust-backend-sdlc:rust-implementer agent is available, independent stories may run as parallel subagents under the DB rule; otherwise implement stories sequentially under the same DB rule.
DB rule: parallel agents run only the DB-free targets `make.format` (make format), `make.lint_code` (make lint-code), `make.unit_tests` (make unit-tests), `make.architecture` (make architecture) and `make.complexity` (make complexity); one serialized verify step at a time runs the DB-backed targets `make.setup_test_db` (make setup-test-db), `make.integration_tests` (make integration-tests), `make.tests_with_coverage` (make tests-with-coverage), `make.e2e_tests` (make e2e-tests) and `make.sqlx_prepare` (make sqlx-prepare). A target that reads not available is skipped and reported.

- Protected files (`protected-config.toml`) change only under the label `approved-config-change`: the additions in Story 12.0 and the edits that section 11 assigns to Story 12.1 (removal of the AWS entries of `architecture.toml`; the AWS bans in `deny.toml`; removals and added rows in the Bats files on the base ref); a story that needs any other protected edit stops and escalates, never edits it.
- Domain crates stay framework-free: krafka, serde and tokio live in infrastructure or application only; run `make architecture` after every crate change.
- Regenerate the contract snapshots in the story that changes a route; `/metrics` and `/ping` never appear in them.
- Never write `#[allow]`; use `#[expect]` with a reason where the lint policy permits it; never lower a threshold, a coverage floor or a load budget.
- Chart templates stay thin (`{{ include "vilna-service.all" . }}` plus named extras); no secret value anywhere in git.
- Update docs, `workspace.dsl` and the verification block of `AGENTS.md` in the story that adds a command, variable, gate or crate.
- Finish one pull request at a time; do not start CI on several branches at once.

## 1. Principles

1. The template stays a template: everything a service must own (values, sealed secrets, routes, flags, release record) is in files that template-sync never overwrites; everything the template owns (library chart dependency, templates, workflows, Dockerfile) updates through sync.
2. No behaviour change for a service that has not synced: every new capability is off unless configured (Kafka, outbox relay, flags).
3. The platform contracts (library chart, reusable workflows, envelope schema, recording rules, route schema, flags schema) are inputs owned by bootstrap-infrastructure. This repository vendors or references them and records the exact version it depends on.
4. Every new gate is a Make target that runs in a pinned container or through cargo, follows the gate-set rule of `scripts/check-invariants.sh` and is listed in `make ci-list`.

## 2. Current and target

| Area | Current | Target | Story |
| --- | --- | --- | --- |
| Image | single arch, no labels, no smoke | labels from build args, native amd64 and arm64, `smoke-image`, base manifest check | 6.1, 24.3 |
| Publish | none | `publish.yml` calling `service-publish.yml@refs/heads/main` | 6.2 |
| AWS | SQS client, probe, six variables, LocalStack, `AWS_REGION` required | none; `check-no-aws` gate; stub for the EC2 dry run | 12.1 |
| Kafka | none | port, krafka adapter, envelope, TLS and SCRAM, probe | 12.2 |
| Consumer | none | `service consume`, retry and DLQ topics | 12.7 |
| Outbox | none | table, writer port, relay (opt-in) | 12.8 |
| Metrics | none | `/metrics`, histogram, active gauge, build info, event counters | 12.3 |
| Logs | request id | request id, `trace_id`, `span_id`, `traceparent` in and out | 12.3 |
| Deploy | none | `deploy/` tree of strategy 4.2, `validate-chart` gate | 12.4 |
| Workflows | 11 gate and sync workflows | plus `ci.yml`, `publish.yml`, `promote.yml`, a multi-arch job | 6.2, 12.5, 24.3 |
| Sync | ignore list without `deploy/` | covers values, release, sealed, routes, flags; sandbox test | 12.6 |
| Flags | none | `FeatureFlags` port, off by default | 12.9 |
| Database | PostgreSQL 16 default | 19 default, direct connection | 12.10 |

## 3. Target repository tree (new or changed paths)

```text
Dockerfile                          # build args and labels (Story 6.1)
deploy/
  chart/
    Chart.yaml                      # dependency vilna-service (OCI), version pinned
    Chart.lock                      # version pin of the dependency
    vilna-service.digest            # digest of the OCI artifact
    values.yaml                     # service defaults, one entry per deployable variable
    values.schema.json              # typed contract; render fails on a missing or invalid value
    values-local.yaml values-test.yaml values-prod.yaml
    release.yaml                    # placeholder; written only by the org GitHub App
    templates/                      # service.yaml with the include; named extras only
    sealed/{test,prod}/README.md    # SealedSecrets arrive here; no secret in the template
    tests/                          # helm-unittest suites
  routes/<service>.json             # gateway route set
  flags/{test,prod}.yaml            # GO Feature Flag definitions, no flag yet
  Tiltfile                          # fragment included by bootstrap's local/Tiltfile
contracts/event-envelope/           # vendored schema, fixtures, source commit record
migrations/<ts>_create_outbox.{up,down}.sql
scripts/check-no-aws.sh scripts/check-base-images.sh scripts/check-thin-chart.sh scripts/smoke-image.sh
.github/workflows/ci.yml publish.yml promote.yml multi-arch.yml
```

The service name used by the chart, the image and the routes file is the repository name; `docs/new-service.md` gains the renaming step and `validate-chart` fails when the service name in `values.yaml` differs from the repository name. The repository name is read from the first source that is present, in this order: the environment variable `SERVICE_REPOSITORY` (`owner/name`, the explicit override, for a renamed fork whose remotes name the fork and not the service), the URL of an `upstream` remote, the URL of the `origin` remote (in each case the last path segment without `.git`), and the last segment of the `GITHUB_REPOSITORY` variable (`owner/name`, for a checkout without a remote); when none is present `validate-chart` fails with a message that names all four sources; `SERVICE_REPOSITORY` is a Make and CI variable (listed in `docs/make-targets.md`, not in the service environment table of section 5), and a service whose `upstream` remote points at the template must set it, as `docs/new-service.md` says; the name is never read from the checkout directory, because the development container mounts the checkout at `/app` whatever the host directory is called.

## 4. Component placement by layer

| Component | Crate and path | Layer |
| --- | --- | --- |
| `IntegrationEvent`, `EventData`, `IntegrationEventPublisher`, `IntegrationEventHandler`, `OutboxWriter`, `OutboxEntry` | `shared-domain` (`src/port/`, `src/event/`) | domain: async-trait, thiserror, uuid only; payload is a validated JSON string built by the application layer |
| Mapping from `DomainEvent` to `IntegrationEvent` (serde) | `some-module-application` (`subscriber/`) | application |
| `FeatureFlags` port and its in-memory implementation `InMemoryFeatureFlags` (public, used by tests of every layer above; it cannot live in `tests/support`, whose layer may depend on domain crates only) | `shared-application` | application |
| Kafka client factory, `KafkaPublisher`, `KafkaConsumer`, retry and DLQ router, envelope encoder, broker state holder | `shared-infrastructure` (`src/messaging/kafka/`, replacing the SQS `messaging.rs`) | infrastructure: krafka, serde, serde_json |
| PostgreSQL `PgOutbox`, `OutboxRelay` | `shared-infrastructure` (`src/persistence/outbox/`) | infrastructure |
| `BrokerProbe` | `health-check-infrastructure` (replaces `probe/sqs.rs`) | infrastructure |
| `consume` command, `/metrics` handler, metrics registry, trace-context middleware, Kafka and outbox wiring | `service` (`command/consume.rs`, `http/metrics.rs`, `http/trace_context.rs`, `bootstrap.rs`, `config.rs`, `cli.rs`) | composition root |
| End-to-end scenarios (metrics, trace id, Kafka publish) | `tests/e2e`, `features/` | test |

Architecture-model impact (`workspace.dsl`): the external system `messageBroker` becomes Apache Kafka (SCRAM over TLS), a new external system Prometheus scrapes the service, and the relationships `sharedInfrastructure -> messageBroker`, `healthCheckInfrastructure` (no call) and `compositionRoot -> sharedInfrastructure` change. `make validate-architecture-model` proves it.

Allow-list impact (`architecture.toml`, protected): infrastructure `external` loses `aws-config`, `aws-sdk-sqs` and gains `krafka`, `serde`, `serde_json` and `tokio` (today `tokio` is only in its `dev_external`, but the producer, the consumer loop, the metadata refresh and the outbox relay run tasks and timers); infrastructure `dev_external` loses `aws-smithy-mocks` and gains `jsonschema`; application `external` gains `serde_json` (the mapping builds the JSON payload); the application `forbidden_transitive` list (where the AWS names sit today, not the domain list) loses the two AWS names and gains `krafka`, and the domain `forbidden_transitive` list gains `krafka`. Any further crate that the spikes of Stories 12.2 and 12.3 name (for example a PEM loader for the custom CA) is added by one amendment of the same request before the story continues. The additions are in Story 12.0, the removals in Story 12.1.

## 5. Configuration

Removed: `AWS_REGION`, `AWS_ENDPOINT_URL_SQS`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `SQS_CONNECT_TIMEOUT`, `SQS_OPERATION_TIMEOUT`, `SQS_MAX_ATTEMPTS`, `LOCALSTACK_HOST`, `LOCALSTACK_PORT`, and the cross-field rule that tied `HEALTH_PROBE_TIMEOUT` to the SQS operation timeout.

Added (all optional unless stated; names and ranges follow notification-service `docs/environment.md`):

| Variable | Meaning | Default |
| --- | --- | --- |
| `KAFKA_BOOTSTRAP_SERVERS` | enables Kafka; 1 to 16 `host:port` | unset (in-process bus only) |
| `KAFKA_SECURITY_PROTOCOL` | `plaintext`, `ssl`, `sasl_plaintext`, `sasl_ssl` | `plaintext` |
| `KAFKA_SASL_MECHANISM`, `KAFKA_SASL_USERNAME`, `KAFKA_SASL_PASSWORD` | SCRAM-SHA-512 credentials; required together with the two SASL protocols, forbidden otherwise | unset |
| `KAFKA_TLS_CA_FILE` | PEM file of the cluster CA (`kafka-ca`) | unset (public roots) |
| `KAFKA_CLIENT_ID` | client id | the service name |
| `KAFKA_EVENTS_TOPIC` | topic of the example context's events | `example.events.v1` |
| `KAFKA_REQUEST_TIMEOUT`, `KAFKA_CONNECT_TIMEOUT` | `1s` to `30s`, `100ms` to `30s` (connect not longer than request) | `3s`, `2s` |
| `KAFKA_MAX_ATTEMPTS`, `KAFKA_BROKER_STATE_WINDOW` | consumer attempts before the DLQ; freshness window of the probe | `3`, `30s` |
| `OUTBOX_ENABLED` | switch of the writer: the example repository appends to the outbox only when `true` | `false` |
| `OUTBOX_RELAY_ENABLED`, `OUTBOX_RELAY_INTERVAL`, `OUTBOX_RELAY_BATCH`, `OUTBOX_RELAY_MAX_ATTEMPTS` | relay switch (publishing only), pacing (rows per cycle), and failed attempts of one row before it is parked (`1` to `100`) | `false`, `500ms`, `100`, `10` |

`HEALTH_PROBE_TIMEOUT` stays with its own bounds and the rule `HTTP_REQUEST_TIMEOUT > HEALTH_PROBE_TIMEOUT`. `docs/environment.md` lists the union and is checked by `make docs-check`.

## 6. Kafka design

Envelope on the wire (JSON, UTF-8): `{"id": "<uuid v7>", "type": "<event_name>", "occurredAt": "<RFC 3339 UTC>", "data": {...}}` plus optional `"audience"`. Record key: aggregate id (UUID text). Record headers: `traceparent` when a trace context exists, `content-type: application/json`. Size limit 64 KiB before send. `data` is built by the application layer; the domain carries it as an opaque validated JSON string, so the domain needs no serde.

Publisher: `KafkaPublisher` implements `IntegrationEventPublisher`; one producer per process, acknowledgement from all in-sync replicas, bounded retries inside `KAFKA_REQUEST_TIMEOUT`, a failed publish returns a typed error and never panics. Success and failure update the broker-state holder and the counters.

Consumer (`service consume --topic <t> --group <g>`): one consumer per process, subscribed to `<t>` and `<t>.retry` with the group `<g>` (the retry is read by the same consumer group; no second worker, no extra chart value) (the chart scales pods, not threads), manual offset commit after the handler succeeded, handlers registered in the composition root like command handlers (a duplicate registration stops start-up). On handler failure: when the `x-attempts` count (absent on the first read, so 0) plus one is below `KAFKA_MAX_ATTEMPTS`, publish to `<topic>.retry` with the incremented header; when it reaches `KAFKA_MAX_ATTEMPTS` publish to `<topic>.dlq` with headers `x-error-class`, `x-attempts`, `x-source-topic`, `x-source-partition`, `x-source-offset`, then commit and continue. Delivery is at-least-once; handlers must tolerate duplicates (the `id` is the dedupe key); the template ships one duplicate-tolerant example handler. No backoff: retries are immediate; a delayed retry is out of scope (follow-up).

Outbox: table `outbox(id uuid primary key, aggregate_id uuid, type text, envelope bytea, trace_parent text null, created_at timestamptz, seq bigint generated always as identity, attempts int not null default 0, last_error text null, failed_at timestamptz null, resolution text null, published_at timestamptz null)` with two partial indexes on the unpublished rows: `(aggregate_id, seq) WHERE published_at IS NULL` for the earlier-row check and `(seq) WHERE published_at IS NULL` for the claim's `ORDER BY seq`. `seq` is the append order (the table has no other order column that reflects it: `created_at` can tie and a UUID carries no order). `PgOutbox::append` runs inside the caller's `sqlx` transaction and encodes each envelope once with the one function of `envelope.rs` that the publisher also uses: the JSON body, `audience` included, is stored unchanged as the bytes in `envelope` (a `bytea` column, so no JSONB normalisation can change the body between the check and the publish), and the `traceparent` header value, captured at append from the current span, is stored in `trace_parent`. The size check (64 KiB over the body plus the `traceparent` value) runs on exactly those bytes and returns a typed error before anything is inserted, so the caller's transaction rolls back with the aggregate change and no unpublishable row is ever stored; it takes all the entries of that transaction in one call, and before inserting takes `pg_advisory_xact_lock` on `hashtextextended(aggregate_id::text, 0)` once per distinct key, in ascending key order (so two transactions that append to several aggregates lock in the same order and cannot deadlock on those locks alone; a second call in the same transaction may only reuse aggregates already locked), so writers of one aggregate are serialised until their transaction commits or rolls back; `seq` is assigned by the insert after the lock is held, so for one aggregate the commit order equals the `seq` order and the relay can never see a later row while an earlier one is still uncommitted (two aggregates whose keys collide share a lock, which can only make one writer wait, never reorder, and cannot deadlock on the advisory locks because the order of acquisition is fixed). The claim is limited to what `append` itself locks: a transaction that also holds aggregate-row locks (the example repository updates the aggregate row before it appends) can still be chosen by PostgreSQL as a deadlock victim (SQLSTATE `40P01`) when its row locks and the advisory locks cross: T1 holds row A, T2 holds row B, T1 appends A and B and takes both advisory locks, T2 appends B and waits on advisory B, T1 updates row B and waits on T2's row lock. The caller must retry the whole transaction (aggregate change and append together), and the retry succeeds with per-aggregate order intact. `OutboxRelay` handles one row per transaction: it opens a transaction, claims the oldest unpublished row `ORDER BY seq FOR UPDATE SKIP LOCKED` that has no unpublished row of the same aggregate with a lower `seq` (so two relay instances never publish one aggregate's rows out of order), publishes it (the `envelope` bytes unchanged as the record value, the aggregate id as key, `trace_parent` as the `traceparent` header and the fixed `content-type` header, so the published body is byte for byte the body that was measured at append), sets `published_at` after the acknowledgement and commits before it claims the next row; `OUTBOX_RELAY_BATCH` only bounds the rows handled per cycle. A claim ignores rows with `failed_at` set. When a publish fails, the relay rolls back the claim. A broker-level failure (no connection, request timeout, no leader, not enough replicas, a topic authorization or unknown-topic error, the broker-state holder reporting the broker as failing; the configuration errors are also logged at ERROR) ends the cycle without touching the row; it never counts toward parking, and the relay retries at the next interval, so events committed during an outage are delivered when the broker returns. Only a failure attributable to the row (a stored envelope that the broker rejects as invalid or too large) is recorded, in its own short transaction that first locks the row (`SELECT ... FOR UPDATE`, which the claim's rollback has released) and re-checks `published_at IS NULL AND failed_at IS NULL`, because a second relay can hit the same error on the same row. Only when the check still holds: `attempts` is incremented and `last_error` set; a permanent error (a stored envelope that the broker rejects as invalid or too large) or `attempts` reaching `OUTBOX_RELAY_MAX_ATTEMPTS` also sets `failed_at`, and only that guarded transition, once committed, increments the counter `outbox_unpublishable_events_total` and writes one ERROR log line with the event id and the aggregate id; when the check fails (another relay parked or resolved the row first) nothing is written, counted or logged, so `failed_at` is written once and the counter is incremented once per parked row; a parked row is never retried. A parked row keeps `published_at IS NULL`, so it keeps blocking every later row of its aggregate (ordering is never broken silently) while other aggregates continue. The gauge `outbox_unpublishable_events` (rows with `failed_at IS NOT NULL AND published_at IS NULL`, so a skipped row, which keeps `failed_at` as audit, no longer counts) is the alert source: the alert rule is requested from bootstrap with the recording rules (section 14) and fires while it is above zero. Runbook (`docs/operations.md`): the operator reads `last_error`, fixes the cause, then either republishes (`UPDATE outbox SET failed_at = NULL, attempts = 0 WHERE id = $1`, after which the relay claims the row again) or records an audited skip (`UPDATE outbox SET published_at = now(), resolution = 'skipped by <operator>: <reason>' WHERE id = $1`, which releases the later rows, leaves the reason on the row, keeps `failed_at` as audit and takes the row out of the gauge, so the alert clears; because the skip sets `published_at`, only `resolution` distinguishes a skipped row from a published one, so any future pruning of the outbox must keep or export rows with a `resolution` first); no other edit of the table is documented. A crash therefore re-publishes the one row in flight and never an acknowledged row of the same batch. `PgOutbox::append` is gated by `OUTBOX_ENABLED` (default `false`), which the example repository reads; `OUTBOX_RELAY_ENABLED` controls only the relay task, so pausing the relay never stops appends and no event committed during a pause is lost. The gauge `outbox_pending_events` reports the unpublished count; it is registered and refreshed whenever `OUTBOX_ENABLED=true` or `OUTBOX_RELAY_ENABLED=true` (a relay can park rows even when the writer is off), by a count query on the partial index every `OUTBOX_RELAY_INTERVAL` from a small task of its own, so a paused relay still shows its backlog. Migration pairs are new files (never edit an applied migration); `.sqlx/` is regenerated in the same story.

Health: `BrokerProbe` reads the broker-state holder (timestamp of the last acknowledged publish, consumed batch or metadata refresh, plus the last error) and answers within the window or fails. It never opens a connection (AD-8). A background metadata refresh keeps the holder fresh when the process is idle.

Local and test: a single-node Kafka (Apache image pinned by digest, KRaft, plaintext listener) in `docker-compose.yml`; tests use it through `scripts/with-env.sh`; a TLS and SCRAM test uses a second listener configured in the same container or a test-only override file.

## 7. Observability design

`GET /metrics` is served by a handler in `service/src/http/metrics.rs` from a `prometheus_client` registry created in the composition root and shared through `AppState`. It is registered outside the OpenAPI document (like `/ping`).

| Metric | Type | Labels | Notes |
| --- | --- | --- | --- |
| `http_server_request_duration_seconds` | histogram | `http_request_method`, `http_route`, `http_response_status_code` | buckets 5 ms to 10 s; not recorded for `/ping`, `/metrics`, `/api/health`; unmatched paths use `http_route="unmatched"` |
| `http_server_active_requests` | gauge | `http_request_method` | incremented on request, decremented on response or drop |
| `service_build_info` | gauge (1) | `version`, `revision` | from build arguments through environment at start |
| `integration_events_published_total`, `integration_events_failed_total` | counter | `topic` | present when Kafka is configured |
| `outbox_pending_events` | gauge | none | present when `OUTBOX_ENABLED=true` or `OUTBOX_RELAY_ENABLED=true` |
| `outbox_unpublishable_events` | gauge | none | rows with `failed_at IS NOT NULL AND published_at IS NULL` (parked and not yet resolved; a skipped row keeps `failed_at` but has `published_at`); present when `OUTBOX_ENABLED=true` or `OUTBOX_RELAY_ENABLED=true`; alert source |
| `outbox_unpublishable_events_total` | counter | none | incremented once when a row is parked (the guarded transition); same presence rule |

Cross-repo contract: S9.2 of bootstrap defines the recording rules `service:http_error_ratio:rate5m` and `service:http_server_request_duration_seconds:p95_5m` over these names and labels. If the rules need other labels, the change is made here in one story, not by relabelling in the cluster.

Trace context: `trace_context` middleware runs outermost after request-id sanitising. It parses `traceparent` (version `00`, 32 lower-case hex trace id not all zero, 16 hex span id not all zero, 2 hex flags); an invalid or missing header yields a new trace id (uuid v4 bytes) and a new span id. The values go into the `http.request` span as `trace_id` and `span_id`, so every line of the request carries them through the existing flattened span list. The response sets no new header. Outbound Kafka records get `traceparent` with the current trace id and a fresh span id; for records the outbox relay publishes it is the value captured at append, which the relay forwards unchanged. OpenTelemetry export is deferred by the strategy (traces are not collected).

## 8. Chart design

`Chart.yaml`: `apiVersion: v2`, `name: service` (neutral and template-owned; the service name is the value `service.name` of `values.yaml`, whose exact key Story 12.4 takes from the library chart; the publish workflow sets the published chart name to the repository name), `type: application`, dependency `vilna-service` from `oci://ghcr.io/vilnacrm-org/charts` at an exact version, `Chart.lock` pins the version; `deploy/chart/vilna-service.digest` holds the digest of the OCI artifact (as `helm pull` reports it), because the digest in `Chart.lock` is computed from the dependency metadata and cannot detect a replaced artifact at the same version; `validate-chart` pulls the version and compares the two digests. `templates/service.yaml` is `{{ include "vilna-service.all" . }}`. The thin-chart check allows that file and files named `extra-*.yaml`, each limited to the resource kinds listed in `scripts/check-thin-chart.sh` (the allow-list is data, in the script header, and is itself covered by a test).

Values contract (what `values.schema.json` types): `image.repository` (`ghcr.io/vilnacrm-org/<service>`), `image.digest` (from `release.yaml`), `service.port: 8081`, `env.*` (every deployable variable of section 5 plus `APP_ENV`, `APP_HOST`, `APP_PORT`, `LOG_LEVEL`, `DATABASE_*`, `HEALTH_PROBE_TIMEOUT`, `HTTP_*`, `SHUTDOWN_GRACE_PERIOD`), `secretRefs.*` (names of SealedSecret-backed Secrets for `DATABASE_URL` and `KAFKA_SASL_PASSWORD`; the value is never in values), `kafka.caConfigMap` (the `kafka-ca` public certificate that kubernetes-replicator copies as a ConfigMap, mounted at the path `KAFKA_TLS_CA_FILE` names), `probes.startup|liveness.path: /ping`, `probes.readiness.path: /api/health`, `lifecycle.preStop.sleepSeconds`, `terminationGracePeriodSeconds`, `replicas`, `autoscaling.{min,max}`, `kafka.topics|users|acls`, `serviceMonitor.{enabled,port,path}`, `migrations.preSync.command: [migrate]`, `workers.consume[]` (name, topic, group).

Environment layering: `values.yaml` holds defaults safe for every environment; `values-local.yaml` (1 replica, plaintext Kafka, dev-secret labelled Secrets, `*.localhost` hosts), `values-test.yaml` (1 replica, test hosts, test database name) and `values-prod.yaml` (2 replicas, HPA bounds inside the fixed nodes, prod hosts). Chart rule from the strategy: the whole deploy configuration travels in the signed OCI chart; Argo CD never reads these files from git.

Invariants proven by helm-unittest: the three probe paths; `terminationGracePeriodSeconds > preStop.sleepSeconds + SHUTDOWN_GRACE_PERIOD`; canary `maxUnavailable: 0` comes from the library and is asserted; the migration Job is a PreSync hook running `migrate`; topic names start with the service prefix; no `latest` tag; no resource lacks requests; the ServiceMonitor targets `/metrics`.

`release.yaml` (placeholder): `image: {digest: null}`, `chart: {version: null, digest: null}`, `source-sha: null` (the key names of strategy section 4.2, read by the ApplicationSet git files generator; the exact shape is taken from `service-publish.yml` when Story 12.4 starts). Its writer is the org GitHub App through the release PR that `service-publish.yml` opens; `ci.yml` (through the required `service-ci.yml`) fails any other author.

## 9. Workflows and supply chain

| Workflow | Trigger | Content |
| --- | --- | --- |
| `ci.yml` | pull request | one job calling `service-ci.yml` (chart lint, render, kubeconform, policy fixtures, contract lint, release-PR rule); `concurrency` declared |
| `publish.yml` | push to `main`, `paths-ignore: deploy/chart/release.yaml` | one job named `release` calling `service-publish.yml@refs/heads/main` with `permissions` for packages, id-token, attestations, contents and pull-requests |
| `promote.yml` | schedule and status event | one job calling `service-promote.yml`, passing the per-repository soak value (default 2 h, never below 1 h, FR-46) as its only input |
| `multi-arch.yml` | pull request touching `Dockerfile`, manifests, `deploy/`, `scripts/smoke-image.sh` | matrix `ubuntu-24.04` and `ubuntu-24.04-arm`: `make check-base-images`, `make build-prod-image`, `make smoke-image`; `timeout-minutes` at most 45 (rule (a)) |

The existing gate workflows keep running the gates of `make ci-list`; the new gates (`check-no-aws`, `validate-chart`, `check-base-images`, `smoke-image`) are added to `CI_GATES` and to the job lists of the PR workflows. `smoke-image` must be a gate (delivery stage, after `build-prod-image`) because rule (d) refuses a workflow that runs a target outside the gate set and the CI-only list, and that list is hard-coded in the protected script. Every job of a new pull-request workflow is listed in `docs/repository-settings.md` (rule (d), required checks), and a new Bats file carries a group tag of the `bats-group` matrix.

The template must never publish or promote, but no workflow may name the repository (rule (e) of `scripts/check-invariants.sh` allows the name only in the template-sync workflows). The guard of the caller jobs is therefore `if: ${{ !github.event.repository.is_template }}` for `push` and `pull_request`, and a repository variable (`vars.DEPLOY_ENABLED == 'true'`, unset in the template) for `schedule` and `status`, whose payloads carry no repository object; the exact form is confirmed in Stories 6.2 and 12.5.

Rule (a) of `scripts/check-invariants.sh` conflicts with the reusable-workflow callers in three ways (rolling ref, no job timeout on a `uses:` job, write permissions only in jobs named `release` or `sync`); the job in `publish.yml` is named `release` to fit the third, and the other two are part of the 12.0 request (AD-13).

## 10. Template sync

`.templatesyncignore` is itself listed in `.templatesyncignore`, so the template's copy reaches a new service only when the service is created and never reaches an existing one by sync. The template's copy gains (for new services, and as the reference list for existing ones, which add the same lines to their own copy before their first sync that carries `deploy/`): `deploy/chart/values.yaml`, `deploy/chart/values-*.yaml`, `deploy/chart/release.yaml`, `deploy/chart/sealed/`, `deploy/routes/`, `deploy/flags/`. Template-owned and synced: `deploy/chart/Chart.yaml`, `Chart.lock` and `vilna-service.digest` (they depend only on the shared `vilna-service` version, so a version bump arrives in one sync pull request and `validate-chart` keeps passing; the chart name in `Chart.yaml` is the neutral `service`, so a sync never overwrites a service-specific value), `templates/`, `tests/`, `values.schema.json`, `deploy/Tiltfile`, the new workflows. Because the ignored paths are never synced, an existing service also needs a one-time provisioning step in the same pull request: after adding the ignore lines it creates the service-owned files (`values.yaml`, the environment values files, `sealed/`, `routes/`, `flags/`) from the reference copies in a checkout of the template at the synced commit without overwriting any file it already has (`cp -n`), documented in `docs/new-service.md`. `release.yaml` is the exception: the release-file rule rejects a human-authored pull request that changes it, so it is not part of that pull request and no one asks the App for a special pull request. The first `service-publish.yml` run of the service opens its normal release pull request, which creates `deploy/chart/release.yaml`; that pull request is authored by the org GitHub App and changes only that file, so the rule already admits it, and from then on the rule applies without exception. Until that pull request merges, a missing `release.yaml` counts as the null placeholder of section 8 for `validate-chart` and for `values.schema.json`, so a provisioned service passes its gates without the file. The sandbox test (Story 12.6) uses a throw-away repository generated from the template, applies a template change and a local `values-test.yaml` edit, runs the sync action in a branch, and checks the two outcomes with a script that is kept in the story's evidence, not in the template.

## 11. Protected configuration impact

| File | Change | Why | Story |
| --- | --- | --- | --- |
| `architecture.toml` | allow-lists as in section 4 | AWS out; krafka, serde, serde_json, tokio (infrastructure), serde_json (application), jsonschema in | 12.0 (additions), 12.1 (removals) |
| `deny.toml` | ban `aws-config`, `aws-sdk-*`, `aws-smithy-*`; licence entries for new crates if the policy lacks them | RST-FR-7 | 12.0 (licence entries), 12.1 (AWS bans) |
| `make/tool-versions.mk` | tool images with tag and digest for helm, helm-unittest, kubeconform; `AWS_CLI_IMAGE` kept for the EC2 runner | RST-FR-37 | 12.0 |
| `.yamllint.yml`, `.prettierignore` | ignore `deploy/chart/templates/**` | Go-template YAML, FR-43 | 12.0 |
| `scripts/check-invariants.sh` | accept the bootstrap reusable-workflow ref `@refs/heads/main` for `uses:` of `VilnaCRM-Org/bootstrap-infrastructure/.github/workflows/*`; accept a job with `uses:` and no `timeout-minutes`; accept the write scopes `service-promote.yml` declares for the promote job of a workflow no pull request starts, unless that job can be named `sync` | org decision, strategy 3.10 | 12.0 |
| `tests/CLI/bats/*` (files on the base ref) | remove LocalStack expectations; add rows for the new targets and gate set to existing files; a new Bats file is not protected (only files that exist on the base ref are) | RST-FR-8 | 12.1, with the label of 12.0 |
| `.hadolint.yaml` | none expected; confirmed by `make lint-docker` after Story 6.1 | build args and labels | 6.1 |
| `.claude/settings.json` | none planned | protected; no story needs it | none |
| `AGENTS.md`, `.claude/skills/**` (not protected) | documentation of the new layout, the verification block regenerated from `make ci-list`, the SQS lines of `.claude/skills/testing-workflow/SKILL.md` | guidance; steering files, maintainer-reviewed | 12.1, 12.4, 12.5 |

## 12. Decisions

- **AD-1 SQS and LocalStack leave the service entirely.** Follows notification-service ADR 0023. The EC2 load-test runner stays and its dry run uses an AWS CLI stub. Rejected: keeping SQS behind a feature flag (dead code, an AWS dependency in every build).
- **AD-2 The AWS-free gate matches dependency names, not substrings.** `aws-lc-rs` and `aws-lc-sys` are TLS crates used by sqlx and krafka and stay. The gate reads `cargo metadata` names and greps tracked files against an allow-list of paths. Rejected: `grep aws` (false positives).
- **AD-3 krafka behind a port in shared-infrastructure.** Same decision as notification-service ADR 0016. Domain gets types only.
- **AD-4 Kafka is optional at run time.** Unset `KAFKA_BOOTSTRAP_SERVERS` keeps the in-process bus. Rejected: a required variable (a service that publishes nothing would need a broker to start).
- **AD-5 One envelope, vendored schema.** Source of truth is bootstrap `contracts/event-envelope/`; the template holds a copy with the source commit and a conformance test; an update is a documented step.
- **AD-6 Outbox as an opt-in seam.** Table and port ship; the relay runs only on request. Rejected: mandatory outbox (cost for services without stateful consumers).
- **AD-7 At-least-once with retry and DLQ topics; no inbox in the template.** Duplicates are identified by `id`; idempotency storage is the service's.
- **AD-8 The broker probe makes no network call.** It reads a state holder. Rejected: a metadata request per readiness probe (the measured failure mode of notification-service ADR 0023).
- **AD-9 `/metrics` on the application port with `prometheus-client`; operational routes excluded from the histogram.** Probes would otherwise supply the minimum traffic and dilute the error ratio.
- **AD-10 Trace context without an OpenTelemetry SDK.** Parse, generate, log and forward only; traces are deferred platform-wide.
- **AD-11 The chart is thin; configuration lives in values.** Template files other than the include and named extras fail the check.
- **AD-12 `validate-chart` runs in pinned containers and is a gate.** It is listed in `make ci-list`; the admission fixtures stay in bootstrap's `service-ci.yml`.
- **AD-13 Callers use `@refs/heads/main`.** Required by the SAN rule of strategy 3.10; the invariants script is extended once, by a maintainer. Fallback if refused: pin by SHA and change the SAN regex in bootstrap in one PR.
- **AD-14 `release.yaml` ownership is a required-check property, not CODEOWNERS.** Strategy 4.3; the template only ships the placeholder and the workflow that calls the check.
- **AD-15 Native arm64 builds on arm64 runners.** No QEMU. A manifest check of every `FROM` runs before the build.
- **AD-16 Sync ignore list is the contract.** Template owns structure; service owns values.
- **AD-17 The flags port defaults to off.** The adapter waits for E28.
- **AD-18 PostgreSQL 19 and a direct connection.** The Pooler in transaction mode serves PHP services; Rust services use session mode. Local, CI and test stay on 19 (FR-17, ADR-22); the 18 fallback of ADR-22 is a prod-only gate and is never a template default.
- **AD-19 One maintainer request for all protected changes.** Story 12.0; later stories assume it is applied.
- **AD-20 The Tilt fragment builds the `prod` target.** Live-update of a Rust binary is not worth a second image; cargo-chef caches dependencies.
- **AD-21 The chart name is neutral and the publish workflow renames it.** `Chart.yaml` holds `name: service` so that a sync never overwrites a service-specific value, and `service-publish.yml` pushes the chart under the repository name. Fallback if bootstrap cannot take the rename on: `Chart.yaml` becomes service-owned (back in `.templatesyncignore`) and a library bump arrives through a documented `make chart-lock` step that rewrites `Chart.yaml`, `Chart.lock` and `vilna-service.digest`. Taking the fallback also requires revising AD-16, the section 10 sync list, T12.6.1 and the Story 12.6 bump criterion. Rejected: a service-specific name in a synced file (overwritten by every sync).

## 13. Test strategy per layer

| Layer | Tests |
| --- | --- |
| Domain | unit tests of `IntegrationEvent` (UUID v7 id, size, key), the ports' fakes in `tests/support` |
| Application | unit tests of the mapping, of the `FeatureFlags` default-off rule and of `InMemoryFeatureFlags` |
| Infrastructure | integration tests against PostgreSQL (outbox transaction, relay crash) and against a Kafka container (publish, key, consume, retry, DLQ, TLS and SCRAM); conformance test against the schema and the notification-service samples |
| Composition root | unit tests for configuration rules, `/metrics` format and exclusions, trace-context parsing; integration tests that start the binary with no AWS variable |
| End to end | cucumber scenarios: a request produces a metric sample and a `trace_id`; the example create publishes one record |
| Delivery | Bats tests for the new targets; helm-unittest; render checks; sandbox sync; `multi-arch.yml` on a PR |

Coverage stays at 100 percent of lines and functions; mutation testing runs on the changed code; no `#[mutants::skip]` or coverage exclusion is planned.

## 14. Cross-repository contracts and their owners

| Contract | Owner | What this repository needs | Verified when |
| --- | --- | --- | --- |
| Library chart `vilna-service` published, signed, digest known | bootstrap S7.1 to S7.11 | version for `Chart.lock`, artifact digest for `vilna-service.digest`; value names, including the key the library uses for the service name; objects are named from that value (or the release name), never from `.Chart.Name` | before Story 12.4 starts |
| `service-publish.yml` packages and pushes the chart under the repository name (it overrides the neutral `name: service` at package time) | bootstrap S6.1 | the push target name | Story 12.5 |
| Required `service-ci.yml`: inputs, jobs, release-PR rule | bootstrap S8.3 | input names (assumed: none beyond the repository), the check list | Story 12.5 |
| Reusable `service-publish.yml` and `service-promote.yml`: inputs and permissions | bootstrap S6.1 to S6.3, S8 | call signatures, required permissions of the caller; the release PR of `service-publish.yml` creates `deploy/chart/release.yaml` when the file is absent (an App-authored PR that changes only that file) | Stories 6.2, 12.5, 12.6 |
| Per-architecture smoke command | bootstrap S24.2 | agreed command: `make smoke-image IMAGE=<ref>` | Story 6.1 |
| Envelope schema and samples | bootstrap S5.2; notification-service#22 | schema version, sample files | Story 12.2 |
| Recording rule labels | bootstrap S9.2 | label names of section 7 | Story 12.3 |
| Alert rule on `outbox_unpublishable_events` above zero | bootstrap, with S9.2 | the rule, requested from the owner; until it exists the runbook and the gauge are the control | Story 12.8 |
| Gateway route-set format | api-gateway-service S16.7 and ADR | JSON schema | Story 12.4 |
| flags-lint schema | bootstrap S9.6 | file header and rules | Story 12.4 |
| Rust OpenFeature provider | crm S28.3 (E28) | provider choice | Story 12.9 (port only until then) |
| Sync ignore rules and the sandbox | bootstrap S7.13 | sandbox repository | Story 12.6 |

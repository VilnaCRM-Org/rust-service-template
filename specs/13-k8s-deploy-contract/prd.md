# PRD: the Kubernetes deploy contract of rust-service-template

Issue VilnaCRM-Org/rust-service-template#13 (E12), with the template slices of E6 (publish workflow) and E24 (arm64). Requirement ids carry the prefix `RST-` and each refines an org requirement of `specs/issue-307-k8s-native-platform/prd.md` in VilnaCRM-Org/bootstrap-infrastructure#311 (FR-1 to FR-80, NFR-1 to NFR-32). Targets are named by what they do in prose and by their real names in the stories; the quality bars (100 percent lines and functions, mutation score, complexity, layer boundaries) are repository values that no requirement here relaxes.

## Executive Summary

rust-service-template becomes the carrier of the platform's reference service layout for Rust. A service generated from it (or receiving it by template-sync) runs on Kubernetes with no AWS dependency, speaks the company Kafka envelope through krafka behind a port, exposes Prometheus `/metrics` and trace-id logs, ships a thin Helm chart on the `vilna-service` library, a Tilt fragment, route and flag files and a `release.yaml` placeholder, and builds and publishes multi-arch images through the bootstrap reusable workflows.

Three epics carry the work, all inheriting org story ids: Epic 6 (the template slice of the supply-chain epic: image contract and `publish.yml`), Epic 12 (the deploy contract: SQS removal, Kafka, metrics, chart, workflows, sync test, plus the repository-level additions the issue checklist names) and Epic 24 (the template slice of the arm64 epic). The planning pass produced 45 functional and 16 non-functional requirements and 14 stories (about 15 planned engineer-days in the org plan for the six org stories of E12, plus the splits and additions described in `epics.md`).

## Functional Requirements

### Image and publish path (Epic 6)

| ID | Requirement | Refines | Verified by |
| --- | --- | --- | --- |
| RST-FR-1 | The production image shall accept the build arguments `SOURCE_REPOSITORY`, `SOURCE_REVISION` and `VERSION` and shall carry the labels `org.opencontainers.image.source`, `.revision`, `.version` and `.licenses`; the `Dockerfile` shall contain no instruction that depends on the build architecture. | FR-35, FR-39 | image-contract test |
| RST-FR-2 | A Make target `smoke-image` shall start a given image read-only, as a non-root user, with the capabilities dropped, and shall succeed only when `/ping` answers `pong`, `/api/health` answers 204 against a throw-away database, and `/metrics` answers 200; it shall print the architecture of the image it ran. | FR-39, NFR-25, NFR-14 | Bats test; `make smoke-image` |
| RST-FR-3 | `publish.yml` shall run on a push to `main` that changes anything other than `deploy/chart/release.yaml`, shall call `VilnaCRM-Org/bootstrap-infrastructure/.github/workflows/service-publish.yml@refs/heads/main`, and shall grant the called workflow only the permissions it declares. | FR-35, FR-45, FR-63 | workflow lint; test repository run |
| RST-FR-4 | The `prod` stage shall stay non-root (uid 65532), based on the distroless `nonroot` image pinned by digest, with no shell, and a test shall fail when a stage `FROM` is not pinned by digest or when the user is root. | NFR-14, FR-40 | image-contract test |

### AWS removal (S12.1)

| ID | Requirement | Refines | Verified by |
| --- | --- | --- | --- |
| RST-FR-5 | The crates `aws-config`, `aws-sdk-sqs` and `aws-smithy-mocks`, the SQS client factory, the SQS probe, the six SQS and AWS configuration variables and every rule that tied them together shall be removed. | FR-63 | build; unit tests |
| RST-FR-6 | `service serve`, `check-config` and `healthcheck` shall start and pass with only the database variables set; `AWS_REGION` shall not be read or mentioned in the help output. | FR-63 | integration tests |
| RST-FR-7 | A Make target `check-no-aws` shall fail when a dependency named `aws-config`, `aws-sdk-*` or `aws-smithy-*` appears in `Cargo.lock`, or when `SQS`, `LocalStack` or `AWS_REGION` appears in a tracked file outside the allow-listed EC2 load-test runner (its scripts and the documents that describe it) and the records of this bundle, and shall still fail on `AWS_REGION` in service configuration; `deny.toml` shall ban the same crates; `aws-lc-rs` and `aws-lc-sys` shall stay allowed. | FR-63, FR-40 | gate run with a negative fixture |
| RST-FR-8 | The compose files, `.env`, `.env.test`, the `Makefile`, the dev container and the Dependabot configuration shall no longer start, port-forward or update LocalStack; the EC2 load-test dry run shall use an AWS CLI stub. | FR-63, FR-55 | `make bats`; `make start` |

### Kafka (S12.2, issue #7)

| ID | Requirement | Refines | Verified by |
| --- | --- | --- | --- |
| RST-FR-9 | Kafka shall be configured by `KAFKA_BOOTSTRAP_SERVERS` (optional, 1 to 16 `host:port`), `KAFKA_SECURITY_PROTOCOL`, `KAFKA_SASL_MECHANISM`, `KAFKA_SASL_USERNAME`, `KAFKA_SASL_PASSWORD`, `KAFKA_TLS_CA_FILE`, `KAFKA_CLIENT_ID`, `KAFKA_EVENTS_TOPIC`, `KAFKA_REQUEST_TIMEOUT` and `KAFKA_CONNECT_TIMEOUT`, with the names and the validation rules of notification-service; a configuration problem shall name the variable and never print a secret. | FR-32 | config unit tests |
| RST-FR-10 | A port `IntegrationEventPublisher` and a value `IntegrationEvent` shall live in `shared-domain` with no framework dependency; the Kafka adapter shall live in `shared-infrastructure`; krafka shall be pinned exactly and used only there. | FR-32, FR-63 | `make architecture` |
| RST-FR-11 | A published record shall carry the envelope `{id, type, occurredAt, data}` with a UUID v7 `id`, an RFC 3339 UTC `occurredAt`, the record key set to the aggregate id, the optional `audience`, a `traceparent` header when a trace context exists, and shall be refused before sending when larger than 64 KiB. | FR-32 | integration test; schema validation |
| RST-FR-12 | When `KAFKA_BOOTSTRAP_SERVERS` is set, the example context's domain event shall be published through the port to the topic named by `KAFKA_EVENTS_TOPIC` (default `example.events.v1`, form `<producer-context>.<stream>.v<major>`); when it is unset the service shall use only the in-process bus. | FR-32 | integration test |
| RST-FR-13 | The `message_broker` health probe shall exist only when Kafka is configured, shall perform no network call, and shall report the broker as failing when no delivery or metadata refresh succeeded within a configurable window; the identifier `message_broker` and the OpenAPI document shall not change. | FR-43 | unit tests; contract snapshot diff |
| RST-FR-14 | The client shall support SASL SCRAM-SHA-512 over TLS with a server certificate verified against the CA file named by `KAFKA_TLS_CA_FILE` (cert-manager CA `kafka-ca`). | FR-32 | spike record; integration test against a TLS broker |
| RST-FR-15 | The `service` binary shall have a `consume` command that reads one topic and its `<topic>.retry` topic with one consumer group, runs the registered handlers and shuts down on SIGTERM within the grace period; the chart shall run it as a worker Deployment with one consumer per pod. | FR-32, FR-41 | integration test; chart test |
| RST-FR-16 | A message whose handler fails shall be re-published to `<topic>.retry`, read again by the same consumer, handled again up to a configured attempt count and then moved to `<topic>.dlq` with the original key, the error class (never the payload secrets), the attempt count and the source topic, partition and offset as headers; the consumer shall continue with the next message. | FR-32 | integration test with a poison message |
| RST-FR-17 | An opt-in transactional outbox shall exist: a migration creating an `outbox` table, a port `OutboxWriter` in `shared-domain`, a PostgreSQL implementation that writes within the caller's transaction and is used only when `OUTBOX_ENABLED=true` (default `false`, independent of the relay switch; when it is `true` the events it appends are published by the relay only, never also by direct dispatch), a check in that implementation that encodes the envelope exactly as the publisher will (the same function, including `audience` and `traceparent`), stores the encoded body bytes unchanged for the relay to publish, and returns a typed error for more than 64 KiB before the caller's transaction commits, so the aggregate change and the outbox row roll back together and an unpublishable event is never stored, and a test in the example context that the aggregate row and the outbox row commit or roll back together. | FR-32 | integration test; `make sqlx-prepare` |
| RST-FR-18 | The outbox relay shall run as a task started only with `OUTBOX_RELAY_ENABLED=true`, claim rows in append order (`seq`) with `FOR UPDATE SKIP LOCKED` and only a row with no unpublished row of the same aggregate with a lower `seq`, publish in order per aggregate (the append serialises writers of one aggregate until commit with transaction-scoped advisory locks taken in a fixed order, so a later append never commits before an earlier one), mark a row published only after the broker acknowledged it, commit each mark before the next row is claimed, and after a crash between publish and mark re-publish at most that row (at-least-once, duplicates identifiable by `id`); a row that still cannot be published (a permanent broker rejection of the stored envelope as invalid or too large, or `OUTBOX_RELAY_MAX_ATTEMPTS` failed attempts attributable to the row; a broker-level outage never counts toward parking) shall get `last_error` and `failed_at`, never be retried again, increment `outbox_unpublishable_events_total`, keep blocking later rows of its aggregate (ordering is never broken silently) until an operator resolves it by the documented runbook step (republish after the fix, or an audited skip), and leave other aggregates unaffected. | FR-32 | integration test with a forced crash and a forced rejection |
| RST-FR-19 | A conformance test shall validate the vendored notification-service sample envelopes and every envelope the adapter produces against the vendored JSON schema in `contracts/event-envelope/`, and shall fail on a breaking schema change. | FR-32 | unit test |
| RST-FR-20 | The development, test and load-test compose stacks shall provide a pinned single-node Kafka broker that the integration and end-to-end tests use. | FR-32, FR-55 | `make integration-tests` |

### Observability (S12.3)

| ID | Requirement | Refines | Verified by |
| --- | --- | --- | --- |
| RST-FR-21 | `GET /metrics` shall answer 200 in the OpenMetrics or Prometheus text format with the matching `Content-Type`, on the application port, in every `APP_ENV`, and shall appear in neither the OpenAPI nor the GraphQL snapshot. | FR-50, NFR-26 | unit and end-to-end tests; contract snapshots unchanged |
| RST-FR-22 | The histogram `http_server_request_duration_seconds` (seconds, labels `http_request_method`, `http_route`, `http_response_status_code`) and the gauge `http_server_active_requests` shall be recorded for every application route; the routes `/ping`, `/metrics` and `/api/health` shall not be recorded; an unmatched path shall use the label value `unmatched`. | FR-48, FR-50 | unit tests |
| RST-FR-23 | The metric `service_build_info` shall carry the version and revision, and the counters `integration_events_published_total` and `integration_events_failed_total` and the gauge `outbox_pending_events` shall exist (for the three outbox metrics `outbox_pending_events`, `outbox_unpublishable_events` and `outbox_unpublishable_events_total`, whenever `OUTBOX_ENABLED=true` or `OUTBOX_RELAY_ENABLED=true`, even with the relay paused) when their features are configured. | FR-50 | unit tests |
| RST-FR-24 | Every log line written inside a request shall carry `trace_id`; the value shall be taken from a valid W3C `traceparent` header or generated when absent or invalid; `span_id` shall be recorded; an outbound Kafka record shall carry `traceparent`. | FR-50 | unit and end-to-end tests |
| RST-FR-25 | A test shall enumerate every route of the router and fail when a handler's access-log line has no `trace_id`. | FR-50 | unit test |

### Deploy layout (S12.4, S12.5)

| ID | Requirement | Refines | Verified by |
| --- | --- | --- | --- |
| RST-FR-26 | `deploy/chart/Chart.yaml` shall carry the neutral chart name `service` (the service name is a value in `values.yaml`) and depend on `vilna-service` by OCI reference with the exact version pinned in `Chart.lock` and the digest of the OCI artifact recorded in `deploy/chart/vilna-service.digest` (the `Chart.lock` digest covers the dependency metadata, not the artifact), and `make validate-chart` shall fail when the artifact the registry serves for that version has another digest; `deploy/chart/templates/` shall hold only `{{ include "vilna-service.all" . }}` and named extras. | FR-41, NFR-28 | `make validate-chart` |
| RST-FR-27 | `values.yaml` shall map every deployable variable of `docs/environment.md` to a chart value; `values.schema.json` shall make the render fail for a missing required value or a wrong type, and shall forbid a secret value in a non-sealed file. | FR-45, NFR-28 | helm-unittest; schema negative tests |
| RST-FR-28 | `values-local.yaml`, `values-test.yaml` and `values-prod.yaml` shall set replicas (1, 1, 2), HPA bounds inside the fixed nodes, hosts, database names and Kafka client id per environment. | FR-43 | render check |
| RST-FR-29 | The values shall configure the startup and liveness probes on `/ping`, the readiness probe on `/api/health`, `preStop` sleep, a `terminationGracePeriodSeconds` strictly greater than `preStop` plus `SHUTDOWN_GRACE_PERIOD`, a PreSync Job that runs `service migrate`, and a worker Deployment for `service consume` (the worker part lands with the command, Story 12.7). | FR-43, FR-41 | helm-unittest invariants |
| RST-FR-30 | The values shall declare the Kafka topics (`<topic>`, `<topic>.retry`, `<topic>.dlq`), the SCRAM user and the ACLs for the `kafka-provision` Job, each name starting with the service prefix. | FR-32, FR-41 | helm-unittest; prefix check |
| RST-FR-31 | The values shall enable the ServiceMonitor for port `http` and path `/metrics`. | FR-50, NFR-26 | helm-unittest |
| RST-FR-32 | `deploy/chart/sealed/{test,prod}/` shall contain a README and no secret; `make secrets-scan` shall pass; a plain Secret manifest in the chart shall fail the chart check. | NFR-17 | gate run |
| RST-FR-33 | `deploy/chart/release.yaml` shall exist as a placeholder with the keys image digest, chart version and digest, and source SHA, all null; a pull request that changes it shall fail unless its author is the org GitHub App bot and it changes only that file; in an existing service that lacks it, the first release pull request of `service-publish.yml` (authored by the App, changing only that file) creates it, and until it merges a missing file counts as the null placeholder for `validate-chart` and the values schema; after that the rule applies without exception. | FR-45 | workflow fixture |
| RST-FR-34 | `deploy/routes/<service>.json` shall list the example API routes (not `/metrics`, `/ping`, `/api/docs`) in the format of the gateway route set, N and N-1 compatible. | FR-49 | contract lint in `service-ci.yml` |
| RST-FR-35 | `deploy/flags/test.yaml` and `deploy/flags/prod.yaml` shall exist with no flag and shall pass `flags-lint` (schema, default variation off). | FR-52 | `flags-lint` |
| RST-FR-36 | `deploy/Tiltfile` shall build the `prod` target, deploy the chart with `values-local.yaml`, forward the application port, and report the image and architecture when an image lacks the host architecture instead of falling back to emulation silently. | FR-55, NFR-25 | Tilt CI run in bootstrap |
| RST-FR-37 | A Make target `validate-chart` shall run helm lint, `helm template` for test and prod, kubeconform, helm-unittest and a thin-chart check (fail when a template other than the allowed ones contains a resource or a `range`/`if` block beyond the allow-list) in pinned containers, and shall be a gate of `make ci`. | NFR-28, FR-41 | gate run with a negative fixture |
| RST-FR-38 | `ci.yml` shall call `service-ci.yml` on every pull request; `promote.yml` shall call `service-promote.yml` on schedule and on the status event; neither shall carry logic of its own. | FR-63, FR-46 | template CI; `service-ci.yml` on a generated repository |

### Sync, flags, database, guidance (S12.6 and issue checklist)

| ID | Requirement | Refines | Verified by |
| --- | --- | --- | --- |
| RST-FR-39 | `.templatesyncignore` shall list `deploy/chart/values-*.yaml`, `deploy/chart/release.yaml`, `deploy/chart/sealed/`, `deploy/routes/` and `deploy/flags/`, so that these service-owned files are never overwritten; because `.templatesyncignore` is itself never synced, `docs/new-service.md` and the template-sync guides shall state the lines an existing service adds to its own copy before its first sync that carries `deploy/`; a sandbox sync shall deliver a template change to the other chart files and keep local values. | FR-63, NFR-28 | sandbox sync |
| RST-FR-40 | A port `FeatureFlags` in `shared-application` shall return a boolean, defaulting to off on any error, with a public in-memory implementation in the same crate for tests (the test-support layer may depend on domain crates only); the OFREP adapter shall wait for the E28 record. | FR-52 | unit tests |
| RST-FR-41 | The compose, `.env`, CI and documentation default of `DB_VERSION` shall be 19 and shall not fall back to 18 (the 18 fallback of org ADR-22 is a prod-only gate); the production connection shall be direct (session mode) to the instance, with no PgBouncer-specific code or setting. | FR-17, FR-14 | `make integration-tests` on 19 |
| RST-FR-42 | `docs/`, `.claude/skills/` (through the documentation-sync and architecture-model-sync procedures), `workspace.dsl` and `AGENTS.md` shall describe the new layout, the new variables and the new gates in the same change that introduces them. | NFR-28 | `make docs-check`; `make validate-architecture-model` |
| RST-FR-43 | The base images of every `FROM` shall be manifest lists that contain linux/amd64 and linux/arm64; a Make target `check-base-images` shall fail naming the image otherwise. | FR-39, NFR-25 | gate run with a negative fixture |
| RST-FR-44 | A pull-request job shall build the `prod` target and run `smoke-image` natively on linux/amd64 and linux/arm64 and shall fail before any push when either fails. | FR-63, NFR-25 | template CI run |
| RST-FR-45 | Every change to a protected file shall be collected in one maintainer request (Story 12.0), applied under the label `approved-config-change`, and no story shall edit a protected file without it. | NFR-17 | `make validate-configuration` |

## Non-Functional Requirements

| ID | Requirement | Refines | Verified by |
| --- | --- | --- | --- |
| RST-NFR-1 | Unit and integration coverage shall stay at 100 percent lines and functions for production code, and `mutation-tests-diff` shall report no surviving or timed-out mutant for the changed code. | NFR-29 | `make tests-with-coverage`; `make mutation-tests-diff` |
| RST-NFR-2 | `make architecture`, `make complexity`, `make static-analysis` and `make check-crate-isolation` shall pass; domain crates shall stay framework-free (no krafka, serde or tokio); a new third-party crate shall appear only in the layer whose allow-list a maintainer extended. | NFR-29 | gates |
| RST-NFR-3 | The production image shall stay non-root, read-only at run time, distroless, digest-pinned and free of HIGH and CRITICAL findings. | NFR-14 | `make image-scan` |
| RST-NFR-4 | The image shall build and pass `smoke-image` on linux/amd64 and linux/arm64 from one `Dockerfile`. | NFR-25 | RST-FR-44 |
| RST-NFR-5 | A generated service shall start with 1 CPU and 256 MB (the limits of `docker-compose.prod.yml`) with the Kafka client enabled and shall stay inside them under the smoke load profile. | NFR-5 | `make smoke-load-tests` |
| RST-NFR-6 | The p99 budgets of the shipped load scenarios (protected values) shall not change; the health scenario shall not call a remote service per request. | NFR-5 | `make smoke-load-tests` |
| RST-NFR-7 | `GET /api/health` and `GET /ping` shall perform no network I/O toward Kafka. | NFR-5 | unit tests with a broker that is down |
| RST-NFR-8 | Instrumentation shall add no per-request allocation that grows with route cardinality: the route label is the matched path template, never the raw path. | NFR-26 | unit test with 1,000 distinct paths |
| RST-NFR-9 | A configuration or log line shall never contain a secret value, a SASL password, a token or the payload of a failed message. | NFR-17 | tests; `make secrets-scan` |
| RST-NFR-10 | The repository shall contain no secret, no sealed value and no private key; `sealed/` holds a README only. | NFR-17 | `make secrets-scan` |
| RST-NFR-11 | Every new GitHub Actions step shall be pinned by a 40-character SHA, except the documented reusable-workflow call of the bootstrap repository; every new tool image shall be pinned by tag and digest; every new crate, image or action version shall be at least 14 days old when pinned. | NFR-28, FR-40 | `make validate-invariants` |
| RST-NFR-12 | Chart rendering shall be deterministic: two renders of the same inputs shall be byte-identical. | NFR-28 | render check |
| RST-NFR-13 | A change to a Kafka contract (topic name, key, envelope field) shall be additive only; the conformance test shall fail on a removal or a type change. | FR-32 | RST-FR-19 |
| RST-NFR-14 | Documentation shall describe each new command, variable, workflow and file; the doc-drift gate shall pass. | NFR-28 | `make docs-check` |
| RST-NFR-15 | No quality bar, threshold, allow-list, lint level or protected value shall be lowered; every change to a protected file shall carry the approval label. | NFR-17, NFR-29 | `make validate-configuration` |
| RST-NFR-16 | Commits and pull-request titles shall use the form `type(#13): subject`; hooks shall never be bypassed; the pull requests of this repository shall be finished one at a time. | NFR-29 | `make check-commit-message` |

## Product Scope

In scope (this repository, this issue):

- Everything a Rust service needs from its template to run on the platform: the 45 functional requirements above, in Epics 6, 12 and 24.
- The repository-level additions that issue #13's checklist names beyond the six org stories: the OpenFeature seam (Story 12.9), the PostgreSQL 19 default (Story 12.10), the split of S12.2 into publisher, consumer and outbox (Stories 12.2, 12.7, 12.8) and the protected-configuration request (Story 12.0).

Out of scope: see `product-brief.md`, section "Out of scope". Phases: P1 to P2; no story changes production behaviour for a service that has not yet synced the template.

## Traceability to the acceptance criteria of issue #13

| Issue criterion | Requirements |
| --- | --- |
| A service created from the template renders the chart, publishes a signed multi-arch image by digest through `service-publish.yml` and runs with no AWS credentials | RST-FR-1 to RST-FR-8, RST-FR-26 to RST-FR-29, RST-FR-3, RST-FR-44 |
| A service can publish events in the shared envelope by registering one adapter, and the notification-service sample envelopes pass the conformance test | RST-FR-9 to RST-FR-14, RST-FR-19 |
| The architecture gate still passes: domain crates stay framework-free | RST-FR-10, RST-NFR-2 |
| api-gateway-service receives the SQS-free template by template-sync before P2 | RST-FR-5 to RST-FR-8, RST-FR-39 |
| Probes `/ping` and `/api/health`; Prometheus `/metrics` with a ServiceMonitor value | RST-FR-13, RST-FR-21 to RST-FR-25, RST-FR-29, RST-FR-31 |
| Dockerfile prod target non-root, read-only, digest-pinned | RST-FR-4, RST-NFR-3 |
| `deploy/routes`, `deploy/flags`, Tiltfile, workflows | RST-FR-33 to RST-FR-38 |
| Multi-arch images with arm64 verification (E24) | RST-FR-43, RST-FR-44, RST-NFR-4 |
| OpenFeature client seam | RST-FR-40 |
| Update AGENTS.md, skills and `workspace.dsl` | RST-FR-42 |

## Counts

45 functional requirements (RST-FR-1 to RST-FR-45) and 16 non-functional requirements (RST-NFR-1 to RST-NFR-16). Org coverage: FR-14, FR-17, FR-32, FR-35, FR-39, FR-40, FR-41, FR-43, FR-45, FR-46, FR-49, FR-50, FR-52, FR-55, FR-63; NFR-5, NFR-14, NFR-17, NFR-25, NFR-26, NFR-28, NFR-29.

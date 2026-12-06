# Research: the Kubernetes deploy contract in rust-service-template

Bundle of issue #13 (`E12: Deploy contract in the Rust template: SQS removal, Kafka (#7), /metrics, chart, Tilt, workflows, multi-arch`). It is the repository-scoped slice of the org-wide plan `specs/issue-307-k8s-native-platform/` in VilnaCRM-Org/bootstrap-infrastructure#311 (`migration-strategy.md` sections 3.9, 3.10, 4.2 to 4.4, 5.3 and 8; `prd.md` FR-63, FR-32, FR-50, FR-35, FR-39, FR-45, NFR-25, NFR-28; `epics.md` E12, plus the template slices of E6 and E24).

Planning only. This pass read the code of the repository and of the sibling repositories listed in the source column; it ran no build and no gate that needs Docker. Every statement about the code carries the file it comes from.

## 1. What the template is today

A Rust 1.99.1, edition 2024 workspace of 13 members (`Cargo.toml`): one bounded context `company-subdomain/some-module` (domain, application, infrastructure), the internal context `internal/health-check`, the shared kernel `shared/{domain,application,infrastructure}`, the composition root `crates/service`, `tests/support`, `tests/e2e` and `xtask`. One binary, `service`, with the commands `serve`, `migrate`, `migrate revert`, `check-config`, `healthcheck`, `openapi-export` and `graphql-export` (`crates/service/src/cli.rs`, `command/`). axum 0.8 serves REST and GraphQL on one plain-HTTP port, 8081 (`Dockerfile`, `http/router.rs`). PostgreSQL goes through sqlx 0.9 with embedded reversible migrations (`migrations/`) and offline query metadata (`.sqlx/`). The architecture is enforced by `cargo xtask arch` against `architecture.toml` (protected).

### 1.1 Delivery surface today

| Area | State | Source |
| --- | --- | --- |
| Image | Multi-stage build: `base` (rust 1.99.1-slim-trixie by digest), `chef`, `planner`, `builder`, `dev`, `prod`. `prod` is `gcr.io/distroless/cc-debian13:nonroot` by digest, `USER 65532:65532`, exec-form `HEALTHCHECK` through `service healthcheck`, `ENTRYPOINT ["/app/service"]`. No `ARG`/`LABEL` for source, revision or version. No platform-specific instruction | `Dockerfile` |
| Compose | `app`, `migrate`, `database` (`postgres:${DB_VERSION:-16}-alpine`), `localstack` (pinned by digest, `SERVICES: sqs`). `app` depends on `localstack` being healthy and carries `AWS_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and `AWS_ENDPOINT_URL_SQS`. Hardening anchor: `read_only`, `cap_drop: [ALL]`, `no-new-privileges` | `docker-compose.yml`, `docker-compose.override.yml`, `docker-compose.prod.yml` |
| Probes | `GET /ping` (liveness, touches nothing), `GET /api/health` (204 when the database, cache and message-broker probes pass, a 500 problem otherwise), `service healthcheck` (TCP request to `/ping`) | `http/ping.rs`, `health-check/application/src/http.rs`, `command/healthcheck.rs` |
| Metrics | None. No `/metrics`, no metrics crate, no CloudWatch or EMF code either | `Cargo.toml`, `http/router.rs` |
| Logs | JSON on stdout through `tracing-subscriber`, flattened events, span list, request id from `x-request-id`; the access line `request completed` carries method, route, status, duration. No trace id | `telemetry.rs`, `http/trace.rs` |
| Events | In-process buses only (`InMemoryCommandBus`, `InMemoryQueryBus`, `InMemoryEventBus`); the `DomainEvent` trait has `event_id`, `aggregate_id`, `occurred_at`, `event_name`. No Kafka, no outbox | `shared/domain/src/event.rs`, `shared/infrastructure/src/bus/` |
| SQS | `SqsSettings` and `sqs_client` (aws-config, aws-sdk-sqs), `SqsProbe` (`ListQueues`), six config variables plus the AWS key pair, `AWS_REGION` required, `Dependency::MessageBroker` with identifier `message_broker` | `shared/infrastructure/src/messaging.rs`, `health-check/infrastructure/src/probe/sqs.rs`, `service/src/config.rs`, `cli.rs`, `health-check/domain/src/value_object/dependency.rs` |
| Deploy files | None: no `deploy/`, no chart, no Tiltfile, no `release.yaml` | repository tree |
| Workflows | `change-control`, `contracts`, `load-tests`, `quality`, `release`, `repository`, `scheduled`, `security`, `template-sync-app`, `template-sync-pat`, `tests`. Every PR workflow runs `make` gate targets; none calls a reusable workflow of another repository | `.github/workflows/` |
| Template sync | `.templatesyncignore` lists files a service owns (README, CHANGELOG, manifests, `.sqlx/`, `migrations/`, contracts, `specs/`, the example context and features, `.env*`, `docs/environment.md`, selected crates and tests). It names nothing under `deploy/` | `.templatesyncignore`, `docs/new-service.md` |

### 1.2 SQS and AWS footprint

`grep -rliE "sqs|localstack"` over the tree without `specs/`, `.claude/`, `target/` and `Cargo.lock` finds 53 files. Grouped:

- Production code and manifests: `Cargo.toml` (`aws-config`, `aws-sdk-sqs`, `aws-smithy-mocks`), `shared/infrastructure` (Cargo.toml, `lib.rs`, `messaging.rs` and its tests, integration `messaging.rs`, `support.rs`, `main.rs`), `health-check/infrastructure` (Cargo.toml, `lib.rs`, `probe.rs`, `probe/sqs.rs` and its tests, integration `sqs_probe.rs`, `support.rs`, `main.rs`), `service` (`bootstrap.rs`, `cli.rs`, `config.rs`, their tests, integration `bootstrap.rs`, `check_config.rs`, `serve.rs`, `support.rs`), `tests/e2e/world.rs`.
- Delivery: `.env` (`LOCALSTACK_*`, `AWS_*`), the four compose files, `Makefile` (`DEPS ?= database localstack`, `ensure-deps`, the `aws-load-tests` targets), `.github/dependabot.yml` (the LocalStack image), `workspace.dsl` (`messageBroker` described as Amazon SQS).
- Protected: `architecture.toml` (`aws-config` and `aws-sdk-sqs` in the infrastructure allow-list and in the `forbidden_transitive` list of the domain layer), `tests/CLI/bats/*.bats` and `test_helper.bash` (five files that mention LocalStack or SQS).
- Documentation: `docs/{architecture,environment,extension-seams,getting-started,load-testing,make-targets,operations,troubleshooting}.md` and two ADRs (0008, 0012).

`Cargo.lock` holds 23 packages whose name starts with `aws`; the template also uses `aws-lc-rs` through sqlx's `tls-rustls-aws-lc-rs` feature, so the string `aws` alone is not a valid gate (decision AD-2 of `architecture.md`).

The EC2 load-test runner (`tests/Load/aws-execute-load-tests.sh`, `cleanup.sh`, `user-data.sh`, `config.sh`, three policy JSON files, `make aws-load-tests`) uses AWS for EC2, S3, IAM and STS, not for SQS. LocalStack serves only its dry run (`LOCAL_MODE_ENV=true`, `SERVICES: sqs,ec2,s3,iam,sts` in the override file).

### 1.3 Protected configuration the work touches

`protected-config.toml` lists, among others: `architecture.toml`, `deny.toml`, `make/tool-versions.mk`, `make/gates.mk`, `.yamllint.yml`, `.prettierignore`, `.markdownlint-cli2.yaml`, `.hadolint.yaml`, `_typos.toml`, `scripts/check-invariants.sh`, `scripts/image-scan.sh`, `scripts/with-env.sh`, `.claude/settings.json`, the directory `tests/CLI/bats/` and the directory `xtask/tests/`. A change needs the label `approved-config-change` and a session started with `ALLOW_PROTECTED_CONFIG_EDIT=1` (AGENTS.md, working rules). This is the largest constraint on the work and drives Story 12.0.

Six concrete collisions between the target layout and protected files were found by reading them (details in `architecture.md`, section "Protected configuration impact"):

1. `architecture.toml` must lose `aws-config` and `aws-sdk-sqs` (infrastructure `external` and the application layer's `forbidden_transitive` list, where they sit today) and `aws-smithy-mocks` (infrastructure `dev_external`), and must gain the crates of the Kafka adapter in the infrastructure layer, including `tokio`, which that layer allows today only as a dev dependency, plus `serde_json` in the application layer for the event mapping.
2. `make/tool-versions.mk` must gain pinned images for helm, helm-unittest and kubeconform; cosign is not needed in the template (signing and verification run in `service-publish.yml` and policy-controller, and the cosign commands in `docs/operations.md` are documentation); `AWS_CLI_IMAGE` stays only if the EC2 runner stays.
3. `.yamllint.yml` and `.prettierignore` must ignore `deploy/chart/templates/**` (strategy section 4.2 and FR-43: the template files are Go-template YAML, named `*.yaml`).
4. `scripts/check-invariants.sh` rule (a) fails any `uses:` that is not a 40-character SHA and requires `timeout-minutes` on every job, but the org decision is to call `service-publish.yml@refs/heads/main` (strategy 3.10: the certificate SAN is the `job_workflow_ref`, so the caller must use the rolling ref), and a job that calls a reusable workflow cannot carry `timeout-minutes`. Rule (a) also allows write permissions only in jobs named `release` and `sync` of a workflow that no pull request starts.
5. Rule (d) of the same script requires every `make` target that a workflow runs to be a gate of `make ci-list` or a CI-only target, and every gate to be run by a pull-request workflow. New gates (chart validation, the AWS-free grep, the base-image check) therefore change `CI_GATES` in the `Makefile`, `AGENTS.md` (its verification block must equal `make ci-list`, enforced by `make docs-check`), and probably the Bats pins in `tests/CLI/bats/`.
6. `tests/CLI/bats/` pins the LocalStack-based targets; removing them changes protected tests.

### 1.4 The generated-service view

A service created from the template inherits the repository wholesale and receives later template changes as the weekly `chore(template): merge template changes` pull request (`.github/TEMPLATE_SYNC_APP.md`). Whatever the sync should not overwrite goes in the downstream `.templatesyncignore`. Strategy risk R11 (template-sync overwrites service charts or values) is mitigated by that file covering `deploy/chart/values-*.yaml`, `release.yaml` and `sealed/`; org story S7.13 owns the rule set in bootstrap-infrastructure and S12.6 proves it from this repository.

## 2. What the platform demands of the template

Source: `specs/issue-307-k8s-native-platform/` in VilnaCRM-Org/bootstrap-infrastructure#311.

| Demand | Where | Effect on this repository |
| --- | --- | --- |
| Layout of section 4.2: `Dockerfile` prod target non-root and read-only, `deploy/chart/{Chart.yaml, values.yaml, values.schema.json, values-{local,test,prod}.yaml, release.yaml, templates/, sealed/{test,prod}/, tests/}`, `deploy/routes/<service>.json`, `deploy/flags/{test,prod}.yaml`, `deploy/Tiltfile`, workflows `ci.yml`, `publish.yml`, `promote.yml` | strategy 4.2, FR-63, NFR-28 | New tree `deploy/` and three workflows |
| Thin chart `{{ include "vilna-service.all" . }}` plus extras; chart templates named `*.yaml` | strategy 4.2, FR-43, NFR-28 | The chart has near-empty `templates/`; a check fails a thick template |
| Probes: `/ping` for startup and liveness, `/api/health` for readiness; liveness never depends on downstream services | strategy 4.2, FR-43 | The routes exist; the chart values name them |
| Zero-downtime baseline: 2 replicas in prod, 1 in test, PDB, topology spread, `preStop`, grace longer than preStop plus drain, canary `maxUnavailable: 0`, expand-only PreSync migration Job | strategy section 5, FR-43, NFR-5 | Values files; `service migrate` is already the Job command; grace must exceed `SHUTDOWN_GRACE_PERIOD` (default 10 s) |
| Metrics: `/metrics`; standard recording rules over `http_server_request_duration_seconds`, error ratio and restarts, each requiring minimum traffic | FR-48, FR-50, NFR-26 | New endpoint and a histogram that the platform's rules can read; operational routes must not count as traffic |
| JSON logs on stdout with trace id; W3C trace-context propagation | FR-50 | Trace id on every log line; `traceparent` read and forwarded |
| Kafka: topic `<producer-context>.<stream>.v<major>`, one envelope (JSON schema in `contracts/event-envelope/` of bootstrap), UUID v7 event ids, key = aggregate id, retry and DLQ topics `<topic>.retry`, `<topic>.dlq`, additive changes only, SASL SCRAM-SHA-512 over TLS with the private CA `kafka-ca`, outbox required for stateful or authoritative consumers | strategy 3.9, FR-32 | krafka adapter behind a port, envelope, outbox, consumer with retry and DLQ, TLS with a custom CA |
| No AWS: SQS, SQS probe and the `AWS_REGION` requirement removed; delivered to api-gateway-service by template-sync | strategy 5.3 step 1, S12.1, S16.1 | Removal described in section 1.2 |
| Supply chain: multi-arch build, SBOM, provenance, dual cosign signing, chart push and release PR by the reusable `service-publish.yml`; callers reference `@refs/heads/main`; the release PR changes only `deploy/chart/release.yaml`, written only by the org GitHub App | strategy 3.10, 4.3, FR-35, FR-45 | `publish.yml` caller; a guard that a human cannot edit `release.yaml`; image contract |
| Multi-arch: linux/amd64 and linux/arm64, every base verified on arm64 | ADR-18, FR-39, NFR-25, E24 | Dockerfile and bases must build natively on both; a CI job proves it before any push |
| Local: `local/Tiltfile` of bootstrap includes each service fragment; hosts `*.localhost`; no AWS | FR-55, S10.3 | `deploy/Tiltfile` fragment with `docker_build` and `helm` using `values-local.yaml` |
| Flags: OpenFeature SDK with the GO Feature Flag provider (OFREP); definitions in `deploy/flags/{test,prod}.yaml`; code default of every flag off; providers proven in spike E28 | FR-52, R26 | Placeholder flag files, `flags-lint`-conformant; an OpenFeature seam whose adapter waits for E28 |
| PostgreSQL 19 in local, CI and test; Rust services reach the instance directly in session mode (the Pooler in transaction mode serves the PHP services) | FR-14, FR-17, ADR-4, ADR-22 | Compose and CI default `DB_VERSION` moves from 16 to 19; no PgBouncer-specific code |

## 3. Reference implementations in sibling repositories

Read for precedent only; no file there is changed by this bundle.

- **notification-service** already removed SQS (`docs/adr/0023-sqs-is-removed.md`): it dropped the AWS crates, the variables, LocalStack and the `message_broker` probe, and kept the EC2 load-test dry run by a stub of the AWS CLI. Its reason is measurable: a health request that calls the emulator makes the load test measure the emulator. Its `KAFKA_*` variables (`docs/environment.md`: `KAFKA_BOOTSTRAP_SERVERS`, `KAFKA_SECURITY_PROTOCOL`, `KAFKA_SASL_MECHANISM`, `KAFKA_SASL_USERNAME`, `KAFKA_SASL_PASSWORD`, `KAFKA_CLIENT_ID`, `KAFKA_REQUEST_TIMEOUT`, `KAFKA_CONNECT_TIMEOUT`) are the naming precedent. It pins `krafka = "=0.32.0"` with `default-features = false, features = ["rustls-aws-lc-rs"]` and keeps it behind a port (ADR 0016). Its TLS verifies the broker against the public roots only, so a custom CA is new work.
- **api-gateway-service** has a fenced outbox relay to Kafka (ADR 0017 per issue #7) and still carries SQS; it takes the SQS removal from this template (S16.1).
- **php-service-template** carries the same epic for PHP (E13); the two templates share the envelope, the topic rules and the layout, so decisions here must stay compatible with `ext-rdkafka` consumers.

## 4. Open questions and the decisions taken

> Assumption: `/metrics` is served on the application port 8081, not on a second listener. The edge reaches only paths listed in `deploy/routes/<service>.json`, the chart's NetworkPolicy admits the observability namespace, and one listener keeps shutdown, probes and the OpenAPI/route contract simple. A separate port stays available as a chart value of the library chart (`metrics.port`).
>
> Assumption: the metrics library is `prometheus-client` (official, OpenMetrics, no global recorder, no `unsafe`), chosen over `metrics` plus an exporter because the composition root owns every dependency (AD-04 of `specs/rust-service-template-bootstrap/architecture.md`) and tests need an isolated registry. Story 12.3 starts with a build spike on the pinned toolchain; the alternative is recorded.
>
> Assumption: the broker probe keeps the wire identifier `message_broker` (no OpenAPI change) and performs no network call: it reports the state that the producer and consumer already maintain (last successful delivery or metadata refresh within a window). Precedent: the measured cost of a remote call per health request in notification-service ADR 0023.
>
> Assumption: Kafka is optional at run time. With `KAFKA_BOOTSTRAP_SERVERS` unset the service uses only the in-process bus and registers no broker probe; with it set, the publisher and the probe are wired. A deployed service gets the variable from chart values. Rationale: S12.1 requires a start with no external variable beyond the database, and a service may publish nothing.
>
> Assumption: the outbox is an opt-in seam (issue #7). The table, the writer port and the relay ship; appends happen only with `OUTBOX_ENABLED=true`, the relay runs only with `OUTBOX_RELAY_ENABLED=true`, and the example context shows the transactional write in a test.
>
> Assumption: the envelope schema and fixtures are vendored under `contracts/event-envelope/` with the source commit of bootstrap-infrastructure recorded; the authoritative copy is bootstrap's (S5.2). Drift is a documented update step, not a network fetch in tests.
>
> Assumption: the template keeps the EC2 load-test runner and replaces its LocalStack dry run by the AWS-CLI stub of notification-service (ADR 0023), because the requirement is "no AWS dependency of the service", not "no AWS tooling for an optional load-test host".
>
> Assumption: the route file and the flags files ship as valid placeholders: the route file describes the example API paths, and `deploy/flags/{test,prod}.yaml` hold zero flags with the schema header required by `flags-lint` (S9.6). The exact route schema is the gateway's (E16) and is not final; Story 12.4 treats it as an input contract.
>
> Assumption: arm64 verification runs natively on `ubuntu-24.04-arm` runners (free for public repositories, and the template and its services are public). QEMU emulation of a full Rust release build is not planned.

## 5. Risks found in the research

| ID | Risk | Evidence | Treatment |
| --- | --- | --- | --- |
| RK-1 | The chart cannot be built before the library chart is published | S12.4 depends on S7.11; `Chart.yaml` needs a pinned OCI dependency | Story 12.4 starts only after S7.11; the planning spike may use a sibling checkout, never committed |
| RK-2 | Protected files block the work until a maintainer approves | section 1.3 | Story 12.0 collects every change in one request, human-only |
| RK-3 | The `@refs/heads/main` caller and the missing job timeout break the invariants gate | `scripts/check-invariants.sh` rule (a) | Part of the 12.0 request; fallback: pin by SHA and change the SAN rule in bootstrap (strategy 3.10 says one PR) |
| RK-4 | krafka 0.32.0 may not support a custom CA or SCRAM-SHA-512 over TLS | notification-service verifies public roots only | First task of Story 12.2 is a spike with the Strimzi-free local broker; fallback: contribute upstream or load roots through rustls configuration if krafka exposes it |
| RK-5 | Histogram labels may not match the platform's recording rules | S9.2 is not written yet | Labels follow OpenTelemetry HTTP semantic conventions; the names are a cross-repo contract recorded in `architecture.md` |
| RK-6 | A compile of the release image on arm64 may need a C library | aws-lc already builds through sqlx; krafka uses `rustls-aws-lc-rs` too | Native arm64 CI job; Story 24.3 |
| RK-7 | Gate runtime grows | chart tools and arm64 build added to `make ci` | Chart checks run in containers, the arm64 job runs in parallel on PRs that touch the Dockerfile, `deploy/` or manifests |
| RK-8 | A template change that deletes SQS would re-add it to a service that deliberately kept it | notification-service ADR 0023 notes the same | The sync PR is reviewed by the service maintainer; `docs/new-service.md` gets a note |

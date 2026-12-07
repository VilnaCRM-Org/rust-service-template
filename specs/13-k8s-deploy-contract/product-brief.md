# Product brief: the Kubernetes deploy contract of rust-service-template

Issue: VilnaCRM-Org/rust-service-template#13 (E12). Org source of truth: `specs/issue-307-k8s-native-platform/` in VilnaCRM-Org/bootstrap-infrastructure#311 (`product-brief.md`, `prd.md`, `epics.md` E12, E24, E6).

## Problem

The platform decided to run every VilnaCRM service on its own Kubernetes clusters with one chart library, one publish path and one promotion model. rust-service-template is the origin of every Rust service (api-gateway-service came from it, notification-service too), and the strategy marks it KEEP as the carrier of the reference layout. Today it cannot play that role:

- it requires AWS: SQS client, SQS health probe, `AWS_REGION` and an AWS key pair are mandatory to start, and LocalStack runs in every compose stack;
- it cannot speak the platform's event format: only an in-process bus exists, no Kafka client, no envelope, no outbox;
- it exposes no Prometheus metrics, and its logs carry no trace id, so the platform's recording rules, canary analysis and alerts have nothing to read;
- it has no chart, no Tilt fragment, no `release.yaml` and no workflow that calls the shared reusable workflows, so a generated service must invent its deploy layout and then drifts;
- its image is built for one architecture and carries no provenance labels, while the nodes are Graviton (arm64);
- it has no delivery test gate. Today every test of the template runs in a pull-request or push workflow or inside `make ci`, and nothing runs against a deployed release, so a service generated from it would publish on a green pull request only and would never test the release it is about to promote. The shared infrastructure template that the platform replaces has the same gap by design (its audit row TPL-P-44), and the product owner asked that the new platform give the same or better capability than the old one (decision PR-1 and parity decision P-D6 of the org plan).

Each service that copies the template today repeats this work (the strategy's own examples: notification-service pinned krafka itself, api-gateway-service wrote its own outbox, both removed SQS by hand).

## Users

| User                                                                                      | Need                                                                                                                                                                  | Served by                            |
| ----------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ |
| Service developer (a new Rust service)                                                    | Start in the platform shape: no AWS, publish events in the company envelope, expose metrics, deploy by adding values                                                  | Epic 12                              |
| Service developer on an existing Rust service (api-gateway-service, notification-service) | Receive later template improvements through template-sync without losing local values and sealed secrets                                                              | Stories 12.5 and 12.6                |
| Release manager                                                                           | One publish path, signed multi-arch images by digest, a release record only the org GitHub App writes, and a test gate before and after each promotion                | Epic 6, Stories 12.5, 12.11 to 12.13 |
| Platform maintainer (bootstrap-infrastructure)                                            | A reference consumer that passes `service-ci.yml` unmodified and proves the library chart, the admission fixtures and the metrics contract                            | Stories 12.4, 12.5, 12.3             |
| Security reviewer                                                                         | Non-root, read-only image; no secret in git; protected configuration changed only through a maintainer                                                                | Stories 6.1, 12.0                    |
| SRE                                                                                       | Standard histogram and trace id on every request; probes that follow the zero-downtime baseline; a smoke that aborts a bad canary; runbooks for the delivery statuses | Stories 12.3, 12.4, 12.13, 12.14     |

## Goals

1. A service generated from the template starts and passes its health check with no AWS variable, credential or emulator.
2. A service can publish events in the company envelope (UUID v7 ids, key = aggregate id, optional `traceparent`) by registering one adapter, consume with retry and dead-letter topics, and, when it needs an authoritative stream, write through a transactional outbox.
3. `GET /metrics` serves the platform's standard histogram names; every access log line carries a trace id.
4. `deploy/` carries the layout of strategy section 4.2: a thin chart on `vilna-service`, values for local, test and prod, a typed values schema, a `release.yaml` placeholder, route and flag files, and a Tilt fragment.
5. `ci.yml`, `publish.yml` and `promote.yml` call the bootstrap reusable workflows; a generated service passes `service-ci.yml` unmodified, and a human edit of `release.yaml` fails.
6. The image builds natively for linux/amd64 and linux/arm64 and is smoke-tested on both before any push.
7. A template-sync into a sandbox service delivers the layout and leaves `values-*.yaml`, `release.yaml` and `sealed/` intact (risk R11 closed).
8. No quality bar is lowered: coverage, mutation, complexity, architecture and image-scan gates stay at their values; protected configuration changes only through a maintainer.
9. A generated service inherits the three-layer delivery test gate as template defaults: the full `make ci` on the exact commit before any image is published, a test verify Job (deployed REST and GraphQL smoke, Schemathesis, k6 smoke) as a pre-promotion analysis, and a read-only prod smoke with synthetic probes as a canary step that aborts and rolls back; tests fail when a generated service drops any of them.
10. Every capability of the legacy infrastructure template that applies to a generated service is the same or better after the migration: each of its 50 audited capabilities maps to a story, a task or an accepted residual (the parity trace of `implementation-readiness.md`), and every legacy test lane has a binding equivalent.

## Out of scope

- Writing or publishing the library chart `vilna-service`, the reusable workflows, the admission policies, the Kafka cluster, the envelope schema, the recording rules: bootstrap-infrastructure (E4 to E9). This repository consumes them.
- Moving api-gateway-service or notification-service onto the new layout (E16, E17); they receive it by template-sync.
- The platform flag service and the provider of other languages (spike E28, crm). This repository ships the port, the Rust OFREP adapter (RST-FR-60) and the placeholder flag files.
- Argo CD, Rollouts, the Job and AnalysisTemplate templates of the library chart (org S7.4, S36.2, S36.4), the org cross-service end-to-end suite (S36.3) and the gateway route Job. This repository supplies their inputs: the verify image, the lane scripts, the smoke scenario and the values.
- The edge (WAF, rate limit, country block, CloudFront), the log archive, the backup copy, the audit log, previews of frontends and the account baseline (org E36, decisions P-D1 to P-D5, P-D8 to P-D10): none of them is a property of a Rust service template. The parity trace of `implementation-readiness.md` names the org story for each audited row.
- Idempotent-consumer storage (inbox) and Kafka exactly-once semantics: the template documents at-least-once and gives the consumer a duplicate-tolerant example only.
- Any change to quality thresholds, the load-test p99 budgets or protected configuration without a maintainer.

## Success criteria

| ID    | Criterion                                                                                                                                                                                                                                                                                  | Measured by                                                              | Target date or phase |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------ | -------------------- |
| SC-1  | `service serve` and `service check-config` succeed with `DATABASE_URL` alone; `GET /api/health` returns 204 against PostgreSQL only                                                                                                                                                        | integration tests of Story 12.1; the `check-no-aws` gate                 | P1                   |
| SC-2  | No dependency named `aws-config`, `aws-sdk-*` or `aws-smithy-*` and no `SQS`, `LocalStack`, `AWS_REGION` reference remains outside the EC2 load-test runner                                                                                                                                | `make check-no-aws` (new gate) and `cargo deny` bans                     | P1                   |
| SC-3  | A produced event validates against the vendored envelope schema; its key is the aggregate id; a poison message lands on `<topic>.dlq` and the consumer continues                                                                                                                           | integration tests with a Kafka container (Stories 12.2, 12.7)            | P1 to P2             |
| SC-4  | The outbox writes in the same transaction as the aggregate and the relay publishes once after a crash                                                                                                                                                                                      | integration test (Story 12.8)                                            | P2                   |
| SC-5  | `/metrics` exposes `http_server_request_duration_seconds` buckets for application routes and none for `/ping`, `/metrics`, `/api/health`; every access line has `trace_id`                                                                                                                 | unit and end-to-end tests (Stories 12.3)                                 | P1                   |
| SC-6  | `helm template` renders test and prod, helm-unittest passes, kubeconform passes, a thick chart template fails the thin-chart check                                                                                                                                                         | `make validate-chart` and `service-ci.yml` on the template               | P2                   |
| SC-7  | `publish.yml` produces amd64 and arm64 images by digest through `service-publish.yml`; a failing arm64 build blocks the push                                                                                                                                                               | template CI run (Stories 6.2, 24.3)                                      | P2                   |
| SC-8  | A sandbox sync receives the template change and keeps `values-test.yaml` edits                                                                                                                                                                                                             | sandbox sync run (Story 12.6)                                            | P2                   |
| SC-9  | `make ci` passes with every pre-existing gate threshold unchanged                                                                                                                                                                                                                          | `make ci`                                                                | each story           |
| SC-10 | `publish.yml` declares the quality target `ci`; a seeded failure in `make ci` publishes nothing; `make validate-delivery-contract` fails when a generated service drops the declaration, the verify values, the canary smoke (or declares it as a hook), the probes or the nightly profile | Stories 12.11 to 12.13; negative fixtures; sandbox sync                  | P2                   |
| SC-11 | The verify Job fails on a seeded fault in each of its three lanes and passes on a healthy revision; no verify object, key or host appears in the prod render                                                                                                                               | Story 12.12; Bats stubs; helm-unittest                                   | P2                   |
| SC-12 | A red prod smoke after a sync aborts the Rollout and the previous digest serves                                                                                                                                                                                                            | Story 12.13; k3d install of the prod values with a failing smoke fixture | P2                   |

## Constraints and dependencies

- Org phases: the template is needed before the pilot services of P2; the library chart v0 is built in parallel with P1 (issue #13, Phase line).
- Upstream stories: S5.2 (envelope schema), S6.1 to S6.3 (publish workflow, release PR), S7.11 (chart published), S7.13 (sync ignore rules), S8.3 (required `service-ci.yml`), S24.2 (multi-arch matrix in the publish workflow); for the delivery test gate and the parity guards S36.1 (publish precondition), S36.2 (verify Job and `deploy/verify` status), S36.4 and S36.6 (prod smoke, probes, low-traffic fallback), S36.27 and S36.29 (stateful and RBAC guards), S36.28 (rendered diff), S36.31 (pin rule), S36.32 (k3d install), S36.34 and S36.35 (runbooks, baseline), S36.39 (labels).
- Downstream consumers: api-gateway-service S16.1, S16.2 (SQS removal and `service-publish.yml` by sync), notification-service S17.x, php-service-template E13 (same envelope).
- Process: commits and PR titles `type(#13): subject`; hooks never bypassed; one PR at a time through CI.

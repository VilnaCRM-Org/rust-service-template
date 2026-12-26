# Epics and stories: the Kubernetes deploy contract of rust-service-template

Issue VilnaCRM-Org/rust-service-template#13 (E12). Story ids inherit the org story ids of `specs/issue-307-k8s-native-platform/epics.md` in VilnaCRM-Org/bootstrap-infrastructure#311 where one exists (S12.1 is Story 12.1 here); stories added by this repository are marked "repository addition" in their description. Stories 12.11 to 12.14 and the amendments to Stories 6.2, 12.0, 12.4, 12.5, 12.9, 12.10 and 24.3 come from the parity amendment of 2026-12-07 (org decisions P-D1 to P-D10, org story S12.11). Epic numbers are the org epic numbers (6, 12, 24) and appear in ascending order and every story depends only on earlier ones, except Story 6.2, which also needs the protected request of Story 12.0.

How to read a story: the description states who benefits; the criteria are the proof; `Tasks` name the files and make targets; `Verification` lists the targets that prove the story. Targets in `Verification` run through `make` only. Where the Rust files in the repository change, the story also keeps `make format-check`, `make static-analysis` and `make check-crate-isolation` green, and ends with `make tests-with-coverage` (100 percent lines and functions) and `make mutation-tests-diff` for the code it changed. A story that adds a command, variable, gate, crate or file listed in a doc updates that doc and `workspace.dsl` in the same commit.

Org story to repository story map:

| Org story                                  | Repository stories                                                                                                    | Note                                                                                                                                                               |
| ------------------------------------------ | --------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| S6.1, S6.2, S6.3 (consumer side)           | 6.1, 6.2                                                                                                              | the template calls the reusable workflow and supplies the image contract; bootstrap owns the workflow                                                              |
| S12.1                                      | 12.0 (approval), 12.1                                                                                                 |                                                                                                                                                                    |
| S12.2                                      | 12.2 (publisher and envelope), 12.7 (consumer, retry, DLQ), 12.8 (outbox)                                             | split so that each story is one unit of work; 5 planned days in total                                                                                              |
| S12.3                                      | 12.3                                                                                                                  |                                                                                                                                                                    |
| S12.4                                      | 12.4                                                                                                                  | also consumes S10.3 (Tilt) and S7.13 (ignore rules)                                                                                                                |
| S12.5                                      | 12.5 (`ci.yml`, `promote.yml`, gates), 6.2 (`publish.yml`)                                                            |                                                                                                                                                                    |
| S12.6                                      | 12.6                                                                                                                  |                                                                                                                                                                    |
| S12.11                                     | 12.11 (layer 1 and the delivery contract gate), 12.12 (layer 2), 12.13 (layer 3 and nightly), 12.14 (day-2 documents) | the org story is 2 days; it is split so that each story is one unit of work; the org file `contract file` is the `publish.yml` declaration plus the values (AD-22) |
| S36.1, S36.2, S36.4, S36.6 (consumer side) | 12.11, 12.12, 12.13                                                                                                   | the template declares and supplies; bootstrap owns the workflows and the analysis templates                                                                        |
| S36.27 to S36.35, S36.39 (consumer side)   | 6.2, 12.4, 12.5, 12.14                                                                                                | pins, labels, chart guards, rendered diff, k3d install, runbooks and checklist                                                                                     |
| S24.3                                      | 24.3                                                                                                                  | also covers the verify image                                                                                                                                       |
| issue #13 checklist                        | 12.9 (OpenFeature seam and OFREP adapter), 12.10 (PostgreSQL 19, FR-17)                                               | repository additions                                                                                                                                               |

Planned size (engineer-days): 6.1 1, 6.2 0.5, 12.0 0.5 (human), 12.1 2, 12.2 2, 12.3 2, 12.4 3.5, 12.5 2.5, 12.6 1, 12.7 1.5, 12.8 1.5, 12.9 1.5, 12.10 0.5, 12.11 2, 12.12 3, 12.13 2, 12.14 1, 24.3 1.5: 29.5 days. Without Stories 6.1 and 6.2 (1.5 days) the plan is 28 days against 22 in the org plan (21 for the twelve org stories of E12 and 1 for S24.3), which has no E6 slice. Before the amendment the plan was 19 days; the amendment adds 10.5 days: 8 for Stories 12.11 to 12.14 and 2.5 for the amended Stories 12.4 (+0.5), 12.5 (+0.5), 12.9 (+1) and 24.3 (+0.5). The difference to the org baseline is the split-out work that the org sizing folded into S12.2, the repository additions, and the deployed lanes, probes and documents that the org plan leaves to the services.

## Epic 6: Template slice of the supply chain: image contract and publish workflow

Make the image and the workflow that the reusable `service-publish.yml` of bootstrap-infrastructure (org E6) builds, signs and releases. Refines FR-35, FR-39, FR-45 and NFR-14 for this repository.

### Story 6.1: Image build contract and per-architecture smoke command

As a release manager, I want the production image to carry provenance labels, to build identically on both architectures and to offer one smoke command, so that `service-publish.yml` can label and smoke-test it on each architecture (org S6.1, hook for S24.2).

**Implements:** RST-FR-1, RST-FR-2, RST-FR-4, RST-NFR-3, RST-NFR-4

**Acceptance Criteria:**

- **Given** the `Dockerfile`, **When** the `prod` target is built with `SOURCE_REPOSITORY`, `SOURCE_REVISION` and `VERSION`, **Then** `docker inspect` shows `org.opencontainers.image.source`, `.revision`, `.version` and `.licenses` with those values.
- **Given** a built image, **When** `make smoke-image IMAGE=<ref>` runs, **Then** it starts the image read-only, as uid 65532, with all capabilities dropped and `no-new-privileges`, requests `/ping` through the published port, prints the image architecture, removes its containers and exits 0.
- **Given** an image whose configured user is root or empty, **When** `make smoke-image` runs, **Then** it exits non-zero and names the user.
- **Given** a `Dockerfile` stage `FROM` without a digest, **When** `make validate-invariants` runs, **Then** it fails (existing rule (b), asserted by a Bats row).
- **Given** the `Dockerfile`, **When** it is read, **Then** it contains no `--platform`, `uname`, `TARGETARCH` or architecture-specific package.

**Depends on:** none

**Tasks:**

- T6.1.1 `Dockerfile`: add `ARG SOURCE_REPOSITORY`, `SOURCE_REVISION`, `VERSION` to the `prod` stage and the matching `LABEL` lines; keep `org.opencontainers.image.licenses`; keep the digest pins; run `make lint-docker`.
- T6.1.2 `scripts/smoke-image.sh`: arguments `IMAGE`; checks, each printing one line: configured user is 65532, `docker run --read-only --cap-drop ALL --security-opt no-new-privileges` with `DATABASE_URL` pointing at a lazy, unreachable database (the pool connects lazily) and, until Story 12.1 removes the requirement, a dummy `AWS_REGION` (the configuration check refuses a start without it), `/ping` answers `pong`, architecture from `docker image inspect`; `trap` removes containers. The script grows with the stories that add routes (12.1 adds `/api/health` against a throw-away PostgreSQL container, 12.3 adds `/metrics`).
- T6.1.3 `Makefile`: target `smoke-image` (`IMAGE ?= $(APP_IMAGE)`, `.PHONY`, help text); `build-prod-image` passes the three build arguments when set and accepts `PLATFORM` (adds `--platform`); the target is not a gate yet (Story 24.3 makes the CI job).
- T6.1.4 `docs/make-targets.md` row and table "All targets"; `docs/operations.md` section "Image contract"; `docs/adr/0012-container-images.md` amendment pointing at the labels.
- T6.1.5 Bats rows for `smoke-image` and for the invariants assertion in a new file `tests/CLI/bats/make_delivery.bats` with a group tag of the `bats-group` matrix (rule (d)); a new file is not protected, because only files that exist on the base ref are, so no approval is needed unless an existing Bats file changes.

**Files:** `Dockerfile`, `Makefile`, `scripts/smoke-image.sh`, `docs/make-targets.md`, `docs/operations.md`, `docs/adr/0012-container-images.md`, `tests/CLI/bats/make_delivery.bats` (new), `.github/workflows/tests.yml` (only if a new Bats group is needed).

**Verification:** `make lint-docker`, `make build-prod-image`, `make smoke-image`, `make lint-shell`, `make docs-check`, `make validate-invariants`, `make bats`.

### Story 6.2: `publish.yml` calls `service-publish.yml`

As a release manager, I want `publish.yml` to call the reusable publish workflow on every push to `main` that changes more than the release record, so that every Rust service publishes signed multi-arch images by digest the same way (org S6.1 to S6.3, consumer side).

**Implements:** RST-FR-3, RST-FR-55, RST-NFR-11

**Acceptance Criteria:**

- **Given** a push to `main` that changes code, **When** `publish.yml` runs in a repository generated from the template, **Then** the job `release` calls `VilnaCRM-Org/bootstrap-infrastructure/.github/workflows/service-publish.yml@<40-character SHA>` with the release in a trailing comment, and the called workflow publishes `ghcr.io/vilnacrm-org/<service>@sha256:<digest>` with both architectures.
- **Given** a push that changes only `deploy/chart/release.yaml`, **When** the event arrives, **Then** `publish.yml` does not run.
- **Given** a pull request or a `workflow_dispatch`, **When** the event arrives, **Then** `publish.yml` does not run (the policy of strategy 3.10 admits only the `push` trigger).
- **Given** the workflow file, **When** `make lint-actions` and `make validate-invariants` run, **Then** they pass with the approved extension of Story 12.0 (no `@refs/heads/main`; the SHA rule (a) already accepts the call).
- **Given** a new release of the bootstrap workflows, **When** the dependency bot runs, **Then** it opens one pull request that changes the SHA and the comment, and a call with a branch ref fails `make validate-invariants` (Bats row).
- **Given** the template repository itself, **When** `publish.yml` triggers, **Then** the job is skipped by a guard that does not name the repository (`github.event.repository.is_template`), so that the template never publishes an image and rule (e) of `make validate-invariants` still passes.

**Depends on:** 6.1, 12.0

**Tasks:**

- T6.2.1 `.github/workflows/publish.yml`: `on: push: branches: [main]`, `paths-ignore: [deploy/chart/release.yaml]`, one job `release` with `uses:` pinned by full SHA and the version comment (one pin rule for every reusable workflow, org S36.31) and the guard `if: ${{ !github.event.repository.is_template }}` (rule (e) of `scripts/check-invariants.sh` refuses the repository name in a workflow), top-level `permissions: contents: read`, job-level permissions exactly those the called workflow declares (assumed `contents: write`, `pull-requests: write`, `packages: write`, `id-token: write`, `attestations: write`; confirmed against the workflow header of bootstrap S6.1), `concurrency: {group: publish, cancel-in-progress: false}`, explicit named secrets (not `secrets: inherit`, which zizmor reports).
- T6.2.2 Read the signature of `service-publish.yml` (inputs, secrets) from bootstrap at implementation time; if it is not merged, stop and record the blocker (see readiness, finding F-04).
- T6.2.3 `docs/operations.md` section "Publishing and verifying an image": the `cosign verify` commands for the keyless identity and the key, and the statement that `release.yaml` is written only by the org GitHub App.
- T6.2.4 `.github/AUTORELEASE.md` cross-reference: the `release.yml` workflow (semantic releases) and `publish.yml` (images) are separate; no change to `release.yml`.
- T6.2.5 `.github/dependabot.yml`: confirm the `github-actions` ecosystem covers the called workflow and keeps the pin current; add a Bats row `tests/CLI/bats/workflow_pins.bats` that fails on a bootstrap call with a branch or tag ref.

**Files:** `.github/workflows/publish.yml`, `.github/dependabot.yml`, `tests/CLI/bats/workflow_pins.bats`, `docs/operations.md`, `.github/AUTORELEASE.md`.

**Verification:** `make lint-actions`, `make validate-invariants`, `make bats`, `make docs-check`; template CI run in a generated repository (evidence in the PR).

## Epic 12: Deploy contract in the Rust template

Carry the reference layout of strategy section 4.2: no AWS, Kafka through krafka, `/metrics`, chart, Tilt, workflows, propagated by template-sync. Refines FR-63, FR-32, FR-50, FR-41, FR-43, FR-45, FR-52, FR-55 and NFR-28.

### Story 12.0: Protected-configuration request (repository addition, human-only)

As a maintainer, I want one reviewed request that lists every additive change to a protected file that Epic 12 needs, so that no implementation story edits a protected file on its own.

**Implements:** RST-FR-45, RST-NFR-15, RST-NFR-16

**Acceptance Criteria:**

- **Given** the table "Protected configuration impact" of `architecture.md`, **When** a maintainer reviews the request, **Then** each row is approved or rejected with a reason in the pull request, and the pull request carries the label `approved-config-change`.
- **Given** the approved pull request, **When** `make validate-configuration CONFIG_CHANGE_APPROVED=1` runs, **Then** it passes and lists exactly the approved files.
- **Given** a rejected row for `scripts/check-invariants.sh`, **When** the review ends, **Then** the reason is recorded and Stories 6.2 and 12.5 are re-planned accordingly (the SHA pin of AD-13 stays; only the timeout and write-scope exceptions are at stake, and the fallback is a repository-level wrapper job that the maintainer must accept).
- **Given** the approved changes, **When** `make ci` runs, **Then** every pre-existing gate keeps its threshold.

**Depends on:** none

**Tasks:**

- T12.0.1 Additive protected edits only, prepared as a diff for the maintainer (this was the plan of these lists; what a maintainer applies is `protected-configuration-request.md` with its patch): `architecture.toml` (add `krafka`, `serde`, `serde_json` and `tokio` to the infrastructure `external` list, `jsonschema` to the infrastructure `dev_external` list, `serde_json` to the application `external` list, `krafka` to the domain and application `forbidden_transitive` lists),
  `deny.toml` (the AWS bans are done in 12.1; licences for new crates here), `make/tool-versions.mk` (pinned images by tag and digest read from the registry for helm, helm-unittest, kubeconform), `.yamllint.yml` and `.prettierignore` (`deploy/chart/templates/**`), `scripts/check-invariants.sh` (rule (a):
  accept a job with `uses:` of `VilnaCRM-Org/bootstrap-infrastructure/.github/workflows/*` and no `timeout-minutes`, and the write scopes of the promote job if `service-promote.yml` declares any; the 40-character SHA rule stays untouched), `protected-config.toml` (list `scripts/validate-delivery-contract.sh` and `deploy/verify/layers.txt`,
  with the creation of both by Story 12.11 pre-approved under the same label). The request also states that a crate named by the spikes of Stories 12.2, 12.3 and 12.9 (an HTTP client for the OFREP adapter, if the workspace has none) beyond this list comes as one amendment under the same label.
- T12.0.2 State in the request that the subtractive edits (removing `aws-config` and `aws-sdk-sqs` from the infrastructure `external` list, keeping them in the application `forbidden_transitive` list, and removing `aws-smithy-mocks` from the infrastructure `dev_external` list of `architecture.toml`, the LocalStack rows from `tests/CLI/bats/`,
  adding the AWS bans to `deny.toml`) travel with Story 12.1, because removing them earlier breaks the build; they use the same label.
- T12.0.3 Record the decision and the label in the pull request; add nothing else to the change.

**Files:** `architecture.toml`, `deny.toml`, `make/tool-versions.mk`, `.yamllint.yml`, `.prettierignore`, `scripts/check-invariants.sh`, `protected-config.toml`.

**Verification:** `make validate-configuration CONFIG_CHANGE_APPROVED=1`, `make validate-invariants`, `make architecture`, `make check-security`, `make lint-repo`.

### Story 12.1: Remove SQS and the `AWS_REGION` requirement from the template

As a service developer, I want SQS, the SQS probe and the `AWS_REGION` requirement removed, so that a generated Rust service has no AWS dependency (org S12.1).

**Implements:** RST-FR-5, RST-FR-6, RST-FR-7, RST-FR-8, RST-FR-42, RST-NFR-1, RST-NFR-2, RST-NFR-6, RST-NFR-10, RST-NFR-14

**Acceptance Criteria:**

- **Given** the template built and started with only the database variables set, **When** `service serve` runs and `GET /api/health` is requested, **Then** the service starts, the answer is 204, and no AWS variable is read.
- **Given** `AWS_REGION`, `AWS_ACCESS_KEY_ID` or `AWS_ENDPOINT_URL_SQS` in the environment, **When** `service check-config` runs, **Then** they have no effect and none appears in `service serve --help`.
- **Given** a dependency named `aws-config`, `aws-sdk-sqs` or `aws-smithy-mocks` (or any `aws-sdk-*`), **When** `make check-no-aws` runs, **Then** it fails and names the crate; `aws-lc-rs` and `aws-lc-sys` do not fail it.
- **Given** a dependency on `aws-config`, `aws-sdk-sqs` or `aws-smithy-mocks` (names listed one by one in `deny.toml`) added to a throw-away copy of the workspace, **When** `cargo deny` runs its bans check through `make check-security-offline`, **Then** it fails naming the crate, and on the unmodified workspace it passes.
- **Given** a tracked file outside the allow-list that contains `SQS`, `sqs_client`, `SqsSettings`, `LocalStack` or `AWS_REGION` (one fixture for each), **When** `make check-no-aws` runs, **Then** it fails and names the file and line for each fixture.
- **Given** a fixture whose `cargo metadata` output names a concrete prefixed crate such as `aws-smithy-mocks` or `aws-smithy-eventstream` (the second is absent from `deny.toml`), **When** `make check-no-aws` runs, **Then** it fails and names the crate, which shows the prefix rule is enforced by the gate and not by `deny.toml`.
- **Given** the compose files, **When** `make start` runs, **Then** no LocalStack container starts and port 4566 is not published.
- **Given** the dry run of the legacy EC2 runner, **When** `make aws-load-tests LOCAL_MODE_ENV=true` runs, **Then** it completes against the AWS CLI stub with no emulator and no Docker network.
- **Given** the database down, **When** `GET /api/health` is requested, **Then** the 500 problem names `database` only; the OpenAPI document differs from before only in the description text of the operation.
- **Given** the change, **When** `make ci` runs, **Then** coverage stays at 100 percent and no threshold changed.

**Depends on:** 12.0, 6.1

**Tasks:**

- T12.1.1 `crates/shared/infrastructure`: delete `src/messaging.rs`, `src/messaging/tests.rs`, `tests/integration/messaging.rs`; drop only its own member entries `aws-config.workspace` and `aws-sdk-sqs.workspace` from its `Cargo.toml` (the root declarations stay until T12.1.2);
  remove the module from `lib.rs` and the helpers of `tests/integration/support.rs` that name LocalStack.
- T12.1.2 `crates/internal/health-check/infrastructure`: delete `src/probe/sqs.rs`, `src/probe/sqs/tests.rs`, `tests/integration/sqs_probe.rs`; remove the `SqsProbe` export, the module line in `probe.rs`, the doc comment that names SQS and the member entries `aws-sdk-sqs.workspace`, the `test-util` dev entry and `aws-smithy-mocks.workspace` from its `Cargo.toml`;
  then, with both crates cleared, remove `aws-config`, `aws-sdk-sqs` and `aws-smithy-mocks` from the root `Cargo.toml` `[workspace.dependencies]` (`unused = "deny"`).
- T12.1.3 `crates/internal/health-check/domain`: keep `Dependency::MessageBroker` (Story 12.2 uses it); adjust the doc comment; keep its tests.
- T12.1.4 `crates/service/src/cli.rs`, `config.rs`: remove the `aws_*` and `sqs_*` arguments, `Config.sqs`, the `credentials` rule, the cross-field rule `HEALTH_PROBE_TIMEOUT` versus the SQS operation timeout and every related test in `cli/tests.rs` and `config/tests.rs`; keep the rule `HTTP_REQUEST_TIMEOUT > HEALTH_PROBE_TIMEOUT`.
- T12.1.5 `crates/service/src/bootstrap.rs`: drop the SQS client and `SqsProbe`; probes become database and cache; update `tests`; integration tests `bootstrap.rs`, `check_config.rs`, `serve.rs`, `support.rs` lose the LocalStack setup; `tests/e2e/world.rs` and `features/health_check.feature` lose the queue-unavailable scenario.
- T12.1.6 Compose and environment: remove the `localstack` service, volume and `depends_on` from `docker-compose.yml`; the AWS variables from `app` and the LocalStack override in `docker-compose.override.yml`, `docker-compose.prod.yml` (including the `AWS_REGION:?` requirement) and `docker-compose.load_test.override.yml`; the `LOCALSTACK_*` and `AWS_*` lines of `.env`; `DEPS ?= database` and `ensure-deps` in the `Makefile`; port 4566 in `.devcontainer/devcontainer.json`; the LocalStack rule in `.github/dependabot.yml`.
- T12.1.7 Legacy EC2 runner dry run: add `tests/Load/stub-aws.sh` answering the calls of `aws-execute-load-tests.sh` and `cleanup.sh` with canned values (precedent: notification-service ADR 0023); `config.sh` selects it when `LOCAL_MODE_ENV=true`; keep `AWS_CLI_IMAGE`.
- T12.1.8 `scripts/check-no-aws.sh` and Make target `check-no-aws`: reads package names from `cargo metadata --locked`, bans by prefix `aws-config`, `aws-sdk-*` and `aws-smithy-*` (not `aws-lc-*`), the rule that `deny.toml` cannot hold, then greps tracked files case-sensitively for `SQS`, `sqs_client`, `SqsSettings`, `LocalStack`,
  `AWS_REGION` with an allow-list of paths (`tests/Load/`, `docs/load-testing.md`, `docs/make-targets.md` (its `aws-load-tests` row names the cloud runner's credentials), `docs/adr/`, `specs/`, `CHANGELOG.md`, `.github/AUTORELEASE.md`, the script itself and its fixtures under `tests/CLI/bats/fixtures/`);
  `deny.toml` and `architecture.toml` name the crates in lower case and are not hits; a negative fixture for each identifier (`SQS`, `sqs_client`, `SqsSettings`, `LocalStack`) and one with `AWS_REGION` in service configuration (`.env`, a compose file, `crates/`) must still fail the gate; a fixture that names a prefixed crate absent from `deny.toml` also fails it;
  the target is added to `CI_GATES` (preflight stage), to a PR workflow job and to the verification block of `AGENTS.md`; `deny.toml` gains the exact-name bans.
- T12.1.9 Protected edits with the label of Story 12.0: `architecture.toml` loses `aws-config`, `aws-sdk-sqs` and `aws-smithy-mocks` from its `external` and `dev_external` lists and its application `forbidden_transitive` list keeps `aws-config` and `aws-sdk-sqs`, so a ban stays a ban;
  `deny.toml` gains lines, it does not only lose them: bans on the exact names of the AWS crates that `Cargo.lock` lists today (`aws-config`, `aws-credential-types`, `aws-runtime`, `aws-sdk-sqs`, `aws-sdk-sts`, `aws-sigv4`, `aws-types` and each `aws-smithy-*` crate from `aws-smithy-async` to `aws-smithy-xml`, including `aws-smithy-mocks`; not `aws-lc-*`).
  Cargo-deny `bans.deny` matches crate names exactly and takes no wildcard, so a `*` entry bans nothing; the prefix rule is enforced by the `check-no-aws` gate (T12.1.8). The template's `ignore` list is empty, so no exception is removed; update the five Bats files and `test_helper.bash` that name LocalStack or SQS;
  add Bats rows for `check-no-aws` with a negative fixture under `tests/CLI/bats/fixtures/`.
- T12.1.10 `scripts/smoke-image.sh` (Story 6.1) gains the `/api/health` 204 check against a throw-away PostgreSQL container.
- T12.1.11 `workspace.dsl`: remove the SQS wording and the `healthCheckInfrastructure -> messageBroker` relationship; the `messageBroker` system returns in Story 12.2.
- T12.1.12 Documentation: `docs/environment.md` (variables removed), `architecture.md`, `getting-started.md`, `load-testing.md`, `make-targets.md`, `operations.md`, `troubleshooting.md`, `extension-seams.md`; new `docs/adr/0013-sqs-is-removed.md` (supersedes the SQS sentences of ADR 0008 and 0012, citing notification-service ADR 0023 as precedent); a note in `docs/new-service.md` that a service that deliberately kept SQS lists the files in its `.templatesyncignore`; the SQS and LocalStack lines of `.claude/skills/testing-workflow/SKILL.md` through the documentation-sync procedure (maintainer-reviewed steering file; without it the new gate fails on that file).
- T12.1.13 `make generate-openapi-spec` and `make validate-contract-snapshots`; `make openapi-diff` reports no breaking change.
- T12.1.14 Delivery note: api-gateway-service receives this change by template-sync (its S16.1) and by the service-side migration step that T12.1.15 documents, because its ignore list keeps `bootstrap.rs` and `config.rs` out of the sync; this repository opens no pull request there.
  The same ignore list also keeps these files that still name SQS or LocalStack out of the sync, so the step edits them by hand: `crates/service/tests/integration/{bootstrap,check_config,serve,support}.rs` (each where it still names them), `docker-compose.yml`, `docker-compose.override.yml`, `docker-compose.prod.yml`, `docker-compose.load_test.override.yml`, `docs/operations.md`,
  `docs/extension-seams.md` and `.env`; `crates/shared/infrastructure/tests/integration/support.rs` is synced but differs from the template's copy (it sets `POOL_MAX_LIFETIME`), so its sync merge is by hand too.
- T12.1.15 Service-side SQS migration guide (findings 4896949067 and 4897929632), delivered with this story so that a service that syncs it can build: `docs/new-service.md` section "Migrating an existing service off SQS", in this order.
  First remove the files that the template deleted, because a sync never deletes a file: `crates/shared/infrastructure/src/messaging.rs`, `src/messaging/tests.rs`, `tests/integration/messaging.rs`, and in the health-check infrastructure crate `src/probe/sqs.rs`, `src/probe/sqs/tests.rs` and `tests/integration/sqs_probe.rs`
  (they still contain SQS and are not in the ignore list).
  Remove the line `pub mod sqs;` from `crates/internal/health-check/infrastructure/src/probe.rs`, which the ignore list keeps out of the sync and which would break the build once `probe/sqs.rs` is gone.
  `crates/shared/infrastructure/src/lib.rs` is synced, so its `pub mod messaging;` line is removed by the sync itself.
  Then remove the inherited member entries `aws-config.workspace`, `aws-sdk-sqs.workspace` (the `test-util` dev entry included) and `aws-smithy-mocks.workspace` from the member manifests (`crates/shared/infrastructure/Cargo.toml` and `crates/internal/health-check/infrastructure/Cargo.toml` in the template).
  Then remove `aws-config`, `aws-sdk-sqs` and `aws-smithy-mocks` from the root `Cargo.toml` `[workspace.dependencies]` (keep `aws-lc-rs` wherever a service declares it), because the root declarations cannot go while a member inherits them, and `deny.toml` sets `unused = "deny"` under `[bans.workspace-dependencies]` and the case-sensitive grep of `check-no-aws` does not catch them.
  Then run `cargo update --workspace` in the service and commit `Cargo.lock` (the lock is service-owned and still lists the AWS packages, so `cargo metadata --locked` would fail), then run `make check-no-aws` in the service and clear every hit in a file that the service's own `.templatesyncignore` keeps out of the sync, whatever its list holds.
  The template's list keeps `bootstrap.rs`, `config.rs`, `cli.rs`, the health-check probe files, the manifests, `.env`, `deny.toml`, `architecture.toml` and `docs/environment.md` out. api-gateway-service's list adds `crates/service/tests/integration/{bootstrap,check_config,serve,support}.rs`, the four compose files `docker-compose.yml`, `docker-compose.override.yml`,
  `docker-compose.prod.yml` and `docker-compose.load_test.override.yml`, `docs/operations.md`, `docs/extension-seams.md` and `.env`, and its `crates/shared/infrastructure/tests/integration/support.rs` is synced but diverged, so it is merged by hand.
  In `deny.toml` the step adds the AWS bans (lines added, not only removed); `architecture.toml` keeps its application `forbidden_transitive` AWS names and loses the crates from `external` and `dev_external`; api-gateway-service removes its RUSTSEC-2026-0543 exception from its own `deny.toml` together with the adapter, since that file is in its ignore list.
  The guide lists all of this with the lines to remove; Story 12.6 runs the step in the sandbox (T12.6.6).

**Files:** see tasks, `docs/new-service.md`; the `Cargo.lock` shrinks by the AWS SDK packages.

**Verification:** `make check-no-aws`, `make architecture`, `make unit-tests`, `make setup-test-db`, `make integration-tests`, `make e2e-tests`, `make tests-with-coverage`, `make validate-contract-snapshots`, `make openapi-diff`, `make docs-check`, `make validate-architecture-model`, `make bats`, `make smoke-image`, `make mutation-tests-diff`.

### Story 12.2: Kafka publisher through krafka and the company envelope

As a service developer, I want events published to Kafka through krafka behind a port with the shared envelope, a UUID v7 id and the aggregate id as key, so that Rust services speak the platform's event format (org S12.2, part 1; issue #7).

**Implements:** RST-FR-9, RST-FR-10, RST-FR-11, RST-FR-12, RST-FR-13, RST-FR-14, RST-FR-19, RST-FR-20, RST-NFR-2, RST-NFR-5, RST-NFR-7, RST-NFR-9, RST-NFR-13

**Acceptance Criteria:**

- **Given** Kafka configured and the example resource created, **When** the domain event is published, **Then** exactly one record is on `KAFKA_EVENTS_TOPIC`, its key is the aggregate id, its value validates against the vendored envelope schema, `id` is a UUID v7 and `type` is the event name.
- **Given** `KAFKA_BOOTSTRAP_SERVERS` unset, **When** the example resource is created, **Then** no Kafka client is built, the in-process bus alone runs and the health report lists only the database and the cache.
- **Given** a payload that makes the envelope larger than 64 KiB, **When** it is published, **Then** a typed error is returned before any network call and no record is sent.
- **Given** an event whose envelope, with its `audience` and its `traceparent` header value, is exactly 64 KiB, **When** the publisher encodes it, **Then** it is accepted; **When** one byte is added, **Then** the publisher returns the typed error before any network call.
- **Given** a trace context in the request, **When** the event is published, **Then** the record carries a `traceparent` header with the same trace id.
- **Given** Kafka configured and reachable and the outbox off, **When** `GET /api/health` is requested, **Then** the answer is 204 and the `message_broker` probe passed.
- **Given** Kafka configured, the outbox off and no successful broker interaction within `KAFKA_BROKER_STATE_WINDOW`, **When** `GET /api/health` is requested, **Then** the 500 problem names `message_broker`.
- **Given** the outbox on and an unreachable broker, **When** `GET /api/health` is requested, **Then** the answer is 204: an outage of Kafka does not take the API out of rotation (owner decision of 2026-12-26).
- **Given** an unreachable broker, **When** `GET /api/health` is requested 100 times, **Then** every answer arrives within `HEALTH_PROBE_TIMEOUT` and the broker received no connection from the probe.
- **Given** `KAFKA_SECURITY_PROTOCOL=sasl_ssl` without the SASL variables, **When** `service check-config` runs, **Then** it exits 2 naming each missing variable and printing no value.
- **Given** a broker with a SCRAM-SHA-512 listener over TLS and the CA in `KAFKA_TLS_CA_FILE`, **When** an event is published, **Then** it arrives.
- **Given** the same broker and a different CA in `KAFKA_TLS_CA_FILE`, **When** an event is published, **Then** the publish fails with a typed error and nothing arrives.
- **Given** the sample envelopes of notification-service and the vendored schema, **When** the conformance test runs, **Then** all validate, and a schema with a removed required field makes the test fail.
- **Given** the change, **When** `make architecture` runs, **Then** it passes: krafka appears only in `shared-infrastructure`.

**Depends on:** 12.1

**Tasks:**

- T12.2.1 Spike (first, recorded in `docs/adr/0014-kafka-through-krafka.md`): on the pinned toolchain and the exact krafka version of notification-service, prove SASL SCRAM-SHA-512, TLS with a custom CA file, record headers, acknowledgement from all replicas and a metadata refresh hook; if a capability is missing, record the fallback (upstream change, wrapper) and stop for a decision (finding F-05).
- T12.2.2 `shared-domain`: `IntegrationEvent {id: Uuid, name, aggregate_id: Uuid, occurred_at, data: EventData, audience: Option<String>, trace_parent: Option<TraceParent>}`, `EventData` (validated JSON text, size-limited), `IntegrationEventPublisher` port (`async fn publish`), typed errors (`PayloadTooLarge`, `Unavailable`); unit tests, fakes in `tests/support`.
- T12.2.3 `some-module-application`: a subscriber that maps `ExampleApiResourceCreated` to an `IntegrationEvent` (serde) and publishes through the port; failure is logged and counted, never fails the command (at-most-once direct dispatch; Story 12.8 offers the outbox, which replaces it for the events the outbox carries).
- T12.2.4 `shared-infrastructure/src/messaging/kafka/`: `config.rs` (typed settings), `envelope.rs` (encode/decode and the one size check, over the body as sent, `audience` included, plus the `traceparent` header value; the function is public to the crate family so that Story 12.8's `PgOutbox::append` calls the same one), `publisher.rs` (`KafkaPublisher`), `state.rs` (broker-state holder: last success time, last error), `tests.rs`; replaces `messaging.rs`.
- T12.2.5 `health-check-infrastructure`: `BrokerProbe` reads the holder, no I/O; wired only when Kafka is configured and the outbox is off.
- T12.2.6 `service`: `KAFKA_*` arguments and validation in `cli.rs`/`config.rs` (names and ranges of notification-service; secrets never echoed), wiring in `bootstrap.rs` (`Adapters` gains an optional publisher and the optional probe), `check-config` output, tests.
- T12.2.7 Compose: a single-node Kafka service (Apache image, KRaft, pinned by tag and digest) in `docker-compose.yml`; `DEPS ?= database kafka`; `.env` and `.env.test` hold the host listener; a test-only override with a SASL_SSL listener and a generated CA for the TLS test.
- T12.2.8 `contracts/event-envelope/`: schema copy, notification-service sample files, `SOURCE.md` with the source commit of bootstrap `contracts/event-envelope/` (or notification-service#22 until S5.2 merges, flagged); conformance test with `jsonschema` (dev dependency). While the flag stands, open a follow-up issue that replaces the copy with the bootstrap schema and records the schema's sha256 in `SOURCE.md`; the unchanged conformance test must pass against the replacement.
- T12.2.9 `workspace.dsl`: external system Apache Kafka, relationships; docs: `docs/environment.md`, `extension-seams.md` (register an adapter), `architecture.md`, `docs/adr/0014`.
- T12.2.10 `scripts/smoke-image.sh`: no change (Kafka optional).

**Files:** `crates/shared/domain/src/{event.rs,port/}`, `crates/shared/infrastructure/src/messaging/kafka/`, `crates/internal/health-check/infrastructure/src/probe/broker.rs`, `crates/service/src/{cli.rs,config.rs,bootstrap.rs}`, `docker-compose*.yml`, `.env`, `.env.test`, `contracts/event-envelope/`, `workspace.dsl`, docs.

**Verification:** `make architecture`, `make unit-tests`, `make setup-test-db`, `make integration-tests` (Kafka container), `make e2e-tests`, `make tests-with-coverage`, `make mutation-tests-diff`, `make check-security`, `make unused-dependencies`, `make validate-architecture-model`, `make docs-check`, `make check-requirements`.

### Story 12.3: `/metrics`, JSON logs and trace ids

As a service developer, I want Prometheus `/metrics`, JSON logs with the trace id and W3C trace-context propagation, so that the standard recording rules work out of the box (org S12.3).

**Implements:** RST-FR-21, RST-FR-22, RST-FR-23, RST-FR-24, RST-FR-25, RST-NFR-6, RST-NFR-8

**Acceptance Criteria:**

- **Given** a running service, **When** `GET /metrics` is requested, **Then** the answer is 200 with a Prometheus or OpenMetrics `Content-Type` and the body contains `service_build_info`.
- **Given** requests to application routes, **When** `/metrics` is read, **Then** `http_server_request_duration_seconds_bucket` exists with the labels `http_request_method`, `http_route` (the matched template) and `http_response_status_code`, and `http_server_active_requests` returns to 0 when idle.
- **Given** requests to `/ping`, `/metrics` and `/api/health`, **When** `/metrics` is read, **Then** no sample carries those routes.
- **Given** 1,000 requests to distinct unmatched paths, **When** `/metrics` is read, **Then** one series with `http_route="unmatched"` exists and the series count did not grow with the paths.
- **Given** a request with a valid `traceparent`, **When** the access line is written, **Then** the JSON line has `trace_id` equal to the header's trace id and a `span_id`.
- **Given** a request with no `traceparent` or an invalid one (wrong length, all zero, upper case), **When** the access line is written, **Then** the line has a generated 32-hex `trace_id`.
- **Given** every route of the router, **When** a request to it is made, **Then** its access line contains `trace_id`; a handler without one fails the test.
- **Given** the contract snapshots, **When** `make validate-contract-snapshots` runs, **Then** they are unchanged (`/metrics` is not in them).
- **Given** the health scenario, **When** `make smoke-load-tests` runs, **Then** the protected p99 budgets hold.

**Depends on:** 12.1, 6.1

**Tasks:**

- T12.3.1 Spike (first): build `prometheus-client` on the pinned toolchain, check licence and MSRV with `make check-security`; record the choice and the alternative in `docs/adr/0015-metrics-and-trace-context.md`.
- T12.3.2 `crates/service/src/http/metrics.rs`: registry type created in the composition root, `/metrics` handler with `Content-Type`, the recording middleware (matched path, status, active gauge, exclusion list `/ping`, `/metrics`, `/api/health`), unit tests including the cardinality test.
- T12.3.3 `crates/service/src/http/trace_context.rs`: parser and generator for `traceparent` (`uuid` with the `v4` feature supplies random bytes), tests with valid, malformed, all-zero and upper-case inputs.
- T12.3.4 `trace.rs::make_span` records `trace_id` and `span_id`; `router.rs` registers `/metrics`, the two layers in a fixed order and keeps the panic and timeout layers; `AppState` carries the registry; route-enumeration test.
- T12.3.5 `Dockerfile`/`bootstrap.rs`: `SERVICE_VERSION` and `SERVICE_REVISION` from the build arguments of Story 6.1 feed `service_build_info`; documented in `docs/environment.md`; default `unknown`.
- T12.3.6 `features/observability.feature` and `tests/e2e/steps/`: a request yields a sample and a line with `trace_id`.
- T12.3.7 `scripts/smoke-image.sh`: add the `/metrics` 200 check.
- T12.3.8 Docs: `docs/operations.md` (metrics, labels, the cross-repo label contract), `docs/architecture.md`, ADR 0015; `workspace.dsl`: Prometheus as an external system scraping the service.

**Files:** `crates/service/src/http/{metrics.rs,trace_context.rs,trace.rs,router.rs}`, `crates/service/src/bootstrap.rs`, `crates/service/Cargo.toml`, `Cargo.toml`, `features/observability.feature`, `tests/e2e/`, `scripts/smoke-image.sh`, docs.

**Verification:** `make unit-tests`, `make setup-test-db`, `make integration-tests`, `make e2e-tests`, `make tests-with-coverage`, `make mutation-tests-diff`, `make validate-contract-snapshots`, `make smoke-load-tests`, `make smoke-image`, `make check-security`, `make complexity`, `make docs-check`.

### Story 12.4: Reference deploy layout

As a service developer, I want the layout of strategy section 4.2, so that new services start in the platform shape (org S12.4).

**Implements:** RST-FR-26, RST-FR-27, RST-FR-28, RST-FR-29, RST-FR-30, RST-FR-31, RST-FR-32, RST-FR-34, RST-FR-35, RST-FR-36, RST-FR-37, RST-FR-42, RST-FR-56, RST-FR-57, RST-NFR-10, RST-NFR-12

**Acceptance Criteria:**

- **Given** the template, **When** `helm template` runs for `values-test.yaml` and `values-prod.yaml`, **Then** both render, and the output passes kubeconform and the admission fixtures run by `service-ci.yml`.
- **Given** a template file in `deploy/chart/templates/` that is not the include or a named extra, or that defines a resource outside the allow-list, **When** `make validate-chart` runs, **Then** it fails naming the file.
- **Given** a values file with a missing required value, a wrong type or a secret-looking key set in a plain file, **When** the chart renders, **Then** the render fails with the schema message.
- **Given** the values, **When** helm-unittest runs, **Then** it proves: startup and liveness on `/ping`, readiness on `/api/health`, `terminationGracePeriodSeconds` greater than `preStop` plus `SHUTDOWN_GRACE_PERIOD`, the PreSync migration Job running `migrate`, prod canary `maxUnavailable: 0` (TEST is blue-green), topic names starting with the service prefix, every rendered object name and topic prefix derived from `service.name` (none contains the chart name `service` unless it equals `service.name`), ServiceMonitor on `/metrics`, no `latest` tag, requests on every container.
- **Given** two renders of the same inputs, **When** compared, **Then** they are byte-identical.
- **Given** `Chart.yaml`, **When** `make validate-chart` runs, **Then** the dependency is pinned by version in `Chart.lock`, the digest of the pulled OCI artifact equals the one in `deploy/chart/vilna-service.digest` (a different digest fails the target), and the service name in `values.yaml` equals the repository name taken from the first present of `SERVICE_REPOSITORY`, the `upstream` remote URL, the `origin` remote URL and the last segment of `GITHUB_REPOSITORY` (with none present the target fails with a message naming all four sources; a fork whose `origin` has another name passes when `SERVICE_REPOSITORY` names the service), so the target passes in the development container, where the checkout directory is `/app`, and fails when the name differs.
- **Given** `deploy/chart/sealed/`, **When** `make secrets-scan` runs, **Then** it passes; a plain Secret manifest in the chart fails `validate-chart`.
- **Given** `deploy/routes/<service>.json` and `deploy/flags/*.yaml`, **When** the bootstrap contract lint and `flags-lint` run, **Then** both pass.
- **Given** the values, **When** rendered, **Then** every workload carries `vilna.io/owner`, `vilna.io/cost-center` and `app.kubernetes.io/part-of`, and a values file without them fails the schema.
- **Given** a rendered or declared ClusterRole, ClusterRoleBinding, wildcard Role, Role granting `secrets`, PersistentVolumeClaim, StatefulSet, CloudNativePG `Cluster`, Namespace or CRD, **When** `make validate-chart` runs, **Then** it fails naming the kind and the file, with one negative fixture per kind.
- **Given** `values-test.yaml` and `values-prod.yaml`, **When** helm-unittest runs, **Then** the PreSync migration Job and the service use the same database host value, which is exactly the read-write service of the shared CloudNativePG cluster `pg` as a fully qualified name, `pg-rw.<databases namespace>.svc` taken from a platform value of the library chart, and no value names a pooler host or derives the host from `service.name` (the database name and login do).
- **Given** `values-test.yaml` and `values-prod.yaml`, **When** helm-unittest runs, **Then** test names `databases-test`, `kafka-test` and the PriorityClass `vilna-test`, prod names `databases`, `kafka` and `vilna-prod`, and every container, hook Jobs included, sets requests and limits, because the namespace quota refuses a pod without them.
- **Given** the rendered values, **When** helm-unittest runs, **Then** every topic has replication factor 3 and minimum in-sync replicas 2 in prod and 1 and 1 in test, the pod sets no `vilna.io/egress=external` label, and the render has no Ingress, hostPort, NodePort, LoadBalancer or architecture selector (the entry is the Cloudflare Tunnel to the edge on a ClusterIP).
- **Given** `values-test.yaml` and `values-prod.yaml`, **When** helm-unittest runs, **Then** the egress selectors of the NetworkPolicy select `databases-test`, `kafka-test` and `flags-test` in test and `databases`, `kafka` and `flags` in prod (the flags selector only when `FLAGS_OFREP_URL` is set), and no test render names a prod namespace.
- **Given** the Tilt fragment, **When** Tilt includes it in bootstrap's `local/Tiltfile`, **Then** the image builds from the `prod` target and the chart deploys with `values-local.yaml`; an image without the host architecture is reported by name.

**Depends on:** 12.3, 12.2

**Tasks:**

- T12.4.1 Wait for S7.11 (library chart published, digest known); record the version and the OCI artifact digest in `deploy/chart/vilna-service.digest` (finding F-02).
- T12.4.2 `deploy/chart/Chart.yaml`, `Chart.lock`, `vilna-service.digest`, `templates/service.yaml` (the include only), `values.yaml`, `values.schema.json`, `values-local.yaml`, `values-test.yaml`, `values-prod.yaml`, `release.yaml` placeholder, `sealed/{test,prod}/README.md`.
- T12.4.3 `deploy/chart/tests/`: helm-unittest suites for the invariants listed above.
- T12.4.4 (service identity of `validate-chart`: the four sources in the order of `architecture.md` section 3, with Bats cases for each source and for none; `SERVICE_REPOSITORY` is documented as a Make and CI variable in `docs/make-targets.md`, not in the service environment table, and `docs/new-service.md` says that a service whose `upstream` remote points at the template must set it) `scripts/check-thin-chart.sh` (allow-list header, negative fixtures under `tests/CLI/bats/fixtures/`), `scripts/validate-chart.sh` running pinned containers for `helm lint`, `helm template` (test, prod, twice for determinism), kubeconform and helm-unittest, and the digest comparison of `vilna-service.digest` against the pulled artifact (with a negative fixture); Make target `validate-chart` (needs read access to the chart registry); added to `CI_GATES` in the static-analysis stage.
- T12.4.5 `deploy/routes/<service>.json` for the example API paths (not `/metrics`, `/ping`, `/api/docs`), N and N-1 compatible; format from the gateway's route-set schema (finding F-03).
- T12.4.6 `deploy/flags/test.yaml` and `deploy/flags/prod.yaml`: schema header, no flag.
- T12.4.7 `deploy/Tiltfile`: `docker_build('ghcr.io/vilnacrm-org/<service>', '.', target='prod')`, `helm()` with `values-local.yaml`, `k8s_resource` port forward 8081, a host-architecture check that prints the image name.
- T12.4.8 Docs: `docs/new-service.md` (renaming step: the value `service.name` in `values.yaml` (never the neutral `name: service` of `Chart.yaml`, which the sync owns), image repository, routes file, hosts, and the topic names, which must start with the service prefix because the `kafka-provision` Job refuses others), `docs/operations.md` (deploy layout, values layering, what the template owns and what the service owns), `docs/make-targets.md`, new `docs/adr/0016-deploy-layout.md`; `.github/` note for the workflow that publishes the chart.
- T12.4.9 `workspace.dsl`: deployment view mention of Kubernetes (container instance `service` in an `environment`) only if the existing views validate; otherwise a text note in `docs/architecture.md`.
- T12.4.10 Labels (RST-FR-56): `vilna.io/owner`, `vilna.io/cost-center`, `app.kubernetes.io/part-of` in `values.yaml` (service-owned values keep the real owner), required by `values.schema.json`, asserted in helm-unittest.
- T12.4.11 Guard kinds (RST-FR-57): extend `scripts/check-thin-chart.sh` and its negative fixtures for the eight kinds; `docs/new-service.md` states that state belongs to the platform, not to a service chart.
- T12.4.12 Database host (owner decision C4): a single platform value for the host (the key is read from `vilna-service` at start) shared by the migration Job and the service, defaulting to `pg-rw.<databases namespace>.svc` (the org runs one shared cluster `pg` per environment in the databases add-on namespace); the database name and login derive from `service.name`; helm-unittest asserts that exact host.
- T12.4.13 Platform fit (org plan 1.3, sections 3.4 to 3.9): the value names for namespaces, PriorityClass, resources, per-topic replication and egress classes are read from `vilna-service` at start (condition C-18); requests 50m CPU and 64 MiB, limits 1 CPU and 256 MiB are estimates that the P2 capacity measurement may change.
- T12.4.14 `scripts/provision-service-files.sh` and Make target `provision-service-files` (`SRC=<template checkout>`), created here so that it exists before the first sync that carries `deploy/`: POSIX shell, create-only copy of the service-owned paths with plain `cp`, no GNU-only flag;
  `deploy/verify/smoke/` is copied once the source holds it (Story 12.12); a `docs/make-targets.md` row; Bats file `tests/CLI/bats/make_provision_service_files.bats` with a case where a second run changes nothing and a case where an existing file is left untouched. T12.4.16 documents it and Story 12.6 tests it in the sandbox.
- T12.4.15 `.templatesyncignore`: add `deploy/chart/values.yaml`, `deploy/chart/values-*.yaml`, `deploy/chart/release.yaml`, `deploy/chart/sealed/`, `deploy/routes/`, `deploy/flags/` and `deploy/verify/smoke/`
  (an existing service never gets the template's ignore file, so Story 12.12 cannot add the smoke path later and a sync could replace a customized `smoke.js`). The first-sync guidance lands with the `deploy/` files, so no service can sync them without it.
- T12.4.16 `.github/TEMPLATE_SYNC_APP.md` and `TEMPLATE_SYNC_PAT.md`: a section "What the sync never touches" listing the paths, and the step for an existing service: add the same lines, `deploy/verify/smoke/` included, to its own `.templatesyncignore` before the first sync that carries `deploy/`, because the template's copy never reaches it;
  then create the service-owned files from the reference copies in a checkout of the template at the synced commit without overwriting existing ones (`make provision-service-files SRC=<template checkout>`, created by T12.4.14: `scripts/provision-service-files.sh`, POSIX shell, no GNU-only `cp` flag:
  it walks the source tree and copies each file with plain `cp` only when the destination does not exist, never touches an existing file and changes nothing on a second run, documented in `docs/new-service.md`; `cp -R --update=none` is not used, since BSD `cp` on macOS and GNU coreutils before 9.3 reject it), since the sync excludes them, except `release.yaml`,
  which an existing service receives only from its first release pull request of `service-publish.yml` (never in a human-authored pull request;
  until then a missing file counts as the null placeholder).

**Files:** `deploy/**`, `scripts/check-thin-chart.sh`, `scripts/validate-chart.sh`, `scripts/provision-service-files.sh`, `.templatesyncignore`, `.github/TEMPLATE_SYNC_APP.md`, `.github/TEMPLATE_SYNC_PAT.md`, `docs/new-service.md`, `Makefile`, `tests/CLI/bats/fixtures/`, `tests/CLI/bats/make_provision_service_files.bats`, docs.

**Verification:** `make validate-chart`, `make secrets-scan`, `make lint-repo`, `make docs-check`, `make validate-invariants`, `make bats`, `make validate-architecture-model`; `service-ci.yml` run on a generated repository (Story 12.5).

### Story 12.5: Workflows call the reusable workflows

As a release manager, I want `ci.yml` and `promote.yml` to call the bootstrap reusable workflows and the new gates to run on every pull request, so that a generated service passes `service-ci.yml` unmodified (org S12.5; `publish.yml` is Story 6.2).

**Implements:** RST-FR-33, RST-FR-38, RST-FR-42, RST-FR-55, RST-FR-59, RST-NFR-11, RST-NFR-16

**Acceptance Criteria:**

- **Given** a repository generated from the template, **When** `service-ci.yml` runs on a pull request, **Then** it passes with no edit to the generated files.
- **Given** a pull request by a human that changes `deploy/chart/release.yaml`, **When** `service-ci.yml` runs, **Then** it fails.
- **Given** a pull request that changes only code, **When** `ci.yml` runs, **Then** it calls `service-ci.yml` and does not require the release-PR rule.
- **Given** `promote.yml`, **When** it is read, **Then** it holds one job that calls `service-promote.yml` and no logic of its own, and `docs/new-service.md` and `docs/repository-settings.md` state that each service must set the repository variable `DEPLOY_ENABLED` to `true` or its scheduled and status-triggered promotion stays disabled.
- **Given** the new gates `check-no-aws` and `validate-chart`, **When** `make ci-list` and the pull-request workflows are compared, **Then** every gate is run by a pull-request workflow and no workflow runs a target outside the gate and CI-only lists.
- **Given** `AGENTS.md`, **When** `make docs-check` runs, **Then** its verification block equals `make ci-list`.
- **Given** a publish run, **When** the chart is pushed, **Then** its OCI name is the repository name, not `service`.
- **Given** `ci.yml` and `promote.yml`, **When** read, **Then** each calls its reusable workflow by 40-character SHA with the version in a comment, and the dependency bot keeps both current.
- **Given** a service pull request that changes the chart, **When** `service-ci.yml` runs, **Then** it shows the rendered manifest diff in the run summary (org S36.28).
- **Given** a service pull request, **When** `service-ci.yml` runs, **Then** the chart installs in an ephemeral k3d cluster within 15 minutes, and a failure is reproducible with `make validate-chart` (org S36.32, `docs/troubleshooting.md`).

**Depends on:** 12.4, 6.2

**Tasks:**

- T12.5.1 `.github/workflows/ci.yml`: trigger `pull_request` to `main`; one job calling `service-ci.yml` pinned by commit SHA with the version in a comment; permissions read-only; `concurrency` declared; a guard for the template itself that does not name the repository (`github.event.repository.is_template`, rule (e)).
- T12.5.2 `.github/workflows/promote.yml`: trigger `schedule` and the status event that bootstrap documents; one job calling `service-promote.yml` pinned by commit SHA with the version in a comment, with the per-repository soak value (default 2 h, never below 1 h, org FR-46) as input; `concurrency` declared; guard for the template through a repository variable (`vars.DEPLOY_ENABLED == 'true'`, unset in the template), because the `schedule` payload carries no repository object and the name may not appear (rule (e)); the variable and its required value are documented as in T12.5.6.
- T12.5.3 Add jobs for `check-no-aws` and `validate-chart` to `repository.yml` (or the matching existing workflow); update `scripts/ci/detect-changes.sh` so `deploy/**`, `contracts/**` and the new scripts trigger the jobs.
- T12.5.4 `AGENTS.md` verification block regenerated from `make ci-list` (steering file: the edit is the mechanical one that `docs-check` demands, called out in the PR); `docs/make-targets.md`; `.claude/skills/README.md` untouched unless a skill is added.
- T12.5.5 Run the bootstrap `service-ci.yml` against a repository generated from the template (the throw-away repository of Story 12.6 may be reused) and attach the run to the PR; confirm that `contracts/event-envelope/SOURCE.md` names a bootstrap commit and not notification-service#22 (the follow-up of T12.2.8 is closed), or record the blocker.
- T12.5.6 Document in `docs/repository-settings.md` the rulesets the repository needs (required workflow, App bypass for merging only), referencing bootstrap S8.3, and list the job of `ci.yml` (rule (d) requires every job of a pull-request workflow there); in `docs/new-service.md` and the same file add the step "set the repository variable `DEPLOY_ENABLED` to `true`" with the effect of leaving it unset (no scheduled or status-triggered promotion).
- T12.5.7 Record the run time of the k3d install and the rendered-diff output of the first `service-ci.yml` run in `docs/operations.md` ("First measurements"); `docs/troubleshooting.md` gets the line "k3d install failed: run `make validate-chart`" (the full table is Story 12.14).

**Files:** `.github/workflows/{ci,promote}.yml`, `.github/workflows/repository.yml`, `scripts/ci/detect-changes.sh`, `Makefile`, `AGENTS.md`, docs.

**Verification:** `make lint-actions`, `make validate-invariants`, `make docs-check`, `make ci-list`, `make lint-repo`; template CI on a generated repository.

### Story 12.6: Template-sync propagation test

As a release manager, I want a sync of the template layout into a sandbox service that leaves values and sealed files intact, so that risk R11 is closed (org S12.6).

**Implements:** RST-FR-39

**Acceptance Criteria:**

- **Given** a sandbox repository generated from the template, **When** a template change to `deploy/chart/templates/service.yaml` and to `Dockerfile` is merged and the sync runs, **Then** the sandbox receives a sync pull request containing both.
- **Given** local edits of `deploy/chart/values-test.yaml`, a file in `deploy/chart/sealed/test/` and `deploy/chart/release.yaml` in the sandbox, **When** the sync runs a second time after a further template change to `values-test.yaml`, **Then** the three files are unchanged.
- **Given** the template's `.templatesyncignore`, **When** `make docs-check` runs, **Then** it passes and lists the entries of Story 12.4's service-owned paths.
- **Given** the result, **When** recorded, **Then** the evidence names the sandbox repository, the two sync runs, the pull-request numbers and the ignore behaviour on the first sync (finding F-06).
- **Given** a template change that bumps `vilna-service`, **When** the sync runs, **Then** `Chart.yaml`, `Chart.lock` and `vilna-service.digest` of the service stay unchanged, because the service owns them and raises the version itself.
- **Given** an existing service without `deploy/chart/release.yaml`, **When** it is provisioned following `docs/new-service.md`, **Then** the provisioning pull request does not contain the file and `make validate-chart` passes with the missing file read as the null placeholder; **When** the first `service-publish.yml` run opens its release pull request, **Then** that pull request is authored by the org GitHub App, adds only `deploy/chart/release.yaml` and passes the release-file rule, and a human-authored pull request that changes the file afterwards fails.
- **Given** an existing service whose own `.templatesyncignore` predates this change (the file is itself never synced), **When** a maintainer follows `docs/new-service.md` and `.github/TEMPLATE_SYNC_APP.md`, **Then** the guides name the exact lines to add before the first sync that carries `deploy/` and the step (apart from `release.yaml`, see the criterion above) that creates the service-owned files from the reference copies in a checkout of the template at the synced commit without overwriting existing ones, and the delivery note for api-gateway-service (E16) and notification-service (E17) says so.
- **Given** a sandbox generated from the template at the commit before Story 12.1, with the template's `.templatesyncignore`, **When** the sync that carries the SQS removal merges and the migration step of `docs/new-service.md` runs, **Then** `make check-no-aws` run in the sandbox after the sync
  and after the removal of the template-deleted SQS files lists every hit in a file that the sandbox's ignore list keeps out of the sync,
  none in `messaging.rs` or the SQS probe files,
  no file under `crates/` names `sqs_client` or `SqsSettings` once those hits are cleared, `make check-no-aws` then passes, the workspace builds and `make check-security-offline` (the `cargo deny check bans` step) passes with no unused workspace dependency.

**Depends on:** 12.5

**Tasks:**

- T12.6.1 Sandbox check of the ignore entries of T12.4.15: the template's `.templatesyncignore` lists them and the sandbox sync leaves the service-owned files untouched (the entries themselves are added in Story 12.4).
- T12.6.0 Dry run without a repository: `make check-template-sync SERVICE_DIR=<checkout>` repeats both syncs on a copy of a real service and checks the criteria on the arriving files, the kept files and the provisioning step. Left for the sandbox: the runs of the action on GitHub (T12.6.2), the provisioning pull request (T12.6.4) and the migration guide (T12.6.6). The bump of `vilna-service` never arrives by sync, because `Chart.yaml`, `Chart.lock` and `vilna-service.digest` belong to the service (see `docs/new-service.md`).
- T12.6.2 Create the sandbox repository (human step: repository creation in the organization), run the sync action twice as described, capture the pull requests.
- T12.6.3 If the first sync copies `.templatesyncignore` after copying `deploy/`, decide whether the sandbox needs the ignore file in place before the first sync and document it in `docs/new-service.md` (step 3 of the guide).
- T12.6.4 Sandbox check of the existing-service guide of T12.4.16: follow `docs/new-service.md` and the two sync guides in a service created before Story 12.4, run `make provision-service-files`, and record that the provisioning pull request omits `release.yaml` and that `make validate-chart` passes.
- T12.6.5 Delete the sandbox after the evidence is attached (a human step, never an agent step).
- T12.6.6 Sandbox run of the migration guide of T12.1.15 (finding 4896949067): generate the sandbox from the template at the commit before Story 12.1, sync, follow the guide step by step, record the hits that `make check-no-aws` lists and that the build and `make check-security-offline` pass, before T12.6.5.

**Files:** `docs/new-service.md`.

**Verification:** `make docs-check`, `make lint-repo`; the sandbox runs are the evidence.

### Story 12.7: Kafka consumer, retry and dead-letter topics (repository addition, split of S12.2)

As a service developer, I want a consumer command with retry and dead-letter topics, so that a poison message never blocks a stream (org S12.2, part 2).

**Implements:** RST-FR-15, RST-FR-16, RST-NFR-9

**Acceptance Criteria:**

- **Given** `service consume --topic <t> --group <g>` and a message, **When** the handler succeeds, **Then** the offset is committed after the handler returned and the message is not redelivered.
- **Given** a handler that always fails, **When** the message is consumed, **Then** it is re-published to `<topic>.retry` with an incremented `x-attempts`, read again from `<topic>.retry` by the same consumer and handled again until `KAFKA_MAX_ATTEMPTS`, then to `<topic>.dlq` with `x-error-class`, `x-source-topic`, `x-source-partition`, `x-source-offset` and the original key, and the consumer continues with the next message.
- **Given** a DLQ record, **When** its headers are read, **Then** they contain no payload content and no secret.
- **Given** SIGTERM during processing, **When** the grace period is long enough, **Then** the current message finishes, its offset is committed and the process exits 0.
- **Given** two handlers registered for the same event name, **When** the command starts, **Then** it stops with a duplicate-handler error.
- **Given** the chart, **When** helm-unittest runs with `workers.consume` set, **Then** one worker Deployment per entry renders with one replica and the command `consume`.

**Depends on:** 12.2, 12.4

**Tasks:**

- T12.7.1 `shared-domain`: `IntegrationEventHandler` port and a registry type with duplicate detection; unit tests.
- T12.7.2 `shared-infrastructure/src/messaging/kafka/consumer.rs` and `router.rs` (retry and DLQ routing, header contract, reading the retry topic and publishing to the DLQ when `x-attempts` reaches `KAFKA_MAX_ATTEMPTS`), reusing the publisher; unit tests with fakes and integration tests with a broker (success, retry, DLQ, shutdown).
- T12.7.3 `service/src/command/consume.rs`, `cli.rs` subcommand, wiring (subscribe to `<topic>` and `<topic>.retry` with the one group), shutdown on SIGTERM within `SHUTDOWN_GRACE_PERIOD`; help text for `docs-check`.
- T12.7.4 One duplicate-tolerant example handler in the example context (an audit log line keyed by event id) to show the pattern.
- T12.7.5 `deploy/chart/values.yaml` worker example (disabled by default; the one worker reads `<topic>` and `<topic>.retry` under one group, so no second worker entry) and the helm-unittest case; `kafka.topics` includes the `.retry` and `.dlq` names.
- T12.7.6 Docs: `docs/environment.md`, `extension-seams.md` (add a consumer), `operations.md` (DLQ runbook: how to inspect and re-drive), ADR 0014 amendment.

**Files:** `crates/shared/{domain,infrastructure}`, `crates/service/src/command/consume.rs`, `deploy/chart/`, docs.

**Verification:** `make architecture`, `make unit-tests`, `make setup-test-db`, `make integration-tests`, `make tests-with-coverage`, `make mutation-tests-diff`, `make validate-chart`, `make docs-check`, `make complexity`.

### Story 12.8: Transactional outbox and relay (repository addition, split of S12.2)

As a service developer, I want an opt-in transactional outbox with a relay, so that a topic with stateful consumers is never published from a transaction that rolled back or lost after commit (org S12.2, FR-32 outbox rule).

**Implements:** RST-FR-17, RST-FR-18

**Acceptance Criteria:**

- **Given** an aggregate saved and an outbox entry appended in one transaction, **When** the transaction rolls back, **Then** neither row exists; **When** it commits, **Then** both exist.
- **Given** `OUTBOX_RELAY_ENABLED=true` and unpublished rows, **When** the relay runs, **Then** each row is published once in order per aggregate with the envelope of Story 12.2 and `published_at` is set after the acknowledgement and committed before the next row is claimed.
- **Given** a batch of at least three unpublished rows and a crash after the second publish and before its mark, **When** the relay restarts, **Then** only the second row is published again, the first is not, and its `id` is unchanged.
- **Given** two relay instances, **When** they run together, **Then** no row is claimed by both at the same time (`FOR UPDATE SKIP LOCKED`).
- **Given** `OUTBOX_ENABLED=false` and the relay disabled (defaults), **When** the service runs, **Then** no relay task starts and no query touches the outbox table.
- **Given** `OUTBOX_ENABLED=true`, `OUTBOX_RELAY_ENABLED=true` and Kafka configured, **When** one aggregate is saved and the relay runs, **Then** the topic holds exactly one record with that event id.
- **Given** `OUTBOX_ENABLED=true` and `OUTBOX_RELAY_ENABLED=false`, **When** an aggregate is saved, **Then** the outbox row is appended and stays unpublished until the relay is enabled.
- **Given** two events of one aggregate appended with the same `created_at` and a later event whose id sorts first, **When** the relay runs, **Then** they are published in append (`seq`) order.
- **Given** two transactions appending to the same aggregate, the second started after the first has appended and before it commits, **When** the second tries to append, **Then** it waits for the first to commit or roll back, so a later append is never visible to the relay before an earlier one; appends to different aggregates do not wait for each other.
- **Given** two transactions whose only locks are the advisory locks taken by `append`, each appending to the same two aggregates, one listing them in the opposite order of the other, **When** they run concurrently, **Then** both commit with no deadlock (the entries are locked in ascending key order).
- **Given** the schedule T1 holds the row lock of aggregate A and T2 that of aggregate B, T1 appends A and B (taking both advisory locks), T2 appends B and waits on advisory B, then T1 updates row B and waits on T2's row lock, **When** PostgreSQL detects the cycle, **Then** exactly one transaction is aborted with SQLSTATE `40P01`, the caller retries the whole transaction and it succeeds, and the published order per aggregate is the `seq` order (the claim of no deadlock covers only transactions without other locks).
- **Given** an event whose envelope, with `audience` and `traceparent`, is larger than 64 KiB, **When** the example repository saves the aggregate and `PgOutbox::append` runs, **Then** a typed error is returned before the transaction commits, the aggregate change and the outbox row roll back together, and nothing is stored.
- **Given** an event whose envelope, with its `audience` and its `traceparent` value, is exactly 64 KiB, **When** `PgOutbox::append` encodes it with the function the publisher uses, **Then** it is accepted by both; **When** one byte is added, **Then** both return the same typed error.
- **Given** an event with an `audience` and a trace context appended and later published by the relay, **When** the record is read from the topic, **Then** its value bytes equal the `envelope` bytes measured at append (byte for byte, `audience` included) and its `traceparent` header equals the stored value.
- **Given** a row that the broker rejects permanently, **When** the relay tries it, **Then** `last_error` and `failed_at` are set on the row, it is never claimed again, `outbox_unpublishable_events_total` is incremented once, the gauge `outbox_unpublishable_events` is 1, and the log line names the event id and the aggregate id.
- **Given** a row whose publish fails with a row-attributable retriable error on every attempt, **When** `OUTBOX_RELAY_MAX_ATTEMPTS` attempts have failed, **Then** it is parked as above, and not before.
- **Given** the broker unavailable (including a topic authorization error) for longer than `OUTBOX_RELAY_MAX_ATTEMPTS` × `OUTBOX_RELAY_INTERVAL`, **When** it returns, **Then** no row is parked and every row is published in `seq` order per aggregate.
- **Given** one parked row and no others, **When** an operator applies the audited skip of the runbook, **Then** `outbox_unpublishable_events` returns to 0, `outbox_unpublishable_events_total` is unchanged, and `failed_at` is still set on the skipped row.
- **Given** two relays that hit the same permanent error on the same row, **When** both record it, **Then** `failed_at` is written once, `outbox_unpublishable_events_total` is incremented once, one ERROR line is written, and the second recorder finds the row already parked and changes nothing.
- **Given** a parked row and later rows of the same aggregate and rows of another aggregate, **When** the relay runs, **Then** the later rows of that aggregate stay unpublished and the other aggregate's rows are published in order.
- **Given** a parked row, **When** the operator follows the runbook (republish after the fix, or the audited skip with a recorded `resolution`), **Then** the aggregate resumes in `seq` order, and a skipped row is never published.
- **Given** the migration pair, **When** `make migrate` and `make migrate-rollback` run, **Then** both succeed; `make validate-sqlx-metadata` passes.
- **Given** `OUTBOX_ENABLED=true`, the relay disabled and an unpublished backlog, **When** `/metrics` is read, **Then** `outbox_pending_events` reports the backlog; with both `OUTBOX_ENABLED=false` and `OUTBOX_RELAY_ENABLED=false` the outbox gauges are absent, and with `OUTBOX_ENABLED=false` and `OUTBOX_RELAY_ENABLED=true` the gauges `outbox_pending_events` and `outbox_unpublishable_events` are present.

**Depends on:** 12.2, 12.4

**Tasks:**

- T12.8.1 `migrations/<timestamp>_create_outbox.up.sql` and `.down.sql` (table with the `envelope bytea` column (no `payload` or `occurred_at`), the `seq` identity column, the `attempts`, `last_error`, `failed_at` and `resolution` columns and the two partial indexes of `architecture.md`, section 6); new files only.
- T12.8.2 `shared-domain`: `OutboxWriter` port and `OutboxEntry`; unit tests.
- T12.8.3 `shared-infrastructure/src/persistence/outbox/`: `PgOutbox::append(&mut Transaction, ...)` (encodes once with the shared function, stores the body bytes in `envelope` and the `traceparent` value in `trace_parent`, runs the 64 KiB check on those bytes before any insert; all entries of the transaction in one call, advisory locks in ascending key order first; a later call in the same transaction that names an aggregate whose lock the transaction does not hold, checked in `pg_locks` for its own advisory locks, is rejected with a typed error), `OutboxRelay` (claim in `seq` order of a row with no unpublished row of the same aggregate with a lower `seq`, publish the stored `envelope` bytes unchanged, mark and commit per row), integration tests including the forced crash with a batch of more than one row (drop the process between publish and mark), and a test that a second `append` in one transaction with a new aggregate returns that error.
- T12.8.4 `some-module-infrastructure`: the example repository saves the aggregate and appends in one transaction when `OUTBOX_ENABLED=true`, and in that case the direct-dispatch subscriber of T12.2.3 is not registered for the events the repository appends (the relay is their only publisher; direct dispatch is unchanged when `OUTBOX_ENABLED=false`); unit and integration tests.
- T12.8.5 `service`: `OUTBOX_ENABLED` and `OUTBOX_RELAY_*` configuration (including `OUTBOX_RELAY_MAX_ATTEMPTS`), relay task started in `serve` and stopped on shutdown; gauges `outbox_pending_events` and `outbox_unpublishable_events` and the counter `outbox_unpublishable_events_total` (registered whenever `OUTBOX_ENABLED=true` or `OUTBOX_RELAY_ENABLED=true`); `deploy/chart/values.yaml` and `values.schema.json` gain the `OUTBOX_ENABLED` and `OUTBOX_RELAY_*` values (RST-FR-27) with a helm-unittest case.
- T12.8.6 `make sqlx-prepare`, commit `.sqlx/`; `docs/operations.md` (migrations list, relay runbook including the resolution of a parked row by republish or audited skip (the skip sets `published_at`, so only `resolution` marks a skipped row and a future pruning must keep or export such rows first), and the retry of a deadlock victim by the caller), `docs/extension-seams.md`, ADR 0014 amendment.
- T12.8.7 `OutboxRelay` failure handling: error classification (broker-level, which never touches the row and never counts toward parking; row-attributable and permanent; row-attributable and retriable), the `attempts`, `last_error` and `failed_at` writes in a separate transaction that locks the row and re-checks `published_at IS NULL AND failed_at IS NULL` (the counter and the ERROR line only on the guarded transition), `OUTBOX_RELAY_MAX_ATTEMPTS`, the counter and the gauge, the ERROR log line; integration tests with a forced permanent rejection, two relays recording the same permanent error on one row, a forced run of row-attributable retriable failures, a topic authorization error and an unknown-topic error on every row (broker-level: nothing is parked, the errors are logged at ERROR), a test that the audited skip returns the gauge to 0 and leaves the counter unchanged, and a test that stops the broker for longer than `OUTBOX_RELAY_MAX_ATTEMPTS` × `OUTBOX_RELAY_INTERVAL` and checks that no row is parked and every row is published in order after it returns.

**Files:** `migrations/`, `.sqlx/`, `crates/shared/`, `crates/company-subdomain/some-module/`, `crates/service/`, docs.

**Verification:** `make architecture`, `make setup-test-db`, `make validate-sqlx-metadata`, `make integration-tests`, `make tests-with-coverage`, `make mutation-tests-diff`, `make validate-chart`, `make docs-check`, `make sqlx-prepare`.

### Story 12.9: OpenFeature client seam (repository addition, issue #13 checklist)

As a service developer, I want a feature-flag port that defaults to off and an OFREP adapter behind it, so that new behaviour ships dark and a Rust slice evaluates a flag through OFREP and returns its value (org FR-52 and the Rust criterion of org S28.3).

**Implements:** RST-FR-40, RST-FR-60

**Acceptance Criteria:**

- **Given** the port `FeatureFlags`, **When** a flag is evaluated and the provider fails or is absent, **Then** the answer is `false`.
- **Given** the public in-memory implementation `InMemoryFeatureFlags` in `shared-application`, **When** a test sets a flag, **Then** the evaluation returns it, and `make architecture` passes (the test-support layer may depend on domain crates only, so the implementation does not live in `tests/support`).
- **Given** the example context, **When** a flag-guarded branch exists in one use case (a documented example, off by default), **Then** the default behaviour is unchanged and a test covers both branches.
- **Given** a Rust slice of the example context and a stub OFREP server that answers a flag as on, **When** the slice evaluates the flag through `OfrepFeatureFlags` with `FLAGS_OFREP_URL` set, **Then** it returns the flag value `true` (the criterion of org S28.3).
- **Given** the OFREP endpoint down, slow beyond `FLAGS_OFREP_TIMEOUT` or answering an error, **When** a flag is evaluated, **Then** the answer is `false` and no request fails.
- **Given** `FLAGS_OFREP_URL` unset, **When** the service starts, **Then** it uses the default-off implementation and makes no network call; `docs/environment.md` and the chart values list both variables and `make validate-chart` passes.

**Depends on:** 12.1, 12.4

**Tasks:**

- T12.9.1 `shared-application`: trait `FeatureFlags { async fn is_enabled(&self, key: &FlagKey) -> bool }`, `FlagKey` value object, default-off wrapper; unit tests.
- T12.9.2 `InMemoryFeatureFlags` in `shared-application` (public, not test-only, so the composition root and the e2e crate can use it); wiring of `Adapters.flags`; example guarded branch.
- T12.9.3 Docs: `docs/extension-seams.md`, `docs/new-service.md` (flag files in `deploy/flags/`, code default off, change by pull request).
- T12.9.4 `OfrepFeatureFlags` in `shared-infrastructure` (`src/flags/`): one OFREP evaluation request per call with the timeout of `FLAGS_OFREP_TIMEOUT`, any failure returns off; the HTTP client crate is one already in the workspace graph or the one allow-list amendment of Story 12.0; the endpoint form and response shape are read from bootstrap S28.1 at start (architecture section 14).
- T12.9.5 Configuration and chart: `FLAGS_OFREP_URL` and `FLAGS_OFREP_TIMEOUT` in the configuration with validation, `docs/environment.md`, `values.yaml` and `values.schema.json`; the egress rule to the flag service is the platform's (the `flags` namespace class of the egress template, port 1031, org plan 3.5), documented in `docs/operations.md`.
- T12.9.6 Integration test with a stub OFREP server (on, off, error, timeout) and a Rust slice test in the example context; `workspace.dsl` relationship to the flag service (external system) if the existing views validate.

**Files:** `crates/shared/application/`, `crates/shared/infrastructure/src/flags/`, `crates/service/src/bootstrap.rs`, `crates/service/src/config.rs`, `deploy/chart/values.yaml`, `deploy/chart/values.schema.json`, `workspace.dsl`, docs.

**Verification:** `make architecture`, `make unit-tests`, `make integration-tests`, `make validate-chart`, `make validate-architecture-model`, `make tests-with-coverage`, `make mutation-tests-diff`, `make docs-check`.

### Story 12.10: PostgreSQL 19 and the direct connection (repository addition, FR-17)

As a service developer, I want local, CI and test runs on PostgreSQL 19, so that the template matches the platform's database (org FR-17, FR-14).

**Implements:** RST-FR-41

**Acceptance Criteria:**

- **Given** the compose files and `.env`, **When** `make start` runs, **Then** the database container is PostgreSQL 19.
- **Given** PostgreSQL 19, **When** `make setup-test-db`, `make integration-tests`, `make e2e-tests` and `make validate-sqlx-metadata` run, **Then** all pass.
- **Given** `docs/environment.md` and `docs/operations.md`, **When** read, **Then** they state that deployed services, the migration Job included, connect with a direct connection, no pooler, to the read-write service of the shared CloudNativePG cluster `pg` as a fully qualified name, `pg-rw.<databases namespace>.svc` and that nothing in the code depends on PgBouncer.
- **Given** a regression on 19 that does not occur on 18, **When** found, **Then** the default stays 19, the regression is fixed in code or escalated to the org plan's owners as a blocker, and nothing falls back to 18 (org FR-17 and ADR-22 put local, CI and test on 19; the 18 fallback is a prod-only gate).

**Depends on:** 12.1

**Tasks:**

- T12.10.1 `DB_VERSION` default 19 in `docker-compose.yml` and `.env`; the image tag form `postgres:19-alpine` (no digest, as the comment in the compose file explains); CI workflows that name a PostgreSQL version.
- T12.10.2 Run the DB-backed targets; fix findings only in code or in non-protected files.
- T12.10.3 Docs: `docs/environment.md`, `docs/operations.md` ("A change of the major version needs a fresh volume or `pg_upgrade`"), `docs/troubleshooting.md`.

**Files:** `docker-compose.yml`, `.env`, `.github/workflows/*.yml` (only if a version is named), docs.

**Verification:** `make setup-test-db`, `make integration-tests`, `make e2e-tests`, `make validate-sqlx-metadata`, `make smoke-load-tests`, `make docs-check`.

### Story 12.11: Verification hooks in the reference layout (org S12.11; layer 1 and the delivery contract gate)

As a service developer, I want the reference layout to declare the quality target and the verify Job inputs and to fail when a generated service drops them, so that every service made from the template meets the three-layer CD test gate (org S12.11, decision P-D6, audit row TPL-P-44).

**Implements:** RST-FR-46, RST-FR-47, RST-FR-54, RST-NFR-17, RST-NFR-18

**Acceptance Criteria:**

- **Given** a service made from the template, **When** `publish.yml` runs on a push to `main`, **Then** it passes `quality_target: ci` to the called workflow, which runs `make ci` on the exact commit before it builds the release image (the image builds inside `make ci` are checks and publish nothing), and the status `deploy/ci` reports the result (org S36.1).
- **Given** a service whose `publish.yml` has no `quality_target` input or a value other than `ci`, **When** `make validate-delivery-contract` runs, **Then** it exits non-zero and names the file and the missing declaration.
- **Given** a service whose `values-test.yaml` lacks the verify values (Job, `backoffLimit: 0`, deadline, analysis template reference, preview Service target), whose layer 2 files under `deploy/verify/` are missing or partial while `deploy/verify/layers.txt` lists layer 2, or whose `values-prod.yaml` lacks the canary smoke and the probes, declares the smoke as an Argo CD hook or places the analysis step after the final `setWeight` while the file lists layer 3, **When** `make validate-delivery-contract` runs, **Then** it exits non-zero naming the first missing item. All three layer functions and one negative fixture per layer, per hook form and for the nightly CronJob are written in this story, and each function checks only the layers that `layers.txt` lists (this story ships it with `1`; Stories 12.12 and 12.13 add `2` and `3`), so `make ci` is green after every story, and Stories 12.12 and 12.13 change only `deploy/verify/layers.txt` among protected files (one line each, under the label).
- **Given** a service whose TEST Rollout is not blue-green with `blueGreen.activeService` and `blueGreen.previewService`, whose prod Rollout is not a canary, sets `autoPromotionEnabled: false` (it must be unset or `true`), whose verify or smoke Job lacks `backoffLimit: 0` or `restartPolicy: Never` in its pod template, or has a missing or larger-than-900 `activeDeadlineSeconds`, whose prod analysis `failureLimit` is not 0, or whose Job URL is not the preview Service (TEST) or the canary Service (prod), **When** `make validate-delivery-contract` runs, **Then** it exits non-zero naming the field, with one negative fixture for each.
- **Given** a service pull request that removes a layer from `deploy/verify/layers.txt`, **When** `make validate-configuration` runs, **Then** it fails without `approved-config-change`.
- **Given** a lane script reduced to `exit 0` or `true`, **When** `make validate-delivery-contract` runs, **Then** it fails (the script must call its tool and propagate the exit code).
- **Given** a template-sync pull request that deletes the declaration or the verify values from a service, **When** `repository.yml` runs on it, **Then** the job `validate-delivery-contract` fails.
- **Given** the sandbox of Story 12.6 or a second sandbox, **When** a template change to `publish.yml` is synced, **Then** the sync pull request carries it and the service-owned values stay as they were (evidence named as in Story 12.6).
- **Given** `docs/adr/0018-delivery-test-gate.md` and `docs/operations.md`, **When** read, **Then** each test lane of the template has a named binding equivalent or an accepted residual, and the lanes that run as a subset name their full lane (mutation: the sharded full run on push to `main` and the weekly run).
- **Given** the merge commit of a pull request whose change needed the label `approved-config-change`, `openapi-diff` or `graphql-diff` approval, **When** layer 1 runs `make ci` on it, **Then** either the called workflow passes the approval switches from the merged pull request's labels or the open question Q-6 is answered in the pull request; the criterion is closed only then.

**Depends on:** 12.5, 12.6

**Tasks:**

- T12.11.1 Declaration (org T12.11.1): `publish.yml` gains `with: quality_target: ci` on the called workflow (the input name is read from bootstrap S36.1 at start; stop and record the blocker if it is not merged, see RK-9). There is no separate contract file: the declaration and the values are the contract (AD-22).
- T12.11.2 Verify values skeleton (org T12.11.2): the keys of the verify Job, its deadline and the analysis reference in `deploy/chart/values.yaml` (defaults off) and `values-test.yaml` (on); `values.schema.json` makes the render fail when the Job is enabled without a smoke script path or a deadline.
- T12.11.3 Sync test (org T12.11.3): a second sandbox repository (human step), template change to `publish.yml`, one sync, evidence recorded; delete the sandbox afterwards (human step). It uses its own sandbox so that no task depends on T12.6.5.
- T12.11.4 `scripts/validate-delivery-contract.sh` (reads files only, no network; three functions, one per layer, each run only for the layers named in `deploy/verify/layers.txt`, which this story creates with the line `1`) and Make target `validate-delivery-contract`, added to `CI_PREFLIGHT_TARGETS` and to a `repository.yml` job with the group tag of the `bats-group` matrix; the script and `deploy/verify/layers.txt` are listed in `protected-config.toml` by the request of Story 12.0, which pre-approves their creation under the label (question Q-7). This pull request is opened with a maintainer request and merges only with the `approved-config-change` label (human step); its protected-file edit is additive checks only.
- T12.11.5 `tests/CLI/bats/make_delivery_contract.bats` with the negative fixtures of all three layers, the hook form, the late analysis step, the nightly CronJob, a no-op lane, a missing or too large deadline, a `failureLimit` other than 0, a Job URL that is not the preview or canary Service, a canary TEST strategy, a missing `backoffLimit: 0`, `autoPromotionEnabled: false`, a missing `restartPolicy: Never`, a missing `blueGreen.activeService`, a canary strategy in TEST, a blue-green strategy in prod and a dropped `layers.txt` entry (a `validate-configuration` fixture against a base ref: it fails without the label; synthetic trees, valid for layers that do not exist yet) under `tests/CLI/bats/fixtures/delivery/`.
- T12.11.6 `docs/adr/0018-delivery-test-gate.md` (the decision, the three layers, the rejected options of AD-22 to AD-26, the lane table of the readiness report) and `docs/operations.md` section "Delivery test gate"; `docs/make-targets.md`; `workspace.dsl` unchanged unless a relationship is added.

**Files:** `.github/workflows/publish.yml`, `.github/workflows/repository.yml`, `deploy/chart/values.yaml`, `deploy/chart/values-test.yaml`, `deploy/chart/values.schema.json`, `scripts/validate-delivery-contract.sh`, `Makefile`, `tests/CLI/bats/make_delivery_contract.bats`, `tests/CLI/bats/fixtures/delivery/`, `docs/adr/0018-delivery-test-gate.md`, `docs/operations.md`, `docs/make-targets.md`, `AGENTS.md` (verification block: the mechanical regeneration from `make ci-list` under maintainer review, as in T12.5.4), `deploy/verify/layers.txt`.

**Verification:** `make validate-delivery-contract`, `make bats`, `make validate-chart`, `make lint-repo`, `make validate-invariants`, `make docs-check`; the sandbox sync is the evidence.

### Story 12.12: Layer 2, the verify image and the deployed lanes (repository addition, org S36.2 consumer side)

As a release manager, I want a verify Job in test that proves the deployed release before it takes traffic, so that a red smoke, Schemathesis or k6 result stops the promotion (decision P-D6 layer 2, audit row TPL-P-44).

**Implements:** RST-FR-39, RST-FR-48, RST-FR-49, RST-FR-50, RST-NFR-17, RST-NFR-18, RST-NFR-19, RST-NFR-20, RST-NFR-21

**Acceptance Criteria:**

- **Given** a release deployed in test, **When** the `prePromotionAnalysis` of the blue-green TEST Rollout runs the verify Job, **Then** the Job, aimed only at the preview Service of the new revision, first compares the revision in `service_build_info` served by that Service with the `source-sha` of `release.yaml` and fails on a mismatch, then runs the deployed smoke, Schemathesis and the k6 smoke, and exits 0 only when all three passed.
- **Given** any one lane that does not run (missing script, killed, skipped), **When** `run.sh` ends, **Then** it exits non-zero naming the lane (Bats stub for each lane).
- **Given** a service from which `deploy/verify/Dockerfile` or any lane script is removed, **When** `make validate-delivery-contract` runs, **Then** it fails naming the file (the layer 2 function written in Story 12.11, active because this story sets `deploy/verify/layers.txt` to `1 2`).
- **Given** a service with no verify Job in `values-test.yaml`, **When** the render or `make validate-delivery-contract` runs, **Then** it fails.
- **Given** a verify Job that does not end inside its deadline, **When** the analysis evaluates it, **Then** the analysis fails closed and the Rollout aborts.
- **Given** the smoke script, **When** it runs against the example service, **Then** it checks `/ping` (`pong`), `/api/health` (204), the REST create, read by id and list of `/api/example_api_resources`, and one GraphQL round trip on `POST /api/graphql`, with checks at 100 percent, and the objects it writes have names starting with `verify-` (the smoke lane only; Schemathesis writes go to the disposable test database, question Q-8).
- **Given** Schemathesis in the Job, **When** it runs, **Then** its flags equal `SCHEMATHESIS_FLAGS` of `make/gates.mk` (a Bats row compares the two) and the target is the deployed OpenAPI document.
- **Given** the k6 lane, **When** it runs, **Then** it runs the scenarios of `tests/Load/scripts/` with the smoke profile and the unchanged budgets of `tests/Load/config.json.dist`.
- **Given** the verify image, **When** `make verify-image` runs, **Then** the image builds from the `K6_IMAGE` and `SCHEMATHESIS_IMAGE` digests (a check compares them with `make/tool-versions.mk`), runs as a non-root user, answers its self-test, on the architecture of the runner (the two-architecture build is Story 24.3, which depends on this story).
- **Given** the rendered verify Job and the chart tests, **When** helm-unittest runs, **Then** it asserts `backoffLimit: 0`, `activeDeadlineSeconds` of at most 900, the preview Service as the only target, the deadline, the requests and limits, that the Job reaches no stable Service or ingress host, that the pre-promotion AnalysisTemplate has exactly one Job metric, and that the verify pod sets `restartPolicy: Never`.
- **Given** `values-test.yaml`, **When** helm-unittest renders the TEST Rollout, **Then** helm-unittest proves that the TEST render has `blueGreen.activeService`, `blueGreen.previewService` and `blueGreen.prePromotionAnalysis` and no `canary` field; `autoPromotionEnabled` is unset or `true` (promotion waits for the analysis; a failed analysis aborts the Rollout and keeps the active pods), and the strategy is rendered from the values key `rollout.strategy`, which `values.schema.json` types with an enum for each environment file.
- **Given** a k3d cluster with the TEST values installed, **When** the Rollout is created and a new revision is deployed, **Then** the Rollout is accepted with no `InvalidSpec` condition and the `previewService` has a ready endpoint of the new ReplicaSet before the analysis starts (`make rollout-accept-test`).
- **Given** a namespace other than the test namespace, **When** `guard.sh` runs, **Then** it exits non-zero and sends no request.
- **Given** the Job, **When** rendered, **Then** it sets requests, limits and `activeDeadlineSeconds` of at most 900, and the measured peak memory is recorded in `docs/operations.md`.
- **Given** `.templatesyncignore`, **When** the sandbox sync of this story runs, **Then** `deploy/verify/smoke/` is never overwritten and the other `deploy/verify/` files are updated (evidence as in Story 12.6).
- **Given** an existing service without `deploy/verify/smoke/smoke.js`, **When** it is provisioned following `docs/new-service.md`, **Then** the create-only copy (`make provision-service-files SRC=<template checkout>`, portable to macOS and Linux) of `deploy/verify/smoke/` from a template checkout at the synced commit creates the script,
  a second run changes nothing and a service-owned script is never overwritten.

**Depends on:** 12.3, 12.11

**Tasks:**

- T12.12.1 `deploy/verify/Dockerfile` (bases by digest from `make/tool-versions.mk`, non-root, no shell beyond the lane scripts, labels like the service image), `run.sh`, `guard.sh`, `revision.sh`, `schemathesis.sh`, `k6-smoke.sh`.
- T12.12.2 `deploy/verify/smoke/smoke.js`, a k6 functional script (the Gherkin suite builds its own application and database in process and cannot target a deployed release, so it stays in layer 1, AD-23).
- T12.12.3 Make targets `verify-image` (build and self-test on the runner's architecture; the two-architecture build is Story 24.3, which depends on this story) and `verify-run BASE_URL=<url>` (runs the lanes against a given URL, local reproduction); `verify-image` is added to `CI_DELIVERY_TARGETS` after `build-prod-image`.
- T12.12.4 Chart values: the TEST Rollout set to blue-green in `values-test.yaml` (`previewService`, `prePromotionAnalysis`, `autoPromotionEnabled` unset or `true`; the strategy is the values key `rollout.strategy` with an enum per environment file in `values.schema.json`, org contract O-4; value names read from `vilna-service` at start), the verify Job (`backoffLimit: 0`, `activeDeadlineSeconds` at most 900, base URL the preview Service of the new revision only), the pre-promotion analysis reference (an AnalysisTemplate with exactly one Job metric; `run.sh` runs the lanes in order inside it; the verify pod template sets `restartPolicy: Never`), deadline, requests and limits, the image reference (the digest key in `release.yaml` is read from the bootstrap workflow at start, finding O-2); `deploy/chart/tests/verify_test.yaml` (a new file; no later story edits it).
- T12.12.5 Bats tests `tests/CLI/bats/make_verify.bats` with stubbed `k6` and `schemathesis`: every lane runs, a lane not run is red, the flags equal `SCHEMATHESIS_FLAGS`, the namespace guard, the revision mismatch; `revision.sh` is called with the same Service URL as the lanes.
- T12.12.6 `.templatesyncignore`: no change; the template's copy and existing services already hold `deploy/verify/smoke/` from T12.4.15 and T12.4.16;
  add the non-overwriting copy of `deploy/verify/smoke/` to the one-time provisioning step of `docs/new-service.md` and extend the existing-service provisioning test of Story 12.6 with a service that has no script; second sandbox sync as in T12.11.3 (a third sync in the same sandbox is acceptable).
- T12.12.7 Docs: `docs/operations.md` (verify Job, how to reproduce with `make verify-run`, measured peak), `docs/new-service.md` (own smoke script), `docs/environment.md` unchanged (no service variable).
- T12.12.8 `workspace.dsl`: no change unless the verify Job is modelled; record the decision in the pull request.
- T12.12.10 Make target `rollout-accept-test` (on demand, not a gate): k3d install of the TEST values, asserts no `InvalidSpec` and a ready preview endpoint of the new ReplicaSet before the analysis; its run is recorded in `docs/operations.md`.
- T12.12.9 Set `deploy/verify/layers.txt` to `1 2`: a one-line additive edit of a protected file, in a pull request opened with a maintainer request that merges only with the `approved-config-change` label (human step).
- T12.12.11 Confirm with bootstrap (condition C-17) that the library NetworkPolicy admits the verify Job to the preview Service inside the test namespace; record the blocker in the pull request if it does not.

**Files:** `deploy/verify/**`, `deploy/chart/values-test.yaml`, `deploy/chart/tests/verify_test.yaml`, `Makefile`, `deploy/verify/layers.txt`, `tests/CLI/bats/make_verify.bats`, docs.

**Verification:** `make verify-image`, `make verify-run BASE_URL=<local url>`, `make validate-chart`, `make validate-delivery-contract`, `make bats`, `make lint-shell`, `make lint-docker`, `make schemathesis-validate`, `make smoke-load-tests`, `make docs-check`.

### Story 12.13: Layer 3 and the nightly suites (repository addition, org S36.4 consumer side)

As an SRE, I want a read-only smoke as a canary analysis step on every prod release, a one-minute probe and nightly suites in test, so that a bad release is rolled back by the canary and a slow regression is found overnight (decision P-D6 layer 3 and nightly, audit rows TPL-P-46 and TPL-P-44).

**Implements:** RST-FR-51, RST-FR-52, RST-FR-53, RST-NFR-18, RST-NFR-19, RST-NFR-20

**Acceptance Criteria:**

- **Given** a red smoke Job after a prod sync, **When** it ends, **Then** the Rollout aborts and the previous digest serves.
- **Given** a green smoke Job after a prod sync, **When** it ends, **Then** the canary continues to the next step.
- **Given** the rendered prod Rollout, **When** helm-unittest runs, **Then** the smoke is an inline `analysis` step of `strategy.canary.steps` with the Job provider and `failureLimit: 0`, placed before the final `setWeight`, the Job has `backoffLimit: 0`, `restartPolicy: Never` and `activeDeadlineSeconds` of at most 900, the prod Rollout is a replica-ratio canary with a `canaryService` (the prod render has `canary.canaryService` and `canary.steps` and no `blueGreen` field, rendered from `rollout.strategy`), addresses only the canary Service and runs `revision.sh` against it, and no resource carries an Argo CD hook annotation for the smoke.
- **Given** `values-prod.yaml` that declares the smoke as an Argo CD hook (a fixture), **When** `make validate-delivery-contract` runs, **Then** it fails.
- **Given** a k3d cluster with the prod values installed and a smoke fixture that fails, **When** the canary runs, **Then** the Rollout aborts and the previous digest serves (evidence per org S36.4 T36.4.4 and success criterion SC-12).
- **Given** a script that sends any request other than GET or HEAD, **When** `readonly.sh` runs, **Then** it exits 2 and sends nothing (Bats test with a stub `curl`).
- **Given** the canary with too little traffic to judge, **When** the analysis evaluates it, **Then** it neither stalls nor passes: the probe traffic supplies the signal and no data by the deadline aborts the Rollout (org FR-81, S36.6); the unit test renders the analysis with a zero-traffic fixture.
- **Given** the probe values, **When** rendered, **Then** `/ping` (body `pong`) and `/api/health` (204) of the prod host are requested once per minute, and three consecutive failures feed the canary analysis and the alert rule.
- **Given** `values-prod.yaml` without the canary smoke or the probe values, or `values-test.yaml` without the nightly CronJob, **When** `make validate-delivery-contract` runs, **Then** it fails naming them (the layer 3 function written in Story 12.11, active because this story sets `deploy/verify/layers.txt` to `1 2 3`).
- **Given** the nightly CronJob, **When** rendered, **Then** it exists in `values-test.yaml` only, runs the three lanes with Schemathesis at a larger example count and the `average` profile of `health`, never `stress` or `spike`, and sets requests, limits and a deadline.
- **Given** `docs/operations.md`, **When** read, **Then** it says that `make stress-load-tests` and `make spike-load-tests` stay on demand and why.

**Depends on:** 12.12

**Tasks:**

- T12.13.1 `deploy/verify/readonly.sh` (GET and HEAD only, otherwise exit 2) and `deploy/verify/postsync.sh` (the body of the smoke Job) (the read routes of the example resource and the two probes paths).
- T12.13.2 `values-prod.yaml`: `rollout.strategy` canary (`canaryService`, `steps`) and `canary.smoke` (pod template `restartPolicy: Never`; renamed from a post-sync key so that no one declares a hook) and `probes.synthetic`; the inline `analysis` step of `strategy.canary.steps` (Job provider, `failureLimit: 0`) before the final `setWeight`, which aborts the Rollout on a red Job (names read from `vilna-service` and bootstrap S36.4 at start, finding RK-9); `deploy/chart/tests/postsync_test.yaml` (a new file, with the step form, position, Service target and no-hook assertions).
- T12.13.3 `values-test.yaml`: CronJob `verify-nightly`, schedule off peak, outside the working hours, in the test namespace, profile `nightly` of the verify image.
- T12.13.4 Bats tests for `readonly.sh` and `postsync.sh` in a new file `tests/CLI/bats/make_postsync.bats` (not in `make_verify.bats`, which exists on the base ref by now and is protected); Make target `canary-abort-test` (on demand, not a gate): k3d install of `values-prod.yaml` with a failing smoke fixture, asserting the abort; its run is recorded in `docs/operations.md` as the evidence for the criterion above.
- T12.13.5 Docs: `docs/operations.md` (post-sync, probes, nightly, what a red Job means and how to roll back by hand).
- T12.13.6 Set `deploy/verify/layers.txt` to `1 2 3`: a one-line additive edit of a protected file, in a pull request opened with a maintainer request that merges only with the `approved-config-change` label (human step).

**Files:** `deploy/verify/readonly.sh`, `deploy/verify/postsync.sh`, `deploy/chart/values-prod.yaml`, `deploy/chart/values-test.yaml`, `deploy/chart/tests/postsync_test.yaml`, `deploy/verify/layers.txt`, `Makefile`, `tests/CLI/bats/make_postsync.bats`, docs.

**Verification:** `make validate-chart`, `make validate-delivery-contract`, `make verify-run BASE_URL=<local url>`, `make canary-abort-test`, `make bats`, `make lint-shell`, `make docs-check`.

### Story 12.14: Day-2 documents and the extension checklist (repository addition, audit rows TPL-P-41 and TPL-P-42)

As a service developer, I want documents that map every platform status and every CI failure to a local command and a security checklist for extensions, so that I can reproduce and fix a failure without asking the platform team (org S36.34 and S36.35, consumer side).

**Implements:** RST-FR-58, RST-NFR-22

**Acceptance Criteria:**

- **Given** `docs/operations.md`, **When** read, **Then** each status (`deploy/ci`, `deploy/verify`, `deploy/test-e2e`, the prod smoke commit status) and each Argo CD health state has the local command that reproduces it or the runbook of the org plan.
- **Given** `docs/troubleshooting.md`, **When** read, **Then** each CI job of `ci.yml`, `repository.yml`, `multi-arch.yml` and `publish.yml` maps to one make target.
- **Given** `docs/new-service.md`, **When** read, **Then** it holds a security checklist for an extension (a new secret, a new egress destination, a new image, a new data store) with the owner of each step, the step that sets the owner and cost-center values, and the step that adds the service's RTO and RPO row to the availability and recovery record (org S36.44).
- **Given** a Make target, workflow job or deploy file added by this bundle, **When** `make docs-check` runs, **Then** it passes and the new item is described in one of the three documents.

**Depends on:** 12.13, 12.5

**Tasks:**

- T12.14.1 Status-to-command and failure-to-target tables in `docs/operations.md` and `docs/troubleshooting.md`.
- T12.14.2 Security checklist and cost-center step in `docs/new-service.md`.
- T12.14.3 Link check and doc-drift run; list the new files in the documents that `docs-check` reads.

**Files:** `docs/operations.md`, `docs/troubleshooting.md`, `docs/new-service.md`.

**Verification:** `make docs-check`, `make lint-markdown`, `make lint-spelling`.

## Epic 24: Template slice of the arm64 epic: multi-arch images

Keep the multi-arch build and smoke matrix green in the template (org E24). Refines FR-39, FR-63, NFR-25.

### Story 24.3: Rust template multi-arch

As a service developer, I want rust-service-template building and smoke-testing images for linux/amd64 and linux/arm64 before any push, so that generated Rust services are multi-arch by default (org S24.3).

Why multi-arch stays: the nodes of the hosting decision (Contabo) are x86-64, so no node needs arm64. Images stay multi-arch because developers use arm64 machines and client clusters may run arm64 (org plan 3.4); the arm64 leg guards those users, and no chart value, selector or rollout step depends on it.

**Implements:** RST-FR-43, RST-FR-44, RST-FR-50, RST-NFR-3, RST-NFR-4, RST-NFR-11

**Acceptance Criteria:**

- **Given** the template, **When** the multi-arch job runs on a pull request that touches the `Dockerfile`, a manifest, `deploy/` or the smoke script, **Then** it builds the `prod` target and runs `make smoke-image` natively on `ubuntu-24.04` and `ubuntu-24.04-arm` and both pass.
- **Given** a dependency that needs a C library missing on arm64, **When** the job runs, **Then** the arm64 leg fails and names the step, and the amd64 leg's success does not mask it.
- **Given** a `FROM` whose digest is a single-architecture manifest, **When** `make check-base-images` runs, **Then** it fails naming the image and the missing platform.
- **Given** the publish path, **When** `publish.yml` runs, **Then** the images it publishes were already smoke-tested on both architectures by the called workflow (S24.2) and this repository adds no second publish step.
- **Given** `deploy/verify/Dockerfile`, **When** the multi-arch job runs, **Then** `check-base-images` covers its bases and `make verify-image` builds and self-tests it on both runners (the two-architecture criterion of the verify image, moved here from Story 12.12).
- **Given** the Tilt fragment, **When** a developer on either architecture starts it, **Then** the image builds natively and a missing architecture is reported by image name.

**Depends on:** 6.1, 12.5, 12.12

External: org S24.2 (the matrix inside `service-publish.yml`) is a hard prerequisite of the publish criterion above; the other criteria need only this repository.

Story 12.12 proves the verify image on one architecture and this story proves both, so the dependency runs from this story to Story 12.12 and never back.

**Tasks:**

- T24.3.1 `scripts/check-base-images.sh` and Make target `check-base-images`: for each `FROM` in the `Dockerfile` and each image in the compose files, run `docker buildx imagetools inspect --raw`, parse the manifest list and require `linux/amd64` and `linux/arm64`; negative fixture; added to `CI_GATES` (delivery stage) and a PR workflow job. `smoke-image` joins `CI_DELIVERY_TARGETS` after `build-prod-image` in the same change, because rule (d) of `scripts/check-invariants.sh` refuses a workflow that runs a target outside the gate set and the protected CI-only list.
- T24.3.2 `.github/workflows/multi-arch.yml`: matrix of the two runners, steps `make check-base-images`, `make build-prod-image`, `make smoke-image`, `make image-scan` on each; `fail-fast: false`; `timeout-minutes` at most 45 (the rule (a) maximum; if the arm64 leg needs longer, split the scan into its own job rather than raise it); `concurrency` declared; paths filter through `scripts/ci/detect-changes.sh`; the job listed in `docs/repository-settings.md` (rule (d)); the AGENTS.md verification block regenerated.
- T24.3.3 Confirm on the first run that `ubuntu-24.04-arm` is available for the repository (public repository assumption; finding F-07) and record the build times in `docs/operations.md` ("First measurements").
- T24.3.4 `docs/adr/0017-multi-arch-images.md`: native builds, no QEMU, the arm64 smoke is the proof; the nodes are x86-64 and arm64 stays for developers and clients; `docs/operations.md` section.
- T24.3.5 Bats rows for `check-base-images`.
- T24.3.6 Extend `check-base-images` and the matrix job to `deploy/verify/Dockerfile` and add `make verify-image` to the matrix steps.

**Files:** `scripts/check-base-images.sh`, `.github/workflows/multi-arch.yml`, `Makefile`, `scripts/ci/detect-changes.sh`, `docs/repository-settings.md`, `AGENTS.md`, docs, `tests/CLI/bats/`.

**Verification:** `make check-base-images`, `make build-prod-image`, `make smoke-image`, `make image-scan`, `make lint-actions`, `make validate-invariants`, `make docs-check`, `make bats`; the two-runner job on a pull request.

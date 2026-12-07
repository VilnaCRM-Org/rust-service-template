# Implementation readiness: the Kubernetes deploy contract of rust-service-template

Issue #13 (E12) with the template slices of E6 and E24. This file records the independent review of the bundle `specs/13-k8s-deploy-contract/` at commit `26edc428` and the corrections made to it.

Verdict: ready

Review verdict: READY WITH CONDITIONS. No finding is left unresolved: every BLOCKING and MAJOR finding was fixed in the bundle, and the minor ones were fixed or accepted with a reason. The conditions are external contracts and runtime facts that no planning edit can settle; each has an owner and a gate inside the story that needs it (section 5).

## 1. Reviewer and method

- Reviewer: an independent reviewer subagent that did not write the bundle, run by the orchestrator of the SDLC session. It replaces the author's own cross-check that this file held before.
- Inputs read in full: the seven files of the bundle; the org plan `specs/issue-307-k8s-native-platform/` of bootstrap-infrastructure (`migration-strategy.md` sections 3.9, 3.10, 4.2 to 4.4; `prd.md` FR and NFR rows that the bundle cites; `architecture.md` ADR-22; `epics.md` E12 and S24.3; `implementation-readiness-report.md`); the repository skill `.claude/skills/bmad-autonomous-planning/SKILL.md` and the plugin skill `rust-backend-sdlc/skills/bmad-autonomous-planning/SKILL.md`.
- Code checked against the claims: `Dockerfile`, the four compose files, `.env`, `.devcontainer/devcontainer.json`, `.github/dependabot.yml`, `.github/workflows/`, `Makefile`, `make/gates.mk`, `make/tool-versions.mk`, `protected-config.toml`, `architecture.toml`, `deny.toml`, `scripts/check-invariants.sh` (rules (a), (d), (e)), `.templatesyncignore`, the crates named in the tasks, `features/health_check.feature`, `tests/e2e/world.rs`, `tests/CLI/bats/`, `docs/`, and the notification-service krafka pin and `KAFKA_*` names.
- Scripted checks: requirement coverage, Given/When/Then shape of every criterion, dependency order, the plugin skill's `## Verification` commands, the readiness pattern, `markdownlint-cli2`.
- What held without change: the inventory of SQS and LocalStack files (53 tracked files, recount matches), every Make target the stories name exists, every crate path exists, the protected-file list, the `/ping` and `/api/health` behaviour, the `DB_VERSION` 16 default, the absence of `deploy/`, metrics and trace ids, the org decisions (Kafka 4 KRaft without an operator replacing SQS, PostgreSQL 19 on CloudNativePG, the `vilna-service` library chart with Rollouts canary `maxUnavailable: 0`, keyless cosign through `service-publish.yml@refs/heads/main`, `deploy/prod` promotion by the org GitHub App, `release.yaml` written only by that App).

## 2. Findings

Severity: BLOCKING stops implementation of the first stories; MAJOR would fail a gate or contradict the org plan during implementation; MINOR is a precision or completeness gap.

| ID | Severity | Artifact | Finding | Status |
| --- | --- | --- | --- | --- |
| R-01 | MAJOR | `epics.md` 6.2, 12.5; `architecture.md` section 9 | The planned guard `if: github.repository != '<owner>/<this repository>'` in `publish.yml`, `ci.yml` and `promote.yml` puts the repository name in a workflow, which rule (e) of the protected `scripts/check-invariants.sh` refuses outside the two template-sync workflows | fixed: guard on `github.event.repository.is_template` for push and pull request, a repository variable for schedule and status; criterion of 6.2 asserts rule (e) passes |
| R-02 | MAJOR | `research.md` 1.3; `architecture.md` sections 4, 11; `epics.md` 12.0, 12.1 | The allow-list request was incomplete and misplaced: the infrastructure layer allows `tokio` only as a dev dependency, yet the producer, consumer loop, metadata refresh and relay need it; the application mapping needs `serde_json`, absent from that layer's `external`; the AWS names sit in the application layer's `forbidden_transitive` list, not the domain's. A second protected request mid-story would have stopped 12.2 | fixed: request lists `tokio` and `serde_json` (infrastructure), `serde_json` (application), the correct lists for the removals, and one amendment path for spike-named crates |
| R-03 | MAJOR | `prd.md` RST-FR-40; `architecture.md` sections 4, 13; `epics.md` 12.9 | The in-memory `FeatureFlags` implementation was planned in `tests/support`, whose layer (`test-support`) may depend on domain crates only, while the port is in `shared-application`; `make architecture` would fail | fixed: `InMemoryFeatureFlags` is public in `shared-application`; criterion asserts `make architecture` |
| R-04 | MAJOR | `epics.md` 24.3; `architecture.md` section 9 | `multi-arch.yml` runs `make smoke-image`, which Story 6.1 leaves outside `CI_GATES`; rule (d) refuses a workflow target that is neither a gate nor in the CI-only list hard-coded in the protected script. New pull-request jobs must also be listed in `docs/repository-settings.md` (rule (d), required checks) | fixed: `smoke-image` joins `CI_DELIVERY_TARGETS` in 24.3; the jobs of `ci.yml` and `multi-arch.yml` are listed in `docs/repository-settings.md` by 12.5 and 24.3 |
| R-05 | MAJOR | `epics.md` 12.10; `prd.md` RST-FR-41 | The fallback "default stays the lower version" contradicts org FR-17 and ADR-22: local, CI and test run PostgreSQL 19 from P0, and the 18 fallback is a prod-only gate | fixed: the default stays 19; a regression is fixed or escalated; AD-18 states the rule |
| R-06 | MAJOR | `prd.md` RST-FR-39; `architecture.md` section 10; `epics.md` 12.6 | `.templatesyncignore` lists itself, so the template's new entries reach a new service at creation and never reach an existing one by sync; the plan claimed propagation to api-gateway-service and notification-service | fixed: guides name the lines an existing service adds before its first sync that carries `deploy/`; new criterion and task in 12.6 |
| R-07 | MAJOR | `architecture.md` section 8 | The `release.yaml` placeholder used the key `sourceSha`; strategy 4.2 and 4.3 name it `source-sha`, read by the ApplicationSet git files generator | fixed: `source-sha`, shape confirmed from `service-publish.yml` at 12.4 |
| R-08 | MINOR | `epics.md` 6.1 | Before Story 12.1 the configuration check refuses a start without `AWS_REGION`, so the first `smoke-image` with only `DATABASE_URL` would fail | fixed: dummy `AWS_REGION` until 12.1 |
| R-09 | MINOR | `epics.md` 12.2, 12.3 | Three criteria carried a second Given and Then with no When | fixed: split into separate criteria (89 criteria now) |
| R-10 | MINOR | `architecture.md` section 11 | The protected-impact table listed `.claude/settings.json` (protected) as changed in 12.4 and 12.5 without the approval story | fixed: no change planned; row split |
| R-11 | MINOR | `epics.md` 12.1 | `check-no-aws` would fail on `.claude/skills/testing-workflow/SKILL.md`, on its own script and fixtures; the grep case was unstated | fixed: skill update planned through documentation-sync, allow-list and case-sensitive grep stated |
| R-12 | MINOR | `epics.md` 6.1; `architecture.md` section 11 | A new Bats file under `tests/CLI/bats/` is not protected (only base-ref files are), and it needs a group tag of the `bats-group` matrix | fixed |
| R-13 | MINOR | `epics.md` 12.1 | Org S12.1 depends on S5.2 (envelope schema); the repository story drops it | accepted: the SQS removal reads no envelope; S5.2 stays a dependency of 12.2 |
| R-14 | MINOR | `research.md` 1.3 | Research named a cosign tool image; no gate in the template needs cosign | fixed |
| R-15 | MINOR | `epics.md` 12.8 | Outbox variables arrive after Story 12.4 maps every deployable variable to a chart value | fixed: 12.8 updates `values.yaml` and the schema and runs `make validate-chart` |
| R-16 | MINOR | `prd.md` RST-NFR-11 | Org NFR-28 requires pinned versions at least 14 days old | fixed |
| R-17 | MINOR | `epics.md` 12.5; `architecture.md` section 9 | Org FR-46 makes the soak a per-repository value of `promote.yml`; the plan said the caller holds no input | fixed |
| R-18 | MINOR | `epics.md` 24.3, 12.5 | Rule (a) caps job timeouts at 45 minutes and requires `concurrency`; a native arm64 release build plus scan may approach the cap | fixed: stated, with a split of the scan job as the remedy instead of a raised cap |
| R-19 | MINOR | `epics.md` 12.4 | The default topic `example.events.v1` lacks the service prefix that the `kafka-provision` Job demands | fixed: renaming step in `docs/new-service.md` |
| R-20 | MINOR | `architecture.md` section 8 | The cluster CA reaches pods as a ConfigMap copied by kubernetes-replicator; no value mounted it | fixed: `kafka.caConfigMap` |
| R-21 | MINOR | `prd.md` | RST-NFR-1, 2, 15, 16 refine org NFR-29, whose repository column is bootstrap only | accepted: the rules it states are this repository's own rules too (AGENTS.md) |
| R-22 | MINOR | `run-summary.md` | The repository skill asks for one subagent per stage; the author worked alone | accepted: recorded; this independent review is the compensating control |
| R-23 | MINOR | `epics.md` 24.3 | Org S24.3 depends on S24.2, which the story treated as soft | fixed: S24.2 named as a hard prerequisite of the publish criterion |

Counts: BLOCKING 0; MAJOR 7 (7 fixed); MINOR 16 (13 fixed, 3 accepted).

## 3. Coverage and shape after the fixes

| Check | Result |
| --- | --- |
| Every RST-FR (45) and RST-NFR (16) is named in the `Implements` line of at least one story | pass (script) |
| Every RST requirement names the org FR or NFR it refines, and the cited org rows say what the bundle claims | pass (R-21 accepted) |
| Every story has one `Implements`, one `Depends on`, one `**Acceptance Criteria:**` block, every criterion a Given, a When and a Then | pass: 14 stories, 109 criteria |
| Dependencies are acyclic; every dependency is an earlier story except 6.2 on 12.0 (the human-only protected request, which has no dependencies) | pass: 6.1, 6.2, 12.0 to 12.10, 24.3 |
| Every org story of E12 (S12.1 to S12.6) and the template slices of S6.1 to S6.3 and S24.3 have a repository story | pass (map in `epics.md`) |
| Nothing contradicts the org strategy (PostgreSQL 19 on CloudNativePG, Kafka 4 KRaft instead of SQS, `vilna-service`, Argo Rollouts, cosign, `deploy/prod` promotion) | pass after R-05 and R-07 |
| Plugin and repository bundle shape: seven files; PRD headings in order; `## Tech Stack` names the toolchain and crates only; `## Constraints` under 4,500 bytes with part (a) then part (b) and the ten keys; `## Epic N:` and `### Story N.M:` headings; unique ids; `Verdict: ready` line; the readiness pattern absent | pass (plugin `## Verification` commands print nothing) |
| No story plans `#[allow]`, a coverage exclusion, a mutation skip or a lowered bar; protected files change only under the approval label | pass |

## 4. Dependency order and critical path

After review round 1 of the pull request: 6.1 and 12.0 can start at once; 6.2 follows both; 12.1 follows both; after 12.1, Stories 12.2, 12.3 (also after 6.1), 12.9 and 12.10 can run in parallel under the DB rule; 12.4 follows 12.2 and 12.3; 12.7 and 12.8 follow 12.2 and 12.4. Critical path: 6.1 (1 day, longer than 12.0's half day, and a prerequisite of 12.1 together with it), 12.1, then 12.2 and 12.3 in parallel, 12.4, 12.5, then 12.6 and 24.3 in parallel (24.3 also needs 6.1). Starting 12.0 to 12.3, 12.9 and 12.10 before the org's P2 is an acceleration, consistent with the issue's criterion that api-gateway-service receives the SQS-free template before P2, and needs none of the hard external stories; 12.4, 12.7 and 12.8 wait for the library chart (C-1).

## 5. Conditions (accepted, each with an owner and a gate)

| ID | Condition | Owner | Gate |
| --- | --- | --- | --- |
| C-1 (was F-02) | Library chart `vilna-service` published with a known digest (S7.11) | bootstrap-infrastructure | Story 12.4 starts only after it |
| C-2 (was F-03) | Gateway route-set format final (S16.7) | api-gateway-service | contract lint of `service-ci.yml` in 12.4 and 12.5 |
| C-3 (was F-04) | Signatures and permissions of `service-publish.yml`, `service-promote.yml`, `service-ci.yml` merged (S6.1 to S6.3, S8.3); the release PR creates `release.yaml` when it is absent (Story 12.6) | bootstrap-infrastructure | Stories 6.2 and 12.5 stop and record a blocker if absent |
| C-4 (was F-05) | krafka 0.32.0 supports SCRAM-SHA-512 over TLS with a custom CA, headers and a metadata hook | Story 12.2 spike | first task of 12.2; fallback recorded |
| C-5 (was F-06) | First-sync behaviour of the sync action and the downstream ignore file | Story 12.6 | sandbox evidence |
| C-6 (was F-07) | `ubuntu-24.04-arm` runners available to the repository | Story 24.3 | first run |
| C-7 (was F-08) | Maintainer approves the 12.0 request, including the `scripts/check-invariants.sh` extension, or AD-13's fallback applies | maintainer | Story 12.0 criteria |
| C-8 (was F-09) | Histogram label names agreed with the recording rules (S9.2) | bootstrap-infrastructure | Story 12.3 |
| C-9 | Envelope schema S5.2 merged (12.2 may start from notification-service#22, flagged in `SOURCE.md`); a flagged copy is replaced by the bootstrap schema through a follow-up issue opened in T12.2.8 | bootstrap-infrastructure | Story 12.2 starts; Story 12.5 (T12.5.5) does not finish while the flag stands |
| C-10 | Repository variable for the schedule guard of `promote.yml` is created in each service (not in the template) and set to `true`; unset, scheduled and status-triggered promotion stay disabled | service maintainers | Story 12.5 docs and acceptance criterion |

## 6. Risks that remain (not findings)

RK-1 to RK-8 of `research.md` stand. The largest schedule effects are RK-2 (maintainer approval of protected changes, C-7) and RK-1 (library chart, C-1). Capacity: 19 planned engineer-days include 1.5 days for Stories 6.1 and 6.2 (the template slices of E6), which the org baseline of 16 days (the six stories of E12 plus S24.3) does not contain; for matching scope the plan is 17.5 days against 16, the difference being the split-out work and the repository additions named in `epics.md`.

## 7. What was not verified

Nothing was built or run: no gate that needs Docker, no krafka spike, no sync, no runner. The statements about the code were checked by reading the files named in section 1 on 2026-12-06.

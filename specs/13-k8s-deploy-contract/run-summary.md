# Run summary: planning bundle of issue #13

- Bundle directory: `specs/13-k8s-deploy-contract/` (repository rule: `specs/<issue>-<kebab-title>/`, the seven-file contract of the `rust-backend-sdlc` plugin `bmad-autonomous-planning` skill; the repository's earlier bundle `specs/rust-service-template-bootstrap/` has more files and is a different layout, so the plugin contract was used).
- Issue: VilnaCRM-Org/rust-service-template#13, "E12: Deploy contract in the Rust template: SQS removal, Kafka (#7), /metrics, chart, Tilt, workflows, multi-arch". Also covered: the template slices of E24 (S24.3, arm64) and E6 (publish workflow, consumer side). Absorbed or linked: #7 (Kafka publisher and outbox) and #12 (template-sync customization contract).
- Org source of truth (read, not changed): `specs/issue-307-k8s-native-platform/` (`migration-strategy.md`, `product-brief.md`, `prd.md`, `architecture.md`, `epics.md`, `research.md`) in VilnaCRM-Org/bootstrap-infrastructure#311. `implementation-readiness-report.md` of that folder did not exist yet when this bundle was written.
- Scope: planning only. No production code, test, configuration or protected file changed; the only new files are the seven below.
- Branch: `claude/vilnacrm-sdlc-orchestrator-xcu1qj`, created from `main` before this run with no commit beyond it; reused.
- Commit convention: `type(#13): subject`. The bundle commit `docs(#13): plan the Kubernetes deploy contract of the Rust template` was amended after the independent review (same subject); it carries the session's attribution trailers. The commit was then pushed, followed by `docs(#13): drop model names from the plan's review records`, which touched `implementation-readiness.md` and this file; the hashes below are recomputed after it.

## Artifacts

| File | Lines | sha256 (first 16 hex) |
| --- | --- | --- |
| `research.md` | 115 | `25986fa711e276a3` |
| `product-brief.md` | 67 | `804a3ef53241a079` |
| `prd.md` | 135 | `367ce5e467434ac5` |
| `architecture.md` | 247 | `10e48af0dde99b59` |
| `epics.md` | 484 | `b115693bf7be46a2` |
| `implementation-readiness.md` | 87 | `bf95e767ba74a4f8` |
| `run-summary.md` | (this file) | (in the commit) |

Hashes recomputed after review round 4 of the pull request. The hash of this file is not listed (a file cannot hold its own hash); it is in the commit.

## Counts

| Item | Count |
| --- | --- |
| Functional requirements | 45 (`RST-FR-1` to `RST-FR-45`) |
| Non-functional requirements | 16 (`RST-NFR-1` to `RST-NFR-16`) |
| Epics | 3 (6, 12, 24) |
| Stories | 14 (6.1, 6.2, 12.0 to 12.10, 24.3) |
| Tasks | 88 |
| Acceptance criteria | 109 (85 before the first review; three compound criteria split, one added to Story 12.6; two added to Story 12.8, one to Story 12.6 and one to Story 12.5 in review round 1 of the pull request; three added to Story 12.8 and one to Story 12.6 in review round 2; one added to Story 12.2 and eight to Story 12.8 in review round 3; three added to Story 12.8 in review round 4) |
| Decisions | 21 (AD-1 to AD-21) |
| Assumptions recorded | 9 in `research.md`, plus the per-story assumptions in `epics.md` |

## Stages run

| Stage (plugin command or BMAD label) | Done by | Result |
| --- | --- | --- |
| Resolve the inputs: issue #13 and #7 read with `gh api` (the `gh issue` porcelain is refused here), branch checked | the worker | issue bodies read; branch is not `main` |
| Research (`analyst`, `technical-research`) | the worker | `research.md`: code of this repository, the org plan, notification-service ADR 0023 and krafka pin as precedents |
| Brief (`create-brief`) | the worker | `product-brief.md` |
| PRD (`create-prd`) | the worker | `prd.md`, 45 FR and 16 NFR, each mapped to an org requirement |
| Architecture (`create-architecture`) | the worker | `architecture.md`, 21 decisions, protected-configuration impact table |
| Epics (`create-epics-stories`) | the worker | `epics.md`, 14 stories |
| Readiness (`implementation-readiness`) | the worker (author's cross-check) | first `implementation-readiness.md`, `Verdict: ready` with conditions F-02 to F-09 |
| Readiness: independent review | an independent reviewer subagent that did not write the bundle | done: 23 findings (BLOCKING 0, MAJOR 7 fixed, MINOR 13 fixed and 3 accepted); fixes applied to `research.md`, `prd.md`, `architecture.md`, `epics.md`; `implementation-readiness.md` rewritten; `Verdict: ready`, review verdict READY WITH CONDITIONS, conditions C-1 to C-10 |

Self-check rounds used: 1 of 5 (every check of the plugin skill's `## Verification` passed on the first full run, after two edits made during writing: a wrong cross-reference in `research.md` and a vague requirement text in `prd.md`; one markdown fix to `research.md` after the lint run, see Commands). The independent review ran the same checks again after its fixes: round 2 of 5, every check passed.

## Assumptions and decisions taken for the owner

The nine `> Assumption:` lines of `research.md` (metrics on the application port; `prometheus-client`; probe without a network call and the identifier `message_broker`; Kafka optional at run time; outbox as an opt-in seam; vendored envelope schema; EC2 load-test runner kept with an AWS CLI stub; placeholder route and flag files; native arm64 runners) are the answers a maintainer would otherwise be asked. Other decisions that a maintainer may overrule: the split of S12.2 into Stories 12.2, 12.7 and 12.8; the repository additions 12.0, 12.9 and 12.10; the default `DB_VERSION` 19; the name `release` for the publish job so that rule (a) of the invariants script allows its write permissions. Decisions added by the independent review: the template guard of the caller workflows reads `github.event.repository.is_template` (and a repository variable for `schedule`), never the repository name; `InMemoryFeatureFlags` lives in `shared-application`; `smoke-image` becomes a delivery gate; PostgreSQL 19 never falls back to 18 outside prod.

## Open questions for the orchestrator and the maintainers

1. Done: the independent review ran and its verdict is recorded above and in `implementation-readiness.md`. Conditions C-1 to C-10 stay open with their owners.
2. Bootstrap contracts needed before Stories 6.2, 12.4 and 12.5: signature of `service-publish.yml`, `service-promote.yml` and `service-ci.yml`; the per-architecture smoke command (this bundle proposes `make smoke-image IMAGE=<ref>`); the route-set format; the `flags-lint` header; the label names for the recording rules.
3. Maintainer approval of Story 12.0 (protected files) and the choice between extending `scripts/check-invariants.sh` and the fallback of AD-13.
4. Whether api-gateway-service should receive the SQS removal by template-sync only (the plan) or also directly.

## Skill triage

Every skill of `.claude/skills/` and of the `rust-backend-sdlc` plugin has a verdict. Verdicts are formed from the skill descriptions and the decision guide; a skill body was loaded only where the verdict is EXECUTE and says so. The eleven repository skills carry the same names as eleven plugin skills; the repository skill wins, so each such name is one row. Column "Planning pass" is this run; column "Implementation" is the planned use in the stories.

| Skill | Source | Planning pass | Implementation |
| --- | --- | --- | --- |
| bmad-autonomous-planning | repo + plugin | EXECUTE: both bodies read and followed; seven files, verification commands print nothing, staging dry run exit 0 | n/a |
| verification-workflow | repo + plugin | EXECUTE (partial): documentation-only change, so `make lint-repo docs-check`; Docker is unavailable, so the underlying markdownlint-cli2 ran directly on the bundle (0 issues) and `make docs-check`, which excludes `specs/`, was not run | every story ends with its `Verification` line |
| quality-standards | repo + plugin | EXECUTE (planning lens): the protected-configuration table of `architecture.md` comes from reading `protected-config.toml`, `make/gates.mk`, `make/tool-versions.mk` and `scripts/check-invariants.sh`; the skill body was not loaded | all stories: no threshold changes |
| documentation-sync | repo + plugin | NOT APPLICABLE: no command, variable, endpoint, workflow or guidance changed by a specs-only pull request | every story that adds a command, variable, gate or file |
| api-contract-development | repo + plugin | NOT APPLICABLE: no contract changed | 12.1 (description text of the health operation), 12.3 (snapshots unchanged) |
| api-resource-development | repo + plugin | NOT APPLICABLE: no route, command or migration written | 12.2 (subscriber), 12.7 (handler registry), 12.8 (migration) |
| architecture-boundary-fixer | repo + plugin | NOT APPLICABLE: `make architecture` was not run on changed code | on demand in 12.2, 12.7, 12.8 |
| architecture-model-sync | repo + plugin | NOT APPLICABLE: no crate or relationship added now; the impact on `workspace.dsl` is planned | 12.1, 12.2, 12.3, 12.4 |
| complexity-management | repo + plugin | NOT APPLICABLE: no code | 12.2, 12.3, 12.7 (consumer loop, relay) |
| load-testing | repo + plugin | NOT APPLICABLE: no scenario or budget touched | 12.3 (budgets unchanged), 12.1 (health scenario no longer calls an emulator) |
| testing-workflow | repo + plugin | NOT APPLICABLE: no test written | all code stories |
| async-runtime-safety | plugin only | NOT APPLICABLE: no async code | 12.2, 12.7, 12.8 (shutdown, cancellation, relay task) |
| bmad-fr-nfr-review-gate | plugin only | NOT APPLICABLE: runs after implementation, against the pull request | after the last story |
| bounded-context-scaffolding | plugin only | NOT APPLICABLE: every context the plan needs exists in `[workspace].members`, so no scaffold story (story-1 rule) | none |
| cache-management | plugin only | NOT APPLICABLE: no cache change | none |
| clean-architecture-llm | plugin only | NOT APPLICABLE: no LLM module | none |
| code-organization | plugin only | NOT APPLICABLE: no code placed | 12.2, 12.3 (module placement of `architecture.md` section 4) |
| code-review | plugin only | NOT APPLICABLE: no review comments yet | when the pull request is reviewed |
| configuration-management | plugin only | NOT APPLICABLE: no configuration written | 12.1, 12.2, 12.8 (variables added and removed) |
| database-migrations | plugin only | NOT APPLICABLE: no migration written | 12.8 |
| dependency-policy | plugin only | NOT APPLICABLE: no dependency changed | 12.0 (policy files), 12.1, 12.2, 12.3 |
| documentation-creation | plugin only | NOT APPLICABLE: the bundle is not project documentation | none |
| implementing-ddd-architecture | plugin only | NOT APPLICABLE: no domain code | 12.2, 12.7, 12.8, 12.9 (ports and values) |
| observability-instrumentation | plugin only | NOT APPLICABLE: no instrumentation written | 12.3 |
| query-performance-analysis | plugin only | NOT APPLICABLE: no query written | 12.8 (relay claim query) |
| rust-error-handling | plugin only | NOT APPLICABLE: no error type written | 12.2, 12.7, 12.8 |
| security-audit | plugin only | NOT APPLICABLE: no code to audit; TLS, SCRAM and secret handling are planned | 12.0, 12.2, 12.4 |
| service-scaffolding | plugin only | NOT APPLICABLE: no new service is created | none |

Not skills: `AI-AGENT-GUIDE.md` and `SKILL-DECISION-GUIDE.md` (read through the list of skills only).

## Commands run and results

| Command | Result |
| --- | --- |
| `git status`, `git branch -a`, `git log main..HEAD` | branch `claude/vilnacrm-sdlc-orchestrator-xcu1qj`, clean tree, no commit beyond `main` |
| `gh api repos/VilnaCRM-Org/rust-service-template/issues/7` and `/13` | bodies read |
| Verification commands of the plugin skill (seven files, four PRD headings, Tech Stack, `## Constraints` 2,119 bytes, part order, story, `Depends on` and criteria counts 14, 14, 14, no duplicate id, `Verdict: ready`, verdict pattern) | no output: every check passed |
| `markdownlint-cli2` with the repository rules (copy of `.markdownlint-cli2.yaml` without the `specs/**` ignore) | first run: 8 MD028 findings in `research.md` (blank lines inside the blockquote of the assumptions); fixed; second run: 0 issues in 6 files |
| `scripts/stage-planning-artifacts.sh specs/13-k8s-deploy-contract --dry-run` | exit 0; six `WOULD: stage` lines (prd, architecture, epics, readiness, brief, research as technical-research); nothing written |
| `make check-commit-message COMMIT_TITLE=...` | exit 0 for `docs(#13): plan the Kubernetes deploy contract of the Rust template`; exit non-zero for a title without the form |
| Independent review: plugin `## Verification` commands, requirement-coverage and Given/When/Then script, readiness pattern | no output after the fixes; 61 of 61 requirements covered; 14 stories, 89 criteria, each with Given, When and Then |
| Independent review: `markdownlint-cli2` with the repository rules (copy of `.markdownlint-cli2.yaml` without the `specs/**` ignore) | see the result line below the table |
| `make docs-check`, `make lint-repo`, any gate that needs Docker | not run: Docker is not reachable in this environment; `specs/` is excluded from `docs-check`, Prettier, typos and the repository markdownlint configuration |

Result of the review's lint run: `markdownlint-cli2` v0.24.0 on the seven files, 0 issues.

## Next step

1. Independent review of the bundle: done.
2. The orchestrator pushes the branch and opens the pull request for #13, serially with the other repositories.
3. After the review and the merge: `/rs-sdlc-implement` on Stories 6.1 and 12.0 (independent), then 12.1.

## Review round 1 (PR #14)

Twelve review comments were checked against the bundle and the repository. All twelve were valid in substance. Added or changed: four criteria (two in Story 12.8, one in Story 12.6, one in Story 12.5; 93 criteria in all), one decision (AD-21, 21 in all), no task added or removed (87 tasks).

| Comment id | File | Verdict | What changed |
| --- | --- | --- | --- |
| 4817928400 | `architecture.md` | VALID | Constraint on protected files now names the edits of Story 12.1 as section 11 lists them (removal of the AWS entries of `architecture.toml`; the AWS bans in `deny.toml`; removals and added rows in the Bats files on the base ref) next to the additions of Story 12.0. Round 2 (reply 4817981555): section 11 now assigns the `deny.toml` AWS bans to Story 12.1, matching T12.0.1 and T12.0.2, and the rule permits them. |
| 4817928403 | `architecture.md` | VALID | The relay claims, publishes, marks and commits one row per transaction, so a crash repeats one row; `RST-FR-18`, the Story 12.8 criteria and T12.8.3 use a batch of more than one row in the forced-crash test. |
| 4817928408 | `architecture.md` | VALID | Section 10 and Story 12.6 (criterion, T12.6.4) add the one-time provisioning of the service-owned files from a checkout of the template at the synced commit, without overwriting. `Chart.lock` and `vilna-service.digest` leave the ignore list and are synced with `Chart.yaml`, whose chart name is now the neutral `service` (the service name is a value in `values.yaml`); a new Story 12.6 criterion and T12.6.2 cover a `vilna-service` bump through sync. The neutral name is published under the repository name by `service-publish.yml` (external-contracts row, Story 12.5 criterion, AD-21 with its fallback); object names derive from `service.name` (Story 12.4 criterion, T12.4.8). |
| 4817928410 | `epics.md` | VALID | T12.1.8 adds `docs/make-targets.md` to the allow-list and requires a negative fixture with `AWS_REGION` in service configuration; `RST-FR-7` aligned. |
| 4817928411 | `epics.md` | VALID | The consumer reads `<topic>` and `<topic>.retry` under one group and publishes to the DLQ when `x-attempts` reaches the limit; `RST-FR-15`, `RST-FR-16`, `architecture.md` section 6, the Story 12.7 criterion and T12.7.2, T12.7.3, T12.7.5 updated. |
| 4817928414 | `epics.md` | VALID | Dependencies: 12.7 and 12.8 on 12.4, 12.1 on 6.1, 6.2 on 12.0; the dependency paragraph and the dependency check row of `implementation-readiness.md` follow. |
| 4817928418 | `epics.md` | VALID | New switch `OUTBOX_ENABLED` (default `false`) for the writer; `OUTBOX_RELAY_ENABLED` controls only publishing; with the outbox on, direct dispatch (T12.2.3) is not registered for the appended events (T12.8.4, `RST-FR-17`), and a Story 12.8 criterion requires exactly one topic record per event; PRD, architecture, research assumption, criteria and tasks aligned. |
| 4817928423 | `implementation-readiness.md` | VALID | Critical path replaced: 12.0, 12.1, then 12.2 and 12.3 in parallel, 12.4, 12.5, then 12.6 and 24.3 in parallel. |
| 4817928436 | `implementation-readiness.md` | VALID | T12.2.8 opens a follow-up issue to replace a flagged copy of the envelope schema; T12.5.5 checks it; C-9 names that gate. |
| 4817928443 | `implementation-readiness.md` | VALID | Story 12.5 criterion, T12.5.2 and T12.5.6 require documenting `DEPLOY_ENABLED=true`; C-10 states the effect of leaving it unset. |
| 4817928446 | `implementation-readiness.md` | VALID | The per-story estimates total 19, not 19.5; corrected in `epics.md` and section 6 of `implementation-readiness.md`. |
| 4817928452 | `prd.md` | VALID | `RST-FR-26`, the architecture, Story 12.4 criterion, T12.4.1, T12.4.2, T12.4.4 and the sync ownership (synced with `Chart.yaml`) record and verify the OCI artifact digest in `deploy/chart/vilna-service.digest`, apart from `Chart.lock`. |

## Review round 2 (PR #14)

Six review comments were checked against the bundle and the repository, and a seventh point raised on the outbox comment was added to the first of them. All were valid. Added or changed: four criteria (three in Story 12.8, one in Story 12.6; 97 criteria in all), no decision, no task added or removed (87 tasks).

| Comment id | File | Verdict | What changed |
| --- | --- | --- | --- |
| 4819101764 | `architecture.md` | VALID | `.devcontainer/devcontainer.json` mounts the checkout at `/app` (`workspaceMount`, `workspaceFolder`), so a name taken from the checkout directory is `app` there. `validate-chart` now compares the service name with the repository name from the `origin` remote URL (or the last segment of `GITHUB_REPOSITORY` without a remote; with neither, the target fails naming both sources); the Story 12.4 criterion matches. |
| 4819101769 | `architecture.md` | VALID | No outbox exists in the code yet (only the design in `docs/extension-seams.md`), so there is no schema to reuse. The table gains `seq bigint generated always as identity`; the claim orders by `seq` and the earlier-row check compares `seq` of the same aggregate; the index is `(aggregate_id, seq)` on the unpublished rows. `prd.md` (`RST-FR-18`), T12.8.1 and T12.8.3 aligned; a second partial index `(seq)` serves the claim; a Story 12.8 criterion covers equal `created_at`. |
| 4819101769 (added point) | `architecture.md` | VALID | The earlier-row check sees only committed rows. `PgOutbox::append` now takes a transaction-scoped advisory lock keyed by `aggregate_id` as its first statement, so writers of one aggregate are serialised until commit and, because `seq` is assigned after the lock is held, commit order equals `seq` order for the aggregate. A Story 12.8 criterion covers the wait; `RST-FR-18` and T12.8.3 state it. Appends take all entries of a transaction in one call and lock the distinct keys in ascending order, so two multi-aggregate transactions cannot deadlock (Story 12.8 criterion). |
| 4819101773 | `architecture.md` | VALID | `release.yaml` leaves the human provisioning pull request. The independent review found that no step makes the App open a special pull request, so the existing path is used: the first `service-publish.yml` run's release pull request creates the file (App-authored, changes only that file, so the rule already admits it); until it merges, a missing file counts as the null placeholder for `validate-chart` and the values schema. `prd.md` (`RST-FR-33`), section 10, T12.6.4 and the Story 12.6 criterion (testable: passes `validate-chart` without the file; the release pull request adds it and passes the rule) updated. |
| 4819101776 | `epics.md` | VALID | `outbox_pending_events` is registered whenever `OUTBOX_ENABLED=true`, independent of the relay switch, and refreshed by its own small task; `architecture.md` (outbox paragraph and metrics table), `prd.md` (`RST-FR-23`), T12.8.5 and the criterion at the end of Story 12.8 aligned. |
| 4819101784 | `implementation-readiness.md` | VALID | Story 12.1 depends on 12.0 (0.5 day) and 6.1 (1 day); 6.1 is the longer prerequisite, so the critical path starts with 6.1. |
| 4819101789 | `implementation-readiness.md` | VALID | The 19 days include 1.5 days for Stories 6.1 and 6.2, which the 16-day org baseline does not; both texts state it and give 17.5 days for matching scope. |

## Review round 3 (PR #14)

Three review points were checked against the bundle. All were valid. Added: nine criteria (one in Story 12.2, eight in Story 12.8; 106 criteria in all) and one task (T12.8.7; 88 tasks in all). No decision changed.

| Point | File | Verdict | What changed |
| --- | --- | --- | --- |
| Oversized event blocks its aggregate (major) | `prd.md` RST-FR-17, RST-FR-18; `architecture.md` section 6; Stories 12.2 and 12.8 | VALID | The 64 KiB check lived only in the publisher, so an event could commit with its aggregate and then block every later row of that aggregate. `PgOutbox::append` now calls the same encoding function as the publisher (so `audience` and the `traceparent` value count) and returns a typed error before the caller's transaction commits. A broker-level failure (no connection, timeout, no leader, not enough replicas, a topic authorization or unknown-topic error, broker reported failing; the configuration errors are also logged at ERROR, because every event goes to the one configured topic and the error hits every row) ends the cycle without touching the row and never counts toward parking, so events committed during an outage are delivered when the broker returns; only row-attributable failures count. A row the relay still cannot publish is parked: `attempts`, `last_error`, `failed_at` and `resolution` columns, `OUTBOX_RELAY_MAX_ATTEMPTS` (default 10), the counter `outbox_unpublishable_events_total`, the gauge `outbox_unpublishable_events` (rows with `failed_at` set and `published_at` null, so an audited skip, which keeps `failed_at` as audit, clears the alert) as alert source (alert rule requested from bootstrap, section 14), an ERROR log line. A parked row keeps blocking its aggregate; other aggregates continue; the runbook offers republish after the fix or an audited skip (a skipped row carries `published_at`, so only `resolution` marks it, and pruning must keep or export such rows). One Story 12.2 criterion (the limit is the same in both paths) and five Story 12.8 criteria (append rejection with rollback, permanent rejection, bounded transient attempts, blocking scope, runbook resolution); T12.2.4, T12.8.1, T12.8.3, T12.8.5, T12.8.6 updated and T12.8.7 added. |
| No-deadlock claim too wide (minor) | `architecture.md` section 6; Story 12.8 | VALID | The claim is limited to transactions whose only locks are the advisory locks of `append`. The schedule in which a transaction that also holds aggregate-row locks is chosen as a deadlock victim (SQLSTATE `40P01`) is stated, with the rule that the caller retries the whole transaction; a new Story 12.8 criterion tests it and the existing criterion is narrowed. |
| Service identity of a renamed fork (minor) | `architecture.md` section 3; Story 12.4 | VALID | Precedence: `SERVICE_REPOSITORY`, then an `upstream` remote, then `origin`, then the last segment of `GITHUB_REPOSITORY`; the failure message names all four. The Story 12.4 criterion and T12.4.4 (Bats case per source) updated; `SERVICE_REPOSITORY` is a Make and CI variable documented in `docs/make-targets.md`, and `docs/new-service.md` tells a service whose `upstream` points at the template to set it. |

## Review round 4 (PR #14)

Review 6214113119 raised four points, all valid. Added: three criteria in Story 12.8 (109 criteria in all; the Story 12.2 boundary criterion was narrowed, not added); no task added or removed (88 tasks).

| Point | File | Verdict | What changed |
| --- | --- | --- | --- |
| Story 12.2 cannot test `PgOutbox::append` (major) | `epics.md` Stories 12.2 and 12.8 | VALID | Story 12.2 keeps only the publisher boundary (exactly 64 KiB accepted, one byte more rejected before any network call); the shared check is exported for Story 12.8, whose new criterion tests that the publisher and `PgOutbox::append` accept and reject the same boundary. T12.2.4 and T12.8.3 adjusted. |
| The relay could not publish what append measured (major) | `architecture.md` section 6; `prd.md` RST-FR-17; Story 12.8 | VALID | The row did not store `audience`, and a JSONB payload could change the body. The table now holds `envelope bytea` (the encoded body, `audience` included, stored unchanged) and `trace_parent` (captured at append from the current span); `payload` and `occurred_at` are dropped. The size check runs on those bytes; the relay publishes them unchanged with the aggregate id as key and the stored `traceparent` header. A new criterion checks that the record bytes equal the bytes measured at append. T12.8.1 and T12.8.3 updated. |
| Gauge absent when only the relay is enabled (major) | `architecture.md` sections 6 and 7; `prd.md` RST-FR-23; Story 12.8 | VALID | `outbox_pending_events`, `outbox_unpublishable_events` and `outbox_unpublishable_events_total` are present when `OUTBOX_ENABLED=true` or `OUTBOX_RELAY_ENABLED=true`. The existing criterion now covers both switches off (absent) and writer off with relay on (present); T12.8.5 aligned. |
| Two relays record the same permanent error (minor) | `architecture.md` section 6; Story 12.8 | VALID | The recording transaction locks the row (`SELECT ... FOR UPDATE`) and re-checks `published_at IS NULL AND failed_at IS NULL`; `attempts`, `last_error`, `failed_at`, the counter and the ERROR line are written only on that guarded transition, so the counter is incremented once per parked row. A new criterion covers two relays; T12.8.7 updated. |

Consistency edits after the approval of round 4 (no count changes): in `architecture.md` section 6 and `prd.md` RST-FR-18 the relay no longer lists an encode error, because it publishes the stored bytes and `PgOutbox::append` rejects encode errors; the row-attributable and permanent failures are now "a stored envelope that the broker rejects as invalid or too large". Section 7 states that the `traceparent` of a relayed record is the value captured at append, forwarded unchanged. `prd.md` RST-FR-23 names the three outbox metrics (`outbox_pending_events`, `outbox_unpublishable_events`, `outbox_unpublishable_events_total`) in its presence rule.

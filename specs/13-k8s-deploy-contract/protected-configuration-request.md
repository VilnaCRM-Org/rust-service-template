# Request: change of protected configuration (Story 12.0)

**Status: approved by the owner and applied on 2026-12-24**, with the five permissions below. The text and the patch stay as the record of what was asked.

The deploy contract needs changes to files that `protected-config.toml` guards. Only a maintainer may approve them, so this pull request does **not** contain them. The exact change is in [`protected-configuration.patch`](protected-configuration.patch). Until it is applied, the checks in the last table are red by design.

## What to approve

| File | Change | Reason |
| --- | --- | --- |
| `architecture.toml` | infrastructure may use `krafka`, `open-feature`, `open-feature-ofrep`, `tokio`; application may use `serde_json` (tests: `jsonschema`); the AWS crates leave the lists; `krafka` is forbidden in domain and application | Kafka, outbox and feature flags; no AWS |
| `deny.toml` | bans the 21 AWS crates by name (`aws-lc-*`, the TLS library, stays allowed); ignores RUSTSEC-2026-0542 (humantime) and RUSTSEC-2026-0543 (chrono) until 2027-06-30 | an AWS dependency cannot return; both crates are unmaintained with no patched version: `humantime` is a direct runtime dependency of the service since before this change (durations in `config.rs`, times in the event envelope and the audit log) and `cucumber` needs it too; `chrono` comes with `open-feature-ofrep`. Moreover, `deny.toml` as it is would fail on them on `main` too (read from the lock file; `cargo deny` was not run) |
| `.trivyignore` | accepts CVE-2026-146838 (glibc in the base image) until 2027-01-22 | Debian 13 has no fix yet. The entry and its reason are those of user-service: the flaw needs the character set CP1255, and the service sets no locale |
| `scripts/check-invariants.sh` | rule (a): a job that calls a workflow of bootstrap-infrastructure at a full commit SHA needs no `timeout-minutes` | GitHub refuses the key on such a job; every other job still needs it |
| `protected-config.toml` | guards the six new gate scripts and `deploy/verify/layers.txt` | nobody can weaken the new gates without the label |
| `tests/CLI/bats/make_{execution_mode,general,lifecycle,load_tests,security}.bats` | LocalStack and `AWS_REGION` expectations become Kafka ones or go | LocalStack is removed |

No threshold, budget, lint level or existing ban changes. The two advisory exceptions and the one image exception are the only loosening.

## How to apply it

From a checkout of the branch of this pull request:

```bash
git apply specs/13-k8s-deploy-contract/protected-configuration.patch
```

Then review the change, commit it, push it, and set the label `approved-config-change` on the pull request.

After that, remove the entries of those five Bats files from the allow-list of `scripts/check-no-aws.sh` where they no longer name AWS.

## A permission to add by hand

`make_general.bats` wants every gate of `make ci-list` on the allow-list of `.claude/settings.json`, so that a coding agent runs it without a prompt. That file sets what agents may do, so the patch leaves it out and a maintainer decides. The five entries are:

```json
"Bash(make check-no-aws:*)",
"Bash(make validate-delivery-contract:*)",
"Bash(make validate-chart:*)",
"Bash(make check-base-images:*)",
"Bash(make smoke-image:*)"
```

## Decide

Each row can be refused on its own. The effect of a refusal:

- `architecture.toml`: the Kafka, outbox and flag adapters cannot be merged.
- `check-invariants.sh`: `publish.yml` and `service-ci.yml` cannot call the organisation workflows.
- `deny.toml`: `make check-no-aws` still refuses AWS crates by prefix, but `cargo deny` stays red on the two advisories.
- `.trivyignore`: the image scan stays red until Debian publishes a fix.
- `protected-config.toml`: the new gates work, but any pull request can change them.

## Red until it is applied

| Check | Why |
| --- | --- |
| `make architecture`, the test of xtask that reads the real workspace, and the test "new-context creates three crates and the gates of the workspace still pass" of `make_scaffolding.bats` and "pre-commit passes" of `make_quality_gates.bats` | the new crates are not on the allow-lists |
| coverage, and the tests G14 and G15 of `make_tests.bats` | their tools stop at that failing xtask test, so CI measures no coverage until then |
| `make validate-invariants`, and `check_invariants_calls.bats` | the two reusable-workflow jobs have no timeout |
| the five Bats files above | they expect LocalStack |
| the test "every target of make ci-list runs without a prompt" of `make_general.bats` | the five entries for `.claude/settings.json` are missing |
| `cargo deny check advisories` | the two unmaintained crates |
| the image scan, also inside both `Native image` jobs | CVE-2026-146838 has no fix |

## Not in the request

The load-test runner on EC2 (`make aws-load-tests`) stays as it is: removing it also needs changes to `make/tool-versions.mk`, `.claude/settings.json` and more Bats files. Its local dry run no longer works, because it needed LocalStack. Removing the runner is a separate decision.

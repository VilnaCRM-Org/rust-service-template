# Deployment

The template ships the deploy contract of the VilnaCRM k3s platform: a thin Helm chart over the library chart `vilna-service`, and workflows that call the organisation's reusable workflows. The platform (bootstrap-infrastructure) owns the cluster, the database, Kafka, the edge and the promotion.

## Files

| Path | Content |
| --- | --- |
| `deploy/chart` | the chart: identity (`Chart.yaml`), values, schema, tests and the release record `release.yaml` |
| `deploy/chart/templates` | one include of the library and the named extras (migration Job, workers) |
| `deploy/routes/service.json` | the public routes, for the API gateway |
| `deploy/flags` | feature flag files for test and prod |
| `deploy/kafka/topics.yaml` | the topics the platform creates |
| `deploy/Tiltfile` | the chart on a local cluster: `tilt up -f deploy/Tiltfile` |
| `deploy/verify/layers.txt` | the layers of the delivery contract that are checked (only `1` exists) |

## Who owns what

The template owns the templates, the schema, the Tiltfile, the workflows and the check scripts; the template sync updates them. A service owns everything the sync ignores: `Chart.yaml`, `Chart.lock`, `vilna-service.digest`, the values files, the chart tests, `release.yaml`, the routes, the flags and the topics. See the sync guides for a service that predates `deploy/`.

## Rename the chart

The publish workflow refuses a chart whose name is not the repository name, and `make validate-chart` checks it, so a new repository must rename the chart first. From the repository root, with the lower-case repository name in `NAME`:

```sh
NAME=my-service
grep -rl rust-service-template deploy | xargs sed -i.bak "s/rust-service-template/${NAME}/g"
find deploy -name '*.bak' -delete
make validate-chart
```

Then replace the placeholder hosts (`*.invalid`) in `values-test.yaml` and `values-prod.yaml`, and set `vilna.io/owner` and `vilna.io/cost-center` in `values.yaml`. `make validate-chart` takes the repository name from `SERVICE_REPOSITORY`, then `GITHUB_REPOSITORY`, then the remote `origin`.

## The workload

| Setting | Value |
| --- | --- |
| Ports | 8080 API (`APP_PORT`), 9090 metrics only (`MANAGEMENT_PORT`); 8081 is reserved by the platform |
| Probes | startup and liveness `/ping`, readiness `/api/health` |
| Shutdown | `preStop` 10 s, then `SHUTDOWN_GRACE_PERIOD` (at most `drainSeconds`, 20 s); grace period 45 s |
| Settings | `vilna-service.config`, public, in a ConfigMap |
| Secrets | the Secret `<name>-env`, created outside the chart (never rendered). It holds `DATABASE_URL` and, when used, the Kafka credentials |
| Priority | `vilna-test` in test, `vilna-prod` in prod |
| Hardening | non-root, read-only root file system, no capabilities, `RuntimeDefault` seccomp, no service account token |

Only the paths of `httpRoute.rules` are public. Keep the metrics path, the probes and the API documentation out of them. Add `kafka` or `flags` to `vilna-service.egress.classes` when you set `KAFKA_BOOTSTRAP_SERVERS` or `FEATURE_FLAGS_OFREP_URL`, and keep the tenant's catalog entry in step.

## Publish

A push to `main` runs `.github/workflows/publish.yml`, which calls `service-publish.yml` of bootstrap-infrastructure: it builds both architectures, smoke-tests them, signs and pushes the image and the chart by digest. A second job verifies the signature of the digest and runs the image smoke test (the script smoke-image.sh) on it.

Publishing is off until a service turns it on. The template itself never publishes. A service needs:

1. the repository variable `SERVICE_PUBLISH_ENABLED` set to `true`;
2. the environment `publish`, admitting only `main`, with the secrets `COSIGN_PRIVATE_KEY` and `COSIGN_PASSWORD`;
3. its tenant entry in the platform catalog.

## Release, canary and rollback

The service has no promote workflow. The organisation's `release-pr.yml` opens a pull request that writes `deploy/chart/release.yaml`; `.github/workflows/service-ci.yml` refuses any other change of that file. Its merge releases to test. `promote.yml` moves the deploy/prod branch after test has served the release healthily.

Both environments release by canary. After each weight the analysis judges error rate, p95 latency and restarts, and a failure aborts the rollout: test uses 50 %, prod 25 % and 50 %. Below `analysis.minRequestRate` (0.5 requests per second) the rollout pauses, and the first release of an environment has no canary.

The canary shifts weights on the `HTTPRoute`, so the analysis needs that route, and promotion refuses a chart without it. Two limits follow:

- The route attaches to the edge `Gateway`. A service whose tenant entry has `ingress.from: api-gateway` receives its traffic through the API gateway, not through this route, so the canary does not judge it. This is a gap of the platform, to be agreed with its owners before the service relies on the canary.
- A service with little traffic can set `vilna-service.syntheticLoad.enabled: true` (paths outside `/api`), when the platform grants it `syntheticLoad`.

Rollback: before promotion, revert the release pull request (test returns to the previous release). In prod use the organisation's rollback, which adds a new commit to the deploy/prod branch; an issue labelled `hold-prod` stops promotions at once.

## Migration and workers

Both are off, because the platform project of a service behind the edge admits no `Job` and no `Deployment`. Turn them on only when the platform admits them.

- `migrate.enabled: true` renders an Argo CD PreSync Job that runs `service migrate` with only `DATABASE_URL` from the Secret.
- `workers.outboxRelay.enabled` and `workers.consume.enabled` render one Deployment each (`outbox-relay`, `consume`), probed by `service healthcheck --worker`.

Without the Job, run the migration as a platform operation before the release, and keep every migration compatible with the previous release.

## Check the chart

```sh
make validate-chart
make validate-delivery-contract
```

`validate-chart` checks the chart name, that no secret is in a values file, that the chart is thin, the digest of the pulled library, lint, two identical renders per environment, the schemas and the unit tests. The admission rules of the platform run in `service-ci.yml` of bootstrap-infrastructure, or locally with `PLATFORM_ADMISSION_CHECKER=<path to platform_chart_admission.py>`.

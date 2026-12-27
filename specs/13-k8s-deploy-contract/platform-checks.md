# Rendered diff and install check: ready to add

Story 12.5 and the stories S36.28 and S36.32 of the organisation plan ask for two more checks on a service pull request. `service-diff.yml` is released and called. `service-install.yml` exists only in an open pull request of bootstrap-infrastructure and runs scripts from its `main`, so a caller added now fails; this file holds it until then.

| Check | Reusable workflow | Pull request | State on 2026-12-27 |
| --- | --- | --- | --- |
| Rendered diff of the chart as a comment | `service-diff.yml` | [924](https://github.com/VilnaCRM-Org/bootstrap-infrastructure/pull/924) | released in v0.83.0 |
| Install on a throwaway k3d cluster | `service-install.yml` | [917](https://github.com/VilnaCRM-Org/bootstrap-infrastructure/pull/917) | not merged |

## When both are released

1. Replace `<SHA>` by the commit of the release and `<version>` by its tag, as in `service-ci.yml`.
2. Add the files below and their jobs to the tables of `docs/repository-settings.md`; `make validate-invariants` and `make lint-actions` check both.
3. Make neither a required check before it ran on a few pull requests.

`.github/workflows/service-diff.yml` works in the template and in every service without a registration:

```yaml
# Shows what a pull request changes in the rendered chart, for test and prod.
# `pull_request`, never `pull_request_target`: the job runs helm on files of the pull request.
name: service-diff

on:
  pull_request:
    branches: [main]

permissions:
  contents: read

concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number }}
  cancel-in-progress: true

jobs:
  manifests:
    # A called workflow cannot exceed the permissions of its caller.
    permissions:
      contents: read
      pull-requests: write # the one comment with the diff
    uses: VilnaCRM-Org/bootstrap-infrastructure/.github/workflows/service-diff.yml@<SHA> # <version>
```

`.github/workflows/service-install.yml` runs only where the repository variable `SERVICE_INSTALL_ENABLED` is `true`. The template leaves it unset, because it is no service of the platform:

```yaml
# Installs the image and the chart of a pull request into a throwaway cluster with the project, the
# quota and the admission policies of the platform. Needs the entries of the service in
# local/services.yaml and platform/tenancy/tenants of bootstrap-infrastructure.
name: service-install

on:
  pull_request:
    branches: [main]

permissions: {}

concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number }}
  cancel-in-progress: true

jobs:
  install:
    if: vars.SERVICE_INSTALL_ENABLED == 'true'
    # A called workflow cannot exceed the permissions of its caller.
    permissions:
      contents: read
    uses: VilnaCRM-Org/bootstrap-infrastructure/.github/workflows/service-install.yml@<SHA> # <version>
    with:
      service: ${{ github.event.repository.name }}
```

Before a service sets the variable, bootstrap-infrastructure needs its entry in `local/services.yaml` (with `needs: [databases]`), its tenant file, and a way to give it the Secret `<name>-env` with the `DATABASE_URL` of its database: the local cluster creates `<database>-login` Secrets only. The name in `with: service:` must be the key in `local/services.yaml`, which for api-gateway-service is `api-gateway`. The project of a service behind the edge admits no Job, so this check does not run the migration.

Two criteria of Story 12.5 differ from the workflow: its limit is 45 minutes, not 15, and the local repeat is `stack-install` in bootstrap-infrastructure, not `make validate-chart`.

## What was tried on 2026-12-25

- `scripts/service_manifest_diff.py` of pull request 924 with Helm 3.22.1 on this chart: no change against `main`, the right two lines for a changed memory request, and a failure that names the file for a broken template.
- The chart with `values-test.yaml` and `values-local.yaml` on a k3s v1.34.13 node, with the tenant objects (quota, limits, Pod Security, network policies) and the admission policies of pull request 917: the Rollout became healthy, the migration Job completed when it was turned on by hand, and an image without a digest was refused. The objects were applied with `kubectl`.
- Not run: `scripts/platform_local.py install` itself. It needs images from quay.io (Argo CD), which the environment of this work cannot reach.

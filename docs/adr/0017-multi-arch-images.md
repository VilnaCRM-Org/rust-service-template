# 0017. Multi-architecture images

Planning decisions: the deploy contract of the Kubernetes platform (`specs/13-k8s-deploy-contract`).

## Context

The platform's nodes are x86-64, while developers and client clusters may run arm64. An image that only builds under emulation can still fail on arm64.

## Decision

Images are built for `linux/amd64` and `linux/arm64`. A pull request builds the production image and runs its smoke test natively on a runner of each architecture, without emulation and without stopping at the first failure. `make check-base-images` refuses a base or compose image that lacks either platform. The publish workflow of the organisation builds the released image and runs no test of it, so this pull-request job is what blocks a broken image; this repository adds no second publish step.

## Consequences

A dependency that cannot build on arm64 is found in the pull request. No chart value, selector or rollout step depends on the architecture. The image job costs one more runner per pull request that changes code.

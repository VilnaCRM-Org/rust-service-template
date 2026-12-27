# 0018. Delivery test gate

Planning decisions: the deploy contract of the Kubernetes platform (`specs/13-k8s-deploy-contract`).

## Context

A release must be tested before it serves users, and a later change or a template sync must not remove that test unnoticed.

## Decision

Three things judge a release. Before the merge, the gates of `make ci` run on the pull request, except the mutation and Bats suites, which run on `main` at night. The pull request also builds and smoke-tests the image on both architectures. At publish, the organisation's workflow builds and signs the image; the smoke test of the published digest runs afterwards, on amd64, and does not stop a release. At release, the canary in test and in prod judges error rate, latency and restarts before promotion. `make validate-delivery-contract` checks that a repository keeps the publish call, the release-record check, the form of `release.yaml` and the judged canary in both environments. `deploy/verify/layers.txt` names the checked layers; only layer 1 exists.

## Consequences

A service that removes a part of the contract fails the gate. The gate reads files and proves only what they declare.

Accepted residuals: the deployed release gets no functional, Schemathesis or load test in the cluster (a verify Job needs a `Job`, which the platform project does not admit; the chart holds a post-sync gate that stays off until it does, and `make verify-deployed` checks a deployed service from outside); `make ci` is not run again on the merge commit by the publish workflow; a canary with too few requests pauses instead of judging; a service behind the API gateway is not judged by the canary.

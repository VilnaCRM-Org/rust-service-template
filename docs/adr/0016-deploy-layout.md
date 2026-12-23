# 0016. Deploy layout

Planning decisions: the deploy contract of the Kubernetes platform (`specs/13-k8s-deploy-contract`).

## Context

Every service of the organisation is deployed by Argo CD to the same platform, from a chart in the service repository. The platform owns a library chart that renders the objects and carries its hardening, and admission rules that refuse other shapes. The chart name must equal the repository name for the publish workflow.

## Decision

`deploy/chart` is a thin chart: one include of `vilna-service`, pinned by version and digest, plus a few named extras that are off by default (a PreSync migration Job and the worker Deployments). The only change to the library's output is a `secretRef` to the Secret `<name>-env` on the Rollout, added by a named template that fails when the library's output changes shape. Test and prod both release by canary with analysis, as the organisation's promotion requires. The chart carries the template's repository name, and a service renames it once.

## Consequences

A library fix reaches a service by a version change. The sync leaves the chart identity and values alone, so a library update is applied by hand. A service that keeps the old chart name fails `make validate-chart`.

Alternatives rejected: a copy of the library; a neutral chart name (the publish workflow refuses it); blue-green in test and a promote workflow of the service (the platform promotes with its own workflows).

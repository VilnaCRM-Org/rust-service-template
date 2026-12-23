# 0019. Feature flags behind a port, evaluated over OFREP

Planning decisions: the feature-flag seam of the deployment contract.

## Context

New behaviour should ship switched off and be turned on without a release. The application layer must not depend on a flag product, and a flag service that is down must not take the service down.

## Decision

The port `shared_domain::port::flags::FlagEvaluator` answers a flag key with a boolean and a default. A use case names a `Flag` with its default, which is off for new behaviour. The adapter `shared_infrastructure::flags::OfrepFeatureFlags` speaks the OpenFeature Remote Evaluation Protocol to the relay at `FEATURE_FLAGS_OFREP_URL`, within `FEATURE_FLAGS_TIMEOUT`. No URL, a slow relay or an error all give the default. Tests use `shared_application::flags::InMemoryFeatureFlags`.

The one example is `TRIM_NAME_FLAG` of the example context.

## Consequences

Any OFREP server works, and replacing the product changes one adapter. A flag is read on every use; there is no cache, so a use case that asks often should remember the answer for the request. A flag that has been on everywhere is removed together with its old branch.

Alternatives rejected: flags as environment variables (a restart to change one) and a vendor SDK in the application layer.

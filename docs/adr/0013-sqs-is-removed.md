# 0013. SQS is removed

Planning decisions: the platform requirement that no VilnaCRM service depends on AWS (issue #13).

## Context

The services run on a Kubernetes platform that offers no AWS service. The template built an SQS client at start-up, checked it in `/api/health`, required `AWS_REGION` and started LocalStack for development and tests. No use case published or consumed a message.

## Decision

The SQS client, the SQS probe, the six AWS and SQS variables, the LocalStack container and the AWS SDK crates are removed. `serve` needs only the database variables. The dependency name `message_broker` stays in the health domain and names the Kafka probe ([ADR 0014](0014-kafka-through-krafka.md)); the health scenarios of the PHP template speak of a message broker only, so `features/health_check.feature` stays unchanged. `make check-no-aws` (gate G32) fails when an `aws-config`, `aws-sdk-*` or `aws-smithy-*` crate or a reference to the removed queue comes back; `aws-lc-*`, the cryptography library of the TLS stack, is not an AWS service and stays.

This supersedes the sentences of [ADR 0008](0008-tests-coverage-mutation.md) and [ADR 0012](0012-container-images.md) that name LocalStack. notification-service recorded the same removal in its ADR 0023.

## Consequences

A service that used the SQS client keeps it by owning those files itself; the steps of the migration are in [Creating a service from the template](../new-service.md#migrating-an-existing-service-off-sqs). The legacy EC2 load-test runner still names AWS. It is kept only because protected tests pin it, and it is removed with them.

Alternative rejected: keeping the SQS adapter behind a Cargo feature, which would leave a dependency and its tests in every service for a platform that cannot run it.

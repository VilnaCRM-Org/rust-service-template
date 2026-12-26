# 0015. Metrics and trace context

Planning decisions: the observability part of the platform deploy contract (issue #13).

## Context

The platform correlates logs by W3C trace id and can scrape a service's metrics, but not by itself: a service needs a ServiceMonitor (off by default in the library chart), its metrics port in the tenant entry and its namespace in the observability add-on. The template had request ids only. user-service already serves its metrics on a separate management port from a small registry of its own.

## Decision

`serve` opens a second listener on `MANAGEMENT_PORT` (default 9090) that serves `GET /metrics` and nothing else. The metrics are a closed catalogue in the shared Domain crate (`Metrics` port) and a registry in the shared Infrastructure crate that writes the Prometheus text format, so names, labels and the number of series are fixed in code. The access log takes `trace_id` from a valid `traceparent` header, or generates one, and adds a new `span_id`; both are fields of the request span. The service exports no spans and sends no response header.

## Consequences

The metrics are not reachable through the public port and are not part of the API contracts. `outbox-relay` and `consume` open the same listener, and the chart gives each of them a headless Service and a `ServiceMonitor`, because the platform admits no `PodMonitor`. A new metric is a change of the catalogue. Tracing back ends get correlation ids only, not spans.

Alternatives rejected: `GET /metrics` on the application port, which the gateway could expose; the `prometheus-client` or `metrics` crates, which add dependencies for three metric kinds and would differ from user-service; the OpenTelemetry SDK, which is far more than ids in a log line.

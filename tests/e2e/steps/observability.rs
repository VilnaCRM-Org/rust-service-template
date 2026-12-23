//! The steps about the metrics and the trace context of a request.

use cucumber::{given, then};

use crate::world::AppWorld;

#[given(expr = "the request carries the trace {string}")]
#[expect(
    clippy::needless_pass_by_value,
    reason = "cucumber fixes the step signature"
)]
fn request_carries_the_trace(world: &mut AppWorld, trace_id: String) {
    world.trace_parent(format!("00-{trace_id}-b7ad6b7169203331-01"));
}

#[then(expr = "the access log line should carry the trace id {string}")]
#[expect(
    clippy::needless_pass_by_ref_mut,
    reason = "cucumber fixes the step signature"
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "cucumber fixes the step signature"
)]
fn access_line_should_carry(world: &mut AppWorld, expected: String) {
    assert_eq!(world.access_line_trace_id(), expected);
}

#[then("the access log line should carry a generated trace id")]
#[expect(
    clippy::needless_pass_by_ref_mut,
    reason = "cucumber fixes the step signature"
)]
fn access_line_should_carry_a_generated_id(world: &mut AppWorld) {
    let trace_id = world.access_line_trace_id();
    assert_eq!(trace_id.len(), 32, "{trace_id}");
    assert!(
        trace_id.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{trace_id}"
    );
}

#[then(
    expr = "the metrics should count {int} {string} request to the route {string} with status {int}"
)]
#[expect(
    clippy::needless_pass_by_ref_mut,
    reason = "cucumber fixes the step signature"
)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "cucumber fixes the step signature"
)]
fn metrics_should_count(
    world: &mut AppWorld,
    count: u64,
    method: String,
    route: String,
    status: u16,
) {
    let line = format!(
        "http_server_request_duration_seconds_count{{http_request_method=\"{method}\",http_route=\"{route}\",http_response_status_code=\"{status}\"}} {count}"
    );
    let text = world.exposition();
    assert!(text.lines().any(|found| found == line), "{line} in {text}");
}

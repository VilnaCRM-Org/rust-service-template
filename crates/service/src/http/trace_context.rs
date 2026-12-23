//! W3C trace context: the ids of a request, taken from `traceparent` or generated.

use axum::http::{HeaderMap, HeaderName};
use uuid::Uuid;

/// Header that carries the W3C trace context.
pub const TRACEPARENT: HeaderName = HeaderName::from_static("traceparent");

/// The trace a request belongs to and the span this service opens for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceContext {
    /// 32 lower-case hexadecimal digits, not all zero.
    pub trace_id: String,
    /// 16 lower-case hexadecimal digits, not all zero.
    pub span_id: String,
}

impl TraceContext {
    /// Continues the trace of a valid `traceparent` header and starts a new one otherwise. The
    /// span id is always new: it names the work of this service, not of the caller.
    #[must_use]
    pub fn of(headers: &HeaderMap) -> Self {
        Self {
            trace_id: inbound_trace_id(headers).map_or_else(random_hex, str::to_owned),
            span_id: random_hex().chars().take(16).collect(),
        }
    }
}

/// The trace id of `<2 hex>-<32 hex>-<16 hex>-<2 hex>`, or `None` when the header is absent,
/// malformed, of the forbidden version `ff` or carries an all-zero id.
fn inbound_trace_id(headers: &HeaderMap) -> Option<&str> {
    let header = headers.get(TRACEPARENT)?.to_str().ok()?;
    let mut parts = header.split('-');
    let (version, trace_id, parent, flags) =
        (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let valid = parts.next().is_none()
        && is_hex(version, 2)
        && version != "ff"
        && is_hex(trace_id, 32)
        && !is_zero(trace_id)
        && is_hex(parent, 16)
        && !is_zero(parent)
        && is_hex(flags, 2);
    valid.then_some(trace_id)
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_zero(text: &str) -> bool {
    text.bytes().all(|byte| byte == b'0')
}

/// 32 random hexadecimal digits; the version digit of the UUID keeps them from being all zero.
#[expect(
    clippy::disallowed_methods,
    reason = "trace and span ids are random telemetry ids, not identifiers of the domain"
)]
fn random_hex() -> String {
    Uuid::new_v4().simple().to_string()
}

#[cfg(test)]
mod tests;

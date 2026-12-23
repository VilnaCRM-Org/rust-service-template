use axum::http::HeaderValue;
use rstest::rstest;

use super::*;

const TRACE_ID: &str = "0af7651916cd43dd8448eb211c80319c";

fn headers(traceparent: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(TRACEPARENT, HeaderValue::from_str(traceparent).unwrap());
    headers
}

#[rstest]
#[case("00")]
#[case("01")]
fn continues_the_trace_of_a_valid_header_with_a_new_span(#[case] version: &str) {
    let header = format!("{version}-{TRACE_ID}-b7ad6b7169203331-01");

    let context = TraceContext::of(&headers(&header));

    assert_eq!(context.trace_id, TRACE_ID);
    assert!(is_hex(&context.span_id, 16), "{context:?}");
    assert_ne!(context.span_id, "b7ad6b7169203331");
}

#[rstest]
#[case::empty("")]
#[case::short_trace("00-0af7-b7ad6b7169203331-01")]
#[case::zero_trace("00-00000000000000000000000000000000-b7ad6b7169203331-01")]
#[case::zero_parent("00-0af7651916cd43dd8448eb211c80319c-0000000000000000-01")]
#[case::upper_case("00-0AF7651916CD43DD8448EB211C80319C-b7ad6b7169203331-01")]
#[case::forbidden_version("ff-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01")]
#[case::bad_version("0-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01")]
#[case::bad_parent("00-0af7651916cd43dd8448eb211c80319c-b7ad-01")]
#[case::bad_flags("00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-1")]
#[case::missing_flags("00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331")]
#[case::extra_part("00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01-x")]
fn starts_a_new_trace_for_an_invalid_header(#[case] header: &str) {
    let context = TraceContext::of(&headers(header));

    assert!(is_hex(&context.trace_id, 32), "{context:?}");
    assert!(!is_zero(&context.trace_id));
    assert_ne!(context.trace_id, TRACE_ID);
    assert!(is_hex(&context.span_id, 16));
}

#[test]
fn every_request_without_a_header_gets_its_own_ids() {
    let first = TraceContext::of(&HeaderMap::new());
    let second = TraceContext::of(&HeaderMap::new());

    assert_ne!(first.trace_id, second.trace_id);
    assert_ne!(first.span_id, second.span_id);
}

#[test]
fn ignores_a_header_that_is_not_text() {
    let mut headers = HeaderMap::new();
    headers.insert(TRACEPARENT, HeaderValue::from_bytes(b"\xff").unwrap());

    assert_eq!(inbound_trace_id(&headers), None);
}

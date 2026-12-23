//! The records of the retry and dead-letter topics, and the scrubbing of an error message.

use shared_domain::port::consumption::IncomingRecord;
use shared_domain::port::messaging::{
    HEADER_EVENT_ID, HEADER_EVENT_TYPE, HEADER_TRACE_PARENT, OutgoingRecord, check_record_size,
};
use shared_domain::value_object::uuid::Uuid;

/// Number of failed handling attempts of the message.
pub const HEADER_ATTEMPTS: &str = "x-attempts";
/// `transient`, `permanent` or `invalid`.
pub const HEADER_ERROR_CLASS: &str = "x-error-class";
/// The scrubbed message of the last failure.
pub const HEADER_ERROR_MESSAGE: &str = "x-error-message";
/// The topic the message was first read from. For the reader only: where a record goes follows
/// from the topic it was read from.
pub const HEADER_ORIGINAL_TOPIC: &str = "x-original-topic";
/// The topic, partition and offset of the record that was parked.
pub const HEADER_SOURCE_TOPIC: &str = "x-source-topic";
/// The partition of the record that was parked.
pub const HEADER_SOURCE_PARTITION: &str = "x-source-partition";
/// The offset of the record that was parked.
pub const HEADER_SOURCE_OFFSET: &str = "x-source-offset";

/// Set on a dead letter that lost its value: the size the value had.
pub const HEADER_PAYLOAD_OMITTED: &str = "x-payload-omitted";

/// The longest key and identity header a dead letter without its value keeps.
const IDENTITY_LIMIT: usize = 256;

/// The headers that describe a failure; a retry or a redrive drops them.
const FAILURE_HEADERS: [&str; 8] = [
    HEADER_ATTEMPTS,
    HEADER_ERROR_CLASS,
    HEADER_ERROR_MESSAGE,
    HEADER_ORIGINAL_TOPIC,
    HEADER_SOURCE_TOPIC,
    HEADER_SOURCE_PARTITION,
    HEADER_SOURCE_OFFSET,
    HEADER_PAYLOAD_OMITTED,
];

const RETRY_SUFFIX: &str = ".retry";
const DEAD_LETTER_SUFFIX: &str = ".dlq";

/// The longest scrubbed error message, in characters.
const MESSAGE_LIMIT: usize = 200;

/// The shortest word that looks like a secret when it has no space and only token characters.
const SECRET_LENGTH: usize = 24;

/// The retry topic of `topic`.
#[must_use]
pub fn retry_topic(topic: &str) -> String {
    format!("{}{RETRY_SUFFIX}", base_topic(topic))
}

/// The dead-letter topic of `topic`.
#[must_use]
pub fn dead_letter_topic(topic: &str) -> String {
    format!("{}{DEAD_LETTER_SUFFIX}", base_topic(topic))
}

/// `topic` without a `.retry` or `.dlq` suffix.
#[must_use]
pub fn base_topic(topic: &str) -> &str {
    topic
        .strip_suffix(RETRY_SUFFIX)
        .or_else(|| topic.strip_suffix(DEAD_LETTER_SUFFIX))
        .unwrap_or(topic)
}

/// Whether the record was read from a retry topic.
#[must_use]
pub fn is_retry(record: &IncomingRecord) -> bool {
    record.topic.ends_with(RETRY_SUFFIX)
}

/// The failed attempts that the record carries: 0 for a record that was never retried. Only a
/// retry topic is believed; any producer of the events topic can write the header.
#[must_use]
pub fn attempts_of(record: &IncomingRecord) -> u32 {
    record
        .header_text(HEADER_ATTEMPTS)
        .filter(|_| is_retry(record))
        .and_then(|text| text.parse().ok())
        .unwrap_or(0)
}

/// The headers of `record` without those named in `dropped`.
fn kept_headers(record: &IncomingRecord, dropped: &[&str]) -> Vec<(String, Vec<u8>)> {
    record
        .headers
        .iter()
        .filter(|(name, _)| !dropped.contains(&name.as_str()))
        .cloned()
        .collect()
}

/// The record that carries `record` to its retry topic after `attempts` failures.
#[must_use]
pub fn retry_record(record: &IncomingRecord, attempts: u32) -> OutgoingRecord {
    let original = base_topic(&record.topic);
    let mut headers = kept_headers(record, &[HEADER_ATTEMPTS, HEADER_ORIGINAL_TOPIC]);
    headers.push((
        HEADER_ATTEMPTS.to_owned(),
        attempts.to_string().into_bytes(),
    ));
    headers.push((
        HEADER_ORIGINAL_TOPIC.to_owned(),
        original.as_bytes().to_vec(),
    ));
    OutgoingRecord {
        topic: retry_topic(original),
        key: record.key.clone(),
        payload: record.payload.clone(),
        headers,
    }
}

/// Where the parked record was read from.
fn source_headers(record: &IncomingRecord) -> [(String, Vec<u8>); 3] {
    [
        (HEADER_SOURCE_TOPIC, record.topic.clone()),
        (HEADER_SOURCE_PARTITION, record.partition.to_string()),
        (HEADER_SOURCE_OFFSET, record.offset.to_string()),
    ]
    .map(|(name, value)| (name.to_owned(), value.into_bytes()))
}

/// The record that parks `record` in its dead-letter topic: `x-error-class`, the scrubbed
/// `x-error-message` and `x-attempts` are added, and `x-event-id` and `x-event-type` stay.
#[must_use]
pub fn dead_letter_record(
    record: &IncomingRecord,
    attempts: u32,
    class: &str,
    message: &str,
) -> OutgoingRecord {
    let original = base_topic(&record.topic);
    let mut headers = kept_headers(record, &FAILURE_HEADERS);
    headers.push((
        HEADER_ATTEMPTS.to_owned(),
        attempts.to_string().into_bytes(),
    ));
    headers.push((HEADER_ERROR_CLASS.to_owned(), class.as_bytes().to_vec()));
    headers.push((HEADER_ERROR_MESSAGE.to_owned(), scrub(message).into_bytes()));
    headers.extend(source_headers(record));
    headers.push((
        HEADER_ORIGINAL_TOPIC.to_owned(),
        original.as_bytes().to_vec(),
    ));
    OutgoingRecord {
        topic: dead_letter_topic(original),
        key: record.key.clone(),
        payload: record.payload.clone(),
        headers,
    }
}

/// Whether the record is above the size every event keeps to. Publishing a copy of it could be
/// refused.
#[must_use]
pub fn is_oversized(record: &IncomingRecord) -> bool {
    check_record_size(&record.payload, record.header_text(HEADER_TRACE_PARENT)).is_err()
}

/// `parked` without the value and without the headers of the producer, but for the identity of
/// the event: the rest is read at the place the source headers name.
#[must_use]
pub fn without_payload(mut parked: OutgoingRecord, record: &IncomingRecord) -> OutgoingRecord {
    parked.headers.retain(|(name, value)| {
        FAILURE_HEADERS.contains(&name.as_str())
            || ([HEADER_EVENT_ID, HEADER_EVENT_TYPE].contains(&name.as_str())
                && value.len() <= IDENTITY_LIMIT)
    });
    parked.headers.push((
        HEADER_PAYLOAD_OMITTED.to_owned(),
        record.payload.len().to_string().into_bytes(),
    ));
    parked.key = parked.key.filter(|key| key.len() <= IDENTITY_LIMIT);
    parked.payload = Vec::new();
    parked
}

/// The record that puts a dead letter back on the topic its dead-letter topic belongs to: same key, value,
/// `x-event-id` and `x-event-type`, with a fresh count of attempts.
#[must_use]
pub fn redriven_record(record: &IncomingRecord) -> OutgoingRecord {
    OutgoingRecord {
        topic: base_topic(&record.topic).to_owned(),
        key: record.key.clone(),
        payload: record.payload.clone(),
        headers: kept_headers(record, &FAILURE_HEADERS),
    }
}

/// Whether the word names a credential or an address: an `@`, or a `name=value` or `name:value`
/// pair whose name says it is a secret.
fn is_named_secret(word: &str) -> bool {
    const NAMES: [&str; 6] = [
        "password",
        "passwd",
        "secret",
        "token",
        "key",
        "authorization",
    ];
    let lower = word.to_ascii_lowercase();
    let paired = lower.contains('=') || lower.contains(':');
    word.contains('@') || (paired && NAMES.iter().any(|name| lower.contains(name)))
}

/// Whether the word is a long run of token characters that is not a UUID.
fn looks_like_token(word: &str) -> bool {
    let token = |character: char| character.is_ascii_alphanumeric() || "-_.+/=".contains(character);
    word.chars().count() >= SECRET_LENGTH && word.chars().all(token) && Uuid::parse(word).is_err()
}

/// The message with every word that can hold a secret or an address replaced by `[redacted]`,
/// control characters dropped and at most 200 characters.
#[must_use]
pub fn scrub(message: &str) -> String {
    let words: Vec<&str> = message
        .split_whitespace()
        .map(|word| {
            if is_named_secret(word) || looks_like_token(word) {
                "[redacted]"
            } else {
                word
            }
        })
        .collect();
    words
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .take(MESSAGE_LIMIT)
        .collect()
}

#[cfg(test)]
mod tests;

//! The log fields that only this service has, next to the ones of `shared_logging::fields`.
//!
//! Read the rule there before you add a name: a client must not be able to put personal data or a
//! credential into the field.

/// The names, checked by the log format and by `cargo xtask log-policy`.
pub const SERVICE: &[&str] = &[
    // The audit entry of the example context.
    "aggregate_id",
    "occurred_at",
];

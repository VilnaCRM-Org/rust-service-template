//! JSON that hides its depth behind the key `serde_json` reserves for raw values.

/// A document `layers` deep, each layer 126 arrays inside a string, so that a parser that restarts
/// its depth count inside such a string never sees the total.
#[must_use]
pub fn raw_value_bomb(layers: usize) -> String {
    let mut nested = "1".to_owned();
    for _ in 0..layers {
        let text = format!("{}{nested}{}", "[".repeat(126), "]".repeat(126))
            .replace('\\', "\\u005c")
            .replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    nested
}

#[cfg(test)]
mod tests;

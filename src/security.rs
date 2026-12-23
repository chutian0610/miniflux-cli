//! Helpers for removing API secrets from rendered output.

use serde_json::Value;

/// Replaces every occurrence of a secret before values are rendered or logged.
pub fn redact_string(value: &str, secret: &str) -> String {
    if secret.is_empty() {
        value.to_string()
    } else {
        value.replace(secret, "[REDACTED]")
    }
}

/// Recursively replaces the secret in every JSON string value.
pub fn redact_json(value: &mut Value, secret: &str) {
    match value {
        Value::String(text) => *text = redact_string(text, secret),
        Value::Array(items) => items.iter_mut().for_each(|item| redact_json(item, secret)),
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|item| redact_json(item, secret)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redacts_secret_before_json_serialization() {
        let mut value = json!({
            "content_html": "secret before, after",
            "items": [{"body_text": "another secret"}]
        });
        redact_json(&mut value, "secret");
        assert_eq!(
            value,
            json!({
                "content_html": "[REDACTED] before, after",
                "items": [{"body_text": "another [REDACTED]"}]
            })
        );
    }
}

//! Utilities for converting and truncating entry content.

use crate::error::AppError;

/// Renders HTML as normalized single-line plain text.
pub fn normalize_body_text(html: &str) -> Result<String, AppError> {
    let rendered = html2text::from_read(html.as_bytes(), usize::MAX)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    Ok(rendered.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Truncates by Unicode scalar values and reports whether content was cut.
pub fn truncate_by_unicode_scalars(text: &str, max_chars: usize) -> (String, bool) {
    let mut char_count = 0;
    let mut end_offset = text.len();
    for (offset, _) in text.char_indices() {
        if char_count == max_chars {
            end_offset = offset;
            break;
        }
        char_count += 1;
    }
    let truncated = char_count == max_chars && end_offset != text.len();
    (
        text[..end_offset].to_string(),
        truncated || char_count < text.chars().count(),
    )
}

/// Reports whether plain text is shorter than the browser-fetch threshold.
pub fn needs_browser(text: &str, threshold: usize) -> bool {
    text.chars().count() < threshold
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_html_whitespace_as_unicode_scalars() {
        assert_eq!(
            normalize_body_text("  <p>Hello&nbsp;\n\tworld</p>\u{2028}  ").unwrap(),
            "Hello world"
        );
    }

    #[test]
    fn truncates_by_unicode_scalar_value() {
        let exact = "a".repeat(500);
        let (body, truncated) = truncate_by_unicode_scalars(&exact, 500);
        assert_eq!(body, exact);
        assert!(!truncated);

        let text = "\u{1F600}\u{1F601}\u{1F602}tail";
        let (body, truncated) = truncate_by_unicode_scalars(text, 3);
        assert_eq!(body, "\u{1F600}\u{1F601}\u{1F602}");
        assert!(truncated);
        assert_eq!(body.chars().count(), 3);
    }

    #[test]
    fn exactly_threshold_does_not_need_browser() {
        assert!(needs_browser("", 120));
        assert!(needs_browser("a".repeat(119).as_str(), 120));
        assert!(!needs_browser("a".repeat(120).as_str(), 120));
    }
}

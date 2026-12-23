//! Entry and Fetched Content projection for the stable JSON contract.

use crate::error::AppError;
use crate::models::{MinifluxEntry, MinifluxFetchedContent};
use crate::text::{needs_browser, normalize_body_text, truncate_by_unicode_scalars};

/// Body Text length used by Entry list output, in Unicode scalar values.
pub const LIST_BODY_TEXT_LIMIT: usize = 500;

/// A saved Entry or fetched Original URL content to project.
#[derive(Debug)]
pub enum ProjectionRequest<'a> {
    /// A saved Entry in the compact list view.
    SavedList(&'a MinifluxEntry),
    /// A saved Entry in the complete view.
    SavedFull {
        /// Entry returned by Miniflux.
        entry: &'a MinifluxEntry,
        /// Whether to include Entry Content as HTML.
        include_html: bool,
    },
    /// Fetched Original URL content paired with its saved Entry.
    Fetched {
        /// Entry returned by Miniflux.
        entry: &'a MinifluxEntry,
        /// Original URL content fetched for this request only.
        content: &'a MinifluxFetchedContent,
        /// Whether to include fetched content as HTML.
        include_html: bool,
    },
}

/// All Body Text and optional HTML decisions for one output document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectedContent {
    /// Normalized Body Text.
    pub body_text: String,
    /// Whether Body Text was truncated.
    pub body_text_truncated: bool,
    /// Whether Body Text is shorter than the Needs Browser threshold.
    pub needs_browser: bool,
    /// Optional HTML, included only when the projection requests it.
    pub html: Option<String>,
}

/// Projects saved or fetched content into every field needed by CLI output.
pub fn project(
    request: ProjectionRequest<'_>,
    needs_browser_threshold: usize,
) -> Result<ProjectedContent, AppError> {
    match request {
        ProjectionRequest::SavedList(entry) => {
            let body_text = normalize_body_text(&entry.content)?;
            let (body_text, body_text_truncated) =
                truncate_by_unicode_scalars(&body_text, LIST_BODY_TEXT_LIMIT);
            Ok(projected(
                body_text,
                body_text_truncated,
                needs_browser_threshold,
                None,
            ))
        }
        ProjectionRequest::SavedFull {
            entry,
            include_html,
        } => {
            let body_text = normalize_body_text(&entry.content)?;
            Ok(projected(
                body_text,
                false,
                needs_browser_threshold,
                include_html.then(|| entry.content.clone()),
            ))
        }
        ProjectionRequest::Fetched {
            entry: _,
            content,
            include_html,
        } => {
            let body_text = normalize_body_text(&content.content)?;
            Ok(projected(
                body_text,
                false,
                needs_browser_threshold,
                include_html.then(|| content.content.clone()),
            ))
        }
    }
}

fn projected(
    body_text: String,
    body_text_truncated: bool,
    needs_browser_threshold: usize,
    html: Option<String>,
) -> ProjectedContent {
    let needs_browser = needs_browser(&body_text, needs_browser_threshold);
    ProjectedContent {
        body_text,
        body_text_truncated,
        needs_browser,
        html,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_projection_truncates_and_omits_html() {
        let entry = MinifluxEntry {
            content: "<p>a</p>".repeat(300),
            ..Default::default()
        };
        let projected = project(ProjectionRequest::SavedList(&entry), 1).unwrap();

        assert_eq!(projected.body_text.chars().count(), LIST_BODY_TEXT_LIMIT);
        assert!(projected.body_text_truncated);
        assert!(!projected.needs_browser);
        assert_eq!(projected.html, None);
    }

    #[test]
    fn full_projection_controls_html_without_truncation() {
        let entry = MinifluxEntry {
            content: "<p>&nbsp;a</p>".to_string(),
            ..Default::default()
        };
        let projected = project(
            ProjectionRequest::SavedFull {
                entry: &entry,
                include_html: true,
            },
            120,
        )
        .unwrap();

        assert_eq!(projected.body_text, "a");
        assert!(!projected.body_text_truncated);
        assert!(projected.needs_browser);
        assert_eq!(projected.html.as_deref(), Some("<p>&nbsp;a</p>"));
    }

    #[test]
    fn fetched_projection_uses_fetched_html() {
        let entry = MinifluxEntry::default();
        let fetched = MinifluxFetchedContent {
            content: "<p>b</p>".to_string(),
            reading_time: 1,
        };
        let projected = project(
            ProjectionRequest::Fetched {
                entry: &entry,
                content: &fetched,
                include_html: false,
            },
            120,
        )
        .unwrap();

        assert_eq!(projected.body_text, "b");
        assert_eq!(projected.html, None);
    }
}

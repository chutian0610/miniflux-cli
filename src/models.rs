//! Data-transfer objects for the subset of the Miniflux API used by this CLI.

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Default)]
/// A Miniflux category, including summary fields returned by its list API.
pub struct MinifluxCategory {
    /// Stable category ID.
    #[serde(default)]
    pub id: i64,
    /// Category name.
    #[serde(default)]
    pub title: String,
    /// Number of feeds in the category, when Miniflux includes it.
    #[serde(default)]
    pub feed_count: Option<i64>,
    /// Number of unread entries in the category, when Miniflux includes it.
    #[serde(default)]
    pub total_unread: Option<i64>,
}

#[derive(Debug, Deserialize, Default)]
/// A Miniflux feed, including its category summary.
pub struct MinifluxFeed {
    /// Stable feed ID.
    #[serde(default)]
    pub id: i64,
    /// Feed title.
    #[serde(default)]
    pub title: String,
    /// Category containing the feed.
    #[serde(default)]
    pub category: MinifluxCategory,
}

#[derive(Debug, Deserialize, Default)]
/// A Miniflux entry and the fields exposed by CLI output.
pub struct MinifluxEntry {
    /// Stable entry ID.
    #[serde(default)]
    pub id: i64,
    /// ID of the feed containing the entry.
    #[serde(default)]
    pub feed_id: i64,
    /// Entry title.
    #[serde(default)]
    pub title: String,
    /// Author reported by the feed.
    #[serde(default)]
    pub author: String,
    /// Publication timestamp exactly as returned by Miniflux.
    #[serde(default)]
    pub published_at: String,
    /// Entry URL.
    #[serde(default)]
    pub url: String,
    /// Comments page URL, if any.
    #[serde(default)]
    pub comments_url: String,
    /// Miniflux read status (`unread` or `read`).
    #[serde(default)]
    pub status: String,
    /// Whether the entry is starred.
    #[serde(default)]
    pub starred: bool,
    /// Miniflux's estimated reading time in minutes.
    #[serde(default)]
    pub reading_time: i64,
    /// Raw HTML content returned by Miniflux.
    #[serde(default)]
    pub content: String,
    /// Expanded feed information, when Miniflux includes it.
    #[serde(default)]
    pub feed: Option<MinifluxFeed>,
}

#[derive(Debug, Deserialize)]
/// A page of entries returned by the Miniflux list API.
pub struct MinifluxEntries {
    /// Total number of entries matching the query.
    #[serde(default)]
    pub total: i64,
    /// Entries on the requested page.
    #[serde(default)]
    pub entries: Vec<MinifluxEntry>,
}

#[derive(Debug, Deserialize)]
/// Original web-page content fetched by Miniflux.
pub struct MinifluxFetchedContent {
    /// Extracted HTML content.
    pub content: String,
    /// Estimated reading time in minutes.
    pub reading_time: i64,
}

#[derive(Debug, Serialize)]
/// Request body for creating a Miniflux API key.
pub struct CreateApiKey {
    /// Human-readable label stored with the API key.
    pub description: String,
}

#[derive(Debug, Deserialize)]
/// A Miniflux API key returned after creation.
pub struct MinifluxApiKey {
    /// Stable API-key ID.
    #[serde(default)]
    pub id: i64,
    /// Secret token shown at creation time.
    #[serde(default)]
    pub token: String,
    /// Human-readable label for the API key.
    #[serde(default)]
    pub description: String,
    /// Creation timestamp exactly as returned by Miniflux.
    #[serde(default)]
    pub created_at: String,
}

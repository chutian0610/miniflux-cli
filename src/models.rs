use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Default)]
pub struct MinifluxCategory {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub feed_count: Option<i64>,
    #[serde(default)]
    pub total_unread: Option<i64>,
}

#[derive(Debug, Deserialize, Default)]
pub struct MinifluxFeed {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub category: MinifluxCategory,
}

#[derive(Debug, Deserialize, Default)]
pub struct MinifluxEntry {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub feed_id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub comments_url: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub starred: bool,
    #[serde(default)]
    pub reading_time: i64,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub feed: Option<MinifluxFeed>,
}

#[derive(Debug, Deserialize)]
pub struct MinifluxEntries {
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub entries: Vec<MinifluxEntry>,
}

#[derive(Debug, Deserialize)]
pub struct MinifluxFetchedContent {
    pub content: String,
    pub reading_time: i64,
}

#[derive(Debug, Serialize)]
pub struct CreateApiKey {
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct MinifluxApiKey {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub created_at: String,
}

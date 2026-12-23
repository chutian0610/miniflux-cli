//! Blocking, typed access to the Miniflux API.

use std::time::Duration;

use crate::config::Config;
use crate::error::AppError;
use crate::models::{
    CreateApiKey, MinifluxApiKey, MinifluxCategory, MinifluxEntries, MinifluxEntry,
    MinifluxFetchedContent,
};

/// A Miniflux entry read-status filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStatus {
    /// Entries that have not been read.
    Unread,
    /// Entries that have been read.
    Read,
}

impl EntryStatus {
    fn query_value(self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::Read => "read",
        }
    }
}

/// A Miniflux batch state-change operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    /// Mark entries as read.
    Read,
    /// Mark entries as unread.
    Unread,
    /// Star entries.
    Save,
    /// Unstar entries.
    Unsave,
}

impl MarkKind {
    /// Builds the exact JSON body expected by Miniflux.
    pub fn request_body(self, entry_ids: &[i64]) -> serde_json::Value {
        let mut body = serde_json::json!({ "entry_ids": entry_ids });
        match self {
            Self::Read => body["status"] = "read".into(),
            Self::Unread => body["status"] = "unread".into(),
            Self::Save => body["starred"] = true.into(),
            Self::Unsave => body["starred"] = false.into(),
        }
        body
    }
}

/// A blocking HTTP client bound to one Miniflux API base URL and token.
pub struct Client {
    http: reqwest::blocking::Client,
    base_api_url: String,
    api_token: String,
}

/// Parameters accepted by Miniflux's entry-list endpoint.
///
/// The CLI always orders entries by newest publication date.
#[derive(Debug, Clone)]
pub struct EntryListQuery<'a> {
    /// Restrict results to this Miniflux category.
    pub category_id: Option<i64>,
    /// Restrict results to this Miniflux feed.
    pub feed_id: Option<i64>,
    /// Miniflux full-text search expression.
    pub search: Option<&'a str>,
    /// Explicit entry-status filter.
    pub status: EntryStatus,
    /// Whether only starred entries are returned.
    pub starred: bool,
    /// Maximum number of entries requested.
    pub limit: u64,
    /// Number of entries to skip.
    pub offset: u64,
}

impl Client {
    /// Creates a client from normalized configuration values.
    pub fn new(config: &Config) -> Result<Self, AppError> {
        Ok(Self {
            http: Self::blocking_client()?,
            base_api_url: config.base_api_url(),
            api_token: config.api_token().to_string(),
        })
    }

    /// Sends an authenticated GET request and decodes a JSON response.
    pub fn get_json<T>(&self, path: &str, query: &[(&str, String)]) -> Result<T, AppError>
    where
        T: for<'de> serde::Deserialize<'de>,
    {
        let mut request = self
            .http
            .get(self.url(path)?)
            .header("X-Auth-Token", &self.api_token);
        for (key, value) in query {
            request = request.query(&[(key, value)]);
        }
        let response = request.send()?;
        Self::decode_response(response)
    }

    /// Creates a blocking HTTP client shared by standalone API operations.
    fn blocking_client() -> Result<reqwest::blocking::Client, AppError> {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| AppError::Internal(error.to_string()))
    }

    /// Creates a Miniflux API key by using basic authentication.
    ///
    /// This is the only method that uses username/password authentication
    /// rather than an existing API token.
    pub fn create_api_key(
        base_api_url: &str,
        username: &str,
        password: &str,
        description: &str,
    ) -> Result<MinifluxApiKey, AppError> {
        let http = Self::blocking_client()?;
        let response = http
            .post(format!("{base_api_url}/api-keys"))
            .basic_auth(username.to_string(), Some(password.to_string()))
            .json(&CreateApiKey {
                description: description.to_string(),
            })
            .send()?;
        Self::decode_response(response)
    }

    /// Verifies an existing token against Miniflux's authenticated `/me` endpoint.
    pub fn verify_api_token(base_api_url: &str, api_token: &str) -> Result<(), AppError> {
        let api_token =
            reqwest::header::HeaderValue::try_from(api_token.to_string()).map_err(|_| {
                AppError::InvalidInput {
                    message: "API key contains invalid HTTP header characters".to_string(),
                    status: None,
                }
            })?;
        let http = Self::blocking_client()?;
        let response = http
            .get(format!("{base_api_url}/me"))
            .header("X-Auth-Token", api_token)
            .send()?;
        Self::decode_response(response).map(|_: serde_json::Value| ())
    }

    /// Sends an authenticated PUT request with a JSON body.
    pub fn put_json<B>(&self, path: &str, body: &B) -> Result<(), AppError>
    where
        B: serde::Serialize,
    {
        let response = self
            .http
            .put(self.url(path)?)
            .header("X-Auth-Token", &self.api_token)
            .json(body)
            .send()?;
        if !response.status().is_success() {
            return Err(AppError::from_status(response.status().as_u16()));
        }
        Ok(())
    }

    fn decode_response<T>(response: reqwest::blocking::Response) -> Result<T, AppError>
    where
        T: for<'de> serde::Deserialize<'de>,
    {
        let status = response.status();
        if !status.is_success() {
            return Err(AppError::from_status(status.as_u16()));
        }
        response
            .json::<T>()
            .map_err(|error| AppError::Internal(error.to_string()))
    }

    fn require_success(response: reqwest::blocking::Response) -> Result<(), AppError> {
        let status = response.status();
        if !status.is_success() {
            return Err(AppError::from_status(status.as_u16()));
        }
        Ok(())
    }

    fn url(&self, path: &str) -> Result<String, AppError> {
        Ok(format!("{}{}", self.base_api_url, path))
    }

    /// Returns categories, including feed and unread counts.
    pub fn categories(&self) -> Result<Vec<MinifluxCategory>, AppError> {
        self.get_json("/categories", &[("counts", "true".to_string())])
    }

    /// Returns an ordered and filtered page of entries.
    pub fn entries(&self, query: EntryListQuery<'_>) -> Result<MinifluxEntries, AppError> {
        let mut query_parameters = vec![
            ("status", query.status.query_value().to_string()),
            ("order", "published_at".to_string()),
            ("direction", "desc".to_string()),
            ("limit", query.limit.to_string()),
            ("offset", query.offset.to_string()),
        ];
        if let Some(category_id) = query.category_id {
            query_parameters.push(("category_id", category_id.to_string()));
        }
        if let Some(feed_id) = query.feed_id {
            query_parameters.push(("feed_id", feed_id.to_string()));
        }
        if let Some(search) = query.search {
            query_parameters.push(("search", search.to_string()));
        }
        if query.starred {
            query_parameters.push(("starred", "true".to_string()));
        }
        self.get_json("/entries", &query_parameters)
    }

    /// Returns one entry without changing its read status.
    pub fn entry(&self, entry_id: i64) -> Result<MinifluxEntry, AppError> {
        self.get_json(&format!("/entries/{entry_id}"), &[])
    }

    /// Returns content fetched from an entry's original page.
    ///
    /// Miniflux does not persist this fetched content as the entry content.
    pub fn fetched_content(&self, entry_id: i64) -> Result<MinifluxFetchedContent, AppError> {
        self.get_json(&format!("/entries/{entry_id}/fetch-content"), &[])
    }

    /// Changes read status or starred state for a batch of entries.
    pub fn mark_entries(&self, entry_ids: &[i64], operation: MarkKind) -> Result<(), AppError> {
        let body = operation.request_body(entry_ids);
        self.put_json("/entries", &body)
    }

    /// Deletes the API key with the supplied Miniflux ID.
    pub fn delete_api_key(&self, api_key_id: i64) -> Result<(), AppError> {
        let response = self
            .http
            .delete(self.url(&format!("/api-keys/{api_key_id}"))?)
            .header("X-Auth-Token", &self.api_token)
            .send()?;
        Self::require_success(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_request_has_exact_contract() {
        let body = MarkKind::Read.request_body(&[1, 2]);
        assert_eq!(
            body,
            serde_json::json!({"entry_ids": [1, 2], "status": "read"})
        );
        let body = MarkKind::Unsave.request_body(&[1]);
        assert_eq!(
            body,
            serde_json::json!({"entry_ids": [1], "starred": false})
        );
    }
}

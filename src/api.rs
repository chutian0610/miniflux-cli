use std::time::Duration;

use crate::cli::EntryStatusFilter;
use crate::config::Config;
use crate::error::AppError;
use crate::models::{
    CreateApiKey, MinifluxApiKey, MinifluxCategory, MinifluxEntries, MinifluxEntry,
    MinifluxFetchedContent,
};

pub struct Client {
    http: reqwest::blocking::Client,
    base_api_url: String,
    api_token: String,
}

#[derive(Debug, Clone)]
pub struct EntryListQuery<'a> {
    pub category_id: Option<i64>,
    pub feed_id: Option<i64>,
    pub search: Option<&'a str>,
    pub status: EntryStatusFilter,
    pub starred: bool,
    pub limit: u64,
    pub offset: u64,
}

impl Client {
    pub fn new(config: &Config) -> Result<Self, AppError> {
        Ok(Self {
            http: reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|error| AppError::Internal(error.to_string()))?,
            base_api_url: config.base_api_url.clone(),
            api_token: config.api_token.clone(),
        })
    }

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
        self.decode_json(response)
    }

    pub fn create_api_key(
        base_api_url: &str,
        username: &str,
        password: &str,
        description: &str,
    ) -> Result<MinifluxApiKey, AppError> {
        let http = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let response = http
            .post(format!("{base_api_url}/api-keys"))
            .basic_auth(username.to_string(), Some(password.to_string()))
            .json(&CreateApiKey {
                description: description.to_string(),
            })
            .send()?;
        Self::decode_response(response)
    }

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

    fn decode_json<T>(&self, response: reqwest::blocking::Response) -> Result<T, AppError>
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

    pub fn categories(&self) -> Result<Vec<MinifluxCategory>, AppError> {
        self.get_json("/categories", &[("counts", "true".to_string())])
    }

    pub fn entries(&self, query: EntryListQuery<'_>) -> Result<MinifluxEntries, AppError> {
        let mut query_parameters = vec![
            ("status", query.status.as_query_value().to_string()),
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

    pub fn entry(&self, entry_id: i64) -> Result<MinifluxEntry, AppError> {
        self.get_json(&format!("/entries/{entry_id}"), &[])
    }

    pub fn fetched_content(&self, entry_id: i64) -> Result<MinifluxFetchedContent, AppError> {
        self.get_json(&format!("/entries/{entry_id}/fetch-content"), &[])
    }

    pub fn mark_entries(
        &self,
        entry_ids: &[i64],
        operation: crate::cli::MarkOperation,
    ) -> Result<(), AppError> {
        let body = operation.request_body(entry_ids);
        self.put_json("/entries", &body)
    }

    pub fn delete_api_key(&self, api_key_id: i64) -> Result<(), AppError> {
        let response = self
            .http
            .delete(self.url(&format!("/api-keys/{api_key_id}"))?)
            .header("X-Auth-Token", &self.api_token)
            .send()?;
        Self::require_success(response)
    }
}

impl EntryStatusFilter {
    fn as_query_value(self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::Read => "read",
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn operation_request_has_exact_contract() {
        let body = crate::cli::MarkOperation::Read.request_body(&[1, 2]);
        assert_eq!(
            body,
            serde_json::json!({"entry_ids": [1, 2], "status": "read"})
        );
        let body = crate::cli::MarkOperation::Unsave.request_body(&[1]);
        assert_eq!(
            body,
            serde_json::json!({"entry_ids": [1], "starred": false})
        );
    }
}

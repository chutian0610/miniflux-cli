//! Runtime credentials, private local configuration, and URL normalization.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// The schema version accepted and written by this release.
pub const CONFIG_VERSION: u8 = 1;

/// Normalized in-memory credentials used for an authenticated request.
#[derive(Debug, Clone)]
pub struct Config {
    /// Miniflux API base URL, including `/v1`.
    pub base_api_url: String,
    /// API bearer-style token sent in the `X-Auth-Token` header.
    pub api_token: String,
}

/// Versioned API-key state persisted outside the process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredConfig {
    /// Local configuration schema version.
    pub version: u8,
    /// Miniflux server root URL without `/v1`.
    pub base_url: String,
    /// API token saved by login.
    pub api_token: String,
    /// Miniflux API-key ID used for logout revocation.
    ///
    /// `0` means an imported key whose remote ID is unknown.
    pub api_key_id: i64,
}

impl Config {
    /// Loads credentials from environment overrides or optional local config.
    pub fn load(config_path: Option<&Path>) -> Result<Self, AppError> {
        let stored = StoredConfig::read_opt(config_path)?;
        let base_url = std::env::var("MINIFLUX_BASE_URL")
            .ok()
            .or_else(|| stored.as_ref().map(|config| config.base_url.clone()));
        let api_token = std::env::var("MINIFLUX_API_TOKEN")
            .ok()
            .or_else(|| stored.as_ref().map(|config| config.api_token.clone()));

        let base_url = base_url.ok_or_else(|| {
            AppError::Config("MINIFLUX_BASE_URL or local config is required".to_string())
        })?;
        let api_token = api_token.ok_or_else(|| {
            AppError::Config("MINIFLUX_API_TOKEN or auth login is required".to_string())
        })?;
        Self::from_sources(&base_url, &api_token)
    }

    /// Validates and normalizes credentials supplied directly by a caller.
    pub fn from_sources(base_url: &str, api_token: &str) -> Result<Self, AppError> {
        let base_api_url = normalize_base_url(base_url)?;
        if api_token.is_empty() {
            return Err(AppError::Config(
                "MINIFLUX_API_TOKEN must not be empty".to_string(),
            ));
        }
        if reqwest::header::HeaderValue::try_from(api_token.to_string()).is_err() {
            return Err(AppError::Config(
                "MINIFLUX_API_TOKEN contains invalid HTTP header characters".to_string(),
            ));
        }
        Ok(Self {
            base_api_url,
            api_token: api_token.to_string(),
        })
    }
}

impl StoredConfig {
    /// Returns the explicit path or the platform-specific default path.
    pub fn config_path(config_path: Option<&Path>) -> Result<PathBuf, AppError> {
        config_path
            .map(Path::to_path_buf)
            .or_else(|| {
                dirs::config_dir()
                    .map(|directory| directory.join("miniflux-cli").join("config.json"))
            })
            .ok_or_else(|| {
                AppError::Config("cannot determine the local config directory".to_string())
            })
    }

    /// Reads local configuration, returning `None` when the file is absent.
    pub fn read_opt(config_path: Option<&Path>) -> Result<Option<Self>, AppError> {
        let path = Self::config_path(config_path)?;
        match fs::read(&path) {
            Ok(contents) => Self::decode(contents),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(AppError::Config(format!(
                "cannot read local config {}: {error}",
                path.display()
            ))),
        }
    }

    /// Validates and atomically writes the configuration.
    ///
    /// On Unix, both the temporary file and destination are private.
    pub fn write(&self, config_path: Option<&Path>) -> Result<PathBuf, AppError> {
        self.validate()?;
        let path = Self::config_path(config_path)?;
        let parent = path.parent().ok_or_else(|| {
            AppError::Config("local config path has no parent directory".to_string())
        })?;
        fs::create_dir_all(parent).map_err(|error| {
            AppError::Config(format!(
                "cannot create local config directory {}: {error}",
                parent.display()
            ))
        })?;

        let temporary_path = parent.join(format!(".{}.config.json.tmp", std::process::id()));
        let temporary = Self::create_private_file(&temporary_path)?;
        let result = Self::write_atomic(temporary, &temporary_path, &path, self);
        if result.is_err() {
            let _ = fs::remove_file(&temporary_path);
        }
        result.map(|()| path)
    }

    /// Removes local configuration and returns its former path.
    pub fn remove(config_path: Option<&Path>) -> Result<PathBuf, AppError> {
        let path = Self::config_path(config_path)?;
        fs::remove_file(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                AppError::Config(format!("local config does not exist: {}", path.display()))
            } else {
                AppError::Config(format!(
                    "cannot remove local config {}: {error}",
                    path.display()
                ))
            }
        })?;
        Ok(path)
    }

    fn decode(contents: Vec<u8>) -> Result<Option<Self>, AppError> {
        let config: Self = serde_json::from_slice(&contents).map_err(|_| {
            AppError::Config("local config is not valid miniflux-cli JSON".to_string())
        })?;
        config.validate()?;
        Ok(Some(config))
    }

    fn validate(&self) -> Result<(), AppError> {
        if self.version != CONFIG_VERSION {
            return Err(AppError::Config(format!(
                "local config version {} is not supported",
                self.version
            )));
        }
        normalize_base_url(&self.base_url)?;
        if self.api_token.is_empty() {
            return Err(AppError::Config(
                "local config API token is empty".to_string(),
            ));
        }
        if reqwest::header::HeaderValue::try_from(self.api_token.clone()).is_err() {
            return Err(AppError::Config(
                "local config API token contains invalid HTTP header characters".to_string(),
            ));
        }
        if self.api_key_id < 0 {
            return Err(AppError::Config(
                "local config API key ID must not be negative".to_string(),
            ));
        }
        Ok(())
    }

    fn create_private_file(path: &Path) -> Result<File, AppError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
                .map_err(|error| {
                    AppError::Config(format!(
                        "cannot create private config file {}: {error}",
                        path.display()
                    ))
                })
        }
        #[cfg(not(unix))]
        {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(|error| {
                    AppError::Config(format!(
                        "cannot create config file {}: {error}",
                        path.display()
                    ))
                })
        }
    }

    fn write_atomic(
        mut temporary: File,
        temporary_path: &Path,
        destination: &Path,
        config: &Self,
    ) -> Result<(), AppError> {
        let contents = serde_json::to_vec_pretty(config)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        temporary
            .write_all(&contents)
            .map_err(|error| AppError::Config(format!("cannot write local config: {error}")))?;
        temporary
            .sync_all()
            .map_err(|error| AppError::Config(format!("cannot flush local config: {error}")))?;
        drop(temporary);
        fs::rename(temporary_path, destination).map_err(|error| {
            AppError::Config(format!(
                "cannot replace local config {}: {error}",
                destination.display()
            ))
        })?;
        Ok(())
    }
}

/// Parses and validates a Miniflux server root URL.
///
/// Unlike [`normalize_base_url`], this does not append `/v1`.
pub fn normalize_root_url(raw: &str) -> Result<reqwest::Url, AppError> {
    let parsed = reqwest::Url::parse(raw)
        .map_err(|error| AppError::Config(format!("MINIFLUX_BASE_URL is invalid: {error}")))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(AppError::Config(
            "MINIFLUX_BASE_URL must use http or https".to_string(),
        ));
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(AppError::Config(
            "MINIFLUX_BASE_URL must not contain a query or fragment".to_string(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::Config(
            "MINIFLUX_BASE_URL cannot contain credentials".to_string(),
        ));
    }
    Ok(parsed)
}

/// Normalizes a Miniflux server root URL and appends the `/v1` API prefix.
pub fn normalize_base_url(raw: &str) -> Result<String, AppError> {
    let mut normalized = normalize_root_url(raw)?;
    let path = normalized.path().to_string();
    normalized.set_path(path.trim_end_matches('/'));
    normalized
        .path_segments_mut()
        .map_err(|_| AppError::Config("MINIFLUX_BASE_URL cannot be a base URL".to_string()))?
        .push("v1");
    Ok(normalized.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_v1_and_removes_trailing_slash() {
        assert_eq!(
            normalize_base_url("https://miniflux.example.org").unwrap(),
            "https://miniflux.example.org/v1"
        );
        assert_eq!(
            normalize_base_url("https://example.org/miniflux/").unwrap(),
            "https://example.org/miniflux/v1"
        );
    }

    #[test]
    fn rejects_invalid_base_urls() {
        assert!(normalize_base_url("ftp://example.org").is_err());
        assert!(normalize_base_url("https://example.org/miniflux?x=1").is_err());
        assert!(normalize_base_url("https://example.org/#reader").is_err());
        assert!(normalize_base_url("https://alice@example.org").is_err());
    }

    #[test]
    fn serializes_a_versioned_local_config() {
        let config = StoredConfig {
            version: CONFIG_VERSION,
            base_url: "https://miniflux.example.org".to_string(),
            api_token: "stored-api-token".to_string(),
            api_key_id: 8,
        };
        let value = serde_json::to_value(&config).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "version": 1,
                "base_url": "https://miniflux.example.org",
                "api_token": "stored-api-token",
                "api_key_id": 8
            })
        );
    }
}

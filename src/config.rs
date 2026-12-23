//! Runtime credentials, private local configuration, and ServerRoot validation.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::de::{Error as _, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// The schema version accepted and written by this release.
pub const CONFIG_VERSION: u8 = 1;

/// Normalized in-memory credentials used for an authenticated request.
#[derive(Debug, Clone)]
pub struct Config {
    /// Validated Miniflux server root.
    root: ServerRoot,
    /// API bearer-style token sent in the `X-Auth-Token` header.
    api_token: String,
}

impl Config {
    /// Miniflux API base URL derived from the validated root.
    pub fn base_api_url(&self) -> String {
        self.root.base_api_url()
    }

    /// API bearer-style token sent in the `X-Auth-Token` header.
    pub fn api_token(&self) -> &str {
        &self.api_token
    }
}

/// Versioned API-key state persisted outside the process.
#[derive(Debug, Clone, Serialize)]
pub struct StoredConfig {
    /// Local configuration schema version.
    pub version: u8,
    /// Miniflux server root URL without `/v1`.
    pub base_url: String,
    /// API token saved by login.
    pub api_token: String,
    /// Miniflux API-key ID used for logout revocation, when known.
    ///
    /// `None` means an imported key whose remote ID is unknown.
    pub api_key_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ApiKeyIdValue {
    Null,
    Id(i64),
}

struct StoredConfigInput {
    version: u8,
    base_url: String,
    api_token: String,
    api_key_id: ApiKeyIdValue,
}

struct StoredConfigInputVisitor;

impl<'de> Visitor<'de> for StoredConfigInputVisitor {
    type Value = StoredConfigInput;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a versioned local config object")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut version = None;
        let mut base_url = None;
        let mut api_token = None;
        let mut api_key_id = None;
        while let Some(field) = map.next_key::<String>()? {
            match field.as_str() {
                "version" => {
                    version = Some(map.next_value::<u8>()?);
                }
                "base_url" => {
                    base_url = Some(map.next_value::<String>()?);
                }
                "api_token" => {
                    api_token = Some(map.next_value::<String>()?);
                }
                "api_key_id" => {
                    api_key_id = Some(map.next_value::<ApiKeyIdValue>()?);
                }
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(StoredConfigInput {
            version: version.ok_or_else(|| A::Error::missing_field("version"))?,
            base_url: base_url.ok_or_else(|| A::Error::missing_field("base_url"))?,
            api_token: api_token.ok_or_else(|| A::Error::missing_field("api_token"))?,
            api_key_id: api_key_id.ok_or_else(|| A::Error::missing_field("api_key_id"))?,
        })
    }
}

impl<'de> Deserialize<'de> for StoredConfigInput {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(StoredConfigInputVisitor)
    }
}

impl<'de> Deserialize<'de> for StoredConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let input = StoredConfigInput::deserialize(deserializer)?;
        let api_key_id = match input.api_key_id {
            ApiKeyIdValue::Null | ApiKeyIdValue::Id(0) => None,
            ApiKeyIdValue::Id(api_key_id) => Some(api_key_id),
        };
        let config = Self {
            version: input.version,
            base_url: input.base_url,
            api_token: input.api_token,
            api_key_id,
        };
        config
            .validate()
            .map_err(|error| D::Error::custom(error.payload().message))?;
        Ok(config)
    }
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
        let root = ServerRoot::parse(base_url)?;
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
            root,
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
        Ok(Some(config))
    }

    fn validate(&self) -> Result<(), AppError> {
        if self.version != CONFIG_VERSION {
            return Err(AppError::Config(format!(
                "local config version {} is not supported",
                self.version
            )));
        }
        ServerRoot::parse(&self.base_url)?;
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
        if self.api_key_id.is_some_and(|api_key_id| api_key_id <= 0) {
            return Err(AppError::Config(
                "local config API key ID must be positive or null".to_string(),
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

/// A validated Miniflux server root with derived serialization and REST views.
#[derive(Debug, Clone)]
pub struct ServerRoot {
    root: reqwest::Url,
}

impl ServerRoot {
    /// Parses and validates a Miniflux server root URL.
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        let root = reqwest::Url::parse(raw)
            .map_err(|error| AppError::Config(format!("MINIFLUX_BASE_URL is invalid: {error}")))?;
        if root.scheme() != "http" && root.scheme() != "https" {
            return Err(AppError::Config(
                "MINIFLUX_BASE_URL must use http or https".to_string(),
            ));
        }
        if root.query().is_some() || root.fragment().is_some() {
            return Err(AppError::Config(
                "MINIFLUX_BASE_URL must not contain a query or fragment".to_string(),
            ));
        }
        if !root.username().is_empty() || root.password().is_some() {
            return Err(AppError::Config(
                "MINIFLUX_BASE_URL cannot contain credentials".to_string(),
            ));
        }
        Ok(Self { root })
    }

    /// The stable server root stored in Auth Config.
    pub fn root_url(&self) -> String {
        self.trimmed_root().to_string()
    }

    /// The Miniflux REST base URL derived from the same root.
    pub fn base_api_url(&self) -> String {
        let mut root = self.trimmed_root();
        root.path_segments_mut()
            .map(|mut segments| {
                segments.push("v1");
            })
            .expect("a parsed URL always accepts path segments");
        root.to_string()
    }

    fn trimmed_root(&self) -> reqwest::Url {
        let mut root = self.root.clone();
        let path = root.path().to_string();
        root.set_path(path.trim_end_matches('/'));
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_v1_and_removes_trailing_slash() {
        assert_eq!(
            ServerRoot::parse("https://miniflux.example.org")
                .unwrap()
                .base_api_url(),
            "https://miniflux.example.org/v1"
        );
        assert_eq!(
            ServerRoot::parse("https://example.org/miniflux/")
                .unwrap()
                .base_api_url(),
            "https://example.org/miniflux/v1"
        );
        assert_eq!(
            ServerRoot::parse("https://example.org/miniflux/")
                .unwrap()
                .root_url(),
            "https://example.org/miniflux"
        );
    }

    #[test]
    fn rejects_invalid_base_urls() {
        assert!(ServerRoot::parse("ftp://example.org").is_err());
        assert!(ServerRoot::parse("https://example.org/miniflux?x=1").is_err());
        assert!(ServerRoot::parse("https://example.org/#reader").is_err());
        assert!(ServerRoot::parse("https://alice@example.org").is_err());
    }

    #[test]
    fn serializes_a_versioned_local_config() {
        let config = StoredConfig {
            version: CONFIG_VERSION,
            base_url: "https://miniflux.example.org".to_string(),
            api_token: "stored-api-token".to_string(),
            api_key_id: Some(8),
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

    #[test]
    fn normalizes_the_v0_2_0_unknown_id_sentinel_to_null() {
        let contents = serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "base_url": "https://miniflux.example.org",
            "api_token": "stored-api-token",
            "api_key_id": 0
        }))
        .unwrap();
        let config = StoredConfig::decode(contents).unwrap().unwrap();
        assert_eq!(config.api_key_id, None);
    }

    #[test]
    fn requires_an_api_key_id_field() {
        let contents = serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "base_url": "https://miniflux.example.org",
            "api_token": "stored-api-token"
        }))
        .unwrap();
        assert!(StoredConfig::decode(contents).is_err());
    }
}

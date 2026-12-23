//! Login and logout flows for local Miniflux API-key configuration.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::api::Client;
use crate::cli::{CommandOutput, LoginOutput, LogoutOutput, SuccessEnvelope};
use crate::config::{Config, StoredConfig};
use crate::error::AppError;

/// Input values for creating an API key and storing a local configuration.
#[derive(Debug)]
pub struct LoginOptions {
    /// Miniflux server root URL; falls back to `MINIFLUX_BASE_URL`.
    pub base_url: Option<String>,
    /// Miniflux username; omitted values prompt interactively.
    pub username: Option<String>,
    /// Whether to read a one-line password from stdin.
    pub password_stdin: bool,
    /// Optional API-key description.
    pub description: Option<String>,
    /// Optional non-default local configuration path.
    pub config: Option<PathBuf>,
    /// Whether an existing local configuration may be replaced.
    pub force: bool,
}

/// Input values for revoking and removing a local configuration.
#[derive(Debug)]
pub struct LogoutOptions {
    /// Optional non-default local configuration path.
    pub config: Option<PathBuf>,
}

/// Creates a Miniflux API key and atomically stores it locally.
///
/// Existing configuration is rejected unless `options.force` is set. Force
/// replacement does not revoke the previous key; use [`logout`] for that.
pub fn login(options: LoginOptions) -> Result<CommandOutput, AppError> {
    let base_url = options.base_url.clone().or_else(|| {
        std::env::var("MINIFLUX_BASE_URL")
            .ok()
            .filter(|base_url| !base_url.is_empty())
    });
    let base_api_url = normalize_root_api_url(base_url.as_deref())?;
    let username = match options.username.as_deref() {
        Some(username) => require_text("username", username)?,
        None => prompt_username()?,
    };
    let password = if options.password_stdin {
        read_password_from_stdin()?
    } else {
        prompt_password()?
    };
    let description = match options.description.as_deref() {
        Some(description) => require_text("description", description)?,
        None => default_description(),
    };

    let config_path = StoredConfig::config_path(options.config.as_deref())?;
    if config_path.exists() && !options.force {
        return Err(AppError::InvalidInput {
            message: format!(
                "local config already exists: {}; pass --force to replace it",
                config_path.display()
            ),
            status: None,
        });
    }

    let api_key = Client::create_api_key(&base_api_url, &username, &password, &description)?;
    if api_key.id <= 0 || api_key.token.is_empty() {
        return Err(AppError::Internal(
            "Miniflux returned an incomplete API-key response".to_string(),
        ));
    }

    let stored = StoredConfig {
        version: crate::config::CONFIG_VERSION,
        base_url: normalize_root_url_for_storage(base_url.as_deref())?,
        api_token: api_key.token,
        api_key_id: api_key.id,
    };
    let saved_path = stored.write(options.config.as_deref())?;

    Ok(CommandOutput::Login(SuccessEnvelope {
        data: LoginOutput {
            config_path: saved_path.display().to_string(),
            api_key_id: api_key.id,
            description: api_key.description,
            created_at: api_key.created_at,
        },
    }))
}

/// Revokes the configured API key when possible and removes local state.
///
/// A missing remote API key is treated as already revoked; the local file is
/// still removed.
pub fn logout(options: LogoutOptions) -> Result<CommandOutput, AppError> {
    let stored = StoredConfig::read_opt(options.config.as_deref())?.ok_or_else(|| {
        AppError::Config("local config does not exist; run auth login first".to_string())
    })?;
    let config = Config::from_sources(&stored.base_url, &stored.api_token)?;
    let client = Client::new(&config)?;
    let revoked = match client.delete_api_key(stored.api_key_id) {
        Ok(()) => true,
        Err(AppError::NotFound { .. }) => false,
        Err(error) => return Err(error),
    };
    let removed_path = StoredConfig::remove(options.config.as_deref())?;

    Ok(CommandOutput::Logout(SuccessEnvelope {
        data: LogoutOutput {
            config_path: removed_path.display().to_string(),
            api_key_id: stored.api_key_id,
            revoked,
        },
    }))
}

fn normalize_root_api_url(base_url: Option<&str>) -> Result<String, AppError> {
    let base_url = base_url.ok_or_else(|| {
        AppError::Config("MINIFLUX_BASE_URL or --base-url is required for auth login".to_string())
    })?;
    crate::config::normalize_base_url(base_url)
}

fn normalize_root_url_for_storage(base_url: Option<&str>) -> Result<String, AppError> {
    let base_url = base_url.ok_or_else(|| {
        AppError::Config("MINIFLUX_BASE_URL or --base-url is required for auth login".to_string())
    })?;
    let mut normalized = crate::config::normalize_root_url(base_url)?;
    let path = normalized.path().to_string();
    normalized.set_path(path.trim_end_matches('/'));
    Ok(normalized.to_string())
}

fn require_text(field: &str, value: &str) -> Result<String, AppError> {
    if value.is_empty() {
        Err(AppError::InvalidInput {
            message: format!("{field} must not be empty"),
            status: None,
        })
    } else {
        Ok(value.to_string())
    }
}

fn prompt_username() -> Result<String, AppError> {
    let mut stderr = io::stderr();
    stderr
        .write_all(b"Miniflux username: ")
        .and_then(|()| stderr.flush())
        .map_err(|error| AppError::InvalidInput {
            message: format!("cannot prompt for username: {error}"),
            status: None,
        })?;
    let mut username = String::new();
    io::stdin()
        .lock()
        .read_line(&mut username)
        .map_err(|error| AppError::InvalidInput {
            message: format!("cannot read username: {error}"),
            status: None,
        })?;
    require_text("username", username.trim())
}

fn prompt_password() -> Result<String, AppError> {
    rpassword::prompt_password("Miniflux password: ").map_err(|error| AppError::InvalidInput {
        message: format!("cannot prompt for password; use a TTY or --password-stdin: {error}"),
        status: None,
    })
}

fn read_password_from_stdin() -> Result<String, AppError> {
    let mut password = String::new();
    io::stdin()
        .lock()
        .read_line(&mut password)
        .map_err(|error| AppError::InvalidInput {
            message: format!("cannot read password from stdin: {error}"),
            status: None,
        })?;
    let password = password.trim_end_matches(['\r', '\n']);
    require_text("password", password)
}

fn default_description() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    format!("miniflux-cli {timestamp}")
}

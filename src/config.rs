use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct Config {
    pub base_api_url: String,
    pub api_token: String,
}

impl Config {
    pub fn from_env() -> Result<Self, AppError> {
        let base_url = std::env::var("MINIFLUX_BASE_URL")
            .map_err(|_| AppError::Config("MINIFLUX_BASE_URL is required".to_string()))?;
        let base_api_url = normalize_base_url(&base_url)?;
        let api_token = std::env::var("MINIFLUX_API_TOKEN")
            .map_err(|_| AppError::Config("MINIFLUX_API_TOKEN is required".to_string()))?;
        if api_token.is_empty() {
            return Err(AppError::Config(
                "MINIFLUX_API_TOKEN must not be empty".to_string(),
            ));
        }
        if reqwest::header::HeaderValue::try_from(api_token.as_str()).is_err() {
            return Err(AppError::Config(
                "MINIFLUX_API_TOKEN contains invalid HTTP header characters".to_string(),
            ));
        }
        Ok(Self {
            base_api_url,
            api_token,
        })
    }
}

pub fn normalize_base_url(raw: &str) -> Result<String, AppError> {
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

    let mut normalized = parsed;
    let path = normalized.path().to_string();
    normalized.set_path(path.trim_end_matches('/'));
    normalized
        .path_segments_mut()
        .map_err(|_| AppError::Config("MINIFLUX_BASE_URL cannot contain credentials".to_string()))?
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
    }
}

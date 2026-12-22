use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    InvalidInput,
    Config,
    Auth,
    NotFound,
    Api,
    Network,
    Internal,
}

#[derive(Debug, Serialize)]
pub struct ErrorPayload {
    pub kind: ErrorKind,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
}

#[derive(Debug)]
pub enum AppError {
    InvalidInput {
        message: String,
        status: Option<u16>,
    },
    Config(String),
    Auth {
        status: u16,
    },
    NotFound {
        status: u16,
    },
    Api {
        status: u16,
    },
    Network(String),
    Internal(String),
}

impl AppError {
    pub fn payload(&self) -> ErrorPayload {
        match self {
            Self::InvalidInput { message, status } => ErrorPayload {
                kind: self.kind(),
                message: message.clone(),
                status: *status,
            },
            Self::Config(message) | Self::Network(message) | Self::Internal(message) => {
                ErrorPayload {
                    kind: self.kind(),
                    message: message.clone(),
                    status: None,
                }
            }
            Self::Auth { status } | Self::NotFound { status } | Self::Api { status } => {
                ErrorPayload {
                    kind: self.kind(),
                    message: self.message(),
                    status: Some(*status),
                }
            }
        }
    }

    fn kind(&self) -> ErrorKind {
        match self {
            Self::InvalidInput { .. } => ErrorKind::InvalidInput,
            Self::Config(_) => ErrorKind::Config,
            Self::Auth { .. } => ErrorKind::Auth,
            Self::NotFound { .. } => ErrorKind::NotFound,
            Self::Api { .. } => ErrorKind::Api,
            Self::Network(_) => ErrorKind::Network,
            Self::Internal(_) => ErrorKind::Internal,
        }
    }

    fn message(&self) -> String {
        match self {
            Self::InvalidInput { message, .. }
            | Self::Config(message)
            | Self::Network(message)
            | Self::Internal(message) => message.clone(),
            Self::Auth { status } | Self::NotFound { status } | Self::Api { status } => {
                format!("Miniflux returned HTTP {status}")
            }
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self.kind() {
            ErrorKind::InvalidInput | ErrorKind::Config => 2,
            ErrorKind::Auth => 3,
            ErrorKind::NotFound | ErrorKind::Api | ErrorKind::Network => 4,
            ErrorKind::Internal => 5,
        }
    }

    pub fn from_status(status: u16) -> Self {
        match status {
            400 | 422 => Self::InvalidInput {
                message: format!("Miniflux returned HTTP {status}"),
                status: Some(status),
            },
            401 | 403 => Self::Auth { status },
            404 => Self::NotFound { status },
            _ => Self::Api { status },
        }
    }
}

impl From<reqwest::Error> for AppError {
    fn from(error: reqwest::Error) -> Self {
        Self::Network(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_http_statuses_to_stable_kinds() {
        assert_eq!(AppError::from_status(401).kind(), ErrorKind::Auth);
        assert_eq!(AppError::from_status(404).kind(), ErrorKind::NotFound);
        assert_eq!(AppError::from_status(422).kind(), ErrorKind::InvalidInput);
        assert_eq!(AppError::from_status(500).kind(), ErrorKind::Api);
    }

    #[test]
    fn maps_error_kinds_to_exit_codes() {
        assert_eq!(AppError::Config("bad config".into()).exit_code(), 2);
        assert_eq!(AppError::Auth { status: 401 }.exit_code(), 3);
        assert_eq!(AppError::Network("offline".into()).exit_code(), 4);
        assert_eq!(AppError::Internal("panic".into()).exit_code(), 5);
    }
}

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;

#[derive(Debug, Parser)]
#[command(
    name = "miniflux-cli",
    version,
    about = "Read and manage Miniflux entries through a JSON contract",
    long_about = "A JSON-first Miniflux CLI for AI readers.\n\nSuccessful commands write one JSON document to stdout. Failed commands write a stable JSON error to stdout and a human diagnostic to stderr. Reading an Entry never changes Read Status.",
    after_help = "MINIFLUX_BASE_URL and MINIFLUX_API_TOKEN override the local auth config when set."
)]
pub struct Cli {
    /// Minimum Body Text length in Unicode scalar values before browser fallback is suggested.
    #[arg(
        long,
        default_value_t = 120,
        value_name = "N",
        help = "Needs Browser threshold in Unicode scalar values"
    )]
    pub needs_browser_threshold: u32,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Authenticate this machine and manage its local API-key config.
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Work with Miniflux categories.
    Categories {
        #[command(subcommand)]
        command: CategoriesCommand,
    },
    /// Read Entries or change their explicit state.
    Entries {
        #[command(subcommand)]
        command: EntriesCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Create a Miniflux API key and save it in a private local config.
    Login {
        /// Miniflux server root URL; defaults to MINIFLUX_BASE_URL.
        #[arg(long, value_name = "URL")]
        base_url: Option<String>,
        /// Miniflux username; omit it to prompt.
        #[arg(long, value_name = "USERNAME")]
        username: Option<String>,
        /// Read the password from one line of stdin instead of a hidden prompt.
        #[arg(long)]
        password_stdin: bool,
        /// API-key description; defaults to miniflux-cli plus a Unix timestamp.
        #[arg(long, value_name = "TEXT")]
        description: Option<String>,
        /// Local config path; defaults to the platform config directory.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Replace an existing local config; the previous API key stays valid.
        #[arg(long)]
        force: bool,
    },
    /// Revoke the saved API key and remove the local config.
    Logout {
        /// Local config path; defaults to the platform config directory.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum CategoriesCommand {
    /// List categories with feed and unread counts.
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EntryStatusFilter {
    Unread,
    Read,
}

#[derive(Debug, Subcommand)]
pub enum EntriesCommand {
    /// List Entries ordered by newest published date.
    List {
        /// Restrict results to one category.
        #[arg(long, value_name = "ID")]
        category_id: Option<i64>,
        /// Restrict results to one feed.
        #[arg(long, value_name = "ID")]
        feed_id: Option<i64>,
        /// Use Miniflux full-text search syntax.
        #[arg(long, value_name = "TEXT")]
        search: Option<String>,
        /// Filter by Read Status; the default only returns unread Entries.
        #[arg(
            long,
            value_enum,
            default_value_t = EntryStatusFilter::Unread,
            value_name = "STATUS"
        )]
        status: EntryStatusFilter,
        /// Return only starred Entries; omit this flag to include both starred states.
        #[arg(long)]
        starred: bool,
        /// Maximum number of Entries to return.
        #[arg(long, default_value_t = 20, value_name = "N")]
        limit: u64,
        /// Number of Entries to skip.
        #[arg(long, default_value_t = 0, value_name = "N")]
        offset: u64,
    },
    /// Fetch one Entry without changing its Read Status.
    Get {
        /// Miniflux Entry ID.
        entry_id: i64,
        /// Include Entry Content as HTML; omit it to keep output token-efficient.
        #[arg(long)]
        include_html: bool,
    },
    /// Fetch content from the original page without saving it to the Entry.
    FetchContent {
        /// Miniflux Entry ID.
        entry_id: i64,
        /// Include fetched content as HTML; omit it to keep output token-efficient.
        #[arg(long)]
        include_html: bool,
    },
    /// Mark one or more Entries as read in one batch request.
    Read {
        /// One or more Miniflux Entry IDs.
        entry_ids: Vec<i64>,
    },
    /// Mark one or more Entries as unread in one batch request.
    Unread {
        /// One or more Miniflux Entry IDs.
        entry_ids: Vec<i64>,
    },
    /// Star one or more Entries in one batch request.
    Save {
        /// One or more Miniflux Entry IDs.
        entry_ids: Vec<i64>,
    },
    /// Unstar one or more Entries in one batch request.
    Unsave {
        /// One or more Miniflux Entry IDs.
        entry_ids: Vec<i64>,
    },
}

#[derive(Debug, Serialize)]
pub struct SuccessEnvelope<T> {
    pub data: T,
}

#[derive(Debug)]
pub enum CommandOutput {
    Login(SuccessEnvelope<LoginOutput>),
    Logout(SuccessEnvelope<LogoutOutput>),
    EntryList(EntryListOutput),
    Categories(SuccessEnvelope<Vec<CategoryOutput>>),
    Entry(SuccessEnvelope<EntryOutput>),
    FetchedContent(SuccessEnvelope<FetchedContentOutput>),
    Mark(SuccessEnvelope<MarkOutput>),
}

impl CommandOutput {
    pub fn to_json(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::to_value(self)
    }
}

impl serde::Serialize for CommandOutput {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Login(output) => output.serialize(serializer),
            Self::Logout(output) => output.serialize(serializer),
            Self::EntryList(output) => output.serialize(serializer),
            Self::Categories(output) => output.serialize(serializer),
            Self::Entry(output) => output.serialize(serializer),
            Self::FetchedContent(output) => output.serialize(serializer),
            Self::Mark(output) => output.serialize(serializer),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ErrorEnvelope {
    pub data: Option<serde_json::Value>,
    pub error: crate::error::ErrorPayload,
}

#[derive(Debug, Serialize)]
pub struct CategoryOutput {
    pub id: i64,
    pub title: String,
    pub feed_count: i64,
    pub total_unread: i64,
}

#[derive(Debug, Serialize)]
pub struct LoginOutput {
    pub config_path: String,
    pub api_key_id: i64,
    pub description: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct LogoutOutput {
    pub config_path: String,
    pub api_key_id: i64,
    pub revoked: bool,
}

#[derive(Debug, Serialize)]
pub struct EntryOutput {
    pub id: i64,
    pub feed_id: i64,
    pub category_id: Option<i64>,
    pub title: String,
    pub author: String,
    pub published_at: String,
    pub original_url: String,
    pub comments_url: String,
    pub status: String,
    pub starred: bool,
    pub reading_time: i64,
    pub feed_title: String,
    pub body_text: String,
    pub body_text_truncated: bool,
    pub needs_browser: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_html: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FetchedContentOutput {
    pub id: i64,
    pub original_url: String,
    pub body_text: String,
    pub body_text_truncated: bool,
    pub needs_browser: bool,
    pub reading_time: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetched_content_html: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PaginationOutput {
    pub limit: u64,
    pub offset: u64,
    pub total: i64,
    pub has_more: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct EntryListOutput {
    pub data: Vec<EntryOutput>,
    pub pagination: PaginationOutput,
}

#[derive(Debug, Serialize)]
pub struct MarkOutput {
    pub ids: Vec<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starred: Option<bool>,
}

#[derive(Debug, Clone, Copy)]
pub enum MarkOperation {
    Read,
    Unread,
    Save,
    Unsave,
}

impl MarkOperation {
    pub fn from_command(command: &EntriesCommand) -> Option<(Self, Vec<i64>)> {
        match command {
            EntriesCommand::Read { entry_ids } => Some((MarkOperation::Read, entry_ids.clone())),
            EntriesCommand::Unread { entry_ids } => {
                Some((MarkOperation::Unread, entry_ids.clone()))
            }
            EntriesCommand::Save { entry_ids } => Some((MarkOperation::Save, entry_ids.clone())),
            EntriesCommand::Unsave { entry_ids } => {
                Some((MarkOperation::Unsave, entry_ids.clone()))
            }
            _ => None,
        }
    }

    pub fn request_body(&self, entry_ids: &[i64]) -> serde_json::Value {
        let mut body = serde_json::json!({ "entry_ids": entry_ids });
        match self {
            Self::Read => body["status"] = "read".into(),
            Self::Unread => body["status"] = "unread".into(),
            Self::Save => body["starred"] = true.into(),
            Self::Unsave => body["starred"] = false.into(),
        }
        body
    }

    pub fn output(&self, entry_ids: &[i64]) -> MarkOutput {
        match self {
            Self::Read => MarkOutput {
                ids: entry_ids.to_vec(),
                status: Some("read".to_string()),
                starred: None,
            },
            Self::Unread => MarkOutput {
                ids: entry_ids.to_vec(),
                status: Some("unread".to_string()),
                starred: None,
            },
            Self::Save => MarkOutput {
                ids: entry_ids.to_vec(),
                status: None,
                starred: Some(true),
            },
            Self::Unsave => MarkOutput {
                ids: entry_ids.to_vec(),
                status: None,
                starred: Some(false),
            },
        }
    }
}

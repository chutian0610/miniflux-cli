//! Command-line model, subcommands, and serializable output contracts.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;

use crate::api::{EntryStatus, MarkKind};

#[derive(Debug, Parser)]
#[command(
    name = "miniflux-cli",
    version,
    about = "Read and manage Miniflux entries through a JSON contract",
    long_about = "A JSON-first Miniflux CLI for AI readers.\n\nSuccessful commands write one JSON document to stdout. Failed commands write a stable JSON error to stdout and a human diagnostic to stderr. Reading an Entry never changes Read Status.",
    after_help = "MINIFLUX_BASE_URL and MINIFLUX_API_TOKEN override the local auth config when set."
)]
/// Parsed top-level command-line interface.
pub struct Cli {
    /// Minimum Body Text length in Unicode scalar values before browser fallback is suggested.
    #[arg(
        long,
        default_value_t = 120,
        value_name = "N",
        help = "Needs Browser threshold in Unicode scalar values"
    )]
    pub needs_browser_threshold: u32,

    /// Selected top-level command.
    #[command(subcommand)]
    pub command: Command,
}

/// Top-level command families supported by the CLI.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Authenticate this machine and manage its local API-key config.
    #[command(
        after_help = "Run `miniflux-cli auth login --help` for --base-url and credential options."
    )]
    Auth {
        /// Authentication subcommand.
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Work with Miniflux categories.
    Categories {
        /// Category subcommand.
        #[command(subcommand)]
        command: CategoriesCommand,
    },
    /// Read Entries or change their explicit state.
    Entries {
        /// Entry subcommand.
        #[command(subcommand)]
        command: EntriesCommand,
    },
}

/// Authentication subcommands.
#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Create or import a Miniflux API key and save it in a private local config.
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
        /// Import an existing API key read from one line of stdin.
        #[arg(long)]
        api_key_stdin: bool,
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

/// Category subcommands.
#[derive(Debug, Subcommand)]
pub enum CategoriesCommand {
    /// List categories with feed and unread counts.
    List,
}

/// Entry status filter accepted by Miniflux list requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EntryStatusFilter {
    /// Entries that have not been read.
    Unread,
    /// Entries that have been read.
    Read,
}

impl From<EntryStatusFilter> for EntryStatus {
    fn from(status: EntryStatusFilter) -> Self {
        match status {
            EntryStatusFilter::Unread => Self::Unread,
            EntryStatusFilter::Read => Self::Read,
        }
    }
}
/// Entry read, fetch, and state-change subcommands.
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
/// Stable success envelope containing command-specific data.
pub struct SuccessEnvelope<T> {
    /// Command-specific success payload.
    pub data: T,
}

/// Any successful command output as a serializable Rust value.
#[derive(Debug)]
pub enum CommandOutput {
    /// Result of an authentication login.
    Login(SuccessEnvelope<LoginOutput>),
    /// Result of an authentication logout.
    Logout(SuccessEnvelope<LogoutOutput>),
    /// Result of an entry-list request.
    EntryList(EntryListOutput),
    /// Result of a category-list request.
    Categories(SuccessEnvelope<Vec<CategoryOutput>>),
    /// Result of an entry-get request.
    Entry(SuccessEnvelope<EntryOutput>),
    /// Result of an original-content fetch.
    FetchedContent(SuccessEnvelope<FetchedContentOutput>),
    /// Result of a batch state change.
    Mark(SuccessEnvelope<MarkOutput>),
}

impl CommandOutput {
    /// Converts the typed output into the JSON value written to stdout.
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

/// Stable error envelope written to stdout when a command fails.
#[derive(Debug, Serialize)]
pub struct ErrorEnvelope {
    /// Always `None`; retained for symmetry with success envelopes.
    pub data: Option<serde_json::Value>,
    /// Machine-readable error details.
    pub error: crate::error::ErrorPayload,
}

/// One category projected for CLI output.
#[derive(Debug, Serialize)]
pub struct CategoryOutput {
    /// Miniflux category ID.
    pub id: i64,
    /// Category title.
    pub title: String,
    /// Number of feeds in the category.
    pub feed_count: i64,
    /// Number of unread entries across the category.
    pub total_unread: i64,
}

/// Result payload for a successful login.
#[derive(Debug, Serialize)]
pub struct LoginOutput {
    /// Path where the private configuration was written.
    pub config_path: String,
    /// Miniflux API-key ID; `null` for imported keys.
    pub api_key_id: Option<i64>,
    /// Description stored with a created API key; `null` for imported keys.
    pub description: Option<String>,
    /// Whether login imported an existing key rather than creating one.
    ///
    /// Retained as an explicit result flag so callers do not infer it from
    /// null metadata, which could conflict with future Miniflux fields.
    pub imported: bool,
    /// Miniflux-provided creation timestamp; `null` for imported keys.
    pub created_at: Option<String>,
}

/// Result payload for a successful logout.
#[derive(Debug, Serialize)]
pub struct LogoutOutput {
    /// Path of the removed configuration.
    pub config_path: String,
    /// Miniflux API-key ID that logout attempted to revoke.
    ///
    /// `null` when an imported key's remote ID is unknown.
    pub api_key_id: Option<i64>,
    /// Whether Miniflux confirmed that the key was revoked.
    pub revoked: bool,
}

/// A projected entry optimized for text and AI consumption.
#[derive(Debug, Serialize)]
pub struct EntryOutput {
    /// Miniflux entry ID.
    pub id: i64,
    /// Miniflux feed ID.
    pub feed_id: i64,
    /// Category ID from the embedded feed, when Miniflux supplies one.
    pub category_id: Option<i64>,
    /// Entry title.
    pub title: String,
    /// Entry author, when present.
    pub author: String,
    /// Miniflux publication timestamp.
    pub published_at: String,
    /// Original article URL.
    pub original_url: String,
    /// Comments URL supplied by Miniflux.
    pub comments_url: String,
    /// Miniflux entry status, typically `unread` or `read`.
    pub status: String,
    /// Whether the entry is starred.
    pub starred: bool,
    /// Miniflux reading-time estimate in minutes.
    pub reading_time: i64,
    /// Feed title, or an empty string when Miniflux omits the feed.
    pub feed_title: String,
    /// Normalized body text, truncated in list output.
    pub body_text: String,
    /// Whether `body_text` was truncated.
    pub body_text_truncated: bool,
    /// Whether body text is shorter than the configured browser threshold.
    pub needs_browser: bool,
    /// Original entry HTML, included only when explicitly requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_html: Option<String>,
}

/// Content fetched from an entry's original page.
#[derive(Debug, Serialize)]
pub struct FetchedContentOutput {
    /// Miniflux entry ID.
    pub id: i64,
    /// Original article URL.
    pub original_url: String,
    /// Normalized fetched body text.
    pub body_text: String,
    /// Always false; fetched content is not truncated.
    pub body_text_truncated: bool,
    /// Whether body text is shorter than the configured browser threshold.
    pub needs_browser: bool,
    /// Fetched reading-time estimate in minutes.
    pub reading_time: i64,
    /// Fetched HTML, included only when explicitly requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetched_content_html: Option<String>,
}

/// Pagination details for an entry list.
#[derive(Debug, Serialize)]
pub struct PaginationOutput {
    /// Requested page size.
    pub limit: u64,
    /// Requested starting offset.
    pub offset: u64,
    /// Total matching entries reported by Miniflux.
    pub total: i64,
    /// Whether another page is available.
    pub has_more: bool,
    /// Offset to pass to the next list request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u64>,
}

/// Entry list data and its pagination envelope.
#[derive(Debug, Serialize)]
pub struct EntryListOutput {
    /// Projected entries for the requested page.
    pub data: Vec<EntryOutput>,
    /// Pagination information.
    pub pagination: PaginationOutput,
}

/// Result of a batch read/status or starred-state operation.
#[derive(Debug, Serialize)]
pub struct MarkOutput {
    /// Entry IDs included in the request.
    pub ids: Vec<i64>,
    /// New read status, for read and unread operations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// New starred state, for save and unsave operations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starred: Option<bool>,
}

/// A batch state-change operation against Miniflux entries.
#[derive(Debug, Clone, Copy)]
pub enum MarkOperation {
    /// Mark entries as read.
    Read,
    /// Mark entries as unread.
    Unread,
    /// Mark entries as starred.
    Save,
    /// Mark entries as unstarred.
    Unsave,
}

impl MarkOperation {
    /// Extracts the matching operation and entry IDs from a CLI command.
    ///
    /// Returns `None` for commands that do not change state.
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

    /// Converts this CLI operation at the remote-intent seam.
    pub fn remote_kind(self) -> MarkKind {
        match self {
            Self::Read => MarkKind::Read,
            Self::Unread => MarkKind::Unread,
            Self::Save => MarkKind::Save,
            Self::Unsave => MarkKind::Unsave,
        }
    }

    /// Builds the stable CLI output for this operation.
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

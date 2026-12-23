use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;

#[derive(Debug, Parser)]
#[command(
    name = "miniflux-cli",
    version,
    about = "JSON-first Miniflux reader CLI"
)]
pub struct Cli {
    #[arg(long, default_value_t = 120)]
    pub needs_browser_threshold: u32,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Categories {
        #[command(subcommand)]
        command: CategoriesCommand,
    },
    Entries {
        #[command(subcommand)]
        command: EntriesCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum CategoriesCommand {
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EntryStatusFilter {
    Unread,
    Read,
}

#[derive(Debug, Subcommand)]
pub enum EntriesCommand {
    List {
        #[arg(long)]
        category_id: Option<i64>,
        #[arg(long)]
        feed_id: Option<i64>,
        #[arg(long)]
        search: Option<String>,
        #[arg(long, value_enum, default_value_t = EntryStatusFilter::Unread)]
        status: EntryStatusFilter,
        #[arg(long)]
        starred: bool,
        #[arg(long, default_value_t = 20)]
        limit: u64,
        #[arg(long, default_value_t = 0)]
        offset: u64,
    },
    Get {
        entry_id: i64,
        #[arg(long)]
        include_html: bool,
    },
    FetchContent {
        entry_id: i64,
        #[arg(long)]
        include_html: bool,
    },
    Read {
        entry_ids: Vec<i64>,
    },
    Unread {
        entry_ids: Vec<i64>,
    },
    Save {
        entry_ids: Vec<i64>,
    },
    Unsave {
        entry_ids: Vec<i64>,
    },
}

#[derive(Debug, Serialize)]
pub struct SuccessEnvelope<T> {
    pub data: T,
}

#[derive(Debug)]
pub enum CommandOutput {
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

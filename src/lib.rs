#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

//! JSON-first application logic for the Miniflux CLI.
//!
//! The binary in this crate is the primary interface. It parses command-line
//! input with [`cli::Cli`], loads a [`config::Config`], and delegates reads and
//! writes to [`execute`].
//!
//! [`execute`] handles category and entry commands. Authentication is handled
//! by [`auth::login`] and [`auth::logout`] because it creates or removes local
//! configuration rather than requiring an existing one.
//!
//! Successful command data is represented by [`cli::CommandOutput`] and uses a
//! `{"data": ...}` envelope. Failures are represented by [`error::AppError`]
//! and render through a stable error payload.

pub mod api;
pub mod auth;
pub mod cli;
pub mod config;
pub mod error;
pub mod models;
pub mod security;
pub mod text;

use crate::api::{Client, EntryListQuery};
use crate::cli::{
    CategoriesCommand, Command, CommandOutput, EntriesCommand, EntryListOutput, EntryOutput,
    FetchedContentOutput, MarkOperation, PaginationOutput, SuccessEnvelope,
};
use crate::config::Config;
use crate::error::AppError;
use crate::models::{MinifluxCategory, MinifluxEntry};
use crate::text::{needs_browser, normalize_body_text, truncate_by_unicode_scalars};

/// Executes one authenticated category or entry command.
///
/// Authentication commands are rejected here; the binary handles them before
/// loading a regular [`Config`].
///
/// `needs_browser_threshold` is measured in Unicode scalar values.
pub fn execute(
    config: &Config,
    command: &Command,
    needs_browser_threshold: usize,
) -> Result<CommandOutput, AppError> {
    let client = Client::new(config)?;
    let data = match command {
        Command::Auth { .. } => {
            return Err(AppError::Internal(
                "auth commands are handled before command execution".to_string(),
            ))
        }
        Command::Categories {
            command: CategoriesCommand::List,
        } => CommandOutput::Categories(SuccessEnvelope {
            data: categories(&client)?,
        }),
        Command::Entries { command } => match command {
            EntriesCommand::List {
                category_id,
                feed_id,
                search,
                status,
                starred,
                limit,
                offset,
            } => {
                let entries = client.entries(EntryListQuery {
                    category_id: *category_id,
                    feed_id: *feed_id,
                    search: search.as_deref(),
                    status: *status,
                    starred: *starred,
                    limit: *limit,
                    offset: *offset,
                })?;
                CommandOutput::EntryList(entry_list(
                    entries,
                    *limit,
                    *offset,
                    needs_browser_threshold,
                )?)
            }
            EntriesCommand::Get {
                entry_id,
                include_html,
            } => {
                let entry = client.entry(*entry_id)?;
                CommandOutput::Entry(SuccessEnvelope {
                    data: entry_output(
                        &entry,
                        EntryProjection::full(needs_browser_threshold, *include_html),
                    )?,
                })
            }
            EntriesCommand::FetchContent {
                entry_id,
                include_html,
            } => CommandOutput::FetchedContent(SuccessEnvelope {
                data: fetch_content(&client, *entry_id, needs_browser_threshold, *include_html)?,
            }),
            EntriesCommand::Read { .. }
            | EntriesCommand::Unread { .. }
            | EntriesCommand::Save { .. }
            | EntriesCommand::Unsave { .. } => {
                let (operation, entry_ids) =
                    MarkOperation::from_command(command).expect("matched all mark commands");
                if entry_ids.is_empty() {
                    return Err(AppError::InvalidInput {
                        message: "at least one ENTRY_ID is required".to_string(),
                        status: None,
                    });
                }
                client.mark_entries(&entry_ids, operation)?;
                CommandOutput::Mark(SuccessEnvelope {
                    data: operation.output(&entry_ids),
                })
            }
        },
    };
    Ok(data)
}

#[derive(Debug, Clone, Copy)]
struct EntryProjection {
    truncate_body: bool,
    threshold: usize,
    include_html: bool,
}

impl EntryProjection {
    fn list(threshold: usize) -> Self {
        Self {
            truncate_body: true,
            threshold,
            include_html: false,
        }
    }

    fn full(threshold: usize, include_html: bool) -> Self {
        Self {
            truncate_body: false,
            threshold,
            include_html,
        }
    }
}

fn categories(client: &Client) -> Result<Vec<crate::cli::CategoryOutput>, AppError> {
    Ok(client
        .categories()?
        .into_iter()
        .map(category_output)
        .collect())
}

fn category_output(category: MinifluxCategory) -> crate::cli::CategoryOutput {
    crate::cli::CategoryOutput {
        id: category.id,
        title: category.title,
        feed_count: category.feed_count.unwrap_or(0),
        total_unread: category.total_unread.unwrap_or(0),
    }
}

fn entry_list(
    entries: crate::models::MinifluxEntries,
    limit: u64,
    offset: u64,
    threshold: usize,
) -> Result<EntryListOutput, AppError> {
    let data = entries
        .entries
        .iter()
        .map(|entry| entry_output(entry, EntryProjection::list(threshold)))
        .collect::<Result<Vec<_>, _>>()?;
    let has_more =
        entries.total > 0 && (offset as u128 + limit as u128) < entries.total.max(0) as u128;
    Ok(EntryListOutput {
        data,
        pagination: PaginationOutput {
            limit,
            offset,
            total: entries.total,
            has_more,
            next_offset: has_more.then(|| offset.checked_add(limit)).flatten(),
        },
    })
}

fn entry_output(
    entry: &MinifluxEntry,
    projection: EntryProjection,
) -> Result<EntryOutput, AppError> {
    let body_text = normalize_body_text(&entry.content)?;
    let (output_body, truncated) = if projection.truncate_body {
        truncate_by_unicode_scalars(&body_text, 500)
    } else {
        (body_text.clone(), false)
    };
    Ok(EntryOutput {
        id: entry.id,
        feed_id: entry.feed_id,
        category_id: entry.feed.as_ref().map(|feed| feed.category.id),
        title: entry.title.clone(),
        author: entry.author.clone(),
        published_at: entry.published_at.clone(),
        original_url: entry.url.clone(),
        comments_url: entry.comments_url.clone(),
        status: entry.status.clone(),
        starred: entry.starred,
        reading_time: entry.reading_time,
        feed_title: entry
            .feed
            .as_ref()
            .map(|feed| feed.title.clone())
            .unwrap_or_default(),
        body_text: output_body,
        body_text_truncated: truncated,
        needs_browser: needs_browser(&body_text, projection.threshold),
        content_html: projection.include_html.then(|| entry.content.clone()),
    })
}

fn fetch_content(
    client: &Client,
    entry_id: i64,
    threshold: usize,
    include_html: bool,
) -> Result<FetchedContentOutput, AppError> {
    let entry = client.entry(entry_id)?;
    let fetched = client.fetched_content(entry_id)?;
    let body_text = normalize_body_text(&fetched.content)?;
    let truncated = false;
    Ok(FetchedContentOutput {
        id: entry.id,
        original_url: entry.url,
        needs_browser: needs_browser(&body_text, threshold),
        body_text,
        body_text_truncated: truncated,
        reading_time: fetched.reading_time,
        fetched_content_html: include_html.then_some(fetched.content),
    })
}

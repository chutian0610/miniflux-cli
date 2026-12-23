#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

//! JSON-first application logic for the Miniflux CLI.
//!
//! The binary parses command-line input with [`cli::Cli`] and delegates the
//! whole command lifecycle to [`dispatch`]. That application dispatcher loads
//! Auth Config, invokes the relevant command flow, and returns the stable
//! output plus the secret to redact during rendering.
//!
//! [`execute`] remains the narrower authenticated seam for category and entry
//! commands; [`auth::login`] and [`auth::logout`] own Auth Config creation and
//! removal.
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
pub mod projection;
pub mod security;
pub mod text;

use crate::api::{Client, EntryListQuery, EntryStatus};
use crate::auth::{login, logout, LoginOptions, LogoutOptions};
use crate::cli::{
    AuthCommand, CategoriesCommand, Cli, Command, CommandOutput, EntriesCommand, EntryListOutput,
    EntryOutput, FetchedContentOutput, PaginationOutput, SuccessEnvelope,
};
use crate::config::Config;
use crate::error::AppError;
use crate::models::{MinifluxCategory, MinifluxEntry};
use crate::projection::{ProjectedContent, ProjectionRequest};

/// One command after application dispatch, ready for JSON rendering.
#[derive(Debug)]
pub struct ExecutedCommand {
    /// Stable success output.
    pub output: CommandOutput,
    /// Secret to redact from rendered output, when one was used.
    pub redaction_token: Option<String>,
}

/// Owns the lifecycle of every command accepted by [`Cli`].
///
/// The binary uses this application dispatcher instead of learning auth,
/// config-load, remote-call, or projection details itself.
pub fn dispatch(cli: Cli) -> Result<ExecutedCommand, AppError> {
    if cli.needs_browser_threshold == 0 {
        return Err(AppError::InvalidInput {
            message: "--needs-browser-threshold must be at least 1".to_string(),
            status: None,
        });
    }

    match &cli.command {
        Command::Auth { command } => {
            let output = match command {
                AuthCommand::Login {
                    base_url,
                    username,
                    password_stdin,
                    api_key_stdin,
                    description,
                    config,
                    force,
                } => login(LoginOptions {
                    base_url: base_url.clone(),
                    username: username.clone(),
                    password_stdin: *password_stdin,
                    api_key_stdin: *api_key_stdin,
                    description: description.clone(),
                    config: config.clone(),
                    force: *force,
                })?,
                AuthCommand::Logout { config } => logout(LogoutOptions {
                    config: config.clone(),
                })?,
            };
            Ok(ExecutedCommand {
                output,
                redaction_token: None,
            })
        }
        _ => {
            let config = Config::load(None)?;
            let output = execute(&config, &cli.command, cli.needs_browser_threshold as usize)?;
            Ok(ExecutedCommand {
                output,
                redaction_token: Some(config.api_token().to_string()),
            })
        }
    }
}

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
                    status: EntryStatus::from(*status),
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
                        ProjectionRequest::SavedFull {
                            entry: &entry,
                            include_html: *include_html,
                        },
                        needs_browser_threshold,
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
                let (operation, entry_ids) = crate::cli::MarkOperation::from_command(command)
                    .expect("matched all mark commands");
                if entry_ids.is_empty() {
                    return Err(AppError::InvalidInput {
                        message: "at least one ENTRY_ID is required".to_string(),
                        status: None,
                    });
                }
                client.mark_entries(&entry_ids, operation.remote_kind())?;
                CommandOutput::Mark(SuccessEnvelope {
                    data: operation.output(&entry_ids),
                })
            }
        },
    };
    Ok(data)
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
        .map(|entry| entry_output(entry, ProjectionRequest::SavedList(entry), threshold))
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
    request: ProjectionRequest<'_>,
    needs_browser_threshold: usize,
) -> Result<EntryOutput, AppError> {
    let projected: ProjectedContent = crate::projection::project(request, needs_browser_threshold)?;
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
        body_text: projected.body_text,
        body_text_truncated: projected.body_text_truncated,
        needs_browser: projected.needs_browser,
        content_html: projected.html,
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
    let projected = crate::projection::project(
        ProjectionRequest::Fetched {
            entry: &entry,
            content: &fetched,
            include_html,
        },
        threshold,
    )?;
    Ok(FetchedContentOutput {
        id: entry.id,
        original_url: entry.url,
        needs_browser: projected.needs_browser,
        body_text: projected.body_text,
        body_text_truncated: projected.body_text_truncated,
        reading_time: fetched.reading_time,
        fetched_content_html: projected.html,
    })
}

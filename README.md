# miniflux-cli

JSON-first Rust CLI for reading Miniflux entries and explicitly changing their read or saved state.

## Install

```sh
cargo install --path .
```

## Configuration

Read configuration from environment variables only:

```sh
export MINIFLUX_BASE_URL="https://miniflux.example.org"
export MINIFLUX_API_TOKEN="replace-with-an-api-token"
```

The base URL may include a path prefix. The CLI appends `/v1`.

## Commands

```sh
miniflux-cli categories list

miniflux-cli entries list \
  [--category-id ID] \
  [--feed-id ID] \
  [--search TEXT] \
  [--status unread|read] \
  [--starred] \
  [--limit N] \
  [--offset N]

miniflux-cli entries get ENTRY_ID [--include-html]
miniflux-cli entries fetch-content ENTRY_ID [--include-html]
miniflux-cli entries read ENTRY_ID...
miniflux-cli entries unread ENTRY_ID...
miniflux-cli entries save ENTRY_ID...
miniflux-cli entries unsave ENTRY_ID...
```

Successful commands print one JSON document to stdout. Failed commands print a stable JSON error to stdout and a human diagnostic to stderr. Reading an entry never marks it read. Use `--needs-browser-threshold N` before a subcommand to override the default threshold of 120.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

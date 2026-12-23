# miniflux-cli

[![crates.io](https://img.shields.io/crates/v/miniflux-cli.svg)][crates]
[![docs.rs](https://docs.rs/miniflux-cli/badge.svg)][docs]
[![CI](https://github.com/chutian0610/miniflux-cli/actions/workflows/ci.yml/badge.svg)][ci]

A JSON-first Rust CLI for reading Miniflux entries and explicitly changing their read or saved state. It is designed for people, scripts, and AI agents that need a compact and predictable stdout contract.

[crates]: https://crates.io/crates/miniflux-cli
[docs]: https://docs.rs/miniflux-cli
[ci]: https://github.com/chutian0610/miniflux-cli/actions/workflows/ci.yml

## Install

### From crates.io

```sh
cargo install --locked miniflux-cli
```

This requires Rust 1.85 or newer.

### From a GitHub release

Recent GitHub releases include prebuilt archives, checksums, and install scripts.

macOS and Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/chutian0610/miniflux-cli/releases/latest/download/miniflux-cli-installer.sh |
  sh
```

Windows PowerShell:

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://github.com/chutian0610/miniflux-cli/releases/latest/download/miniflux-cli-installer.ps1 | iex"
```

The Release page also contains archives for:

- Linux x86_64 and aarch64
- macOS x86_64 and aarch64
- Windows x86_64

Every archive has a SHA-256 checksum, and the release includes a combined `sha256.sum`.

### From source

```sh
cargo install --locked --path .
```

Or install a Git tag directly:

```sh
cargo install --locked --git https://github.com/chutian0610/miniflux-cli --tag v0.2.0
```

## Documentation

- CLI usage: this document and `miniflux-cli --help`.
- Rust API: [docs.rs/miniflux-cli][docs].
- Design records: [`docs/adr`](docs/adr) and [`spec/spec-design-miniflux-cli.md`](spec/spec-design-miniflux-cli.md).

## Configuration

Login once to create a Miniflux API key and store it in a local config:

```sh
miniflux-cli auth login --base-url https://miniflux.example.org
```

Omit `--base-url` when `MINIFLUX_BASE_URL` is already exported. Login prompts for the username and password, calls `POST /v1/api-keys`, and saves the returned API token. The token is never printed to stdout.

If local password authentication is disabled by Miniflux or blocked by a reverse proxy, import an API key that was created in the Miniflux web UI:

```sh
printf '%s\n' "$MINIFLUX_API_TOKEN" |
  miniflux-cli auth login \
    --base-url https://miniflux.example.org \
    --api-key-stdin
```

Imported keys are verified with `/v1/me`, but their remote API-key ID is unknown and stored as `null`. A local config written by v0.2.0 with the old `0` sentinel is read back as `null`. `auth logout` removes the local config and reports `revoked: false`; it cannot revoke a key the CLI did not create.

The default config path follows the platform convention:

- macOS: `~/Library/Application Support/miniflux-cli/config.json`
- Linux: `${XDG_CONFIG_HOME:-~/.config}/miniflux-cli/config.json`
- Windows: `%APPDATA%\miniflux-cli\config.json`

Use `--config PATH` to select another file. On Unix, the file is atomically written with mode `0600`. It is still a plaintext bearer token: protect it like any other credential, and avoid synced or shared directories.

`auth logout` revokes a saved API key that the CLI created and removes the file. An imported key has unknown ID `null`, so logout only removes local state. `login --force` replaces the local config, but Miniflux keeps the previous API key valid; run `auth logout` first when the old key should be revoked.

For non-interactive login, send a one-line password through stdin instead of an argument:

```sh
printf '%s\n' "$MINIFLUX_PASSWORD" |
  miniflux-cli auth login \
    --base-url https://miniflux.example.org \
    --username alice \
    --password-stdin
```

After login, normal commands read the saved config. Matching environment variables take precedence over config values, which allows one-off calls with another account or token:

```sh
MINIFLUX_BASE_URL="https://miniflux.example.org" \
MINIFLUX_API_TOKEN="..." \
miniflux-cli entries list
```

The base URL may include a path prefix; the CLI appends `/v1`. The CLI does not read `.env` files.

## Commands

### Authentication

```sh
miniflux-cli auth login \
  [--base-url URL] \
  [--username USERNAME] \
  [--password-stdin] \
  [--api-key-stdin] \
  [--description TEXT] \
  [--config PATH] \
  [--force]

miniflux-cli auth logout [--config PATH]
```

`auth --help` points to `auth login --help`, which contains the base URL and credential options. Login output includes `imported`; created keys return populated `api_key_id`, `description`, and `created_at`, while imported keys return `api_key_id` as `null` and description and timestamp as empty strings. Logout reports `api_key_id` as `null` and `revoked` as `false` for imported keys.

### Categories

```sh
miniflux-cli categories list
```

The result includes feed counts and unread totals.

### Entries

```sh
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

Defaults and behavior:

- `entries list` orders by newest publication date and defaults to `--status unread`, `--limit 20`, and `--offset 0`.
- `entries get` never marks an entry read.
- `entries fetch-content` retrieves original-page content without saving it to the Miniflux entry.
- `read`, `unread`, `save`, and `unsave` batch all IDs into one request.
- HTML is omitted unless `--include-html` is passed.
- Successful list output truncates `body_text` to 500 Unicode scalar values and sets `body_text_truncated`.
- `needs_browser` is true when normalized body text is shorter than the threshold.

Use `--needs-browser-threshold N` before a subcommand to override the default threshold of 120:

```sh
miniflux-cli --needs-browser-threshold 250 entries list --limit 5
```

## JSON contract

Successful commands print one JSON document to stdout with a `data` envelope:

```json
{"data": {}}
```

Failed commands print a stable JSON error to stdout and a human-readable diagnostic to stderr:

```json
{"data": null, "error": {"kind": "auth", "message": "...", "status": 401}}
```

The `kind` values are `invalid_input`, `config`, `auth`, `not_found`, `api`, `network`, and `internal`. The corresponding exit codes are:

| Exit code | Kinds |
| --- | --- |
| 2 | `invalid_input`, `config` |
| 3 | `auth` |
| 4 | `not_found`, `api`, `network` |
| 5 | `internal` |

API tokens are redacted from JSON output and stderr diagnostics.

## Development

Run the same fmt, Clippy, and test gate used by CI:

```sh
./scripts/check
```

Build the Rust API documentation:

```sh
cargo doc --no-deps --open
```

## License

MIT. See [LICENSE](LICENSE).

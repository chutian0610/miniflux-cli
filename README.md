# miniflux-cli

JSON-first Rust CLI for reading Miniflux entries and explicitly changing their read or saved state.

## Install

The released CLI is currently distributed from source with Cargo. No prebuilt GitHub release assets or third-party package-manager packages are published yet.

```sh
cargo install --path .
```

Install a released tag directly from the Git repository:

```sh
cargo install --locked --git <repository-url> --tag v0.1.0
```

### Package-manager status

| Channel | Status | Notes |
| --- | --- | --- |
| Cargo from a local checkout | Available | Recommended for development and the current v0.1.0 source distribution. |
| Cargo from a Git tag | Available | Use `cargo install --git <repository-url> --tag v0.1.0`; crates.io is not used. |
| GitHub release archives | Not available | v0.1.0 has source-only release notes and no compiled assets. |
| crates.io | Not published | `Cargo.toml` intentionally sets `publish = false` until release policy is decided. |
| Homebrew / AUR / Nix / Scoop / WinGet / deb / rpm | Not packaged | These require a maintained packaging recipe and reusable release artifacts. |

Before adding a package-manager channel, release assets should be built reproducibly and accompanied by checksums.

## Configuration

Read configuration from environment variables only:

```sh
export MINIFLUX_BASE_URL="https://miniflux.example.org"
export MINIFLUX_API_TOKEN="replace-with-an-api-token"
```

The base URL may include a path prefix. The CLI appends `/v1`.

The CLI does not read `.env`, config files, keychains, or a local login profile. You can pass variables for one process without exporting them in the shell:

```sh
MINIFLUX_BASE_URL="https://miniflux.example.org" \
MINIFLUX_API_TOKEN="replace-with-an-api-token" \
miniflux-cli entries list
```

There is intentionally no `login` command in v0.1.0. Miniflux is the only state store; adding interactive login would require a spec and architecture decision about credential exchange and local storage. A secret manager or shell environment can supply the token, but the CLI itself only reads process environment variables.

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
./scripts/check
```

## License

MIT. See [LICENSE](LICENSE).

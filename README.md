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

Login once to create a Miniflux API key and store it in a local config:

```sh
miniflux-cli auth login --base-url https://miniflux.example.org
```

Omit `--base-url` when `MINIFLUX_BASE_URL` is already exported.

`login` prompts for the username and password, calls `POST /v1/api-keys`, and saves the returned API token. The token is not printed to stdout.

The default config path follows the platform convention:

- macOS: `~/Library/Application Support/miniflux-cli/config.json`
- Linux: `${XDG_CONFIG_HOME:-~/.config}/miniflux-cli/config.json`
- Windows: `%APPDATA%\miniflux-cli\config.json`

Use `--config PATH` to select another file. On Unix, the file is atomically written with mode `0600`. It is still a plaintext bearer token: protect it like any other credential, and do not place it inside a synced or shared directory. `auth logout` revokes the saved API key and removes the file.

For non-interactive login, send a one-line password through stdin rather than an argument:

```sh
printf '%s\n' "$MINIFLUX_PASSWORD" |
  miniflux-cli auth login \
    --base-url https://miniflux.example.org \
    --username alice \
    --password-stdin
```

After login, normal commands read the saved config. Environment variables take precedence over matching config values; this allows one-off calls with another account or token:

```sh
MINIFLUX_BASE_URL="https://miniflux.example.org" \
MINIFLUX_API_TOKEN="replace-with-an-api-token" \
miniflux-cli entries list
```

The base URL may include a path prefix. The CLI appends `/v1`. The CLI does not read `.env` files. Passing `--force` to `login` replaces the local config, but Miniflux keeps the previous API key valid; run `auth logout` first when you want the old key revoked.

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

miniflux-cli auth login [--base-url URL] [--username USERNAME] [--password-stdin] \
  [--description TEXT] [--config PATH] [--force]
miniflux-cli auth logout [--config PATH]
```

Successful commands print one JSON document to stdout. Failed commands print a stable JSON error to stdout and a human diagnostic to stderr. Reading an entry never marks it read. Use `--needs-browser-threshold N` before a subcommand to override the default threshold of 120.

## Development

```sh
./scripts/check
```

## License

MIT. See [LICENSE](LICENSE).

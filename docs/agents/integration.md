# Real API integration

The reversible acceptance test is disabled unless it is explicitly requested:

```sh
MINIFLUX_REAL_API_SMOKE=1 cargo test --test real_api -- --nocapture
```

The test requires `MINIFLUX_BASE_URL` and `MINIFLUX_API_TOKEN`. It selects one Entry, exercises `fetch-content`, toggles Read Status and Saved Status, and restores the initial values. Treat an Entry with a stable Original URL as preferable for the fetch-content assertion.

Never print or log either environment variable. Probe configuration without exposing its value:

```sh
TERM=xterm-256color zsh -ic 'test -n "${MINIFLUX_API_TOKEN:-}" && echo set || echo missing'
```

Non-interactive tool processes do not source `~/.zshrc`. When the user says the Miniflux environment is already configured, run the probe through interactive `zsh` before treating missing variables as a configuration failure.

# miniflux-cli

## Agent skills

### Issue tracker

GitHub Issues, accessed through the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role triage vocabulary. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout with root `GLOSSARY.md` and `docs/adr/`. See `docs/agents/domain.md`.

### Repository checks

Run `./scripts/check` for the same fmt, clippy, and test gate used by CI.

### Release configuration

After changing release workflows or `dist-workspace.toml`, see `docs/agents/release.md`.

### Real API integration

Before real Miniflux API commands or smoke tests, see `docs/agents/integration.md`.

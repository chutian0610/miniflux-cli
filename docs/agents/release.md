# Release configuration

After changing `dist-workspace.toml`, `.github/workflows/release.yml`, or `.github/workflows/publish.yml`, run:

```sh
./scripts/check-release
```

The check runs `dist plan` and verifies all release targets, the Apple Silicon runner, and the manually generated reusable publish reference.

`allow-dirty = ["ci"]` is intentional: cargo-dist 0.34.0 rewrites `publish-jobs = ["./publish"]` into an invalid `$/` workflow reference. Keep the guard until the generator bug is fixed.

For one-off shell captures in zsh, use names such as `check_status` or `release_status`; `status` is a read-only shell variable.

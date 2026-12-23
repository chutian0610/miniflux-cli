Auth login exchanges Miniflux username and password for an API key, then stores the key in a private local config. The command uses HTTP Basic authentication only to call `POST /v1/api-keys`; the resulting API token authenticates later requests. The token is written to disk once and is not returned in command output.

The config contains a version, base URL, API token, and API-key ID. `logout` uses the saved ID to revoke that key and then deletes the config. Environment variables override matching config fields so CI and one-off sessions remain explicit.

This makes repeated local use practical without exporting a token, but it introduces a local bearer-credential file. The CLI mitigates accidental disclosure with an atomic write and Unix mode `0600`; operators must still protect the file or choose an explicit alternate path. Replacing a config with `--force` deliberately does not revoke the previous key.

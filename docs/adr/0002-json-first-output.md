# JSON-first output

Agent-facing CLI output uses a stable JSON envelope on stdout, with `data` for results and `pagination` for lists. Human diagnostics go to stderr, and failure categories are represented by non-zero exit codes. A failed command may also return stable JSON so an agent can consume the error programmatically. This avoids parsing tables, colors, or prose.

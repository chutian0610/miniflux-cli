# Blocking runtime

Miniflux CLI uses Rust blocking HTTP rather than an async runtime. Each invocation performs a small, bounded sequence of synchronous REST calls before printing one JSON result, so a Tokio runtime would add lifecycle and error complexity without improving the agent-facing contract. The HTTP, JSON, argument-parsing, and HTML-to-text foundations are `reqwest`, `serde`, `serde_json`, `clap`, and `html2text`.

# Curated thin facade

Miniflux CLI wraps only the REST calls that an AI reader needs, projects fields, and derives Body Text and Needs Browser from Entry Content. The CLI does not render JavaScript, run a browser, or automatically perform fallback fetching; it exposes Original URL and the Miniflux fetch-content operation for the calling agent to invoke explicitly. This keeps the CLI thin while still providing a stable, token-efficient reader contract.

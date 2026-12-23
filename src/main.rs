use clap::Parser;
use miniflux_cli::cli::{Cli, ErrorEnvelope};
use miniflux_cli::config::Config;
use miniflux_cli::error::{AppError, ErrorKind};
use miniflux_cli::execute;
use miniflux_cli::security::{redact_json, redact_string};

fn main() {
    let cli = Cli::parse();
    if let Err(error) = run(cli) {
        let token = std::env::var("MINIFLUX_API_TOKEN").unwrap_or_default();
        let payload = error.payload();
        let envelope = ErrorEnvelope {
            data: None,
            error: payload,
        };
        let mut json_value =
            serde_json::to_value(&envelope).expect("error envelope is serializable");
        redact_json(&mut json_value, &token);
        let json = serde_json::to_string(&json_value).expect("redacted JSON is serializable");
        println!("{}", redact(&json, &token));
        eprintln!(
            "{}",
            redact(
                &format!(
                    "{}: {}",
                    kind_label(envelope.error.kind),
                    envelope.error.message
                ),
                &token
            )
        );
        std::process::exit(error.exit_code());
    }
}

fn run(cli: Cli) -> Result<(), AppError> {
    if cli.needs_browser_threshold == 0 {
        return Err(AppError::InvalidInput {
            message: "--needs-browser-threshold must be at least 1".to_string(),
            status: None,
        });
    }
    let config = Config::from_env()?;
    let threshold = cli.needs_browser_threshold as usize;
    let result = execute(&config, &cli.command, threshold)?;
    let mut json_value = result
        .to_json()
        .map_err(|error| AppError::Internal(error.to_string()))?;
    redact_json(&mut json_value, &config.api_token);
    let json = serde_json::to_string(&json_value)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    println!("{}", redact(&json, &config.api_token));
    Ok(())
}

fn redact(value: &str, secret: &str) -> String {
    redact_string(value, secret)
}

fn kind_label(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::InvalidInput => "invalid input",
        ErrorKind::Config => "configuration",
        ErrorKind::Auth => "authentication",
        ErrorKind::NotFound => "not found",
        ErrorKind::Api => "API",
        ErrorKind::Network => "network",
        ErrorKind::Internal => "internal",
    }
}

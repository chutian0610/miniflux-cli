use clap::Parser;
use miniflux_cli::cli::{Cli, CommandOutput, ErrorEnvelope};
use miniflux_cli::config::StoredConfig;
use miniflux_cli::dispatch;
use miniflux_cli::error::{AppError, ErrorKind};
use miniflux_cli::security::{redact_json, redact_string};

fn main() {
    let cli = Cli::parse();
    if let Err(error) = run(cli) {
        let token = std::env::var("MINIFLUX_API_TOKEN")
            .ok()
            .or_else(|| {
                StoredConfig::read_opt(None)
                    .ok()
                    .flatten()
                    .map(|config| config.api_token)
            })
            .unwrap_or_default();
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
    let executed = dispatch(cli)?;
    print_success(executed.output, executed.redaction_token.as_deref())?;
    Ok(())
}

fn print_success(result: CommandOutput, secret: Option<&str>) -> Result<(), AppError> {
    let mut json_value = result
        .to_json()
        .map_err(|error| AppError::Internal(error.to_string()))?;
    if let Some(secret) = secret {
        redact_json(&mut json_value, secret);
    }
    let json = serde_json::to_string(&json_value)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    println!("{}", redact(&json, secret.unwrap_or_default()));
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

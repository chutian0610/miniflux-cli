use clap::Parser;
use miniflux_cli::auth::{login, logout, LoginOptions, LogoutOptions};
use miniflux_cli::cli::{AuthCommand, Cli, Command, CommandOutput, ErrorEnvelope};
use miniflux_cli::config::{Config, StoredConfig};
use miniflux_cli::error::{AppError, ErrorKind};
use miniflux_cli::execute;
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
    if cli.needs_browser_threshold == 0 {
        return Err(AppError::InvalidInput {
            message: "--needs-browser-threshold must be at least 1".to_string(),
            status: None,
        });
    }
    let result = match &cli.command {
        Command::Auth { command } => match command {
            AuthCommand::Login {
                base_url,
                username,
                password_stdin,
                api_key_stdin,
                description,
                config,
                force,
            } => login(LoginOptions {
                base_url: base_url.clone(),
                username: username.clone(),
                password_stdin: *password_stdin,
                api_key_stdin: *api_key_stdin,
                description: description.clone(),
                config: config.clone(),
                force: *force,
            })?,
            AuthCommand::Logout { config } => logout(LogoutOptions {
                config: config.clone(),
            })?,
        },
        _ => {
            let config = Config::load(None)?;
            let output = execute(&config, &cli.command, cli.needs_browser_threshold as usize)?;
            print_success(output, Some(&config.api_token))?;
            return Ok(());
        }
    };
    print_success(result, None)?;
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

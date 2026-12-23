mod common;

use clap::Parser;
use common::{query_values, MockResponse, MockServer};
use miniflux_cli::cli::{Cli, Command};
use miniflux_cli::config::Config;
use miniflux_cli::config::StoredConfig;
use miniflux_cli::execute;
use serde_json::{json, Value};

fn config(base_url: &str) -> Config {
    Config::from_sources(base_url, "secret-token").unwrap()
}

fn cli(arguments: &[&str]) -> Cli {
    let mut all = vec!["miniflux-cli"];
    all.extend_from_slice(arguments);
    Cli::try_parse_from(all).expect("valid CLI arguments")
}

fn entry_json(content: &str) -> Value {
    json!({
        "id": 42,
        "feed_id": 7,
        "title": "Example article",
        "author": "Alice",
        "published_at": "2026-12-01T10:00:00Z",
        "url": "https://example.org/article",
        "comments_url": "https://example.org/article#comments",
        "status": "unread",
        "starred": false,
        "reading_time": 4,
        "content": content,
        "feed": {"id": 7, "title": "Example Feed", "category": {"id": 2, "title": "News"}}
    })
}

const TEST_API_TOKEN: &str = "api-token-for-test";
const TEST_EXISTING_API_TOKEN: &str = "existing-token";
const TEST_BASIC_AUTHORIZATION: &str = "Basic YWxpY2U6cGFzc3dvcmQ=";
const TEST_SAVED_API_TOKEN: &str = "logout-token";
const TEST_STORED_API_TOKEN: &str = "stored-token";

fn binary(arguments: &[&str], server: &MockServer) -> (std::process::Output, Value) {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(arguments)
        .env("MINIFLUX_BASE_URL", &server.base_url)
        .env("MINIFLUX_API_TOKEN", "secret-token")
        .output()
        .expect("run compiled CLI");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let value: Value = serde_json::from_str(&stdout).expect("valid JSON stdout");
    (output, value)
}

fn run_with_stdin(arguments: &[&str], stdin: Option<&str>) -> std::process::Output {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(arguments)
        .env_remove("MINIFLUX_BASE_URL")
        .env_remove("MINIFLUX_API_TOKEN")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn compiled CLI");
    if let Some(input) = stdin {
        child
            .stdin
            .as_mut()
            .expect("piped stdin")
            .write_all(input.as_bytes())
            .expect("write command stdin");
    }
    child.wait_with_output().expect("run compiled CLI")
}

#[test]
fn categories_list_uses_counts_and_projects_the_contract() {
    let server = MockServer::start(vec![MockResponse::json(
        200,
        json!([{"id": 1, "title": "News", "feed_count": 3, "total_unread": 12}]),
    )]);
    let parsed = cli(&["categories", "list"]);
    let result =
        serde_json::to_value(execute(&config(&server.base_url), &parsed.command, 120).unwrap())
            .unwrap();

    let request = server.request(0);
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/v1/categories");
    assert_eq!(query_values(&request.query)["counts"], "true");
    assert_eq!(request.auth_token.as_deref(), Some("secret-token"));
    assert_eq!(
        result,
        json!({"data": [{"id": 1, "title": "News", "feed_count": 3, "total_unread": 12}]})
    );
}

#[test]
fn entries_list_sends_defaults_and_truncates_body_text() {
    let content = "x".repeat(501);
    let server = MockServer::start(vec![MockResponse::json(
        200,
        json!({
            "total": 41,
            "entries": [entry_json(&content)]
        }),
    )]);
    let parsed = cli(&["entries", "list"]);
    let result =
        serde_json::to_value(execute(&config(&server.base_url), &parsed.command, 120).unwrap())
            .unwrap();

    let request = server.request(0);
    let query = query_values(&request.query);
    assert_eq!(request.path, "/v1/entries");
    assert_eq!(query["status"], "unread");
    assert_eq!(query["order"], "published_at");
    assert_eq!(query["direction"], "desc");
    assert_eq!(query["limit"], "20");
    assert_eq!(query["offset"], "0");
    assert!(!query.contains_key("starred"));

    assert_eq!(
        result["pagination"],
        json!({
            "limit": 20,
            "offset": 0,
            "total": 41,
            "has_more": true,
            "next_offset": 20
        })
    );
    let entry = &result["data"][0];
    assert_eq!(entry["category_id"], 2);
    assert_eq!(entry["feed_title"], "Example Feed");
    assert_eq!(entry["body_text"].as_str().unwrap().chars().count(), 500);
    assert_eq!(entry["body_text_truncated"], true);
    assert_eq!(entry["needs_browser"], false);
    assert!(entry.get("content_html").is_none());
}

#[test]
fn entries_get_controls_html_presence() {
    let server = MockServer::start(vec![MockResponse::json(
        200,
        entry_json("<p>hello&nbsp;world</p>"),
    )]);
    let parsed = cli(&["entries", "get", "42"]);
    let result =
        serde_json::to_value(execute(&config(&server.base_url), &parsed.command, 120).unwrap())
            .unwrap();
    let entry = &result["data"];
    assert_eq!(entry["body_text"], "hello world");
    assert_eq!(entry["body_text_truncated"], false);
    assert_eq!(entry["needs_browser"], true);
    assert!(entry.get("content_html").is_none());

    let server = MockServer::start(vec![MockResponse::json(200, entry_json("<p>hello</p>"))]);
    let parsed = cli(&["entries", "get", "42", "--include-html"]);
    let result =
        serde_json::to_value(execute(&config(&server.base_url), &parsed.command, 120).unwrap())
            .unwrap();
    assert_eq!(result["data"]["content_html"], "<p>hello</p>");
}

#[test]
fn fetch_content_reads_entry_then_fetches_without_saving() {
    let fetched_body = "a".repeat(120);
    let server = MockServer::start(vec![
        MockResponse::json(200, entry_json("<p>saved body</p>")),
        MockResponse::json(
            200,
            json!({"content": format!("<p>{fetched_body}</p>"), "reading_time": 7}),
        ),
    ]);
    let parsed = cli(&["entries", "fetch-content", "42"]);
    let result =
        serde_json::to_value(execute(&config(&server.base_url), &parsed.command, 120).unwrap())
            .unwrap();

    assert_eq!(server.request(0).path, "/v1/entries/42");
    let fetched_request = server.request(1);
    assert_eq!(fetched_request.path, "/v1/entries/42/fetch-content");
    assert_eq!(fetched_request.query, "");
    assert_eq!(
        result["data"]["original_url"],
        "https://example.org/article"
    );
    assert_eq!(result["data"]["body_text"], fetched_body);
    assert_eq!(result["data"]["reading_time"], 7);
    assert_eq!(result["data"]["needs_browser"], false);
    assert!(result["data"].get("fetched_content_html").is_none());
}

#[test]
fn read_sends_one_batch_request_and_returns_exact_ids() {
    let server = MockServer::start(vec![MockResponse::no_content()]);
    let parsed = cli(&["entries", "read", "1", "2"]);
    let result =
        serde_json::to_value(execute(&config(&server.base_url), &parsed.command, 120).unwrap())
            .unwrap();

    let request = server.request(0);
    assert_eq!(request.method, "PUT");
    assert_eq!(request.path, "/v1/entries");
    assert_eq!(
        serde_json::from_str::<Value>(&request.body).unwrap(),
        json!({"entry_ids": [1, 2], "status": "read"})
    );
    assert_eq!(result, json!({"data": {"ids": [1, 2], "status": "read"}}));
}

#[test]
fn remaining_mark_commands_send_one_batch_request_each() {
    let cases = [
        (
            ["entries", "unread", "1", "2"],
            json!({"entry_ids": [1, 2], "status": "unread"}),
            json!({"ids": [1, 2], "status": "unread"}),
        ),
        (
            ["entries", "save", "3", "4"],
            json!({"entry_ids": [3, 4], "starred": true}),
            json!({"ids": [3, 4], "starred": true}),
        ),
        (
            ["entries", "unsave", "5", "6"],
            json!({"entry_ids": [5, 6], "starred": false}),
            json!({"ids": [5, 6], "starred": false}),
        ),
    ];

    for (arguments, expected_body, expected_output) in cases {
        let server = MockServer::start(vec![MockResponse::no_content()]);
        let parsed = cli(&arguments);
        let result =
            serde_json::to_value(execute(&config(&server.base_url), &parsed.command, 120).unwrap())
                .unwrap();
        let request = server.request(0);

        assert_eq!(request.method, "PUT");
        assert_eq!(request.path, "/v1/entries");
        assert_eq!(
            serde_json::from_str::<Value>(&request.body).unwrap(),
            expected_body
        );
        assert_eq!(result, json!({"data": expected_output}));
    }
}

#[test]
fn api_unauthorized_maps_to_auth_payload_and_exit_code() {
    let server = MockServer::start(vec![MockResponse::json(401, json!({"message": "bad key"}))]);
    let parsed = cli(&["entries", "get", "42"]);
    let error = execute(&config(&server.base_url), &parsed.command, 120).unwrap_err();
    let payload = error.payload();
    assert_eq!(payload.status, Some(401));
    assert_eq!(payload.message, "Miniflux returned HTTP 401");
    assert_eq!(error.exit_code(), 3);
}

#[test]
fn api_status_errors_preserve_status_and_mapped_kind() {
    let cases = [
        (400u16, "invalid_input", 2u32),
        (422, "invalid_input", 2),
        (404, "not_found", 4),
        (500, "api", 4),
    ];

    for (status, kind, exit_code) in cases {
        let server = MockServer::start(vec![MockResponse::json(status, json!({}))]);
        let parsed = cli(&["entries", "get", "42"]);
        let error = execute(&config(&server.base_url), &parsed.command, 120).unwrap_err();
        let payload = error.payload();

        assert_eq!(payload.status, Some(status));
        assert_eq!(serde_json::to_value(payload.kind).unwrap(), json!(kind));
        assert_eq!(error.exit_code(), exit_code as i32);
    }
}

#[test]
fn binary_outputs_error_json_and_redacts_token() {
    let server = MockServer::start(vec![MockResponse::json(401, json!({}))]);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(["entries", "get", "42"])
        .env("MINIFLUX_BASE_URL", &server.base_url)
        .env("MINIFLUX_API_TOKEN", "secret-token")
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();

    assert_eq!(
        output.status.code(),
        Some(3),
        "status={:?}, stdout={stdout}",
        output.status
    );
    let envelope: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(envelope["data"], Value::Null);
    assert_eq!(envelope["error"]["kind"], "auth");
    assert_eq!(envelope["error"]["status"], 401);
    assert!(!stdout.contains("secret-token"));
    assert!(!stderr.contains("secret-token"));
    assert!(stderr.contains("authentication"));
}

#[test]
fn binary_redacts_api_token_in_success_output() {
    let server = MockServer::start(vec![MockResponse::json(
        200,
        entry_json("<p>before secret-token after</p>"),
    )]);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(["entries", "get", "42", "--include-html"])
        .env("MINIFLUX_BASE_URL", &server.base_url)
        .env("MINIFLUX_API_TOKEN", "secret-token")
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert_eq!(output.status.code(), Some(0));
    let envelope: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        envelope["data"]["content_html"],
        "<p>before [REDACTED] after</p>"
    );
    assert!(!stdout.contains("secret-token"));
}

#[test]
fn binary_success_commands_print_the_process_contract() {
    let cases: Vec<(&str, Vec<&str>, Vec<MockResponse>, Value)> = vec![
        (
            "categories list",
            vec!["categories", "list"],
            vec![MockResponse::json(
                200,
                json!([{"id": 1, "title": "News", "feed_count": 3, "total_unread": 12}]),
            )],
            json!({"data": [{"id": 1, "title": "News", "feed_count": 3, "total_unread": 12}]}),
        ),
        (
            "entries list",
            vec!["entries", "list"],
            vec![MockResponse::json(200, json!({"total": 0, "entries": []}))],
            json!({
                "data": [],
                "pagination": {
                    "limit": 20,
                    "offset": 0,
                    "total": 0,
                    "has_more": false
                }
            }),
        ),
        (
            "entries get",
            vec!["entries", "get", "42"],
            vec![MockResponse::json(200, entry_json("<p>hello</p>"))],
            json!({
                "data": {
                    "id": 42,
                    "feed_id": 7,
                    "category_id": 2,
                    "title": "Example article",
                    "author": "Alice",
                    "published_at": "2026-12-01T10:00:00Z",
                    "original_url": "https://example.org/article",
                    "comments_url": "https://example.org/article#comments",
                    "status": "unread",
                    "starred": false,
                    "reading_time": 4,
                    "feed_title": "Example Feed",
                    "body_text": "hello",
                    "body_text_truncated": false,
                    "needs_browser": true
                }
            }),
        ),
        (
            "entries fetch-content",
            vec!["entries", "fetch-content", "42"],
            vec![
                MockResponse::json(200, entry_json("<p>saved</p>")),
                MockResponse::json(200, json!({"content": "<p>fresh</p>", "reading_time": 7})),
            ],
            json!({
                "data": {
                    "id": 42,
                    "original_url": "https://example.org/article",
                    "body_text": "fresh",
                    "body_text_truncated": false,
                    "needs_browser": true,
                    "reading_time": 7
                }
            }),
        ),
        (
            "entries read",
            vec!["entries", "read", "1", "2"],
            vec![MockResponse::no_content()],
            json!({"data": {"ids": [1, 2], "status": "read"}}),
        ),
        (
            "entries unread",
            vec!["entries", "unread", "1", "2"],
            vec![MockResponse::no_content()],
            json!({"data": {"ids": [1, 2], "status": "unread"}}),
        ),
        (
            "entries save",
            vec!["entries", "save", "1", "2"],
            vec![MockResponse::no_content()],
            json!({"data": {"ids": [1, 2], "starred": true}}),
        ),
        (
            "entries unsave",
            vec!["entries", "unsave", "1", "2"],
            vec![MockResponse::no_content()],
            json!({"data": {"ids": [1, 2], "starred": false}}),
        ),
    ];

    for (name, arguments, responses, expected) in cases {
        let server = MockServer::start(responses);
        let (output, value) = binary(&arguments, &server);

        assert_eq!(
            output.status.code(),
            Some(0),
            "{name} exited {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stderr.is_empty(),
            "{name} wrote human diagnostics on success: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(value, expected, "{name} stdout contract");
    }
}

#[test]
fn auth_login_uses_basic_auth_and_saves_a_private_config() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("nested").join("config.json");
    let server = MockServer::start(vec![MockResponse::json(
        200,
        json!({
            "id": 7,
            "user_id": 1,
            "token": TEST_API_TOKEN,
            "description": "CLI key",
            "created_at": "2026-12-23T10:00:00Z"
        }),
    )]);
    let arguments = [
        "auth",
        "login",
        "--base-url",
        &server.base_url,
        "--username",
        "alice",
        "--password-stdin",
        "--description",
        "CLI key",
        "--config",
        config_path.to_str().unwrap(),
    ];
    let output = run_with_stdin(&arguments, Some("password\n"));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let value: Value = serde_json::from_str(&stdout).expect("valid JSON stdout");

    assert_eq!(output.status.code(), Some(0), "stdout={stdout}");
    assert!(
        stderr.is_empty(),
        "login wrote diagnostics on success: {stderr}"
    );
    assert_eq!(
        value,
        json!({
            "data": {
                "config_path": config_path.display().to_string(),
                "api_key_id": 7,
                "description": "CLI key",
                "created_at": "2026-12-23T10:00:00Z",
                "imported": false
            }
        })
    );
    assert!(!stdout.contains(TEST_API_TOKEN));
    assert!(!stderr.contains("password"));
    assert!(!stderr.contains(TEST_API_TOKEN));

    let request = server.request(0);
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/v1/api-keys");
    assert_eq!(request.auth_token, None);
    assert_eq!(
        request.authorization.as_deref(),
        Some(TEST_BASIC_AUTHORIZATION)
    );
    assert_eq!(
        serde_json::from_str::<Value>(&request.body).unwrap(),
        json!({"description": "CLI key"})
    );

    let contents = std::fs::read_to_string(&config_path).unwrap();
    let stored: Value = serde_json::from_str(&contents).unwrap();
    assert_eq!(stored["version"], 1);
    assert_eq!(stored["api_key_id"], 7);
    assert_eq!(stored["api_token"], TEST_API_TOKEN);
    assert!(stored["base_url"]
        .as_str()
        .unwrap()
        .starts_with(&server.base_url));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = config_path.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn auth_login_imports_existing_api_key_and_verifies_it() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("config.json");
    let server = MockServer::start(vec![MockResponse::json(
        200,
        json!({"id": 1, "username": "alice"}),
    )]);
    let arguments = [
        "auth",
        "login",
        "--base-url",
        &server.base_url,
        "--api-key-stdin",
        "--config",
        config_path.to_str().unwrap(),
    ];
    let output = run_with_stdin(&arguments, Some(format!("{TEST_API_TOKEN}\n").as_str()));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).expect("valid JSON stdout");

    assert_eq!(output.status.code(), Some(0), "stdout={stdout}");
    assert_eq!(
        value,
        json!({
            "data": {
                "config_path": config_path.display().to_string(),
                "api_key_id": Value::Null,
                "description": "",
                "created_at": "",
                "imported": true
            }
        })
    );
    assert!(!stdout.contains(TEST_API_TOKEN));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains(TEST_API_TOKEN));

    let request = server.request(0);
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/v1/me");
    assert_eq!(request.auth_token.as_deref(), Some(TEST_API_TOKEN));
    assert_eq!(request.authorization, None);

    let stored: Value =
        serde_json::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    assert_eq!(stored["version"], 1);
    assert_eq!(stored["api_key_id"], Value::Null);
    assert_eq!(stored["api_token"], TEST_API_TOKEN);
    assert!(stored["base_url"]
        .as_str()
        .unwrap()
        .starts_with(&server.base_url));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = config_path.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn auth_login_rejects_import_combinations_and_invalid_keys() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("config.json");
    let server = MockServer::start(vec![MockResponse::json(401, json!({}))]);
    let arguments = [
        "auth",
        "login",
        "--base-url",
        &server.base_url,
        "--username",
        "alice",
        "--api-key-stdin",
        "--config",
        config_path.to_str().unwrap(),
    ];
    let output = run_with_stdin(&arguments, Some(TEST_API_TOKEN));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["error"]["kind"], "invalid_input");
    assert!(value["error"]["message"]
        .as_str()
        .unwrap()
        .contains("cannot be combined"));
    assert!(!stdout.contains(TEST_API_TOKEN));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains(TEST_API_TOKEN));
    assert!(!config_path.exists());
    assert_eq!(server.request_count(), 0);

    let arguments = [
        "auth",
        "login",
        "--base-url",
        &server.base_url,
        "--api-key-stdin",
        "--config",
        config_path.to_str().unwrap(),
    ];
    let output = run_with_stdin(&arguments, Some(TEST_API_TOKEN));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(output.status.code(), Some(3));
    assert_eq!(value["error"]["kind"], "auth");
    assert_eq!(value["error"]["status"], 401);
    assert!(!stdout.contains(TEST_API_TOKEN));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains(TEST_API_TOKEN));
    assert!(!config_path.exists());
}

#[test]
fn auth_login_rejects_existing_config_without_force() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("config.json");
    StoredConfig {
        version: 1,
        base_url: "https://miniflux.example.org".to_string(),
        api_token: TEST_EXISTING_API_TOKEN.to_string(),
        api_key_id: Some(1),
    }
    .write(Some(&config_path))
    .unwrap();
    let server = MockServer::start(Vec::new());
    let arguments = [
        "auth",
        "login",
        "--base-url",
        &server.base_url,
        "--username",
        "alice",
        "--password-stdin",
        "--config",
        config_path.to_str().unwrap(),
    ];
    let output = run_with_stdin(&arguments, Some("password\n"));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["error"]["kind"], "invalid_input");
    assert!(value["error"]["message"]
        .as_str()
        .unwrap()
        .contains("pass --force"));
    assert!(!stdout.contains(TEST_EXISTING_API_TOKEN));
    assert!(std::fs::read_to_string(&config_path)
        .unwrap()
        .contains(TEST_EXISTING_API_TOKEN));
}

#[test]
fn auth_login_maps_duplicate_description_to_invalid_input() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("config.json");
    let server = MockServer::start(vec![MockResponse::json(400, json!({}))]);
    let arguments = [
        "auth",
        "login",
        "--base-url",
        &server.base_url,
        "--username",
        "alice",
        "--password-stdin",
        "--description",
        "CLI key",
        "--config",
        config_path.to_str().unwrap(),
    ];
    let output = run_with_stdin(&arguments, Some("password\n"));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(value["error"]["kind"], "invalid_input");
    assert_eq!(value["error"]["status"], 400);
    assert!(!config_path.exists());
}

#[test]
fn auth_logout_revokes_the_saved_key_and_removes_config() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("config.json");
    let server = MockServer::start(vec![MockResponse::no_content()]);
    StoredConfig {
        version: 1,
        base_url: server.base_url.clone(),
        api_token: TEST_SAVED_API_TOKEN.to_string(),
        api_key_id: Some(8),
    }
    .write(Some(&config_path))
    .unwrap();
    let output = run_with_stdin(
        &["auth", "logout", "--config", config_path.to_str().unwrap()],
        None,
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(output.status.code(), Some(0), "stdout={stdout}");
    assert_eq!(
        value,
        json!({
            "data": {
                "config_path": config_path.display().to_string(),
                "api_key_id": 8,
                "revoked": true
            }
        })
    );
    let request = server.request(0);
    assert_eq!(request.method, "DELETE");
    assert_eq!(request.path, "/v1/api-keys/8");
    assert_eq!(request.auth_token.as_deref(), Some(TEST_SAVED_API_TOKEN));
    assert_eq!(request.authorization, None);
    assert!(!config_path.exists());
}

#[test]
fn auth_logout_succeeds_when_the_remote_key_is_already_revoked() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("config.json");
    let server = MockServer::start(vec![MockResponse::json(404, json!({}))]);
    StoredConfig {
        version: 1,
        base_url: server.base_url.clone(),
        api_token: TEST_SAVED_API_TOKEN.to_string(),
        api_key_id: Some(8),
    }
    .write(Some(&config_path))
    .unwrap();
    let output = run_with_stdin(
        &["auth", "logout", "--config", config_path.to_str().unwrap()],
        None,
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(value["data"]["revoked"], false);
    assert!(!config_path.exists());
}

#[test]
fn auth_logout_removes_imported_key_without_remote_request() {
    let directory = tempfile::tempdir().unwrap();
    let config_path = directory.path().join("config.json");
    let server = MockServer::start(Vec::new());
    StoredConfig {
        version: 1,
        base_url: server.base_url.clone(),
        api_token: TEST_SAVED_API_TOKEN.to_string(),
        api_key_id: None,
    }
    .write(Some(&config_path))
    .unwrap();
    let output = run_with_stdin(
        &["auth", "logout", "--config", config_path.to_str().unwrap()],
        None,
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value: Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(output.status.code(), Some(0), "stdout={stdout}");
    assert_eq!(
        value,
        json!({
            "data": {
                "config_path": config_path.display().to_string(),
                "api_key_id": Value::Null,
                "revoked": false
            }
        })
    );
    assert_eq!(server.request_count(), 0);
    assert!(!config_path.exists());
}

#[test]
fn local_config_supplies_missing_environment_and_env_overrides_each_field() {
    let directory = tempfile::tempdir().unwrap();
    let config_root = if cfg!(target_os = "macos") {
        directory.path().join("Library").join("Application Support")
    } else if cfg!(windows) {
        directory.path().join("AppData").join("Roaming")
    } else {
        directory.path().join(".config")
    };
    let config_directory = config_root.join("miniflux-cli");
    std::fs::create_dir_all(&config_directory).unwrap();
    let config_path = config_directory.join("config.json");
    let server = MockServer::start(vec![MockResponse::json(
        200,
        json!([{"id": 1, "title": "News", "feed_count": 0, "total_unread": 0}]),
    )]);
    StoredConfig {
        version: 1,
        base_url: server.base_url.clone(),
        api_token: TEST_STORED_API_TOKEN.to_string(),
        api_key_id: Some(1),
    }
    .write(Some(&config_path))
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(["categories", "list"])
        .env("HOME", directory.path())
        .env("USERPROFILE", directory.path())
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("MINIFLUX_BASE_URL")
        .env_remove("MINIFLUX_API_TOKEN")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        server.request(0).auth_token.as_deref(),
        Some(TEST_STORED_API_TOKEN)
    );

    let server = MockServer::start(vec![MockResponse::json(
        200,
        json!([{"id": 1, "title": "News", "feed_count": 0, "total_unread": 0}]),
    )]);
    StoredConfig {
        version: 1,
        base_url: server.base_url.clone(),
        api_token: TEST_STORED_API_TOKEN.to_string(),
        api_key_id: Some(1),
    }
    .write(Some(&config_path))
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(["categories", "list"])
        .env("HOME", directory.path())
        .env("USERPROFILE", directory.path())
        .env_remove("XDG_CONFIG_HOME")
        .env("MINIFLUX_API_TOKEN", "environment-token")
        .env_remove("MINIFLUX_BASE_URL")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        server.request(0).auth_token.as_deref(),
        Some("environment-token")
    );
}

#[test]
fn binary_rejects_zero_browser_threshold_as_invalid_input() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(["--needs-browser-threshold", "0", "entries", "get", "42"])
        .env_remove("MINIFLUX_BASE_URL")
        .env_remove("MINIFLUX_API_TOKEN")
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();

    assert_eq!(
        output.status.code(),
        Some(2),
        "status={:?}, stdout={stdout}",
        output.status
    );
    let envelope: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(envelope["error"]["kind"], "invalid_input");
}

#[test]
fn command_parses_global_threshold_before_subcommand() {
    let parsed = Cli::try_parse_from([
        "miniflux-cli",
        "--needs-browser-threshold",
        "10",
        "entries",
        "list",
    ])
    .unwrap();
    assert_eq!(parsed.needs_browser_threshold, 10);
    assert!(matches!(parsed.command, Command::Entries { .. }));
}

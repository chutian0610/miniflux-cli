use serde_json::{json, Value};
use std::process::Output;

fn binary(arguments: &[&str]) -> Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_miniflux-cli"))
        .args(arguments)
        .output()
        .expect("run compiled CLI")
}

fn run(arguments: &[&str], api_token: &str) -> Value {
    let (exit_code, value, stderr) = try_run(arguments, api_token);
    assert_eq!(
        exit_code, 0,
        "real API command failed without exposing its output"
    );
    value
        .as_ref()
        .expect("successful real API command returned JSON");
    assert!(
        stderr.is_empty(),
        "successful real API command wrote diagnostics"
    );
    value.unwrap()
}

fn try_run(arguments: &[&str], api_token: &str) -> (i32, Option<Value>, String) {
    let output = binary(arguments);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !stdout.contains(api_token),
        "real API command leaked the token on stdout"
    );
    assert!(
        !stderr.contains(api_token),
        "real API command leaked the token on stderr"
    );

    let value = if output.status.success() {
        Some(
            serde_json::from_str(&stdout)
                .unwrap_or_else(|_| panic!("real API command returned invalid JSON stdout")),
        )
    } else {
        None
    };
    (
        output.status.code().unwrap_or_default(),
        value,
        stderr.into(),
    )
}

#[test]
fn real_api_acceptance_is_reversible() {
    if std::env::var("MINIFLUX_REAL_API_SMOKE").as_deref() != Ok("1") {
        return;
    }

    let base_url = std::env::var("MINIFLUX_BASE_URL").expect("MINIFLUX_BASE_URL is configured");
    let api_token = std::env::var("MINIFLUX_API_TOKEN").expect("MINIFLUX_API_TOKEN is configured");
    assert!(!base_url.is_empty(), "MINIFLUX_BASE_URL is not empty");
    assert!(!api_token.is_empty(), "MINIFLUX_API_TOKEN is not empty");

    run(&["categories", "list"], &api_token);
    let unread = run(&["entries", "list", "--limit", "1"], &api_token);
    let mut source_status = "unread";
    let mut entry = unread
        .pointer("/data/0")
        .cloned()
        .unwrap_or_else(|| json!({"id": Value::Null}));
    if entry["id"].is_null() {
        source_status = "read";
        entry = run(
            &["entries", "list", "--status", "read", "--limit", "1"],
            &api_token,
        )
        .pointer("/data/0")
        .cloned()
        .expect("at least one entry is available");
    }
    let entry_id = entry["id"].as_i64().expect("entry has a numeric ID");

    let initial = run(&["entries", "get", &entry_id.to_string()], &api_token);
    let initial_status = initial["data"]["status"].as_str().unwrap().to_string();
    let initial_starred = initial["data"]["starred"].as_bool().unwrap();
    assert_eq!(initial_status, source_status);

    let fetched = try_run(
        &["entries", "fetch-content", &entry_id.to_string()],
        &api_token,
    );
    if fetched.0 == 0 {
        let value = fetched.1.expect("successful fetch-content returned JSON");
        assert_eq!(value["data"]["id"], entry_id);
        assert!(value["data"].get("fetched_content_html").is_none());
    } else {
        let fetched_status = fetched.0;
        eprintln!("skipping fetch-content assertion: server returned {fetched_status}");
    }

    let restore_status = if initial_status == "unread" {
        "read"
    } else {
        "unread"
    };
    let mutated_status = run(
        &["entries", restore_status, &entry_id.to_string()],
        &api_token,
    );
    assert_eq!(
        mutated_status,
        json!({"data": {"ids": [entry_id], "status": restore_status}})
    );
    run(
        &["entries", &initial_status, &entry_id.to_string()],
        &api_token,
    );

    let (mutate_saved, restore_saved, expected_mutated, expected_restored) = if initial_starred {
        ("unsave", "save", false, true)
    } else {
        ("save", "unsave", true, false)
    };
    let mutated_saved = run(
        &["entries", mutate_saved, &entry_id.to_string()],
        &api_token,
    );
    assert_eq!(
        mutated_saved,
        json!({"data": {"ids": [entry_id], "starred": expected_mutated}})
    );
    let restored_saved = run(
        &["entries", restore_saved, &entry_id.to_string()],
        &api_token,
    );
    assert_eq!(
        restored_saved,
        json!({"data": {"ids": [entry_id], "starred": expected_restored}})
    );

    let restored = run(&["entries", "get", &entry_id.to_string()], &api_token);
    assert_eq!(restored["data"]["status"], initial_status);
    assert_eq!(restored["data"]["starred"], initial_starred);
}

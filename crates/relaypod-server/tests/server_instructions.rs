mod common;

use axum::http::StatusCode;
use common::{read_body, request};
use relaypod_core::{ServerInstructions, Store};
use relaypod_server::{build_router, AppState};
use serde_json::json;
use std::sync::Arc;

#[tokio::test]
async fn get_instructions_requires_auth_and_returns_live_file_contents() {
    let store = Arc::new(Store::open_in_memory().expect("in-memory store"));
    let admin = store.bootstrap("admin").expect("bootstrap").expect("admin");

    let temp_path = std::env::temp_dir().join(format!(
        "relaypod-server-instructions-test-{}.md",
        std::process::id()
    ));
    std::fs::write(&temp_path, "\n# Team Norms\n\nAlways add Co-Authored-By.\n").unwrap();

    let state = AppState::with_config(Arc::clone(&store), ["admin"], Some(temp_path.clone()));
    let app = build_router(state);

    // Unauthenticated request is rejected
    let unauth = request(&app, "invalid_token", "GET", "/api/instructions", json!({})).await;
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // Authenticated request returns trimmed file content
    let resp = request(&app, &admin.token, "GET", "/api/instructions", json!({})).await;
    let body: ServerInstructions = read_body(resp, StatusCode::OK).await;
    assert_eq!(
        body.instructions.as_deref(),
        Some("# Team Norms\n\nAlways add Co-Authored-By.")
    );

    // Editing the file on disk takes effect immediately without restarting the server
    std::fs::write(&temp_path, "# Updated Norms\n").unwrap();
    let resp = request(&app, &admin.token, "GET", "/api/instructions", json!({})).await;
    let body: ServerInstructions = read_body(resp, StatusCode::OK).await;
    assert_eq!(body.instructions.as_deref(), Some("# Updated Norms"));

    // Whitespace-only file returns None
    std::fs::write(&temp_path, "   \n\t  ").unwrap();
    let resp = request(&app, &admin.token, "GET", "/api/instructions", json!({})).await;
    let body: ServerInstructions = read_body(resp, StatusCode::OK).await;
    assert_eq!(body.instructions, None);

    // Missing file degrades gracefully to None
    let _ = std::fs::remove_file(&temp_path);
    let resp = request(&app, &admin.token, "GET", "/api/instructions", json!({})).await;
    let body: ServerInstructions = read_body(resp, StatusCode::OK).await;
    assert_eq!(body.instructions, None);
}

#[tokio::test]
async fn get_instructions_returns_none_when_unconfigured() {
    let store = Arc::new(Store::open_in_memory().expect("in-memory store"));
    let admin = store.bootstrap("admin").expect("bootstrap").expect("admin");

    let state = AppState::with_config(Arc::clone(&store), ["admin"], None);
    let app = build_router(state);

    let resp = request(&app, &admin.token, "GET", "/api/instructions", json!({})).await;
    let body: ServerInstructions = read_body(resp, StatusCode::OK).await;
    assert_eq!(body.instructions, None);
}

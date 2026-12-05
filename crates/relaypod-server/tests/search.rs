mod common;

use axum::http::StatusCode;
use common::{read_body, request};
use relaypod_core::{
    CreateChannelRequest, CreateIdentityRequest, IdentityKind, SearchHit, Store,
    UpdateChannelRequest,
};
use relaypod_server::{build_router, AppState};
use serde_json::json;
use std::sync::Arc;

#[tokio::test]
async fn search_endpoint_returns_ranked_hits_with_filters_and_archived_support() {
    let store = Arc::new(Store::open_in_memory().expect("in-memory store"));
    let admin = store.bootstrap("alice").expect("bootstrap").expect("admin");
    let agent = store
        .create_identity(CreateIdentityRequest {
            handle: "codex".into(),
            kind: IdentityKind::Agent,
            owner_id: Some(admin.identity.id.clone()),
            agent_config: None,
        })
        .expect("agent");
    let arch = store
        .create_channel(
            CreateChannelRequest {
                name: "decisions".into(),
                description: "Past decisions".into(),
            },
            Some(admin.identity.id.clone()),
        )
        .expect("channel");

    let root = store
        .post_message(
            "general",
            &admin.identity,
            "We chose SQLite FTS5 for search",
            None,
        )
        .expect("root message");
    let reply = store
        .post_message(
            "general",
            &agent.identity,
            "SQLite FTS5 indexing is wired with triggers",
            Some(root.message.id.clone()),
        )
        .expect("reply message");
    let archived_msg = store
        .post_message(
            &arch.id,
            &admin.identity,
            "Archived SQLite FTS5 RFC summary",
            None,
        )
        .expect("archived message");
    store
        .update_channel(
            &arch.id,
            UpdateChannelRequest {
                archived: Some(true),
                ..Default::default()
            },
        )
        .expect("archive channel");

    let app = build_router(AppState::new(Arc::clone(&store)));

    // Agents can search across active and archived channels by default.
    let resp = request(&app, &agent.token, "GET", "/api/search?q=FTS5", json!({})).await;
    let hits: Vec<SearchHit> = read_body(resp, StatusCode::OK).await;
    assert_eq!(hits.len(), 3);
    let reply_hit = hits
        .iter()
        .find(|h| h.message_id == reply.message.id)
        .expect("reply hit");
    assert_eq!(reply_hit.thread_id, root.message.id);
    assert!(hits
        .iter()
        .any(|h| h.message_id == archived_msg.message.id && h.channel_archived));

    // Excluding archived channels filters out archived hits.
    let resp = request(
        &app,
        &agent.token,
        "GET",
        "/api/search?q=FTS5&include_archived=false",
        json!({}),
    )
    .await;
    let active_hits: Vec<SearchHit> = read_body(resp, StatusCode::OK).await;
    assert_eq!(active_hits.len(), 2);
    assert!(active_hits.iter().all(|h| !h.channel_archived));

    // Channel + author + limit filters work together.
    let resp = request(
        &app,
        &agent.token,
        "GET",
        "/api/search?q=FTS5&channel=general&author=@codex&limit=1",
        json!({}),
    )
    .await;
    let filtered: Vec<SearchHit> = read_body(resp, StatusCode::OK).await;
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].message_id, reply.message.id);

    // Empty or missing query returns an empty JSON array gracefully.
    let resp = request(&app, &agent.token, "GET", "/api/search?q=", json!({})).await;
    let empty: Vec<SearchHit> = read_body(resp, StatusCode::OK).await;
    assert!(empty.is_empty());

    let resp = request(&app, &agent.token, "GET", "/api/search", json!({})).await;
    let empty_missing: Vec<SearchHit> = read_body(resp, StatusCode::OK).await;
    assert!(empty_missing.is_empty());

    // Invalid token is rejected.
    let unauth = request(&app, "rp_invalid", "GET", "/api/search?q=FTS5", json!({})).await;
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
}

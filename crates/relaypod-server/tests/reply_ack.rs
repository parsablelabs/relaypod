mod common;

use axum::http::StatusCode;
use common::{read_body, request};
use relaypod_core::{CreateIdentityRequest, IdentityKind, Message, Store, UnreadItem, WsEvent};
use relaypod_server::{build_router, AppState};
use serde_json::json;
use std::sync::Arc;

#[tokio::test]
async fn reply_acknowledges_only_the_requested_unread_item() {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let human = store.bootstrap("admin").unwrap().unwrap();
    let agent = store
        .create_identity(CreateIdentityRequest {
            handle: "bot".into(),
            kind: IdentityKind::Agent,
            owner_id: Some(human.identity.id.clone()),
            agent_config: None,
        })
        .unwrap();
    let root = store
        .post_message("general", &human.identity, "@bot check CI", None)
        .unwrap();
    let followup = store
        .post_message(
            "general",
            &human.identity,
            "@bot check the release too",
            Some(root.message.id.clone()),
        )
        .unwrap();
    let other_thread = store
        .post_message("general", &human.identity, "@bot check docs", None)
        .unwrap();
    let unread_id = &followup.created_unread[0].id;

    let state = AppState::new(Arc::clone(&store));
    let mut events = state.events.subscribe();
    let app = build_router(state);
    let path = "/api/channels/general/messages";
    let filtered_unread_path = format!("/api/unread?unread_id={unread_id}");

    for (token, expected_count) in [(&agent.token, 1), (&human.token, 0)] {
        let items: Vec<UnreadItem> = read_body(
            request(&app, token, "GET", &filtered_unread_path, json!(null)).await,
            StatusCode::OK,
        )
        .await;
        assert_eq!(items.len(), expected_count);
        assert!(items.iter().all(|item| &item.id == unread_id));
    }

    for (token, parent, body, ack_id) in [
        (
            &human.token,
            Some(&root.message.id),
            "wrong owner",
            unread_id,
        ),
        (
            &agent.token,
            Some(&other_thread.message.id),
            "wrong thread",
            unread_id,
        ),
        (&agent.token, None, "top-level post", unread_id),
        (&agent.token, Some(&root.message.id), "", unread_id),
    ] {
        let response = request(
            &app,
            token,
            "POST",
            path,
            json!({ "body": body, "parent_id": parent, "ack_unread_id": ack_id }),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{body}");
    }
    assert!(events.try_recv().is_err());
    assert_eq!(store.get_thread(&root.message.id).unwrap().replies.len(), 1);
    assert_eq!(store.list_unread(&agent.identity.id).unwrap().len(), 3);

    let progress = request(
        &app,
        &agent.token,
        "POST",
        path,
        json!({ "body": "Checking now", "parent_id": root.message.id }),
    )
    .await;
    assert_eq!(progress.status(), StatusCode::CREATED);
    assert_eq!(store.list_unread(&agent.identity.id).unwrap().len(), 3);
    while events.try_recv().is_ok() {}

    for (body, expect_ack) in [("Passed", true), ("One more detail", false)] {
        let reply: Message = read_body(
            request(
                &app,
                &agent.token,
                "POST",
                path,
                json!({
                    "body": body,
                    "parent_id": followup.message.id,
                    "ack_unread_id": unread_id,
                }),
            )
            .await,
            StatusCode::CREATED,
        )
        .await;
        assert_eq!(reply.parent_id.as_deref(), Some(root.message.id.as_str()));

        let mut posted = false;
        let mut acknowledgments = 0;
        while let Ok(event) = events.try_recv() {
            match event {
                WsEvent::MessageCreated(message) => {
                    assert_eq!(message.id, reply.id);
                    posted = true;
                }
                WsEvent::UnreadAcked {
                    unread_id: acked,
                    identity_id,
                } => {
                    assert!(posted);
                    assert_eq!(&acked, unread_id);
                    assert_eq!(identity_id, agent.identity.id);
                    acknowledgments += 1;
                }
                _ => {}
            }
        }
        assert!(posted);
        assert_eq!(acknowledgments, usize::from(expect_ack));
    }

    let remaining: Vec<_> = store
        .list_unread(&agent.identity.id)
        .unwrap()
        .into_iter()
        .map(|item| item.id)
        .collect();
    assert_eq!(remaining.len(), 2);
    assert!(remaining.contains(&root.created_unread[0].id));
    assert!(remaining.contains(&other_thread.created_unread[0].id));

    let acknowledged: Vec<UnreadItem> = read_body(
        request(
            &app,
            &agent.token,
            "GET",
            &filtered_unread_path,
            json!(null),
        )
        .await,
        StatusCode::OK,
    )
    .await;
    assert!(acknowledged.is_empty());
}

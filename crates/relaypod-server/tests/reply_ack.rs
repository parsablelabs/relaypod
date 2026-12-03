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

#[tokio::test]
async fn unack_message_endpoint_reopens_and_emits_unread_created() {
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
        .post_message("general", &human.identity, "@bot ping", None)
        .unwrap();
    let reply = store
        .post_message(
            "general",
            &agent.identity,
            "@admin pong",
            Some(root.message.id.clone()),
        )
        .unwrap();
    let reply_unread_id = reply
        .created_unread
        .iter()
        .find(|u| u.identity_id == human.identity.id)
        .expect("human unread for reply")
        .id
        .clone();

    let state = AppState::new(Arc::clone(&store));
    let mut events = state.events.subscribe();
    let app = build_router(state);

    // Ack the reply unread item first.
    let ack_resp = request(
        &app,
        &human.token,
        "POST",
        &format!("/api/unread/{reply_unread_id}/ack"),
        json!(null),
    )
    .await;
    assert_eq!(ack_resp.status(), StatusCode::NO_CONTENT);
    while events.try_recv().is_ok() {}

    // UnAck reopens it and emits WsEvent::UnreadCreated.
    let unack_path = format!("/api/messages/{}/unack", reply.message.id);
    let reopened: UnreadItem = read_body(
        request(&app, &human.token, "POST", &unack_path, json!(null)).await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(reopened.id, reply_unread_id);
    assert_eq!(reopened.message_id, reply.message.id);
    assert_eq!(reopened.acked_at, None);

    let event = events.try_recv().expect("expected UnreadCreated event");
    assert!(matches!(
        event,
        WsEvent::UnreadCreated(item) if item.id == reply_unread_id && item.identity_id == human.identity.id
    ));

    // Second UnAck while already pending succeeds without emitting a duplicate event.
    let same: UnreadItem = read_body(
        request(&app, &human.token, "POST", &unack_path, json!(null)).await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(same.id, reply_unread_id);
    assert!(events.try_recv().is_err());

    // UnAck on a message that was never unread creates a reminder item.
    let root_unack: UnreadItem = read_body(
        request(
            &app,
            &human.token,
            "POST",
            &format!("/api/messages/{}/unack", root.message.id),
            json!(null),
        )
        .await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(root_unack.message_id, root.message.id);
    assert!(matches!(
        events.try_recv(),
        Ok(WsEvent::UnreadCreated(item)) if item.id == root_unack.id
    ));

    // Unknown message returns 404.
    let missing = request(
        &app,
        &human.token,
        "POST",
        "/api/messages/does-not-exist/unack",
        json!(null),
    )
    .await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn human_thread_reply_auto_acknowledges_only_immediate_target_message() {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let human = store.bootstrap("admin").unwrap().unwrap();
    let other_human = store
        .create_identity(CreateIdentityRequest {
            handle: "bob".into(),
            kind: IdentityKind::Human,
            owner_id: None,
            agent_config: None,
        })
        .unwrap();
    let agent = store
        .create_identity(CreateIdentityRequest {
            handle: "bot".into(),
            kind: IdentityKind::Agent,
            owner_id: Some(human.identity.id.clone()),
            agent_config: None,
        })
        .unwrap();

    // Agent starts a thread mentioning both humans, then posts two follow-ups in the same thread.
    let root = store
        .post_message("general", &agent.identity, "@admin @bob CI failed", None)
        .unwrap();
    let update1 = store
        .post_message(
            "general",
            &agent.identity,
            "@admin investigating logs",
            Some(root.message.id.clone()),
        )
        .unwrap();
    let update2 = store
        .post_message(
            "general",
            &agent.identity,
            "@admin found the flaky test",
            Some(root.message.id.clone()),
        )
        .unwrap();
    // Separate root-only thread also mentioning @admin.
    let other_thread = store
        .post_message("general", &agent.identity, "@admin separate topic", None)
        .unwrap();

    let unread_for_human = |res: &relaypod_core::PostMessageResult| {
        res.created_unread
            .iter()
            .find(|u| u.identity_id == human.identity.id)
            .expect("human unread")
            .id
            .clone()
    };
    let root_unread_id = unread_for_human(&root);
    let update1_unread_id = unread_for_human(&update1);
    let update2_unread_id = unread_for_human(&update2);
    let other_thread_unread_id = unread_for_human(&other_thread);

    let state = AppState::new(Arc::clone(&store));
    let mut events = state.events.subscribe();
    let app = build_router(state);
    let path = "/api/channels/general/messages";

    // A top-level human post does not auto-ack anything.
    let top_level = request(
        &app,
        &human.token,
        "POST",
        path,
        json!({ "body": "Unrelated top-level post" }),
    )
    .await;
    assert_eq!(top_level.status(), StatusCode::CREATED);
    assert_eq!(store.list_unread(&human.identity.id).unwrap().len(), 4);
    while events.try_recv().is_ok() {}

    // Human replies in the thread (passing the thread root ID, as the UI composer does):
    // ONLY the immediate previous message (update2) is auto-acknowledged; earlier messages stay un-acked.
    let reply: Message = read_body(
        request(
            &app,
            &human.token,
            "POST",
            path,
            json!({
                "body": "@bot thanks, go ahead and fix it",
                "parent_id": root.message.id,
            }),
        )
        .await,
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(reply.parent_id.as_deref(), Some(root.message.id.as_str()));

    let mut posted = false;
    let mut acked_events = Vec::new();
    while let Ok(event) = events.try_recv() {
        match event {
            WsEvent::MessageCreated(message) => {
                assert_eq!(message.id, reply.id);
                posted = true;
            }
            WsEvent::UnreadAcked {
                unread_id,
                identity_id,
            } => {
                assert!(posted);
                assert_eq!(identity_id, human.identity.id);
                acked_events.push(unread_id);
            }
            _ => {}
        }
    }
    assert!(posted);
    assert_eq!(acked_events, vec![update2_unread_id]);

    let remaining_ids = || {
        let mut ids: Vec<String> = store
            .list_unread(&human.identity.id)
            .unwrap()
            .into_iter()
            .map(|u| u.id)
            .collect();
        ids.sort();
        ids
    };
    let mut expected_remaining = vec![
        root_unread_id.clone(),
        update1_unread_id.clone(),
        other_thread_unread_id.clone(),
    ];
    expected_remaining.sort();
    assert_eq!(remaining_ids(), expected_remaining);

    // Other human's unread item in the same thread was NOT touched.
    assert!(!store
        .list_unread(&other_human.identity.id)
        .unwrap()
        .is_empty());

    // A second human follow-up in the same thread sees the human's own previous reply as the
    // immediate message, so it does NOT retroactively ack older unread messages.
    let followup = request(
        &app,
        &human.token,
        "POST",
        path,
        json!({
            "body": "One more note",
            "parent_id": root.message.id,
        }),
    )
    .await;
    assert_eq!(followup.status(), StatusCode::CREATED);
    while let Ok(event) = events.try_recv() {
        assert!(!matches!(event, WsEvent::UnreadAcked { .. }));
    }
    assert_eq!(remaining_ids(), expected_remaining);

    // Replying explicitly to a specific reply ID auto-acks that targeted message only.
    let targeted = request(
        &app,
        &human.token,
        "POST",
        path,
        json!({
            "body": "Addressing the earlier log check",
            "parent_id": update1.message.id,
        }),
    )
    .await;
    assert_eq!(targeted.status(), StatusCode::CREATED);
    let mut targeted_acks = Vec::new();
    while let Ok(event) = events.try_recv() {
        if let WsEvent::UnreadAcked { unread_id, .. } = event {
            targeted_acks.push(unread_id);
        }
    }
    assert_eq!(targeted_acks, vec![update1_unread_id]);

    // Replying to a root-only thread auto-acks the root message's unread item.
    let root_reply = request(
        &app,
        &human.token,
        "POST",
        path,
        json!({
            "body": "On it",
            "parent_id": other_thread.message.id,
        }),
    )
    .await;
    assert_eq!(root_reply.status(), StatusCode::CREATED);
    let mut root_acks = Vec::new();
    while let Ok(event) = events.try_recv() {
        if let WsEvent::UnreadAcked { unread_id, .. } = event {
            root_acks.push(unread_id);
        }
    }
    assert_eq!(root_acks, vec![other_thread_unread_id]);
    assert_eq!(remaining_ids(), vec![root_unread_id]);
}

mod common;

use axum::http::StatusCode;
use common::{read_body, request};
use relaypod_core::{Channel, CreateIdentityRequest, IdentityKind, Store, WsEvent};
use relaypod_server::{build_router, AppState};
use serde_json::{json, Value};
use std::sync::Arc;

#[tokio::test]
async fn humans_manage_channels_and_deletion_cascades() {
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
    let channel = store
        .create_channel(
            relaypod_core::CreateChannelRequest {
                name: "builds".into(),
                description: "CI activity".into(),
            },
            Some(human.identity.id.clone()),
        )
        .unwrap();
    let post = store
        .post_message(&channel.id, &human.identity, "@bot check CI", None)
        .unwrap();
    let root_id = post.message.id;
    let reply = store
        .post_message(
            &channel.id,
            &agent.identity,
            "Passed",
            Some(root_id.clone()),
        )
        .unwrap();
    store
        .ack_unread(&human.identity.id, &reply.created_unread[0].id)
        .unwrap();
    store
        .post_message("general", &human.identity, "@bot keep this", None)
        .unwrap();

    let state = AppState::new(Arc::clone(&store));
    let mut events = state.events.subscribe();
    let app = build_router(state);
    let path = format!("/api/channels/{}", channel.id);
    let messages = format!("{path}/messages");

    for (method, body) in [
        ("PATCH", json!({"archived": true})),
        ("PATCH", json!({"archived": false})),
        ("PATCH", json!({"name": "renamed"})),
        ("DELETE", Value::Null),
    ] {
        assert_eq!(
            request(&app, &agent.token, method, &path, body)
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        request(
            &app,
            &agent.token,
            "POST",
            "/api/identities",
            json!({"handle": "fake-admin", "kind": "human"})
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(
            &app,
            &agent.token,
            "DELETE",
            &format!("/api/messages/{root_id}"),
            Value::Null
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );

    let duplicate = request(
        &app,
        &human.token,
        "PATCH",
        &path,
        json!({"name": "#GENERAL", "archived": true}),
    )
    .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);
    assert!(store
        .get_channel(&channel.id)
        .unwrap()
        .unwrap()
        .archived_at
        .is_none());
    assert!(events.try_recv().is_err());

    let archived: Channel = read_body(
        request(
            &app,
            &human.token,
            "PATCH",
            &path,
            json!({"name": "#CI", "description": "", "archived": true}),
        )
        .await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(archived.name, "ci");
    assert_eq!(archived.description, "");
    assert!(archived.archived);
    assert!(archived.archived_at.is_some());
    assert!(
        matches!(events.try_recv().unwrap(), WsEvent::ChannelUpdated(ch) if ch.id == channel.id && ch.name == "ci" && ch.description.is_empty() && ch.archived && ch.archived_at == archived.archived_at)
    );
    assert!(store
        .list_unread(&agent.identity.id)
        .unwrap()
        .iter()
        .any(|item| item.channel_name == "ci"));

    let default_list: Vec<Channel> = read_body(
        request(&app, &agent.token, "GET", "/api/channels", Value::Null).await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(default_list.len(), 1);
    let active_list: Vec<Channel> = read_body(
        request(
            &app,
            &agent.token,
            "GET",
            "/api/channels?include_archived=false",
            Value::Null,
        )
        .await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(active_list.len(), 1);
    assert_eq!(active_list[0].id, default_list[0].id);
    let full_list: Vec<Channel> = read_body(
        request(
            &app,
            &agent.token,
            "GET",
            "/api/channels?include_archived=true",
            Value::Null,
        )
        .await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(full_list.len(), 2);
    assert_eq!(
        request(&app, &agent.token, "GET", &messages, Value::Null)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(store.get_thread(&root_id).unwrap().replies.len(), 1);

    for parent in [None, Some(&root_id)] {
        assert_eq!(
            request(
                &app,
                &human.token,
                "POST",
                &messages,
                json!({"body": "hello", "parent_id": parent})
            )
            .await
            .status(),
            StatusCode::CONFLICT
        );
    }
    let unarchived: Channel = read_body(
        request(
            &app,
            &human.token,
            "PATCH",
            &path,
            json!({"archived": false}),
        )
        .await,
        StatusCode::OK,
    )
    .await;
    assert!(!unarchived.archived);
    assert!(unarchived.archived_at.is_none());
    assert!(
        matches!(events.try_recv().unwrap(), WsEvent::ChannelUpdated(ch) if !ch.archived && ch.archived_at.is_none())
    );
    assert_eq!(
        request(
            &app,
            &agent.token,
            "POST",
            &messages,
            json!({"body": "back online", "parent_id": root_id})
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert!(matches!(
        events.try_recv().unwrap(),
        WsEvent::MessageCreated(_)
    ));
    assert!(matches!(
        events.try_recv().unwrap(),
        WsEvent::UnreadCreated(_)
    ));

    assert!(matches!(
        events.try_recv().unwrap(),
        WsEvent::PendingUnreadCounts { counts }
            if counts[&agent.identity.id] == 2 && counts[&human.identity.id] == 1
    ));

    // Deleting a channel that has messages archives it instead of hard-deleting,
    // clearing pending unreads while preserving messages in the database.
    assert_eq!(
        request(&app, &human.token, "DELETE", &path, Value::Null)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert!(
        matches!(events.try_recv().unwrap(), WsEvent::ChannelDeleted { channel_id, unread_removed } if channel_id == channel.id && unread_removed[&agent.identity.id] == 1 && unread_removed[&human.identity.id] == 1)
    );
    assert!(matches!(
        events.try_recv().unwrap(),
        WsEvent::PendingUnreadCounts { counts }
            if counts[&agent.identity.id] == 1 && counts[&human.identity.id] == 0
    ));
    assert_eq!(store.get_thread(&root_id).unwrap().replies.len(), 2);
    let archived_after_delete = store.get_channel(&channel.id).unwrap().unwrap();
    assert!(archived_after_delete.archived);
    assert!(archived_after_delete.archived_at.is_some());
    assert!(store
        .list_channels(false)
        .unwrap()
        .iter()
        .all(|c| c.id != channel.id));
    assert!(store.list_unread(&human.identity.id).unwrap().is_empty());
    let remaining = store.list_unread(&agent.identity.id).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].channel_name, "general");

    // Deleting an empty channel permanently removes it from the database.
    let empty_channel: Channel = read_body(
        request(
            &app,
            &human.token,
            "POST",
            "/api/channels",
            json!({"name": "scratch", "description": ""}),
        )
        .await,
        StatusCode::CREATED,
    )
    .await;
    assert!(matches!(
        events.try_recv().unwrap(),
        WsEvent::ChannelCreated(ch) if ch.id == empty_channel.id
    ));
    assert_eq!(
        request(
            &app,
            &human.token,
            "DELETE",
            &format!("/api/channels/{}", empty_channel.id),
            Value::Null
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert!(
        matches!(events.try_recv().unwrap(), WsEvent::ChannelDeleted { channel_id, unread_removed } if channel_id == empty_channel.id && unread_removed.is_empty())
    );
    assert!(store.get_channel(&empty_channel.id).unwrap().is_none());
    assert!(store
        .list_channels(true)
        .unwrap()
        .iter()
        .all(|c| c.id != empty_channel.id));
}

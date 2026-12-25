use futures_util::{SinkExt, StreamExt};
use relaypod_core::{WsClientMessage, WsEvent};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{HeaderValue, AUTHORIZATION};
use tokio_tungstenite::tungstenite::Message as TungsteniteMsg;
use tracing::warn;

/// Default interval between presence keepalive pings sent over WebSocket.
pub const DEFAULT_PING_INTERVAL: Duration = Duration::from_secs(10);

/// Shared reconnecting WebSocket loop with periodic presence pings and a
/// heartbeat deadline of two ping intervals.
/// Used by both the desktop UI runtime and `relaypod watch` so both report
/// live presence identically.
pub async fn run_live_ws_loop<OnStatus, OnEvent>(
    ws_url: String,
    token: String,
    ping_interval: Duration,
    on_status: OnStatus,
    on_event: OnEvent,
) where
    OnStatus: FnMut(bool),
    OnEvent: FnMut(WsEvent),
{
    let (_tx, rx) = mpsc::unbounded_channel();
    run_live_ws_loop_with_outgoing(ws_url, token, ping_interval, rx, on_status, on_event).await;
}

/// Variant of [`run_live_ws_loop`] that also forwards outgoing [`WsClientMessage`]s
/// (such as agent working/activity indicators) over the active WebSocket connection.
pub async fn run_live_ws_loop_with_outgoing<OnStatus, OnEvent>(
    ws_url: String,
    token: String,
    ping_interval: Duration,
    mut outgoing_rx: mpsc::UnboundedReceiver<WsClientMessage>,
    mut on_status: OnStatus,
    mut on_event: OnEvent,
) where
    OnStatus: FnMut(bool),
    OnEvent: FnMut(WsEvent),
{
    let ping_payload = serde_json::to_string(&WsClientMessage::Ping)
        .unwrap_or_else(|_| r#"{"type":"ping"}"#.into());

    // A watcher may still be running its current turn after a socket reconnects.
    let mut active_dispatch: Option<String> = None;
    loop {
        let request = match build_ws_request(&ws_url, &token) {
            Ok(req) => req,
            Err(e) => {
                warn!("invalid WebSocket request for {ws_url}: {e}");
                on_status(false);
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };

        let heartbeat_timeout = ping_interval * 2;
        match tokio::time::timeout(heartbeat_timeout, connect_async(request)).await {
            Ok(Ok((ws_stream, _))) => {
                let (mut write, mut read) = ws_stream.split();
                if let Some(text) = &active_dispatch {
                    let replay = write.send(TungsteniteMsg::Text(text.clone().into()));
                    if !matches!(
                        tokio::time::timeout(heartbeat_timeout, replay).await,
                        Ok(Ok(()))
                    ) {
                        on_status(false);
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        continue;
                    }
                }
                on_status(true);
                let mut ticker = tokio::time::interval(ping_interval);
                ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                let deadline = tokio::time::sleep(heartbeat_timeout);
                tokio::pin!(deadline);

                loop {
                    tokio::select! {
                        _ = &mut deadline => {
                            warn!("WebSocket heartbeat timed out for {ws_url}");
                            break;
                        }
                        _ = ticker.tick() => {
                            let sent = tokio::time::timeout_at(deadline.deadline(), async {
                                write.send(TungsteniteMsg::Text(ping_payload.clone().into())).await?;
                                write.send(TungsteniteMsg::Ping(b"relaypod".to_vec().into())).await
                            }).await;
                            if !matches!(sent, Ok(Ok(()))) {
                                break;
                            }
                        }
                        Some(msg) = outgoing_rx.recv() => {
                            if let Ok(text) = serde_json::to_string(&msg) {
                                if let WsClientMessage::DispatchActive { unread_id } = msg {
                                    active_dispatch = unread_id.map(|_| text.clone());
                                }
                                if !matches!(tokio::time::timeout_at(deadline.deadline(), write.send(TungsteniteMsg::Text(text.into()))).await, Ok(Ok(()))) {
                                    break;
                                }
                            }
                        }
                        frame = read.next() => {
                            match frame {
                                Some(Ok(TungsteniteMsg::Pong(payload))) if payload.as_ref() == b"relaypod" => {
                                    deadline.as_mut().reset(tokio::time::Instant::now() + heartbeat_timeout);
                                }
                                Some(Ok(TungsteniteMsg::Text(text))) => {
                                    if let Ok(ev) = serde_json::from_str::<WsEvent>(&text) {
                                        on_event(ev);
                                    }
                                }
                                Some(Ok(TungsteniteMsg::Close(_))) | Some(Err(_)) | None => {
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                on_status(false);
            }
            Ok(Err(e)) => {
                warn!("WebSocket connection to {ws_url} failed: {e}");
                on_status(false);
            }
            Err(_) => {
                warn!("WebSocket connection to {ws_url} timed out");
                on_status(false);
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

fn build_ws_request(
    ws_url: &str,
    token: &str,
) -> anyhow::Result<tokio_tungstenite::tungstenite::http::Request<()>> {
    let mut req = ws_url.into_client_request()?;
    let auth_value = HeaderValue::from_str(&format!("Bearer {token}"))?;
    req.headers_mut().insert(AUTHORIZATION, auth_value);
    Ok(req)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn reconnect_replays_the_watcher_dispatch_until_it_finishes() {
        use tokio::net::TcpStream;
        use tokio_tungstenite::{accept_async, WebSocketStream};

        async fn read_dispatch(socket: &mut WebSocketStream<TcpStream>) -> Option<String> {
            while let Some(frame) = socket.next().await {
                if let TungsteniteMsg::Text(text) = frame.unwrap() {
                    if let Ok(WsClientMessage::DispatchActive { unread_id }) =
                        serde_json::from_str(&text)
                    {
                        return unread_id;
                    }
                }
            }
            panic!("socket closed before reporting the active dispatch");
        }

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (outgoing, rx) = mpsc::unbounded_channel();
        let client = tokio::spawn(run_live_ws_loop_with_outgoing(
            url,
            "test".into(),
            DEFAULT_PING_INTERVAL,
            rx,
            |_| {},
            |_| {},
        ));
        tokio::time::timeout(Duration::from_secs(8), async {
            let (first, _) = listener.accept().await.unwrap();
            let mut first = accept_async(first).await.unwrap();
            outgoing
                .send(WsClientMessage::DispatchActive {
                    unread_id: Some("item".into()),
                })
                .unwrap();
            assert_eq!(read_dispatch(&mut first).await.as_deref(), Some("item"));
            first.close(None).await.unwrap();

            let (second, _) = listener.accept().await.unwrap();
            let mut second = accept_async(second).await.unwrap();
            assert_eq!(read_dispatch(&mut second).await.as_deref(), Some("item"));
            outgoing
                .send(WsClientMessage::DispatchActive { unread_id: None })
                .unwrap();
            assert_eq!(read_dispatch(&mut second).await, None);
        })
        .await
        .unwrap();
        client.abort();
    }

    #[tokio::test]
    async fn silent_server_times_out_then_reconnects_and_healthy_pongs_keep_it_live() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            // Complete the upgrade but never read frames or send pongs. Keep
            // the socket open to simulate a stalled server or blackholed link.
            let stalled = tokio_tungstenite::accept_async(socket).await.unwrap();
            let (socket, _) = listener.accept().await.unwrap();
            let mut healthy = tokio_tungstenite::accept_async(socket).await.unwrap();
            let _stalled = stalled;
            while let Some(Ok(_)) = healthy.next().await {
                // Tungstenite queues a matching pong automatically on Ping.
                healthy.flush().await.unwrap();
            }
        });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let client = tokio::spawn(run_live_ws_loop(
            url,
            "test".into(),
            Duration::from_millis(100),
            move |live| {
                let _ = tx.send(live);
            },
            |_| {},
        ));
        let next_status = async {
            assert_eq!(rx.recv().await, Some(true));
            assert_eq!(rx.recv().await, Some(false));
            assert_eq!(rx.recv().await, Some(true));
        };
        tokio::time::timeout(Duration::from_secs(5), next_status)
            .await
            .unwrap();
        // Several heartbeat deadlines elapse without disconnecting a healthy server.
        assert!(tokio::time::timeout(Duration::from_millis(600), rx.recv())
            .await
            .is_err());
        client.abort();
        server.abort();
    }

    #[tokio::test]
    async fn stalled_websocket_upgrade_reports_disconnected() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (_socket, _) = listener.accept().await.unwrap();
            std::future::pending::<()>().await;
        });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let client = tokio::spawn(run_live_ws_loop(
            url,
            "test".into(),
            Duration::from_millis(100),
            move |live| {
                let _ = tx.send(live);
            },
            |_| {},
        ));
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(2), rx.recv())
                .await
                .unwrap(),
            Some(false)
        );
        client.abort();
        server.abort();
    }
}

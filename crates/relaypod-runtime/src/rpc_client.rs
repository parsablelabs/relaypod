//! Bidirectional NDJSON JSON-RPC transport over stdio (for `codex app-server` and `agy acp`).

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot, Mutex as AsyncMutex};
use tracing::{debug, warn};

/// Incoming server-initiated JSON-RPC message (notification or reverse request).
#[derive(Debug, Clone)]
pub enum IncomingRpc {
    Notification {
        method: String,
        params: Value,
    },
    Request {
        id: Value,
        method: String,
        params: Value,
    },
}

type PendingCalls = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// Asynchronous bidirectional JSON-RPC client backed by a child process or stream pair.
pub struct JsonRpcClient {
    out_tx: mpsc::UnboundedSender<String>,
    pending: PendingCalls,
    next_id: AtomicU64,
    alive: Arc<AtomicBool>,
    incoming_rx: AsyncMutex<mpsc::UnboundedReceiver<IncomingRpc>>,
    child: AsyncMutex<Option<Child>>,
}

impl JsonRpcClient {
    /// Spawns a child process with piped stdin/stdout and starts JSON-RPC reader/writer tasks.
    pub fn spawn(mut cmd: Command) -> Result<Self, String> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|err| format!("failed to spawn rpc process: {err}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "failed to capture rpc process stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "failed to capture rpc process stdout".to_string())?;

        Ok(Self::from_io(stdin, stdout, Some(child)))
    }

    /// Constructs a JSON-RPC client over arbitrary async streams (also used by unit tests).
    pub(crate) fn from_io<W, R>(writer: W, reader: R, child: Option<Child>) -> Self
    where
        W: AsyncWrite + Unpin + Send + 'static,
        R: AsyncRead + Unpin + Send + 'static,
    {
        let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
        let (incoming_tx, incoming_rx) = mpsc::unbounded_channel::<IncomingRpc>();
        let pending: PendingCalls = Arc::new(Mutex::new(HashMap::new()));
        let alive = Arc::new(AtomicBool::new(true));

        let writer_alive = Arc::clone(&alive);
        tokio::spawn(async move {
            let mut writer = writer;
            while let Some(line) = out_rx.recv().await {
                if writer.write_all(line.as_bytes()).await.is_err()
                    || writer.write_all(b"\n").await.is_err()
                    || writer.flush().await.is_err()
                {
                    break;
                }
            }
            writer_alive.store(false, Ordering::Release);
        });

        let reader_pending = Arc::clone(&pending);
        let reader_alive = Arc::clone(&alive);
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let val: Value = match serde_json::from_str(trimmed) {
                    Ok(v) => v,
                    Err(_) => {
                        debug!(line = %trimmed, "ignoring non-JSON line from rpc process");
                        continue;
                    }
                };

                let has_method = val.get("method").and_then(Value::as_str);
                let id = val.get("id");

                match (id, has_method) {
                    // Server-to-client request (e.g. approval / permission prompt).
                    (Some(req_id), Some(method)) if !req_id.is_null() => {
                        let params = val.get("params").cloned().unwrap_or(Value::Null);
                        let _ = incoming_tx.send(IncomingRpc::Request {
                            id: req_id.clone(),
                            method: method.to_string(),
                            params,
                        });
                    }
                    // Server notification.
                    (None, Some(method)) | (Some(Value::Null), Some(method)) => {
                        let params = val.get("params").cloned().unwrap_or(Value::Null);
                        let _ = incoming_tx.send(IncomingRpc::Notification {
                            method: method.to_string(),
                            params,
                        });
                    }
                    // Response to one of our outgoing calls.
                    (Some(resp_id), None) => {
                        let numeric_id = resp_id
                            .as_u64()
                            .or_else(|| resp_id.as_str().and_then(|s| s.parse::<u64>().ok()));
                        let Some(call_id) = numeric_id else {
                            warn!(id = %resp_id, "received rpc response with non-numeric id");
                            continue;
                        };
                        let tx = {
                            let mut guard =
                                reader_pending.lock().expect("rpc pending lock poisoned");
                            guard.remove(&call_id)
                        };
                        if let Some(tx) = tx {
                            if let Some(err) = val.get("error") {
                                let msg = err
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .map(ToString::to_string)
                                    .unwrap_or_else(|| err.to_string());
                                let _ = tx.send(Err(msg));
                            } else {
                                let result = val.get("result").cloned().unwrap_or(Value::Null);
                                let _ = tx.send(Ok(result));
                            }
                        }
                    }
                    _ => {
                        debug!(payload = %val, "ignoring unrecognized JSON-RPC frame");
                    }
                }
            }

            reader_alive.store(false, Ordering::Release);
            let mut guard = reader_pending.lock().expect("rpc pending lock poisoned");
            for (_, tx) in guard.drain() {
                let _ = tx.send(Err("rpc process closed stdout".to_string()));
            }
        });

        Self {
            out_tx,
            pending,
            next_id: AtomicU64::new(1),
            alive,
            incoming_rx: AsyncMutex::new(incoming_rx),
            child: AsyncMutex::new(child),
        }
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire) && !self.out_tx.is_closed()
    }

    /// Sends a JSON-RPC request and awaits its response.
    pub async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.pending.lock().expect("rpc pending lock poisoned");
            guard.insert(id, tx);
        }

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let encoded =
            serde_json::to_string(&payload).map_err(|err| format!("serialize rpc call: {err}"))?;
        if self.out_tx.send(encoded).is_err() {
            let mut guard = self.pending.lock().expect("rpc pending lock poisoned");
            guard.remove(&id);
            return Err(format!("rpc process disconnected before `{method}`"));
        }

        match rx.await {
            Ok(result) => result,
            Err(_) => Err(format!("rpc call `{method}` cancelled")),
        }
    }

    /// Sends a JSON-RPC notification (no response expected).
    pub fn notify(&self, method: &str, params: Option<Value>) -> Result<(), String> {
        let payload = match params {
            Some(p) => json!({ "jsonrpc": "2.0", "method": method, "params": p }),
            None => json!({ "jsonrpc": "2.0", "method": method }),
        };
        let encoded = serde_json::to_string(&payload)
            .map_err(|err| format!("serialize rpc notify: {err}"))?;
        self.out_tx
            .send(encoded)
            .map_err(|_| format!("rpc process disconnected before notify `{method}`"))
    }

    /// Replies to a server-to-client JSON-RPC request with a `result` payload.
    pub fn respond(&self, id: Value, result: Value) -> Result<(), String> {
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result,
        });
        let encoded = serde_json::to_string(&payload)
            .map_err(|err| format!("serialize rpc response: {err}"))?;
        self.out_tx
            .send(encoded)
            .map_err(|_| "rpc process disconnected before response".to_string())
    }

    /// Replies to a server-to-client JSON-RPC request with an error payload.
    pub fn respond_error(&self, id: Value, code: i64, message: &str) -> Result<(), String> {
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message },
        });
        let encoded = serde_json::to_string(&payload)
            .map_err(|err| format!("serialize rpc error response: {err}"))?;
        self.out_tx
            .send(encoded)
            .map_err(|_| "rpc process disconnected before error response".to_string())
    }

    /// Receives the next server-initiated notification or request.
    pub async fn recv_incoming(&self) -> Option<IncomingRpc> {
        let mut rx = self.incoming_rx.lock().await;
        rx.recv().await
    }

    /// Drains any stale queued incoming messages before starting a new turn.
    pub async fn drain_stale_incoming(&self) {
        let mut rx = self.incoming_rx.lock().await;
        while rx.try_recv().is_ok() {}
    }

    /// Terminates the underlying child process if present.
    pub async fn shutdown(&self) {
        self.alive.store(false, Ordering::Release);
        let mut guard = self.child.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    #[tokio::test]
    async fn correlates_calls_notifications_and_reverse_requests() {
        let (client_in, server_in) = tokio::io::duplex(4096);
        let (server_out, client_out) = tokio::io::duplex(4096);

        let rpc = JsonRpcClient::from_io(client_in, client_out, None);

        let server = tokio::spawn(async move {
            let mut reader = BufReader::new(server_in).lines();
            let mut writer = server_out;

            // Read client call
            let line = reader.next_line().await.unwrap().unwrap();
            let req: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(req["method"], "turn/start");
            let req_id = req["id"].clone();

            // Send notification + reverse approval request before responding
            writer
                .write_all(b"{\"method\":\"progress\",\"params\":{\"step\":1}}\n")
                .await
                .unwrap();
            writer
                .write_all(
                    b"{\"id\":99,\"method\":\"item/commandExecution/requestApproval\",\"params\":{\"command\":\"ls\"}}\n",
                )
                .await
                .unwrap();
            writer.flush().await.unwrap();

            // Read client's approval reply
            let approval_line = reader.next_line().await.unwrap().unwrap();
            let approval: Value = serde_json::from_str(&approval_line).unwrap();
            assert_eq!(approval["id"], 99);
            assert_eq!(approval["result"]["decision"], "accept");

            // Now respond to the original call
            let resp = json!({"id": req_id, "result": {"ok": true}});
            writer
                .write_all(format!("{resp}\n").as_bytes())
                .await
                .unwrap();
            writer.flush().await.unwrap();
        });

        let call_fut = rpc.call("turn/start", json!({"threadId": "t1"}));
        tokio::pin!(call_fut);

        let mut saw_progress = false;
        let mut saw_approval = false;
        let result = loop {
            tokio::select! {
                biased;
                res = &mut call_fut => break res.unwrap(),
                msg = rpc.recv_incoming() => match msg {
                    Some(IncomingRpc::Notification { method, params }) => {
                        assert_eq!(method, "progress");
                        assert_eq!(params["step"], 1);
                        saw_progress = true;
                    }
                    Some(IncomingRpc::Request { id, method, .. }) => {
                        assert_eq!(method, "item/commandExecution/requestApproval");
                        rpc.respond(id, json!({"decision": "accept"})).unwrap();
                        saw_approval = true;
                    }
                    None => break call_fut.await.unwrap(),
                }
            }
        };

        assert_eq!(result["ok"], true);
        assert!(saw_progress);
        assert!(saw_approval);
        server.await.unwrap();
    }
}

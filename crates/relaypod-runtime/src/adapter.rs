use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::RelayPodClient;
use relaypod_core::{
    ActivityProgress, ActivityState, ApprovalDecision, UnreadItem, WsClientMessage,
};
use tokio::sync::{mpsc, oneshot};

use super::{ResolvedTarget, SessionStore};

/// Bridges mid-turn harness approval requests over the watcher's WebSocket connection.
#[derive(Clone)]
pub struct ApprovalBroker {
    ws_out_tx: mpsc::UnboundedSender<WsClientMessage>,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<ApprovalDecision>>>>,
    next_id: Arc<AtomicU64>,
}

impl ApprovalBroker {
    pub fn new(ws_out_tx: mpsc::UnboundedSender<WsClientMessage>) -> Self {
        Self {
            ws_out_tx,
            pending: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(AtomicU64::new(1)),
        }
    }

    /// Sends an approval request to the server and awaits the human decision.
    ///
    /// Returns [`ApprovalDecision::Deny`] if the broker is disconnected or cancelled.
    pub async fn request(
        &self,
        channel_id: String,
        thread_id: Option<String>,
        summary: String,
        detail: Option<String>,
    ) -> ApprovalDecision {
        let seq = self.next_id.fetch_add(1, Ordering::Relaxed);
        let ts_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let request_id = format!("apr_{ts_ms}_{seq}");

        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.pending.lock().expect("approval broker lock poisoned");
            guard.insert(request_id.clone(), tx);
        }

        if self
            .ws_out_tx
            .send(WsClientMessage::ApprovalRequested {
                request_id: request_id.clone(),
                channel_id,
                thread_id,
                summary,
                detail,
            })
            .is_err()
        {
            let mut guard = self.pending.lock().expect("approval broker lock poisoned");
            guard.remove(&request_id);
            return ApprovalDecision::Deny;
        }

        match rx.await {
            Ok(decision) => decision,
            Err(_) => {
                let mut guard = self.pending.lock().expect("approval broker lock poisoned");
                guard.remove(&request_id);
                ApprovalDecision::Deny
            }
        }
    }

    /// Delivers a human decision for a pending approval request.
    pub fn resolve(&self, request_id: &str, decision: ApprovalDecision) {
        let tx = {
            let mut guard = self.pending.lock().expect("approval broker lock poisoned");
            guard.remove(request_id)
        };
        if let Some(tx) = tx {
            let _ = tx.send(decision);
        }
    }

    /// Cancels all pending approval requests as denied (e.g. on WS disconnect or shutdown).
    pub fn cancel_all(&self) {
        let drained: Vec<oneshot::Sender<ApprovalDecision>> = {
            let mut guard = self.pending.lock().expect("approval broker lock poisoned");
            guard.drain().map(|(_, tx)| tx).collect()
        };
        for tx in drained {
            let _ = tx.send(ApprovalDecision::Deny);
        }
    }
}

/// Live activity update reported by a [`WatcherAdapter`] while a dispatch is running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityUpdate {
    pub state: ActivityState,
    pub pane_id: Option<String>,
    pub detail: Option<String>,
    pub progress: Option<ActivityProgress>,
}

impl ActivityUpdate {
    pub fn working() -> Self {
        Self {
            state: ActivityState::Working,
            pane_id: None,
            detail: None,
            progress: None,
        }
    }

    pub fn working_with_detail(detail: impl Into<String>) -> Self {
        Self {
            state: ActivityState::Working,
            pane_id: None,
            detail: Some(detail.into()),
            progress: None,
        }
    }

    pub fn working_with_progress(
        detail: Option<String>,
        progress: ActivityProgress,
    ) -> Self {
        Self {
            state: ActivityState::Working,
            pane_id: None,
            detail,
            progress: (!progress.is_empty()).then_some(progress),
        }
    }

    pub fn blocked(pane_id: Option<String>, detail: Option<String>) -> Self {
        Self {
            state: ActivityState::Blocked,
            pane_id,
            detail,
            progress: None,
        }
    }
}

/// Context passed to a [`WatcherAdapter`] for a single unread item.
pub struct DispatchContext<'a> {
    pub client: &'a RelayPodClient,
    pub target: &'a ResolvedTarget,
    pub identity_id: &'a str,
    pub handle: &'a str,
    pub item: &'a UnreadItem,
    pub thread_id: &'a str,
    pub sessions: &'a SessionStore,
    pub on_activity: &'a (dyn Fn(ActivityUpdate) + Send + Sync),
    pub approvals: Option<&'a ApprovalBroker>,
}

/// Result of dispatching one unread item through an adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchOutcome {
    /// Whether the dispatch itself succeeded without error.
    pub succeeded: bool,
    /// Whether `auto_ack` is safe to run (false e.g. if an interactive agent is `blocked`).
    pub allow_auto_ack: bool,
    /// Optional human-readable error or status detail (surfaced in UI watcher logs).
    pub detail: Option<String>,
}

impl DispatchOutcome {
    pub fn ok() -> Self {
        Self {
            succeeded: true,
            allow_auto_ack: true,
            detail: None,
        }
    }

    pub fn blocked() -> Self {
        Self {
            succeeded: true,
            allow_auto_ack: false,
            detail: None,
        }
    }

    pub fn failed_with(detail: impl Into<String>) -> Self {
        Self {
            succeeded: false,
            allow_auto_ack: false,
            detail: Some(detail.into()),
        }
    }
}

/// Pluggable execution backend for `relaypod watch`.
///
/// Current implementations:
/// - `ExecAdapter`: runs headless `codex` / `claude -p` / `agy` or custom shell `exec:` commands.
///
/// Future backends (e.g. `tmux`, remote runners) implement this same trait.
pub trait WatcherAdapter: Send + Sync {
    fn name(&self) -> &'static str;

    /// Returns `true` if this adapter streams structured live progress updates
    /// (e.g. tool calls and partial text) while working on `target`.
    ///
    /// Adapters that return `false` (such as one-shot `-p` commands)
    /// only report coarse working/blocked states.
    fn progress_aware(&self, _target: &ResolvedTarget) -> bool {
        false
    }

    fn dispatch<'a>(
        &'a self,
        ctx: DispatchContext<'a>,
    ) -> Pin<Box<dyn Future<Output = DispatchOutcome> + Send + 'a>>;
}

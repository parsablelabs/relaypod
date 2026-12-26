use axum::{
    extract::{
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
        DefaultBodyLimit, FromRequestParts, Path, Query, State,
    },
    http::{header, request::Parts, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use relaypod_core::{
    auth::normalize_handle, ActivityProgress, ActivityState, ActivityToolStep, ApprovalDecision,
    ApprovalRequest, CoreError, CreateChannelRequest, CreateIdentityRequest, Identity,
    IdentityKind, PostMessageRequest, ResolveApprovalRequest, SearchHit, SearchMessagesQuery,
    ServerInstructions, Store, TerminalSessionSummary, UpdateChannelRequest, WsClientMessage,
    WsEvent, DEFAULT_SEARCH_LIMIT,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc, Notify};
use tracing::{error, info, warn};

const PRESENCE_TTL: Duration = Duration::from_secs(30);
const MAX_HTTP_BODY_BYTES: usize = 256 * 1024;
// Must comfortably exceed the 128 KiB PTY ring buffer after base64 + JSON encoding (~175 KiB).
const MAX_WS_MESSAGE_BYTES: usize = 512 * 1024;
const MAX_ACTIVITY_PER_IDENTITY: usize = 16;
const MAX_ACTIVITY_ID_LEN: usize = 128;
const MAX_ACTIVITY_DETAIL_LEN: usize = 2048;
const MAX_PROGRESS_STEP_LEN: usize = 256;
const MAX_PROGRESS_THINKING_LEN: usize = 2400;
const MAX_PROGRESS_TEXT_LEN: usize = 4096;
const MAX_PROGRESS_TOOLS: usize = 12;
const MAX_PROGRESS_TOOL_TITLE_LEN: usize = 200;
const MAX_APPROVALS_PER_IDENTITY: usize = 8;
const MAX_APPROVAL_SUMMARY_LEN: usize = 256;
const MAX_APPROVAL_DETAIL_LEN: usize = 4096;

type ActivityKey = (String, String, Option<String>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActivityEntry {
    handle: String,
    state: ActivityState,
    pane_id: Option<String>,
    detail: Option<String>,
    progress: Option<ActivityProgress>,
}

struct PresenceEntry {
    connections: usize,
    last_ping: Instant,
}

pub struct AppState {
    pub store: Arc<Store>,
    pub events: broadcast::Sender<WsEvent>,
    /// Internal signal carrying an `identity_id` whose token was rotated, so active WS sessions disconnect.
    token_revoked: broadcast::Sender<String>,
    /// Lowercased human handles granted admin privileges via `server.yaml` (`admin_handles`).
    admin_handles: HashSet<String>,
    /// Optional path to shared team instructions/norms configured in `server.yaml` (`instructions_file`).
    instructions_file: Option<PathBuf>,
    presence: Mutex<HashMap<String, PresenceEntry>>,
    /// Active working/blocked indicators keyed by `(identity_id, channel_id, thread_id)`.
    activity: Mutex<HashMap<ActivityKey, ActivityEntry>>,
    /// Pending mid-turn agent approval requests keyed by `request_id`.
    approvals: Mutex<HashMap<String, ApprovalRequest>>,
    /// Per-identity active WS connection senders `(conn_id, tx)` for directed terminal events.
    direct_senders: Mutex<HashMap<String, Vec<(String, mpsc::UnboundedSender<WsEvent>)>>>,
    /// Per-connection sender lookup `conn_id -> tx`.
    conn_senders: Mutex<HashMap<String, mpsc::UnboundedSender<WsEvent>>>,
    /// Live terminal sessions hosted by connected agent runtimes, keyed by `terminal_id`.
    active_terminals: Mutex<HashMap<String, TerminalSessionSummary>>,
    /// Subscribed human connection IDs per `terminal_id`.
    terminal_subscribers: Mutex<HashMap<String, HashSet<String>>>,
    // Reference-count active (identity ID, unread ID) pairs across watcher sockets.
    active_dispatches: Mutex<HashMap<(String, String), usize>>,
    // Keep board events in the same order as their committed writes.
    board_writes: Mutex<()>,
}

impl AppState {
    pub fn new(store: Arc<Store>) -> Arc<Self> {
        Self::with_config(store, Vec::<String>::new(), None)
    }

    pub fn with_config<I, S>(
        store: Arc<Store>,
        admin_handles: I,
        instructions_file: Option<PathBuf>,
    ) -> Arc<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let (events, _) = broadcast::channel(512);
        let (token_revoked, _) = broadcast::channel(256);
        let admin_handles = admin_handles
            .into_iter()
            .map(|h| normalize_handle(&h.into()))
            .filter(|h| !h.is_empty())
            .collect();
        Arc::new(Self {
            store,
            events,
            token_revoked,
            admin_handles,
            instructions_file,
            presence: Mutex::new(HashMap::new()),
            activity: Mutex::new(HashMap::new()),
            approvals: Mutex::new(HashMap::new()),
            direct_senders: Mutex::new(HashMap::new()),
            conn_senders: Mutex::new(HashMap::new()),
            active_terminals: Mutex::new(HashMap::new()),
            terminal_subscribers: Mutex::new(HashMap::new()),
            active_dispatches: Mutex::new(HashMap::new()),
            board_writes: Mutex::new(()),
        })
    }

    pub fn can_access_agent_terminal(&self, agent: &Identity, requester: &Identity) -> bool {
        if requester.kind != IdentityKind::Human || agent.kind != IdentityKind::Agent {
            return false;
        }
        let remote_allowed = agent
            .agent_config
            .as_ref()
            .and_then(|c| c.allow_remote_terminal)
            .unwrap_or(false);
        remote_allowed || agent.owner_id.as_deref() == Some(requester.id.as_str())
    }

    fn register_ws_sender(
        &self,
        identity_id: &str,
        conn_id: &str,
        tx: mpsc::UnboundedSender<WsEvent>,
    ) {
        self.direct_senders
            .lock()
            .expect("direct_senders lock poisoned")
            .entry(identity_id.to_string())
            .or_default()
            .push((conn_id.to_string(), tx.clone()));
        self.conn_senders
            .lock()
            .expect("conn_senders lock poisoned")
            .insert(conn_id.to_string(), tx);
    }

    fn unregister_ws_sender(&self, identity_id: &str, conn_id: &str) {
        self.conn_senders
            .lock()
            .expect("conn_senders lock poisoned")
            .remove(conn_id);

        let agent_fully_disconnected = {
            let mut map = self
                .direct_senders
                .lock()
                .expect("direct_senders lock poisoned");
            if let Some(list) = map.get_mut(identity_id) {
                list.retain(|(cid, _)| cid != conn_id);
                if list.is_empty() {
                    map.remove(identity_id);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };

        {
            let mut subs = self
                .terminal_subscribers
                .lock()
                .expect("terminal_subscribers lock poisoned");
            subs.retain(|_, set| {
                set.remove(conn_id);
                !set.is_empty()
            });
        }

        if agent_fully_disconnected {
            let removed: Vec<TerminalSessionSummary> = {
                let mut terms = self
                    .active_terminals
                    .lock()
                    .expect("active_terminals lock poisoned");
                let ids: Vec<String> = terms
                    .iter()
                    .filter(|(_, s)| s.identity_id == identity_id)
                    .map(|(k, _)| k.clone())
                    .collect();
                ids.into_iter().filter_map(|id| terms.remove(&id)).collect()
            };
            if !removed.is_empty() {
                let mut subs = self
                    .terminal_subscribers
                    .lock()
                    .expect("terminal_subscribers lock poisoned");
                for session in removed {
                    subs.remove(&session.terminal_id);
                    let _ = self.events.send(WsEvent::TerminalStateChanged {
                        session,
                        active: false,
                    });
                }
            }
        }
    }

    fn send_direct_to_identity(&self, identity_id: &str, event: WsEvent) -> bool {
        let senders: Vec<mpsc::UnboundedSender<WsEvent>> = {
            let map = self
                .direct_senders
                .lock()
                .expect("direct_senders lock poisoned");
            map.get(identity_id)
                .map(|list| list.iter().map(|(_, tx)| tx.clone()).collect())
                .unwrap_or_default()
        };
        let mut sent = false;
        for tx in senders {
            if tx.send(event.clone()).is_ok() {
                sent = true;
            }
        }
        sent
    }

    fn send_direct_to_conn(&self, conn_id: &str, event: WsEvent) {
        let tx = self
            .conn_senders
            .lock()
            .expect("conn_senders lock poisoned")
            .get(conn_id)
            .cloned();
        if let Some(tx) = tx {
            let _ = tx.send(event);
        }
    }

    fn snapshot_terminal_sessions(&self) -> Vec<TerminalSessionSummary> {
        self.active_terminals
            .lock()
            .expect("active_terminals lock poisoned")
            .values()
            .cloned()
            .collect()
    }

    pub fn is_admin(&self, identity: &Identity) -> bool {
        identity.kind == IdentityKind::Human
            && self.admin_handles.contains(&identity.handle.to_lowercase())
    }

    fn hydrate_identity(&self, identity: &mut Identity) {
        identity.online = self.is_online(&identity.id);
        identity.busy = self.is_busy(&identity.id);
        identity.is_admin = self.is_admin(identity);
    }

    pub fn emit(&self, event: WsEvent) {
        let _ = self.events.send(event);
    }

    fn pending_unread_counts(&self) -> Result<HashMap<String, i64>, CoreError> {
        let dispatches = self
            .active_dispatches
            .lock()
            .expect("dispatch lock poisoned");
        let active = dispatches
            .keys()
            .map(|(identity, unread)| (identity.as_str(), unread.as_str()))
            .collect::<Vec<_>>();
        self.store.pending_unread_counts(&active)
    }

    fn pending_unread_event(&self) -> Option<WsEvent> {
        match self.pending_unread_counts() {
            Ok(counts) => Some(WsEvent::PendingUnreadCounts { counts }),
            Err(err) => {
                warn!("failed to load pending unread counts: {err}");
                None
            }
        }
    }

    // Call while holding board_writes so snapshots and live updates stay ordered.
    fn emit_pending_unread_counts(&self) {
        if let Some(event) = self.pending_unread_event() {
            self.emit(event);
        }
    }

    fn set_active_dispatch(
        &self,
        identity_id: &str,
        current: &mut Option<String>,
        unread_id: Option<String>,
    ) {
        if *current == unread_id {
            return;
        }
        let _write = self.board_writes.lock().expect("board write lock poisoned");
        {
            let mut dispatches = self
                .active_dispatches
                .lock()
                .expect("dispatch lock poisoned");
            if let Some(previous) = current.take() {
                let key = (identity_id.to_owned(), previous);
                if let Some(claims) = dispatches.get_mut(&key) {
                    *claims -= 1;
                    if *claims == 0 {
                        dispatches.remove(&key);
                    }
                }
            }
            if let Some(next) = &unread_id {
                *dispatches
                    .entry((identity_id.to_owned(), next.clone()))
                    .or_default() += 1;
            }
        }
        *current = unread_id;
        self.emit_pending_unread_counts();
    }

    pub fn is_online(&self, identity_id: &str) -> bool {
        let guard = self.presence.lock().expect("presence lock poisoned");
        guard
            .get(identity_id)
            .is_some_and(|e| e.connections > 0 && e.last_ping.elapsed() <= PRESENCE_TTL)
    }

    fn on_ws_connect(&self, identity_id: &str) {
        let became_online = {
            let mut guard = self.presence.lock().expect("presence lock poisoned");
            let now = Instant::now();
            let was_online = guard
                .get(identity_id)
                .is_some_and(|e| e.connections > 0 && e.last_ping.elapsed() <= PRESENCE_TTL);
            let entry = guard
                .entry(identity_id.to_string())
                .or_insert(PresenceEntry {
                    connections: 0,
                    last_ping: now,
                });
            entry.connections += 1;
            entry.last_ping = now;
            !was_online
        };

        if became_online {
            self.emit(WsEvent::PresenceChanged {
                identity_id: identity_id.to_string(),
                online: true,
            });
        }
    }

    fn on_ws_ping(&self, identity_id: &str) {
        let became_online = {
            let mut guard = self.presence.lock().expect("presence lock poisoned");
            let now = Instant::now();
            let was_online = guard
                .get(identity_id)
                .is_some_and(|e| e.connections > 0 && e.last_ping.elapsed() <= PRESENCE_TTL);
            let entry = guard
                .entry(identity_id.to_string())
                .or_insert(PresenceEntry {
                    connections: 1,
                    last_ping: now,
                });
            if entry.connections == 0 {
                entry.connections = 1;
            }
            entry.last_ping = now;
            !was_online
        };

        if became_online {
            self.emit(WsEvent::PresenceChanged {
                identity_id: identity_id.to_string(),
                online: true,
            });
        }
    }

    fn on_ws_disconnect(&self, identity_id: &str) {
        let became_offline = {
            let mut guard = self.presence.lock().expect("presence lock poisoned");
            if let Some(entry) = guard.get_mut(identity_id) {
                entry.connections = entry.connections.saturating_sub(1);
                if entry.connections == 0 {
                    guard.remove(identity_id);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };

        if became_offline {
            self.clear_activity_for_identity(identity_id);
            self.emit(WsEvent::PresenceChanged {
                identity_id: identity_id.to_string(),
                online: false,
            });
        }
    }

    fn sweep_stale_presence(&self) {
        let expired: Vec<String> = {
            let mut guard = self.presence.lock().expect("presence lock poisoned");
            let stale: Vec<String> = guard
                .iter()
                .filter(|(_, e)| e.last_ping.elapsed() > PRESENCE_TTL)
                .map(|(id, _)| id.clone())
                .collect();
            for id in &stale {
                guard.remove(id);
            }
            stale
        };

        for identity_id in expired {
            self.clear_activity_for_identity(&identity_id);
            self.emit(WsEvent::PresenceChanged {
                identity_id,
                online: false,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn set_activity(
        &self,
        identity_id: &str,
        handle: &str,
        channel_id: String,
        thread_id: Option<String>,
        active: bool,
        state: ActivityState,
        pane_id: Option<String>,
        detail: Option<String>,
        progress: Option<ActivityProgress>,
    ) {
        if channel_id.is_empty()
            || channel_id.len() > MAX_ACTIVITY_ID_LEN
            || thread_id
                .as_deref()
                .is_some_and(|t| t.is_empty() || t.len() > MAX_ACTIVITY_ID_LEN)
        {
            return;
        }
        let pane_id = pane_id
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty() && p.len() <= MAX_ACTIVITY_ID_LEN);
        let detail = detail.and_then(|d| {
            let trimmed = d.trim();
            if trimmed.is_empty() {
                return None;
            }
            Some(truncate_str(trimmed, MAX_ACTIVITY_DETAIL_LEN))
        });
        let progress = progress.and_then(sanitize_progress);

        let emitted = {
            let mut guard = self.activity.lock().expect("activity lock poisoned");
            let key = (
                identity_id.to_string(),
                channel_id.clone(),
                thread_id.clone(),
            );
            if active {
                if !guard.contains_key(&key) {
                    let count = guard.keys().filter(|(id, _, _)| id == identity_id).count();
                    if count >= MAX_ACTIVITY_PER_IDENTITY {
                        return;
                    }
                }
                let next = ActivityEntry {
                    handle: handle.to_string(),
                    state,
                    pane_id,
                    detail,
                    progress,
                };
                if guard.get(&key) == Some(&next) {
                    None
                } else {
                    let out = (
                        next.state,
                        next.pane_id.clone(),
                        next.detail.clone(),
                        next.progress.clone(),
                    );
                    guard.insert(key, next);
                    Some(out)
                }
            } else {
                guard
                    .remove(&key)
                    .map(|removed| (removed.state, None, None, None))
            }
        };

        if let Some((emitted_state, emitted_pane_id, emitted_detail, emitted_progress)) = emitted {
            self.emit(WsEvent::ActivityChanged {
                identity_id: identity_id.to_string(),
                handle: handle.to_string(),
                channel_id,
                thread_id,
                active,
                state: emitted_state,
                pane_id: emitted_pane_id,
                detail: emitted_detail,
                progress: emitted_progress,
            });
        }
    }

    fn clear_activity_for_identity(&self, identity_id: &str) {
        let removed: Vec<(String, Option<String>, ActivityEntry)> = {
            let mut guard = self.activity.lock().expect("activity lock poisoned");
            let keys: Vec<(String, String, Option<String>)> = guard
                .keys()
                .filter(|(id, _, _)| id == identity_id)
                .cloned()
                .collect();
            keys.into_iter()
                .filter_map(|k| guard.remove(&k).map(|entry| (k.1, k.2, entry)))
                .collect()
        };

        for (channel_id, thread_id, entry) in removed {
            self.emit(WsEvent::ActivityChanged {
                identity_id: identity_id.to_string(),
                handle: entry.handle,
                channel_id,
                thread_id,
                active: false,
                state: entry.state,
                pane_id: None,
                detail: None,
                progress: None,
            });
        }
        self.clear_approvals_for_identity(identity_id);
    }

    fn register_approval(&self, mut req: ApprovalRequest) {
        if req.request_id.is_empty()
            || req.request_id.len() > MAX_ACTIVITY_ID_LEN
            || req.channel_id.is_empty()
            || req.channel_id.len() > MAX_ACTIVITY_ID_LEN
            || req
                .thread_id
                .as_deref()
                .is_some_and(|t| t.is_empty() || t.len() > MAX_ACTIVITY_ID_LEN)
        {
            return;
        }
        req.summary = truncate_str(req.summary.trim(), MAX_APPROVAL_SUMMARY_LEN);
        if req.summary.is_empty() {
            req.summary = "Permission requested".to_string();
        }
        req.detail = req
            .detail
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| truncate_str(s, MAX_APPROVAL_DETAIL_LEN));

        let inserted = {
            let mut guard = self.approvals.lock().expect("approvals lock poisoned");
            if !guard.contains_key(&req.request_id) {
                let count = guard
                    .values()
                    .filter(|r| r.identity_id == req.identity_id)
                    .count();
                if count >= MAX_APPROVALS_PER_IDENTITY {
                    return;
                }
            }
            guard.insert(req.request_id.clone(), req.clone());
            true
        };
        if inserted {
            self.emit(WsEvent::ApprovalRequested(req));
        }
    }

    fn resolve_approval(
        &self,
        request_id: &str,
        decision: ApprovalDecision,
        resolved_by: &str,
    ) -> bool {
        let removed = {
            let mut guard = self.approvals.lock().expect("approvals lock poisoned");
            guard.remove(request_id)
        };
        if let Some(req) = removed {
            self.emit(WsEvent::ApprovalResolved {
                request_id: req.request_id,
                identity_id: req.identity_id,
                decision,
                resolved_by: resolved_by.to_string(),
            });
            true
        } else {
            false
        }
    }

    fn clear_approvals_for_identity(&self, identity_id: &str) {
        let removed: Vec<ApprovalRequest> = {
            let mut guard = self.approvals.lock().expect("approvals lock poisoned");
            let keys: Vec<String> = guard
                .iter()
                .filter(|(_, req)| req.identity_id == identity_id)
                .map(|(k, _)| k.clone())
                .collect();
            keys.into_iter().filter_map(|k| guard.remove(&k)).collect()
        };
        for req in removed {
            self.emit(WsEvent::ApprovalResolved {
                request_id: req.request_id,
                identity_id: req.identity_id,
                decision: ApprovalDecision::Deny,
                resolved_by: "system".to_string(),
            });
        }
    }

    fn is_busy(&self, identity_id: &str) -> bool {
        let guard = self.activity.lock().expect("activity lock poisoned");
        guard.keys().any(|(id, _, _)| id == identity_id)
    }

    fn rename_activity_handle(&self, identity_id: &str, new_handle: &str) {
        let mut guard = self.activity.lock().expect("activity lock poisoned");
        for ((id, _, _), entry) in guard.iter_mut() {
            if id == identity_id {
                entry.handle = new_handle.to_string();
            }
        }
        let mut approvals = self.approvals.lock().expect("approvals lock poisoned");
        for req in approvals.values_mut() {
            if req.identity_id == identity_id {
                req.handle = new_handle.to_string();
            }
        }
    }

    fn snapshot_active_events(&self) -> Vec<WsEvent> {
        let mut events: Vec<WsEvent> = {
            let guard = self.activity.lock().expect("activity lock poisoned");
            guard
                .iter()
                .map(
                    |((identity_id, channel_id, thread_id), entry)| WsEvent::ActivityChanged {
                        identity_id: identity_id.clone(),
                        handle: entry.handle.clone(),
                        channel_id: channel_id.clone(),
                        thread_id: thread_id.clone(),
                        active: true,
                        state: entry.state,
                        pane_id: entry.pane_id.clone(),
                        detail: entry.detail.clone(),
                        progress: entry.progress.clone(),
                    },
                )
                .collect()
        };
        let approvals = self.approvals.lock().expect("approvals lock poisoned");
        for req in approvals.values() {
            events.push(WsEvent::ApprovalRequested(req.clone()));
        }
        events
    }
}

fn truncate_tail(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        s.to_string()
    } else {
        let mut start = s.len() - max_bytes;
        while !s.is_char_boundary(start) {
            start += 1;
        }
        s[start..].to_string()
    }
}

fn sanitize_progress(progress: ActivityProgress) -> Option<ActivityProgress> {
    let step = progress
        .step
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| truncate_str(&s, MAX_PROGRESS_STEP_LEN));
    let thinking = progress
        .thinking
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| truncate_tail(&s, MAX_PROGRESS_THINKING_LEN));
    let text = progress
        .text
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| truncate_tail(&s, MAX_PROGRESS_TEXT_LEN));
    let mut tools: Vec<ActivityToolStep> = progress
        .tools
        .into_iter()
        .filter_map(|t| {
            let title = t.title.trim();
            if title.is_empty() {
                None
            } else {
                Some(ActivityToolStep {
                    title: truncate_str(title, MAX_PROGRESS_TOOL_TITLE_LEN),
                    status: t.status,
                })
            }
        })
        .collect();
    if tools.len() > MAX_PROGRESS_TOOLS {
        let excess = tools.len() - MAX_PROGRESS_TOOLS;
        tools.drain(..excess);
    }
    let out = ActivityProgress {
        step,
        thinking,
        text,
        tools,
    };
    (!out.is_empty()).then_some(out)
}

fn truncate_str(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        s.to_string()
    } else {
        let mut end = max_bytes;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s[..end].to_string()
    }
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::NotFound(m) => Self::new(StatusCode::NOT_FOUND, m),
            CoreError::InvalidInput(m) => Self::new(StatusCode::BAD_REQUEST, m),
            CoreError::Conflict(m) => Self::new(StatusCode::CONFLICT, m),
            CoreError::Db(e) => {
                error!("database error: {e}");
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}

struct AuthIdentity(Identity);

impl FromRequestParts<Arc<AppState>> for AuthIdentity {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let token = extract_bearer_token(parts).ok_or_else(|| {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "missing Authorization: Bearer <token>",
            )
        })?;

        let identity = state
            .store
            .authenticate(&token)
            .map_err(ApiError::from)?
            .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "invalid token"))?;

        Ok(AuthIdentity(identity))
    }
}

fn require_human(identity: &Identity) -> Result<(), ApiError> {
    if identity.kind != IdentityKind::Human {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "human identity required",
        ));
    }
    Ok(())
}

fn extract_bearer_token(parts: &Parts) -> Option<String> {
    if let Some(val) = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(token) = val.strip_prefix("Bearer ") {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    None
}

async fn cors_middleware(
    req: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> Response {
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    if req.method() == axum::http::Method::OPTIONS {
        let mut resp = StatusCode::NO_CONTENT.into_response();
        apply_cors_headers(resp.headers_mut(), origin.as_deref());
        return resp;
    }

    let mut resp = next.run(req).await;
    apply_cors_headers(resp.headers_mut(), origin.as_deref());
    resp
}

fn apply_cors_headers(headers: &mut axum::http::HeaderMap, origin: Option<&str>) {
    let allow_origin = origin
        .and_then(|o| axum::http::HeaderValue::from_str(o).ok())
        .unwrap_or_else(|| axum::http::HeaderValue::from_static("*"));
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, allow_origin);
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        axum::http::HeaderValue::from_static("GET, POST, PATCH, DELETE, OPTIONS"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        axum::http::HeaderValue::from_static("Authorization, Content-Type"),
    );
}

#[cfg(feature = "embedded-ui")]
#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist"]
struct EmbeddedUiAssets;

#[cfg(feature = "embedded-ui")]
async fn serve_embedded_ui(uri: axum::http::Uri) -> Response {
    let raw_path = uri.path().trim_start_matches('/');
    let path = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    let asset = EmbeddedUiAssets::get(path).or_else(|| EmbeddedUiAssets::get("index.html"));
    match asset {
        Some(file) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                [(header::CONTENT_TYPE, mime.as_ref().to_string())],
                file.data,
            )
                .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

pub fn build_router(state: Arc<AppState>) -> Router {
    let router = Router::new()
        .route("/health", get(health))
        .route("/api/me", get(get_me))
        .route("/api/instructions", get(get_instructions))
        .route(
            "/api/identities",
            get(list_identities).post(create_identity),
        )
        .route(
            "/api/identities/{id}",
            patch(update_identity).delete(delete_identity),
        )
        .route(
            "/api/identities/{id}/token",
            post(regenerate_identity_token),
        )
        .route("/api/channels", get(list_channels).post(create_channel))
        .route(
            "/api/channels/{id}",
            patch(update_channel).delete(delete_channel),
        )
        .route(
            "/api/channels/{id}/messages",
            get(list_channel_messages).post(post_message),
        )
        .route("/api/messages/{id}", delete(delete_message))
        .route("/api/messages/{id}/thread", get(get_thread))
        .route("/api/messages/{id}/unack", post(unack_message))
        .route("/api/search", get(search_messages))
        .route("/api/unread", get(list_unread))
        .route("/api/unread/{id}/ack", post(ack_unread))
        .route("/api/approvals/{id}/resolve", post(resolve_approval))
        .route("/api/ws", get(ws_handler));

    #[cfg(feature = "embedded-ui")]
    let router = router.fallback(serve_embedded_ui);

    router
        .layer(DefaultBodyLimit::max(MAX_HTTP_BODY_BYTES))
        .layer(axum::middleware::from_fn(cors_middleware))
        .with_state(state)
}

pub struct EmbeddedServerHandle {
    pub addr: SocketAddr,
    pub url: String,
    shutdown_tx: Option<tokio::sync::oneshot::Sender<()>>,
    sweeper_task: tokio::task::JoinHandle<()>,
    server_task: Option<tokio::task::JoinHandle<anyhow::Result<()>>>,
}

impl EmbeddedServerHandle {
    /// Gracefully stops the embedded server and its presence sweeper.
    pub async fn shutdown(mut self) {
        self.signal_shutdown();
        if let Some(task) = self.server_task.take() {
            let _ = task.await;
        }
    }

    /// Awaits the server task until exit.
    pub async fn wait(mut self) -> anyhow::Result<()> {
        let res = match self.server_task.take() {
            Some(task) => task.await?,
            None => Ok(()),
        };
        self.signal_shutdown();
        res
    }

    /// Signals shutdown without awaiting completion (useful in Drop/sync paths).
    pub fn signal_shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        self.sweeper_task.abort();
    }
}

impl Drop for EmbeddedServerHandle {
    fn drop(&mut self) {
        self.signal_shutdown();
    }
}

/// Starts an embedded `relaypod-server` bound to `addr` (supports ephemeral port `0` on `127.0.0.1`).
pub async fn serve_embedded(
    addr: SocketAddr,
    store: Arc<Store>,
    admin_handles: Vec<String>,
    instructions_file: Option<PathBuf>,
) -> anyhow::Result<EmbeddedServerHandle> {
    if !addr.ip().is_loopback() {
        warn!(
            "RelayPod is binding to non-loopback address {addr} over plaintext HTTP/WS; terminate TLS with a reverse proxy"
        );
    }
    let state = AppState::with_config(store, admin_handles, instructions_file);
    let sweeper_state = Arc::clone(&state);
    let sweeper_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(10));
        loop {
            interval.tick().await;
            sweeper_state.sweep_stale_presence();
        }
    });

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;
    let url = format!("http://{local_addr}");
    info!("Embedded RelayPod server listening on {url}");

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let server_task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await?;
        Ok(())
    });

    Ok(EmbeddedServerHandle {
        addr: local_addr,
        url,
        shutdown_tx: Some(shutdown_tx),
        sweeper_task,
        server_task: Some(server_task),
    })
}

pub async fn serve(
    addr: SocketAddr,
    store: Arc<Store>,
    admin_handles: Vec<String>,
    instructions_file: Option<PathBuf>,
) -> anyhow::Result<()> {
    serve_embedded(addr, store, admin_handles, instructions_file)
        .await?
        .wait()
        .await
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok", "service": "relaypod" }))
}

async fn get_me(
    State(state): State<Arc<AppState>>,
    AuthIdentity(mut identity): AuthIdentity,
) -> Json<Identity> {
    state.hydrate_identity(&mut identity);
    Json(identity)
}

async fn get_instructions(
    State(state): State<Arc<AppState>>,
    AuthIdentity(_): AuthIdentity,
) -> Json<ServerInstructions> {
    let instructions = match state.instructions_file.as_ref() {
        Some(path) => match tokio::fs::read_to_string(path).await {
            Ok(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            }
            Err(err) => {
                warn!(
                    path = %path.display(),
                    error = %err,
                    "Failed to read server instructions_file"
                );
                None
            }
        },
        None => None,
    };
    Json(ServerInstructions { instructions })
}

async fn list_identities(
    State(state): State<Arc<AppState>>,
    AuthIdentity(_): AuthIdentity,
) -> Result<Json<Vec<Identity>>, ApiError> {
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    let mut items = state.store.list_identities()?;
    let counts = state.pending_unread_counts()?;
    for item in &mut items {
        state.hydrate_identity(item);
        item.pending_unread_count = counts.get(&item.id).copied();
    }
    Ok(Json(items))
}

async fn create_identity(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Json(mut req): Json<CreateIdentityRequest>,
) -> Result<(StatusCode, Json<relaypod_core::CreatedIdentity>), ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    if req.kind == IdentityKind::Human {
        if !state.is_admin(&caller) {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "only admin humans can add human identities",
            ));
        }
        req.owner_id = None;
        req.agent_config = None;
    } else {
        req.owner_id = Some(caller.id);
        let cfg = req
            .agent_config
            .get_or_insert_with(relaypod_core::AgentConfig::default);
        if cfg.args.is_none() {
            if let Some(ref harness) = cfg.harness {
                if let Some(default_args) =
                    relaypod_core::AgentConfig::default_args_for_harness(harness)
                {
                    cfg.args = Some(default_args.to_string());
                }
            }
        }
    }
    let mut created = state.store.create_identity(req)?;
    state.hydrate_identity(&mut created.identity);
    state.emit(WsEvent::IdentityCreated(created.identity.clone()));
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update_identity(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Path(identity_id): Path<String>,
    Json(request): Json<relaypod_core::UpdateIdentityRequest>,
) -> Result<Json<Identity>, ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");

    let target = state.store.get_identity(&identity_id)?.ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            format!("identity '{identity_id}' not found"),
        )
    })?;

    if target.kind != IdentityKind::Agent {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "only agent identities can be updated",
        ));
    }
    if target.owner_id.as_deref() != Some(caller.id.as_str()) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "only the human who registered this agent can update it",
        ));
    }

    let mut updated = state.store.update_identity(&target.id, request)?;
    state.rename_activity_handle(&updated.id, &updated.handle);
    state.hydrate_identity(&mut updated);
    state.emit(WsEvent::IdentityUpdated(updated.clone()));
    Ok(Json(updated))
}

async fn delete_identity(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Path(identity_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");

    let target = state.store.get_identity(&identity_id)?.ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            format!("identity '{identity_id}' not found"),
        )
    })?;

    match target.kind {
        IdentityKind::Human => {
            if !state.is_admin(&caller) {
                return Err(ApiError::new(
                    StatusCode::FORBIDDEN,
                    "only admin humans can remove human identities",
                ));
            }
            if target.id == caller.id {
                return Err(ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "cannot delete your own identity",
                ));
            }
        }
        IdentityKind::Agent => {
            if target.owner_id.as_deref() != Some(caller.id.as_str()) {
                return Err(ApiError::new(
                    StatusCode::FORBIDDEN,
                    "only the human who registered this agent can delete it",
                ));
            }
        }
    }

    let deleted = state.store.delete_identity(&target.id)?;
    state.clear_activity_for_identity(&deleted.identity_id);
    {
        let mut guard = state.presence.lock().expect("presence lock poisoned");
        guard.remove(&deleted.identity_id);
    }
    state.emit(WsEvent::IdentityDeleted {
        identity_id: deleted.identity_id,
    });
    Ok(StatusCode::NO_CONTENT)
}

async fn regenerate_identity_token(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Path(identity_id): Path<String>,
) -> Result<Json<relaypod_core::CreatedIdentity>, ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");

    let target = state.store.get_identity(&identity_id)?.ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            format!("identity '{identity_id}' not found"),
        )
    })?;

    match target.kind {
        IdentityKind::Human => {
            if !state.is_admin(&caller) {
                return Err(ApiError::new(
                    StatusCode::FORBIDDEN,
                    "only admin humans can regenerate tokens for human identities",
                ));
            }
        }
        IdentityKind::Agent => {
            if !state.is_admin(&caller) && target.owner_id.as_deref() != Some(caller.id.as_str()) {
                return Err(ApiError::new(
                    StatusCode::FORBIDDEN,
                    "only the human who registered this agent or an admin can regenerate its token",
                ));
            }
        }
    }

    let mut regenerated = state.store.regenerate_identity_token(&target.id)?;
    state.hydrate_identity(&mut regenerated.identity);
    let _ = state.token_revoked.send(target.id);
    Ok(Json(regenerated))
}

#[derive(Debug, Deserialize)]
struct ChannelListQuery {
    #[serde(default)]
    include_archived: bool,
}

async fn list_channels(
    State(state): State<Arc<AppState>>,
    AuthIdentity(_): AuthIdentity,
    Query(query): Query<ChannelListQuery>,
) -> Result<Json<Vec<relaypod_core::Channel>>, ApiError> {
    Ok(Json(state.store.list_channels(query.include_archived)?))
}

async fn create_channel(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Json(req): Json<CreateChannelRequest>,
) -> Result<(StatusCode, Json<relaypod_core::Channel>), ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    let channel = state.store.create_channel(req, Some(caller.id))?;
    state.emit(WsEvent::ChannelCreated(channel.clone()));
    Ok((StatusCode::CREATED, Json(channel)))
}

async fn update_channel(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Path(channel_id): Path<String>,
    Json(request): Json<UpdateChannelRequest>,
) -> Result<Json<relaypod_core::Channel>, ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    let channel = state.store.update_channel(&channel_id, request)?;
    state.emit(WsEvent::ChannelUpdated(channel.clone()));
    Ok(Json(channel))
}

async fn delete_channel(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Path(channel_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    let channel = state.store.get_channel(&channel_id)?.ok_or_else(|| {
        ApiError::new(
            StatusCode::NOT_FOUND,
            format!("channel '{channel_id}' not found"),
        )
    })?;
    if !state.is_admin(&caller) && channel.created_by.as_deref() != Some(caller.id.as_str()) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "only the human who created this channel or an admin can delete it",
        ));
    }
    let deleted = state.store.delete_channel(&channel.id)?;
    let queue_changed = !deleted.unread_removed.is_empty();
    state.emit(WsEvent::ChannelDeleted {
        channel_id: deleted.channel_id,
        unread_removed: deleted.unread_removed,
    });
    if queue_changed {
        state.emit_pending_unread_counts();
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
struct MessagesQuery {
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    50
}

async fn list_channel_messages(
    State(state): State<Arc<AppState>>,
    AuthIdentity(_): AuthIdentity,
    Path(channel_id): Path<String>,
    Query(query): Query<MessagesQuery>,
) -> Result<Json<Vec<relaypod_core::Message>>, ApiError> {
    let msgs = state
        .store
        .list_channel_messages(&channel_id, query.limit)?;
    Ok(Json(msgs))
}

async fn post_message(
    State(state): State<Arc<AppState>>,
    AuthIdentity(author): AuthIdentity,
    Path(channel_id): Path<String>,
    Json(req): Json<PostMessageRequest>,
) -> Result<(StatusCode, Json<relaypod_core::Message>), ApiError> {
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    let res = state.store.post_message_with_ack(
        &channel_id,
        &author,
        &req.body,
        req.parent_id,
        req.ack_unread_id.as_deref(),
    )?;

    state.set_activity(
        &author.id,
        &author.handle,
        res.message.channel_id.clone(),
        res.message.parent_id.clone(),
        false,
        ActivityState::Working,
        None,
        None,
        None,
    );
    state.emit(WsEvent::MessageCreated(res.message.clone()));
    let queue_changed = !res.created_unread.is_empty() || !res.acked_unread_ids.is_empty();
    for unread in res.created_unread {
        state.emit(WsEvent::UnreadCreated(unread));
    }
    for unread_id in res.acked_unread_ids {
        state.emit(WsEvent::UnreadAcked {
            unread_id,
            identity_id: author.id.clone(),
        });
    }

    if queue_changed {
        state.emit_pending_unread_counts();
    }
    Ok((StatusCode::CREATED, Json(res.message)))
}

#[derive(Deserialize)]
struct DeleteMessageQuery {
    expected_reply_count: Option<u64>,
}

async fn delete_message(
    State(state): State<Arc<AppState>>,
    AuthIdentity(caller): AuthIdentity,
    Path(message_id): Path<String>,
    Query(query): Query<DeleteMessageQuery>,
) -> Result<StatusCode, ApiError> {
    require_human(&caller)?;
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    let info = state
        .store
        .get_message_delete_info(&message_id)?
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::NOT_FOUND,
                format!("message '{message_id}' not found"),
            )
        })?;
    if info.parent_id.is_some() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "cannot delete an individual thread reply; delete the top-level message instead",
        ));
    }
    let allowed = state.is_admin(&caller)
        || info.author_id == caller.id
        || (info.author_kind == IdentityKind::Agent
            && info.author_owner_id.as_deref() == Some(caller.id.as_str()));
    if !allowed {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "only an admin, the message author, or the owner of the authoring agent can delete this message",
        ));
    }
    let deleted = state
        .store
        .delete_message_with_reply_count(&message_id, query.expected_reply_count)?;
    let queue_changed = !deleted.affected_unread.is_empty();
    for (unread_id, identity_id) in deleted.affected_unread {
        state.emit(WsEvent::UnreadAcked {
            unread_id,
            identity_id,
        });
    }
    state.emit(WsEvent::MessageDeleted {
        message_id: deleted.message_id,
        channel_id: deleted.channel_id,
        parent_id: deleted.parent_id,
    });
    if queue_changed {
        state.emit_pending_unread_counts();
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn get_thread(
    State(state): State<Arc<AppState>>,
    AuthIdentity(_): AuthIdentity,
    Path(message_id): Path<String>,
) -> Result<Json<relaypod_core::ThreadView>, ApiError> {
    let thread = state.store.get_thread(&message_id)?;
    Ok(Json(thread))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    channel: Option<String>,
    author: Option<String>,
    #[serde(default = "default_search_include_archived")]
    include_archived: bool,
    #[serde(default = "default_search_limit")]
    limit: usize,
}

fn default_search_include_archived() -> bool {
    true
}

fn default_search_limit() -> usize {
    DEFAULT_SEARCH_LIMIT
}

async fn search_messages(
    State(state): State<Arc<AppState>>,
    AuthIdentity(_): AuthIdentity,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<SearchHit>>, ApiError> {
    let hits = state.store.search_messages(SearchMessagesQuery {
        query: query.q,
        channel: query.channel,
        author: query.author,
        include_archived: query.include_archived,
        limit: query.limit,
    })?;
    Ok(Json(hits))
}

#[derive(Deserialize)]
struct UnreadQuery {
    unread_id: Option<String>,
}

async fn list_unread(
    State(state): State<Arc<AppState>>,
    AuthIdentity(identity): AuthIdentity,
    Query(query): Query<UnreadQuery>,
) -> Result<Json<Vec<relaypod_core::UnreadItem>>, ApiError> {
    let items = state
        .store
        .list_unread_matching(&identity.id, query.unread_id.as_deref())?;
    Ok(Json(items))
}

async fn ack_unread(
    State(state): State<Arc<AppState>>,
    AuthIdentity(identity): AuthIdentity,
    Path(unread_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    state.store.ack_unread(&identity.id, &unread_id)?;
    state.emit(WsEvent::UnreadAcked {
        unread_id,
        identity_id: identity.id,
    });
    state.emit_pending_unread_counts();
    Ok(StatusCode::NO_CONTENT)
}

async fn unack_message(
    State(state): State<Arc<AppState>>,
    AuthIdentity(identity): AuthIdentity,
    Path(message_id): Path<String>,
) -> Result<Json<relaypod_core::UnreadItem>, ApiError> {
    let _write = state
        .board_writes
        .lock()
        .expect("board write lock poisoned");
    let (item, changed) = state.store.unack_message(&identity.id, &message_id)?;
    if changed {
        state.emit(WsEvent::UnreadCreated(item.clone()));
        state.emit_pending_unread_counts();
    }
    Ok(Json(item))
}

async fn resolve_approval(
    State(state): State<Arc<AppState>>,
    AuthIdentity(identity): AuthIdentity,
    Path(request_id): Path<String>,
    Json(req): Json<ResolveApprovalRequest>,
) -> Result<StatusCode, ApiError> {
    require_human(&identity)?;
    if state.resolve_approval(&request_id, req.decision, &identity.handle) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            format!("pending approval not found: {request_id}"),
        ))
    }
}

#[derive(Debug, Deserialize)]
struct WsAuthQuery {
    token: Option<String>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(query): Query<WsAuthQuery>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            query
                .token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
        })
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "missing Authorization: Bearer <token> or ?token=<token>",
            )
        })?;

    let identity = state
        .store
        .authenticate(&bearer)
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "invalid token"))?;

    Ok(ws
        .max_message_size(MAX_WS_MESSAGE_BYTES)
        .max_frame_size(MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_ws(socket, state, identity)))
}

async fn handle_ws(socket: WebSocket, state: Arc<AppState>, identity: Identity) {
    let (mut sender, mut receiver) = socket.split();
    let (mut rx, queue_snapshot) = {
        let _write = state
            .board_writes
            .lock()
            .expect("board write lock poisoned");
        (state.events.subscribe(), state.pending_unread_event())
    };
    let mut token_revoked_rx = state.token_revoked.subscribe();
    let conn_id = ulid::Ulid::new().to_string();
    let (direct_tx, mut direct_rx) = mpsc::unbounded_channel::<WsEvent>();

    state.on_ws_connect(&identity.id);
    state.register_ws_sender(&identity.id, &conn_id, direct_tx);
    info!("ws connected: @{}", identity.handle);

    let initial_activity = state.snapshot_active_events();
    let initial_terminals = state.snapshot_terminal_sessions();
    let my_id = identity.id.clone();
    let my_kind = identity.kind;
    let revoked = Arc::new(Notify::new());
    let revoked_tx = Arc::clone(&revoked);
    let mut send_task = tokio::spawn(async move {
        for event in queue_snapshot.into_iter().chain(initial_activity) {
            if let Ok(text) = serde_json::to_string(&event) {
                if sender.send(WsMessage::Text(text.into())).await.is_err() {
                    return;
                }
            }
        }
        if !initial_terminals.is_empty() {
            if let Ok(text) =
                serde_json::to_string(&WsEvent::TerminalSessionsSnapshot(initial_terminals))
            {
                if sender.send(WsMessage::Text(text.into())).await.is_err() {
                    return;
                }
            }
        }
        loop {
            let event = tokio::select! {
                direct = direct_rx.recv() => {
                    match direct {
                        Some(ev) => ev,
                        None => break,
                    }
                }
                broadcast_ev = rx.recv() => {
                    match broadcast_ev {
                        Ok(ev) => ev,
                        Err(broadcast::error::RecvError::Lagged(skipped)) => {
                            warn!("ws client {my_id} lagged by {skipped} events");
                            // Reconnect for a fresh queue snapshot after missed events.
                            return;
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            };

            if let WsEvent::IdentityDeleted { ref identity_id } = event {
                if identity_id == &my_id {
                    revoked_tx.notify_one();
                    break;
                }
            }

            // Agents only receive their own unread queue and approval resolution events;
            // humans see board-wide badges and pending approvals.
            if my_kind == IdentityKind::Agent {
                match &event {
                    WsEvent::UnreadCreated(item) if item.identity_id != my_id => continue,
                    WsEvent::UnreadAcked { identity_id, .. } if identity_id != &my_id => continue,
                    WsEvent::ApprovalRequested(_) => continue,
                    WsEvent::ApprovalResolved { identity_id, .. } if identity_id != &my_id => {
                        continue
                    }
                    _ => {}
                }
            }

            match serde_json::to_string(&event) {
                Ok(text) => {
                    if sender.send(WsMessage::Text(text.into())).await.is_err() {
                        break;
                    }
                }
                Err(e) => warn!("failed to serialize ws event: {e}"),
            }
        }
    });

    let mut active_dispatch = None;
    let mut last_frame = tokio::time::Instant::now();
    loop {
        tokio::select! {
            _ = &mut send_task => break,
            _ = tokio::time::sleep_until(last_frame + PRESENCE_TTL),
                if active_dispatch.is_some() => break,
            _ = revoked.notified() => break,
            revoked_id = token_revoked_rx.recv() => {
                match revoked_id {
                    Ok(id) if id == identity.id => break,
                    Err(broadcast::error::RecvError::Closed) => break,
                    _ => {}
                }
            }
            next = receiver.next() => {
                let Some(Ok(msg)) = next else { break; };
                last_frame = tokio::time::Instant::now();
                match msg {
                    WsMessage::Text(text) => {
                        if let Ok(client_msg) = serde_json::from_str::<WsClientMessage>(&text) {
                            match client_msg {
                                WsClientMessage::Ping => state.on_ws_ping(&identity.id),
                                WsClientMessage::DispatchActive { unread_id } => {
                                    if identity.kind == IdentityKind::Agent
                                        && unread_id.as_ref().is_none_or(|id| {
                                            !id.is_empty() && id.len() <= MAX_ACTIVITY_ID_LEN
                                        })
                                    {
                                        state.set_active_dispatch(
                                            &identity.id,
                                            &mut active_dispatch,
                                            unread_id,
                                        );
                                    }
                                }
                                WsClientMessage::Activity {
                                    channel_id,
                                    thread_id,
                                    active,
                                    state: activity_state,
                                    pane_id,
                                    detail,
                                    progress,
                                } => {
                                    state.on_ws_ping(&identity.id);
                                    let current_handle = state
                                        .store
                                        .get_identity(&identity.id)
                                        .ok()
                                        .flatten()
                                        .map(|i| i.handle)
                                        .unwrap_or_else(|| identity.handle.clone());
                                    state.set_activity(
                                        &identity.id,
                                        &current_handle,
                                        channel_id,
                                        thread_id,
                                        active,
                                        activity_state,
                                        pane_id,
                                        detail,
                                        progress,
                                    );
                                }
                                WsClientMessage::ApprovalRequested {
                                    request_id,
                                    channel_id,
                                    thread_id,
                                    summary,
                                    detail,
                                } => {
                                    state.on_ws_ping(&identity.id);
                                    let current_handle = state
                                        .store
                                        .get_identity(&identity.id)
                                        .ok()
                                        .flatten()
                                        .map(|i| i.handle)
                                        .unwrap_or_else(|| identity.handle.clone());
                                    state.register_approval(ApprovalRequest {
                                        request_id,
                                        identity_id: identity.id.clone(),
                                        handle: current_handle,
                                        channel_id,
                                        thread_id,
                                        summary,
                                        detail,
                                    });
                                }
                                WsClientMessage::TerminalOpen {
                                    terminal_id,
                                    identity_id: target_agent_id,
                                    channel_id,
                                    thread_id,
                                    cols,
                                    rows,
                                } => {
                                    state.on_ws_ping(&identity.id);
                                    match state.store.get_identity(&target_agent_id).ok().flatten() {
                                        Some(agent) if state.can_access_agent_terminal(&agent, &identity) => {
                                            state
                                                .terminal_subscribers
                                                .lock()
                                                .expect("terminal_subscribers lock poisoned")
                                                .entry(terminal_id.clone())
                                                .or_default()
                                                .insert(conn_id.clone());
                                            let forwarded = state.send_direct_to_identity(
                                                &target_agent_id,
                                                WsEvent::TerminalOpenRequested {
                                                    terminal_id: terminal_id.clone(),
                                                    channel_id,
                                                    thread_id,
                                                    subscriber_id: conn_id.clone(),
                                                    cols,
                                                    rows,
                                                },
                                            );
                                            if !forwarded {
                                                state.send_direct_to_conn(
                                                    &conn_id,
                                                    WsEvent::TerminalError {
                                                        terminal_id,
                                                        message: format!(
                                                            "Agent @{} runtime is offline",
                                                            agent.handle
                                                        ),
                                                    },
                                                );
                                            }
                                        }
                                        Some(agent) => {
                                            state.send_direct_to_conn(
                                                &conn_id,
                                                WsEvent::TerminalError {
                                                    terminal_id,
                                                    message: format!(
                                                        "Remote terminal mode is disabled for @{}",
                                                        agent.handle
                                                    ),
                                                },
                                            );
                                        }
                                        None => {
                                            state.send_direct_to_conn(
                                                &conn_id,
                                                WsEvent::TerminalError {
                                                    terminal_id,
                                                    message: "Target agent not found".to_string(),
                                                },
                                            );
                                        }
                                    }
                                }
                                WsClientMessage::TerminalAttach { terminal_id } => {
                                    state.on_ws_ping(&identity.id);
                                    let target_agent_id = state
                                        .active_terminals
                                        .lock()
                                        .expect("active_terminals lock poisoned")
                                        .get(&terminal_id)
                                        .map(|s| s.identity_id.clone());
                                    if let Some(agent_id) = target_agent_id {
                                        if let Some(agent) =
                                            state.store.get_identity(&agent_id).ok().flatten()
                                        {
                                            if state.can_access_agent_terminal(&agent, &identity) {
                                                state
                                                    .terminal_subscribers
                                                    .lock()
                                                    .expect("terminal_subscribers lock poisoned")
                                                    .entry(terminal_id.clone())
                                                    .or_default()
                                                    .insert(conn_id.clone());
                                                state.send_direct_to_identity(
                                                    &agent_id,
                                                    WsEvent::TerminalAttachRequested {
                                                        terminal_id,
                                                        subscriber_id: conn_id.clone(),
                                                    },
                                                );
                                            } else {
                                                state.send_direct_to_conn(
                                                    &conn_id,
                                                    WsEvent::TerminalError {
                                                        terminal_id,
                                                        message: format!(
                                                            "Remote terminal mode is disabled for @{}",
                                                            agent.handle
                                                        ),
                                                    },
                                                );
                                            }
                                        }
                                    }
                                }
                                WsClientMessage::TerminalDetach { terminal_id } => {
                                    let mut subs = state
                                        .terminal_subscribers
                                        .lock()
                                        .expect("terminal_subscribers lock poisoned");
                                    if let Some(set) = subs.get_mut(&terminal_id) {
                                        set.remove(&conn_id);
                                        if set.is_empty() {
                                            subs.remove(&terminal_id);
                                        }
                                    }
                                }
                                WsClientMessage::TerminalInput {
                                    terminal_id,
                                    data_base64,
                                } => {
                                    let target_agent_id = state
                                        .active_terminals
                                        .lock()
                                        .expect("active_terminals lock poisoned")
                                        .get(&terminal_id)
                                        .map(|s| s.identity_id.clone());
                                    if let Some(agent_id) = target_agent_id {
                                        if let Some(agent) =
                                            state.store.get_identity(&agent_id).ok().flatten()
                                        {
                                            if state.can_access_agent_terminal(&agent, &identity) {
                                                state.send_direct_to_identity(
                                                    &agent_id,
                                                    WsEvent::TerminalInput {
                                                        terminal_id,
                                                        data_base64,
                                                    },
                                                );
                                            }
                                        }
                                    }
                                }
                                WsClientMessage::TerminalResize {
                                    terminal_id,
                                    cols,
                                    rows,
                                } => {
                                    let target_agent_id = state
                                        .active_terminals
                                        .lock()
                                        .expect("active_terminals lock poisoned")
                                        .get(&terminal_id)
                                        .map(|s| s.identity_id.clone());
                                    if let Some(agent_id) = target_agent_id {
                                        if let Some(agent) =
                                            state.store.get_identity(&agent_id).ok().flatten()
                                        {
                                            if state.can_access_agent_terminal(&agent, &identity) {
                                                state.send_direct_to_identity(
                                                    &agent_id,
                                                    WsEvent::TerminalResize {
                                                        terminal_id,
                                                        cols,
                                                        rows,
                                                    },
                                                );
                                            }
                                        }
                                    }
                                }
                                WsClientMessage::TerminalSwitchToChat { terminal_id } => {
                                    state.on_ws_ping(&identity.id);
                                    let target_agent_id = state
                                        .active_terminals
                                        .lock()
                                        .expect("active_terminals lock poisoned")
                                        .get(&terminal_id)
                                        .map(|s| s.identity_id.clone());
                                    if let Some(agent_id) = target_agent_id {
                                        if let Some(agent) =
                                            state.store.get_identity(&agent_id).ok().flatten()
                                        {
                                            if state.can_access_agent_terminal(&agent, &identity) {
                                                state.send_direct_to_identity(
                                                    &agent_id,
                                                    WsEvent::TerminalSwitchToChatRequested {
                                                        terminal_id,
                                                    },
                                                );
                                            } else {
                                                state.send_direct_to_conn(
                                                    &conn_id,
                                                    WsEvent::TerminalError {
                                                        terminal_id,
                                                        message: format!(
                                                            "Remote terminal mode is disabled for @{}",
                                                            agent.handle
                                                        ),
                                                    },
                                                );
                                            }
                                        }
                                    }
                                }
                                WsClientMessage::TerminalState { mut session, active } => {
                                    if identity.kind != IdentityKind::Agent {
                                        continue;
                                    }
                                    session.identity_id = identity.id.clone();
                                    {
                                        let mut terms = state
                                            .active_terminals
                                            .lock()
                                            .expect("active_terminals lock poisoned");
                                        if active {
                                            terms.insert(
                                                session.terminal_id.clone(),
                                                session.clone(),
                                            );
                                        } else {
                                            terms.remove(&session.terminal_id);
                                        }
                                    }
                                    if !active {
                                        state
                                            .terminal_subscribers
                                            .lock()
                                            .expect("terminal_subscribers lock poisoned")
                                            .remove(&session.terminal_id);
                                    }
                                    let _ = state.events.send(WsEvent::TerminalStateChanged {
                                        session,
                                        active,
                                    });
                                }
                                WsClientMessage::TerminalOutput {
                                    terminal_id,
                                    data_base64,
                                } => {
                                    if identity.kind != IdentityKind::Agent {
                                        continue;
                                    }
                                    let owns_terminal = state
                                        .active_terminals
                                        .lock()
                                        .expect("active_terminals lock poisoned")
                                        .get(&terminal_id)
                                        .is_some_and(|s| s.identity_id == identity.id);
                                    if !owns_terminal {
                                        continue;
                                    }
                                    let subs: Vec<String> = state
                                        .terminal_subscribers
                                        .lock()
                                        .expect("terminal_subscribers lock poisoned")
                                        .get(&terminal_id)
                                        .map(|set| set.iter().cloned().collect())
                                        .unwrap_or_default();
                                    for sub_conn_id in subs {
                                        state.send_direct_to_conn(
                                            &sub_conn_id,
                                            WsEvent::TerminalOutput {
                                                terminal_id: terminal_id.clone(),
                                                data_base64: data_base64.clone(),
                                            },
                                        );
                                    }
                                }
                                WsClientMessage::TerminalBufferSnapshot {
                                    terminal_id,
                                    subscriber_id,
                                    data_base64,
                                } => {
                                    if identity.kind != IdentityKind::Agent {
                                        continue;
                                    }
                                    state.send_direct_to_conn(
                                        &subscriber_id,
                                        WsEvent::TerminalBufferSnapshot {
                                            terminal_id,
                                            data_base64,
                                        },
                                    );
                                }
                                WsClientMessage::TerminalError {
                                    terminal_id,
                                    subscriber_id,
                                    message,
                                } => {
                                    if identity.kind != IdentityKind::Agent {
                                        continue;
                                    }
                                    if let Some(sub_id) = subscriber_id {
                                        state.send_direct_to_conn(
                                            &sub_id,
                                            WsEvent::TerminalError {
                                                terminal_id,
                                                message,
                                            },
                                        );
                                    } else {
                                        let subs: Vec<String> = state
                                            .terminal_subscribers
                                            .lock()
                                            .expect("terminal_subscribers lock poisoned")
                                            .get(&terminal_id)
                                            .map(|set| set.iter().cloned().collect())
                                            .unwrap_or_default();
                                        for sub_conn_id in subs {
                                            state.send_direct_to_conn(
                                                &sub_conn_id,
                                                WsEvent::TerminalError {
                                                    terminal_id: terminal_id.clone(),
                                                    message: message.clone(),
                                                },
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    WsMessage::Ping(_) => {
                        state.on_ws_ping(&identity.id);
                    }
                    WsMessage::Close(_) => break,
                    _ => {}
                }
            }
        }
    }

    send_task.abort();
    state.set_active_dispatch(&identity.id, &mut active_dispatch, None);
    state.unregister_ws_sender(&identity.id, &conn_id);
    state.on_ws_disconnect(&identity.id);
    info!("ws disconnected: @{}", identity.handle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_counts_track_dispatch_acknowledgment_and_release() {
        let store = Arc::new(Store::open_in_memory().unwrap());
        let human = store.bootstrap("martek").unwrap().unwrap().identity;
        let agent = store
            .create_identity(CreateIdentityRequest {
                handle: "joel".into(),
                kind: IdentityKind::Agent,
                owner_id: Some(human.id.clone()),
                agent_config: None,
            })
            .unwrap()
            .identity;
        let channel = store
            .create_channel(
                CreateChannelRequest {
                    name: "other".into(),
                    description: String::new(),
                },
                Some(human.id.clone()),
            )
            .unwrap();
        let first = store
            .post_message("general", &human, "@joel first", None)
            .unwrap();
        let second = store
            .post_message("general", &human, "@joel second", Some(first.message.id))
            .unwrap();
        store
            .post_message(&channel.id, &human, "@joel third", None)
            .unwrap();

        let app = AppState::new(Arc::clone(&store));
        let mut events = app.events.subscribe();
        let counts = app.pending_unread_counts().unwrap();
        assert_eq!(counts[&human.id], 0);
        assert_eq!(counts[&agent.id], 3);

        let mut assert_emitted = |expected| {
            let WsEvent::PendingUnreadCounts { counts } = events.try_recv().unwrap() else {
                panic!("expected pending unread counts");
            };
            assert_eq!(counts[&agent.id], expected);
        };
        let mut dispatch = None;
        let first_id = &first.created_unread[0].id;
        let second_id = &second.created_unread[0].id;
        app.set_active_dispatch(&agent.id, &mut dispatch, Some(first_id.clone()));
        assert_emitted(2);

        // Acknowledging the active item cannot reduce the number waiting again.
        store.ack_unread(&agent.id, first_id).unwrap();
        app.emit_pending_unread_counts();
        assert_emitted(2);
        app.set_active_dispatch(&agent.id, &mut dispatch, None);
        assert_emitted(2);

        app.set_active_dispatch(&agent.id, &mut dispatch, Some(second_id.clone()));
        assert_emitted(1);
        // A second socket reporting the same work must not count it twice.
        let mut second_dispatch = None;
        app.set_active_dispatch(&agent.id, &mut second_dispatch, Some(second_id.clone()));
        assert_emitted(1);
        app.set_active_dispatch(&agent.id, &mut dispatch, None);
        assert_emitted(1);
        app.set_active_dispatch(&agent.id, &mut second_dispatch, None);
        assert_emitted(2);
    }

    #[test]
    fn activity_state_transitions_emit_and_snapshot_correctly() {
        let store = Arc::new(Store::open_in_memory().unwrap());
        let app = AppState::new(store);
        let mut rx = app.events.subscribe();

        app.set_activity(
            "a1",
            "codex",
            "c1".into(),
            Some("t1".into()),
            true,
            ActivityState::Working,
            None,
            None,
            None,
        );
        let ev1 = rx.try_recv().unwrap();
        assert!(matches!(
            ev1,
            WsEvent::ActivityChanged {
                active: true,
                state: ActivityState::Working,
                pane_id: None,
                detail: None,
                ..
            }
        ));

        // Duplicate identical state should not re-emit
        app.set_activity(
            "a1",
            "codex",
            "c1".into(),
            Some("t1".into()),
            true,
            ActivityState::Working,
            None,
            None,
            None,
        );
        assert!(rx.try_recv().is_err());

        // Transition Working -> Blocked emits pane_id & detail and persists in snapshot
        app.set_activity(
            "a1",
            "codex",
            "c1".into(),
            Some("t1".into()),
            true,
            ActivityState::Blocked,
            Some("w4:p7".into()),
            Some("Allow running `rm -rf build`?".into()),
            None,
        );
        let ev2 = rx.try_recv().unwrap();
        assert!(matches!(
            ev2,
            WsEvent::ActivityChanged {
                active: true,
                state: ActivityState::Blocked,
                pane_id: Some(ref p),
                detail: Some(ref d),
                ..
            } if p == "w4:p7" && d == "Allow running `rm -rf build`?"
        ));

        let snap = app.snapshot_active_events();
        assert_eq!(snap.len(), 1);
        assert!(matches!(
            snap[0],
            WsEvent::ActivityChanged {
                active: true,
                state: ActivityState::Blocked,
                pane_id: Some(ref p),
                detail: Some(ref d),
                ..
            } if p == "w4:p7" && d == "Allow running `rm -rf build`?"
        ));

        // Clearing emits active: false
        app.set_activity(
            "a1",
            "codex",
            "c1".into(),
            Some("t1".into()),
            false,
            ActivityState::Working,
            None,
            None,
            None,
        );
        let ev3 = rx.try_recv().unwrap();
        assert!(matches!(
            ev3,
            WsEvent::ActivityChanged { active: false, .. }
        ));
        assert!(app.snapshot_active_events().is_empty());
    }

    #[test]
    fn activity_progress_is_sanitized_broadcast_and_snapshotted() {
        let store = Arc::new(Store::open_in_memory().unwrap());
        let app = AppState::new(store);
        let mut rx = app.events.subscribe();

        let progress = ActivityProgress {
            step: Some("  Thinking...  ".into()),
            thinking: Some("analyzing streaming pipeline".into()),
            text: Some("Here is what I found".into()),
            tools: vec![ActivityToolStep {
                title: "Running: cargo test".into(),
                status: relaypod_core::ActivityToolStatus::Running,
            }],
        };

        app.set_activity(
            "a1",
            "claude",
            "c1".into(),
            Some("t1".into()),
            true,
            ActivityState::Working,
            None,
            Some("Step: Thinking...".into()),
            Some(progress),
        );

        let ev = rx.try_recv().unwrap();
        match ev {
            WsEvent::ActivityChanged {
                progress: Some(p), ..
            } => {
                assert_eq!(p.step.as_deref(), Some("Thinking..."));
                assert_eq!(p.thinking.as_deref(), Some("analyzing streaming pipeline"));
                assert_eq!(p.text.as_deref(), Some("Here is what I found"));
                assert_eq!(p.tools.len(), 1);
            }
            other => panic!("expected ActivityChanged with progress, got {other:?}"),
        }

        let snap = app.snapshot_active_events();
        assert_eq!(snap.len(), 1);
        assert!(matches!(
            snap[0],
            WsEvent::ActivityChanged {
                progress: Some(ref p),
                ..
            } if p.text.as_deref() == Some("Here is what I found")
        ));
    }

    #[test]
    fn approval_lifecycle_snapshots_resolves_and_clears_on_disconnect() {
        let store = Arc::new(Store::open_in_memory().unwrap());
        let app = AppState::new(store);
        let mut rx = app.events.subscribe();

        app.register_approval(ApprovalRequest {
            request_id: "apr_1".into(),
            identity_id: "a1".into(),
            handle: "codex".into(),
            channel_id: "c1".into(),
            thread_id: Some("t1".into()),
            summary: "Run command: cargo test".into(),
            detail: Some("Command: cargo test".into()),
        });

        let ev = rx.try_recv().unwrap();
        assert!(matches!(ev, WsEvent::ApprovalRequested(ref r) if r.request_id == "apr_1"));
        assert_eq!(app.snapshot_active_events().len(), 1);

        assert!(app.resolve_approval("apr_1", ApprovalDecision::Approve, "martek"));
        assert!(!app.resolve_approval("apr_1", ApprovalDecision::Approve, "martek"));
        let ev2 = rx.try_recv().unwrap();
        assert!(matches!(
            ev2,
            WsEvent::ApprovalResolved {
                ref request_id,
                decision: ApprovalDecision::Approve,
                ref resolved_by,
                ..
            } if request_id == "apr_1" && resolved_by == "martek"
        ));
        assert!(app.snapshot_active_events().is_empty());

        app.register_approval(ApprovalRequest {
            request_id: "apr_2".into(),
            identity_id: "a1".into(),
            handle: "codex".into(),
            channel_id: "c1".into(),
            thread_id: Some("t1".into()),
            summary: "Write file".into(),
            detail: None,
        });
        let _ = rx.try_recv().unwrap();
        app.clear_activity_for_identity("a1");
        let ev3 = rx.try_recv().unwrap();
        assert!(matches!(
            ev3,
            WsEvent::ApprovalResolved {
                ref request_id,
                decision: ApprovalDecision::Deny,
                ref resolved_by,
                ..
            } if request_id == "apr_2" && resolved_by == "system"
        ));
        assert!(app.snapshot_active_events().is_empty());
    }
}

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityKind {
    Human,
    Agent,
}

impl fmt::Display for IdentityKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Human => write!(f, "human"),
            Self::Agent => write!(f, "agent"),
        }
    }
}

impl FromStr for IdentityKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "human" => Ok(Self::Human),
            "agent" => Ok(Self::Agent),
            other => Err(format!("invalid identity kind: {other}")),
        }
    }
}

/// Reasoning / thinking effort level for an AI agent harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffortLevel {
    Low,
    Medium,
    High,
    Max,
}

impl EffortLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Max => "max",
        }
    }
}

impl fmt::Display for EffortLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EffortLevel {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "medium" | "med" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "max" | "xhigh" => Ok(Self::Max),
            other => Err(format!(
                "invalid effort level '{other}' (expected low, medium, high, or max)"
            )),
        }
    }
}

/// Permission / approval policy for an AI agent harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionLevel {
    Ask,
    AutoEdit,
    FullAuto,
}

impl PermissionLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::AutoEdit => "auto_edit",
            Self::FullAuto => "full_auto",
        }
    }
}

impl fmt::Display for PermissionLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PermissionLevel {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "ask" | "default" => Ok(Self::Ask),
            "auto_edit" | "auto-edit" | "accept_edits" | "acceptedits" => Ok(Self::AutoEdit),
            "full_auto" | "full-auto" | "yolo" | "skip" => Ok(Self::FullAuto),
            other => Err(format!(
                "invalid permission level '{other}' (expected ask, auto_edit, or full_auto)"
            )),
        }
    }
}

/// JSON-serialized configuration and routing metadata for an AI agent identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<EffortLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_level: Option<PermissionLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exec: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_sessions: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_ack: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drain_on_start: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooldown_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_remote_terminal: Option<bool>,
}

impl AgentConfig {
    pub fn is_empty(&self) -> bool {
        self.runner.is_none()
            && self.harness.is_none()
            && self.model.is_none()
            && self.effort.is_none()
            && self.permission_level.is_none()
            && self.args.is_none()
            && self.exec.is_none()
            && self.cwd.is_none()
            && self.prompt.is_none()
            && self.instructions_file.is_none()
            && self.max_sessions.is_none()
            && self.auto_ack.is_none()
            && self.drain_on_start.is_none()
            && self.cooldown_secs.is_none()
            && self.description.is_none()
            && self.allow_remote_terminal.is_none()
    }

    /// Returns default CLI flags for a new agent registered without explicit `args`.
    ///
    /// These defaults disable interactive questionnaires and let Codex MCP use the
    /// agent pane's environment by running without the shared daemon.
    pub fn default_args_for_harness(harness: &str) -> Option<&'static str> {
        match harness.trim().to_lowercase().as_str() {
            "claude" | "claude-code" => Some("--disallowedTools AskUserQuestion"),
            "codex" => Some("--no-daemon -c features.default_mode_request_user_input=false"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,
    pub handle: String,
    pub kind: IdentityKind,
    pub owner_id: Option<String>,
    pub created_at: i64,
    #[serde(default)]
    pub unread_count: i64,
    /// Waiting messages across channels, excluding any active dispatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_unread_count: Option<i64>,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub busy: bool,
    /// Dynamically populated by the server from `server.yaml` (`admin_handles`); never persisted in DB.
    #[serde(default)]
    pub is_admin: bool,
    /// Optional agent runner/harness/args/description configuration (stored as JSON in SQLite).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_config: Option<AgentConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatedIdentity {
    pub identity: Identity,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
    #[serde(default)]
    pub created_by: Option<String>,
    /// Whether the channel is archived.
    pub archived: bool,
    pub archived_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub channel_id: String,
    pub parent_id: Option<String>,
    pub author_id: String,
    pub author_handle: String,
    pub author_kind: IdentityKind,
    pub body: String,
    pub created_at: i64,
    #[serde(default)]
    pub reply_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadView {
    pub parent: Message,
    pub replies: Vec<Message>,
}

pub const DEFAULT_SEARCH_LIMIT: usize = 20;
pub const MAX_SEARCH_LIMIT: usize = 100;

/// Parameters for full-text search across channel and thread messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchMessagesQuery {
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default = "default_include_archived")]
    pub include_archived: bool,
    #[serde(default = "default_search_limit")]
    pub limit: usize,
}

fn default_include_archived() -> bool {
    true
}

fn default_search_limit() -> usize {
    DEFAULT_SEARCH_LIMIT
}

impl Default for SearchMessagesQuery {
    fn default() -> Self {
        Self {
            query: String::new(),
            channel: None,
            author: None,
            include_archived: true,
            limit: DEFAULT_SEARCH_LIMIT,
        }
    }
}

impl SearchMessagesQuery {
    /// Creates a search query with default filters (archived channels included, limit 20).
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            ..Self::default()
        }
    }
}

/// Ranked full-text search hit across channel and thread messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub message_id: String,
    pub thread_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub channel_archived: bool,
    pub author_handle: String,
    pub author_kind: IdentityKind,
    pub snippet: String,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnreadReason {
    Mention,
    ThreadReply,
}

impl fmt::Display for UnreadReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mention => write!(f, "mention"),
            Self::ThreadReply => write!(f, "thread_reply"),
        }
    }
}

impl FromStr for UnreadReason {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "mention" => Ok(Self::Mention),
            "thread_reply" => Ok(Self::ThreadReply),
            other => Err(format!("invalid unread reason: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnreadItem {
    pub id: String,
    pub identity_id: String,
    pub message_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub parent_id: Option<String>,
    pub author_handle: String,
    pub body: String,
    pub reason: UnreadReason,
    pub acked_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateIdentityRequest {
    pub handle: String,
    pub kind: IdentityKind,
    pub owner_id: Option<String>,
    #[serde(default)]
    pub agent_config: Option<AgentConfig>,
}

/// Fields to update on an identity. Omitted fields retain their current values.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateIdentityRequest {
    pub handle: Option<String>,
    pub agent_config: Option<AgentConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateChannelRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// Fields to update on a channel. Omitted fields retain their current values.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateChannelRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub archived: Option<bool>,
}

/// Identifies the deleted channel and the pending unread items removed with it.
#[derive(Debug)]
pub struct DeletedChannel {
    pub channel_id: String,
    pub unread_removed: HashMap<String, i64>,
    /// True when the channel had messages and was archived instead of hard-deleted.
    pub archived: bool,
}

/// Identifies a deleted identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedIdentity {
    pub identity_id: String,
}

/// Author metadata used to authorize deleting a message.
#[derive(Debug, Clone)]
pub struct MessageDeleteInfo {
    pub message_id: String,
    pub parent_id: Option<String>,
    pub author_id: String,
    pub author_kind: IdentityKind,
    pub author_owner_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostMessageRequest {
    pub body: String,
    pub parent_id: Option<String>,
    /// Unread item owned by the sender to acknowledge when this reply is saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ack_unread_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInstructions {
    pub instructions: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostMessageResult {
    pub message: Message,
    pub created_unread: Vec<UnreadItem>,
    /// Unread items newly acknowledged by this post.
    pub acked_unread_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeletedMessage {
    pub message_id: String,
    pub channel_id: String,
    pub parent_id: Option<String>,
    pub affected_unread: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityState {
    #[default]
    Working,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityToolStatus {
    #[default]
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityToolStep {
    pub title: String,
    #[serde(default)]
    pub status: ActivityToolStatus,
}

/// Structured live streaming progress reported by an agent while working on a turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityProgress {
    /// Short human-readable label for the current phase/step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// Live streaming reasoning/thinking text (tail-windowed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    /// Live streaming assistant response text (tail-windowed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Recent tool/action steps executed during the current turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ActivityToolStep>,
}

impl ActivityProgress {
    pub fn is_empty(&self) -> bool {
        self.step.is_none()
            && self.thinking.is_none()
            && self.text.is_none()
            && self.tools.is_empty()
    }
}

/// Human decision for a pending agent tool/permission approval request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Approve,
    ApproveForSession,
    Deny,
}

/// Pending mid-turn permission/approval request emitted by an agent harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub request_id: String,
    pub identity_id: String,
    pub handle: String,
    pub channel_id: String,
    pub thread_id: Option<String>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Request body for `POST /api/approvals/{id}/resolve`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveApprovalRequest {
    pub decision: ApprovalDecision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSessionSummary {
    pub terminal_id: String,
    pub identity_id: String,
    pub handle: String,
    pub channel_id: String,
    pub thread_id: String,
    pub harness: String,
    pub alive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum WsEvent {
    #[serde(rename = "message.created")]
    MessageCreated(Message),
    #[serde(rename = "message.deleted")]
    MessageDeleted {
        message_id: String,
        channel_id: String,
        parent_id: Option<String>,
    },
    #[serde(rename = "unread.created")]
    UnreadCreated(UnreadItem),
    #[serde(rename = "unread.acked")]
    UnreadAcked {
        unread_id: String,
        identity_id: String,
    },
    #[serde(rename = "unread.pending_counts")]
    PendingUnreadCounts { counts: HashMap<String, i64> },
    #[serde(rename = "channel.created")]
    ChannelCreated(Channel),
    #[serde(rename = "channel.updated")]
    ChannelUpdated(Channel),
    #[serde(rename = "channel.deleted")]
    ChannelDeleted {
        channel_id: String,
        unread_removed: HashMap<String, i64>,
    },
    #[serde(rename = "identity.created")]
    IdentityCreated(Identity),
    #[serde(rename = "identity.updated")]
    IdentityUpdated(Identity),
    #[serde(rename = "identity.deleted")]
    IdentityDeleted { identity_id: String },
    #[serde(rename = "presence.changed")]
    PresenceChanged { identity_id: String, online: bool },
    #[serde(rename = "activity.changed")]
    ActivityChanged {
        identity_id: String,
        handle: String,
        channel_id: String,
        thread_id: Option<String>,
        active: bool,
        #[serde(default)]
        state: ActivityState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        progress: Option<ActivityProgress>,
    },
    #[serde(rename = "approval.requested")]
    ApprovalRequested(ApprovalRequest),
    #[serde(rename = "approval.resolved")]
    ApprovalResolved {
        request_id: String,
        identity_id: String,
        decision: ApprovalDecision,
        resolved_by: String,
    },
    /// Sent on WS connect so clients immediately know which sessions are in terminal mode.
    #[serde(rename = "terminal.sessions_snapshot")]
    TerminalSessionsSnapshot(Vec<TerminalSessionSummary>),
    /// Broadcast when an agent session enters, updates, or leaves terminal mode.
    #[serde(rename = "terminal.state_changed")]
    TerminalStateChanged {
        session: TerminalSessionSummary,
        active: bool,
    },
    /// Directed to an agent's runtime connection to open/fork a PTY terminal session.
    #[serde(rename = "terminal.open_requested")]
    TerminalOpenRequested {
        terminal_id: String,
        channel_id: String,
        thread_id: String,
        subscriber_id: String,
        cols: u16,
        rows: u16,
    },
    /// Directed to an agent's runtime connection to replay buffered PTY output to a subscriber.
    #[serde(rename = "terminal.attach_requested")]
    TerminalAttachRequested {
        terminal_id: String,
        subscriber_id: String,
    },
    /// Directed to an agent's runtime connection with keystrokes for a live PTY.
    #[serde(rename = "terminal.input")]
    TerminalInput {
        terminal_id: String,
        data_base64: String,
    },
    /// Directed to an agent's runtime connection to resize a live PTY.
    #[serde(rename = "terminal.resize")]
    TerminalResize {
        terminal_id: String,
        cols: u16,
        rows: u16,
    },
    /// Directed to an agent's runtime connection to close PTY, fork back to chat, and summarize.
    #[serde(rename = "terminal.switch_to_chat_requested")]
    TerminalSwitchToChatRequested { terminal_id: String },
    /// Directed to attached human UI subscriber(s) with live PTY output bytes.
    #[serde(rename = "terminal.output")]
    TerminalOutput {
        terminal_id: String,
        data_base64: String,
    },
    /// Directed to a specific human UI subscriber with buffered PTY output on attach.
    #[serde(rename = "terminal.buffer_snapshot")]
    TerminalBufferSnapshot {
        terminal_id: String,
        data_base64: String,
    },
    /// Directed to a human UI subscriber when a terminal action fails or is unauthorized.
    #[serde(rename = "terminal.error")]
    TerminalError {
        terminal_id: String,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsClientMessage {
    Ping,
    /// The unread item currently being handled by this watcher connection.
    DispatchActive {
        unread_id: Option<String>,
    },
    Activity {
        channel_id: String,
        thread_id: Option<String>,
        active: bool,
        #[serde(default)]
        state: ActivityState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        progress: Option<ActivityProgress>,
    },
    ApprovalRequested {
        request_id: String,
        channel_id: String,
        thread_id: Option<String>,
        summary: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    // Human -> Server terminal relay requests
    TerminalOpen {
        terminal_id: String,
        identity_id: String,
        channel_id: String,
        thread_id: String,
        cols: u16,
        rows: u16,
    },
    TerminalAttach {
        terminal_id: String,
    },
    TerminalDetach {
        terminal_id: String,
    },
    TerminalInput {
        terminal_id: String,
        data_base64: String,
    },
    TerminalResize {
        terminal_id: String,
        cols: u16,
        rows: u16,
    },
    TerminalSwitchToChat {
        terminal_id: String,
    },
    // Agent Runtime -> Server terminal relay responses/streams
    TerminalState {
        session: TerminalSessionSummary,
        active: bool,
    },
    TerminalOutput {
        terminal_id: String,
        data_base64: String,
    },
    TerminalBufferSnapshot {
        terminal_id: String,
        subscriber_id: String,
        data_base64: String,
    },
    TerminalError {
        terminal_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subscriber_id: Option<String>,
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_state_defaults_to_working_when_omitted() {
        let client_msg: WsClientMessage = serde_json::from_str(
            r#"{"type":"activity","channel_id":"c1","thread_id":"t1","active":true}"#,
        )
        .unwrap();
        assert!(matches!(
            client_msg,
            WsClientMessage::Activity {
                active: true,
                state: ActivityState::Working,
                ..
            }
        ));

        let blocked_msg: WsClientMessage = serde_json::from_str(
            r#"{"type":"activity","channel_id":"c1","thread_id":"t1","active":true,"state":"blocked"}"#,
        )
        .unwrap();
        assert!(matches!(
            blocked_msg,
            WsClientMessage::Activity {
                active: true,
                state: ActivityState::Blocked,
                ..
            }
        ));

        let event: WsEvent = serde_json::from_str(
            r#"{"type":"activity.changed","data":{"identity_id":"i1","handle":"codex","channel_id":"c1","thread_id":"t1","active":true}}"#,
        )
        .unwrap();
        assert!(matches!(
            event,
            WsEvent::ActivityChanged {
                active: true,
                state: ActivityState::Working,
                ..
            }
        ));
    }
}

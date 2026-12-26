import { Schema } from "effect";

// ---------------------------------------------------------------------------
// Core domain schemas (mirroring crates/relaypod-core/src/models.rs)
// ---------------------------------------------------------------------------

export const IdentityKindSchema = Schema.Literal("human", "agent");
export type IdentityKind = typeof IdentityKindSchema.Type;

export const EffortLevelSchema = Schema.Literal("low", "medium", "high", "max");
export type EffortLevel = typeof EffortLevelSchema.Type;

export const PermissionLevelSchema = Schema.Literal(
  "ask",
  "auto_edit",
  "full_auto",
);
export type PermissionLevel = typeof PermissionLevelSchema.Type;

export const AgentConfigSchema = Schema.Struct({
  runner: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  harness: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  model: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  effort: Schema.optionalWith(Schema.NullOr(EffortLevelSchema), { exact: true }),
  permission_level: Schema.optionalWith(Schema.NullOr(PermissionLevelSchema), {
    exact: true,
  }),
  args: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  exec: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  cwd: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  prompt: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  instructions_file: Schema.optionalWith(Schema.NullOr(Schema.String), {
    exact: true,
  }),
  max_sessions: Schema.optionalWith(Schema.NullOr(Schema.Number), {
    exact: true,
  }),
  auto_ack: Schema.optionalWith(Schema.NullOr(Schema.Boolean), { exact: true }),
  drain_on_start: Schema.optionalWith(Schema.NullOr(Schema.Boolean), {
    exact: true,
  }),
  cooldown_secs: Schema.optionalWith(Schema.NullOr(Schema.Number), {
    exact: true,
  }),
  description: Schema.optionalWith(Schema.NullOr(Schema.String), {
    exact: true,
  }),
  allow_remote_terminal: Schema.optionalWith(Schema.NullOr(Schema.Boolean), {
    exact: true,
  }),
});
export type AgentConfig = typeof AgentConfigSchema.Type;

export const IdentitySchema = Schema.Struct({
  id: Schema.String,
  handle: Schema.String,
  kind: IdentityKindSchema,
  owner_id: Schema.NullOr(Schema.String),
  created_at: Schema.Number,
  unread_count: Schema.optionalWith(Schema.Number, { default: () => 0 }),
  pending_unread_count: Schema.optional(Schema.Number),
  online: Schema.optionalWith(Schema.Boolean, { default: () => false }),
  busy: Schema.optionalWith(Schema.Boolean, { default: () => false }),
  is_admin: Schema.optionalWith(Schema.Boolean, { default: () => false }),
  agent_config: Schema.optionalWith(Schema.NullOr(AgentConfigSchema), {
    exact: true,
  }),
});
export type Identity = typeof IdentitySchema.Type;

export const CreatedIdentitySchema = Schema.Struct({
  identity: IdentitySchema,
  token: Schema.String,
});
export type CreatedIdentity = typeof CreatedIdentitySchema.Type;

export const ChannelSchema = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  description: Schema.String,
  created_at: Schema.Number,
  created_by: Schema.optionalWith(Schema.NullOr(Schema.String), {
    default: () => null,
  }),
  archived: Schema.Boolean,
  archived_at: Schema.NullOr(Schema.Number),
});
export type Channel = typeof ChannelSchema.Type;

export const MessageSchema = Schema.Struct({
  id: Schema.String,
  channel_id: Schema.String,
  parent_id: Schema.NullOr(Schema.String),
  author_id: Schema.String,
  author_handle: Schema.String,
  author_kind: IdentityKindSchema,
  body: Schema.String,
  created_at: Schema.Number,
  reply_count: Schema.optionalWith(Schema.Number, { default: () => 0 }),
});
export type Message = typeof MessageSchema.Type;

export const ThreadViewSchema = Schema.Struct({
  parent: MessageSchema,
  replies: Schema.Array(MessageSchema),
});
export type ThreadView = typeof ThreadViewSchema.Type;

export const SearchHitSchema = Schema.Struct({
  message_id: Schema.String,
  thread_id: Schema.String,
  channel_id: Schema.String,
  channel_name: Schema.String,
  channel_archived: Schema.Boolean,
  author_handle: Schema.String,
  author_kind: IdentityKindSchema,
  snippet: Schema.String,
  body: Schema.String,
  created_at: Schema.Number,
});
export type SearchHit = typeof SearchHitSchema.Type;

export const UnreadReasonSchema = Schema.Literal("mention", "thread_reply");
export type UnreadReason = typeof UnreadReasonSchema.Type;

export const UnreadItemSchema = Schema.Struct({
  id: Schema.String,
  identity_id: Schema.String,
  message_id: Schema.String,
  channel_id: Schema.String,
  channel_name: Schema.String,
  parent_id: Schema.NullOr(Schema.String),
  author_handle: Schema.String,
  body: Schema.String,
  reason: UnreadReasonSchema,
  acked_at: Schema.NullOr(Schema.Number),
  created_at: Schema.Number,
});
export type UnreadItem = typeof UnreadItemSchema.Type;

export const ActivityStateSchema = Schema.Literal("working", "blocked");
export type ActivityState = typeof ActivityStateSchema.Type;

export const ActivityToolStatusSchema = Schema.Literal(
  "running",
  "completed",
  "failed",
);
export type ActivityToolStatus = typeof ActivityToolStatusSchema.Type;

export const ActivityToolStepSchema = Schema.Struct({
  title: Schema.String,
  status: Schema.optionalWith(ActivityToolStatusSchema, {
    default: () => "running" as const,
  }),
});
export type ActivityToolStep = typeof ActivityToolStepSchema.Type;

export const ActivityProgressSchema = Schema.Struct({
  step: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  thinking: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  text: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
  tools: Schema.optionalWith(Schema.Array(ActivityToolStepSchema), {
    default: () => [],
  }),
});
export type ActivityProgress = typeof ActivityProgressSchema.Type;

export const ApprovalDecisionSchema = Schema.Literal(
  "approve",
  "approve_for_session",
  "deny",
);
export type ApprovalDecision = typeof ApprovalDecisionSchema.Type;

export const ApprovalRequestSchema = Schema.Struct({
  request_id: Schema.String,
  identity_id: Schema.String,
  handle: Schema.String,
  channel_id: Schema.String,
  thread_id: Schema.NullOr(Schema.String),
  summary: Schema.String,
  detail: Schema.optionalWith(Schema.NullOr(Schema.String), { exact: true }),
});
export type ApprovalRequest = typeof ApprovalRequestSchema.Type;

export const TerminalSessionSummarySchema = Schema.Struct({
  terminal_id: Schema.String,
  identity_id: Schema.String,
  handle: Schema.String,
  channel_id: Schema.String,
  thread_id: Schema.String,
  harness: Schema.String,
  alive: Schema.Boolean,
});
export type TerminalSessionSummary = typeof TerminalSessionSummarySchema.Type;

export const ServerInstructionsSchema = Schema.Struct({
  instructions: Schema.NullOr(Schema.String),
});
export type ServerInstructions = typeof ServerInstructionsSchema.Type;

export const PostMessageResultSchema = Schema.Struct({
  message: MessageSchema,
  created_unread: Schema.Array(UnreadItemSchema),
  acked_unread_ids: Schema.Array(Schema.String),
});
export type PostMessageResult = typeof PostMessageResultSchema.Type;

// ---------------------------------------------------------------------------
// WebSocket server -> client events (tagged union matching WsEvent)
// ---------------------------------------------------------------------------

export const WsEventSchema = Schema.Union(
  Schema.Struct({
    type: Schema.Literal("message.created"),
    data: MessageSchema,
  }),
  Schema.Struct({
    type: Schema.Literal("message.deleted"),
    data: Schema.Struct({
      message_id: Schema.String,
      channel_id: Schema.String,
      parent_id: Schema.NullOr(Schema.String),
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("unread.created"),
    data: UnreadItemSchema,
  }),
  Schema.Struct({
    type: Schema.Literal("unread.acked"),
    data: Schema.Struct({
      unread_id: Schema.String,
      identity_id: Schema.String,
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("unread.pending_counts"),
    data: Schema.Struct({
      counts: Schema.Record({ key: Schema.String, value: Schema.Number }),
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("channel.created"),
    data: ChannelSchema,
  }),
  Schema.Struct({
    type: Schema.Literal("channel.updated"),
    data: ChannelSchema,
  }),
  Schema.Struct({
    type: Schema.Literal("channel.deleted"),
    data: Schema.Struct({
      channel_id: Schema.String,
      unread_removed: Schema.Record({
        key: Schema.String,
        value: Schema.Number,
      }),
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("identity.created"),
    data: IdentitySchema,
  }),
  Schema.Struct({
    type: Schema.Literal("identity.updated"),
    data: IdentitySchema,
  }),
  Schema.Struct({
    type: Schema.Literal("identity.deleted"),
    data: Schema.Struct({
      identity_id: Schema.String,
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("presence.changed"),
    data: Schema.Struct({
      identity_id: Schema.String,
      online: Schema.Boolean,
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("activity.changed"),
    data: Schema.Struct({
      identity_id: Schema.String,
      handle: Schema.String,
      channel_id: Schema.String,
      thread_id: Schema.NullOr(Schema.String),
      active: Schema.Boolean,
      state: Schema.optionalWith(ActivityStateSchema, {
        default: () => "working" as const,
      }),
      pane_id: Schema.optionalWith(Schema.NullOr(Schema.String), {
        exact: true,
      }),
      detail: Schema.optionalWith(Schema.NullOr(Schema.String), {
        exact: true,
      }),
      progress: Schema.optionalWith(Schema.NullOr(ActivityProgressSchema), {
        exact: true,
      }),
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("approval.requested"),
    data: ApprovalRequestSchema,
  }),
  Schema.Struct({
    type: Schema.Literal("approval.resolved"),
    data: Schema.Struct({
      request_id: Schema.String,
      identity_id: Schema.String,
      decision: ApprovalDecisionSchema,
      resolved_by: Schema.String,
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("terminal.sessions_snapshot"),
    data: Schema.Array(TerminalSessionSummarySchema),
  }),
  Schema.Struct({
    type: Schema.Literal("terminal.state_changed"),
    data: Schema.Struct({
      session: TerminalSessionSummarySchema,
      active: Schema.Boolean,
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("terminal.output"),
    data: Schema.Struct({
      terminal_id: Schema.String,
      data_base64: Schema.String,
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("terminal.buffer_snapshot"),
    data: Schema.Struct({
      terminal_id: Schema.String,
      data_base64: Schema.String,
    }),
  }),
  Schema.Struct({
    type: Schema.Literal("terminal.error"),
    data: Schema.Struct({
      terminal_id: Schema.String,
      message: Schema.String,
    }),
  }),
);
export type WsEvent = typeof WsEventSchema.Type;

// ---------------------------------------------------------------------------
// HostApi schemas (Desktop Tauri IPC & Browser/Storage host layer)
// ---------------------------------------------------------------------------

export const WorkspaceKindSchema = Schema.Literal("local", "remote");
export type WorkspaceKind = typeof WorkspaceKindSchema.Type;

export const WorkspaceSummarySchema = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  kind: WorkspaceKindSchema,
  url: Schema.NullOr(Schema.String),
  token: Schema.NullOr(Schema.String),
  runtime_enabled: Schema.Boolean,
  watched_agent_count: Schema.Number,
});
export type WorkspaceSummary = typeof WorkspaceSummarySchema.Type;

export const WorkspaceListSchema = Schema.Struct({
  active_workspace: Schema.String,
  workspaces: Schema.Array(WorkspaceSummarySchema),
});
export type WorkspaceList = typeof WorkspaceListSchema.Type;

export const TargetPhaseSchema = Schema.Union(
  Schema.Struct({ kind: Schema.Literal("connecting") }),
  Schema.Struct({ kind: Schema.Literal("connected") }),
  Schema.Struct({ kind: Schema.Literal("working"), channel: Schema.String }),
  Schema.Struct({ kind: Schema.Literal("blocked"), channel: Schema.String }),
  Schema.Struct({ kind: Schema.Literal("reconnecting") }),
  Schema.Struct({ kind: Schema.Literal("stopped") }),
  Schema.Struct({ kind: Schema.Literal("error"), message: Schema.String }),
);
export type TargetPhase = typeof TargetPhaseSchema.Type;

export const RuntimeTargetStateSchema = Schema.Struct({
  token_name: Schema.String,
  identity_id: Schema.NullOr(Schema.String),
  handle: Schema.NullOr(Schema.String),
  runner: Schema.NullOr(Schema.String),
  harness: Schema.NullOr(Schema.String),
  phase: TargetPhaseSchema,
});
export type RuntimeTargetState = typeof RuntimeTargetStateSchema.Type;

export const RuntimeSnapshotSchema = Schema.Struct({
  workspace_id: Schema.NullOr(Schema.String),
  running: Schema.Boolean,
  config_path: Schema.NullOr(Schema.String),
  targets: Schema.Array(RuntimeTargetStateSchema),
  last_error: Schema.NullOr(Schema.String),
  recent_logs: Schema.Array(Schema.String),
});
export type RuntimeSnapshot = typeof RuntimeSnapshotSchema.Type;

export const HarnessStatusSchema = Schema.Struct({
  id: Schema.String,
  binary: Schema.String,
  installed: Schema.Boolean,
  path: Schema.NullOr(Schema.String),
});
export type HarnessStatus = typeof HarnessStatusSchema.Type;

export const HostCapabilitiesSchema = Schema.Struct({
  localWorkspaces: Schema.Boolean,
  agentRuntime: Schema.Boolean,
  harnessDetection: Schema.Boolean,
  worktrees: Schema.optionalWith(Schema.Boolean, { default: () => false }),
});
export type HostCapabilities = typeof HostCapabilitiesSchema.Type;

export const WorktreeSettingsDtoSchema = Schema.Struct({
  worktrees_dir: Schema.NullOr(Schema.String),
  default_worktrees_dir: Schema.String,
  resolved_worktrees_dir: Schema.String,
  branch_prefix: Schema.String,
  auto_prune_merged: Schema.Boolean,
  auto_prune_after_days: Schema.Number,
});
export type WorktreeSettingsDto = typeof WorktreeSettingsDtoSchema.Type;

export const ManagedWorktreeSchema = Schema.Struct({
  id: Schema.String,
  thread_id: Schema.String,
  repo_root: Schema.String,
  repo_name: Schema.String,
  worktree_path: Schema.String,
  branch: Schema.String,
  base_ref: Schema.String,
  created_by_handle: Schema.String,
  created_at: Schema.Number,
  last_used_at: Schema.Number,
});
export type ManagedWorktree = typeof ManagedWorktreeSchema.Type;

export const ManagedWorktreeStatusSchema = Schema.Struct({
  worktree: ManagedWorktreeSchema,
  exists_on_disk: Schema.Boolean,
  dirty_files: Schema.Number,
  untracked_files: Schema.Number,
  ahead: Schema.Number,
  behind: Schema.Number,
  merged: Schema.Boolean,
});
export type ManagedWorktreeStatus = typeof ManagedWorktreeStatusSchema.Type;

export const WorktreeDiffSchema = Schema.Struct({
  worktree_id: Schema.String,
  branch: Schema.String,
  stat: Schema.String,
  diff: Schema.String,
  dirty_files: Schema.Number,
});
export type WorktreeDiff = typeof WorktreeDiffSchema.Type;

export const PruneWorktreesResultSchema = Schema.Struct({
  removed_ids: Schema.Array(Schema.String),
  skipped_dirty_ids: Schema.Array(Schema.String),
  pruned_orphans: Schema.Number,
});
export type PruneWorktreesResult = typeof PruneWorktreesResultSchema.Type;

export const DirectoryGitInfoSchema = Schema.Struct({
  is_git_repo: Schema.Boolean,
  repo_name: Schema.NullOr(Schema.String),
  branch: Schema.NullOr(Schema.String),
  dirty_files: Schema.Number,
});
export type DirectoryGitInfo = typeof DirectoryGitInfoSchema.Type;

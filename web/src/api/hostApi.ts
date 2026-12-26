import { Context, Effect, Layer, Schema } from "effect";
import {
  DecodeError,
  HostError,
  UnsupportedCapabilityError,
  type HostApiError,
} from "./errors.js";
import {
  type DirectoryGitInfo,
  DirectoryGitInfoSchema,
  type HarnessStatus,
  HarnessStatusSchema,
  type HostCapabilities,
  type ManagedWorktree,
  ManagedWorktreeSchema,
  type ManagedWorktreeStatus,
  ManagedWorktreeStatusSchema,
  type PruneWorktreesResult,
  PruneWorktreesResultSchema,
  type RuntimeSnapshot,
  RuntimeSnapshotSchema,
  type WorktreeDiff,
  WorktreeDiffSchema,
  type WorktreeSettingsDto,
  WorktreeSettingsDtoSchema,
  type WorkspaceList,
  WorkspaceListSchema,
  type WorkspaceSummary,
  WorkspaceSummarySchema,
} from "./schemas.js";

export interface UpdateWorktreeSettingsInput {
  readonly worktreesDir?: string | null;
  readonly branchPrefix?: string | null;
  readonly autoPruneMerged?: boolean | null;
  readonly autoPruneAfterDays?: number | null;
}

export interface CreateWorktreeInput {
  readonly threadId: string;
  readonly repoPath?: string;
  readonly branch?: string;
  readonly baseRef?: string;
  readonly slug?: string;
  readonly carryChanges?: boolean;
}

export interface CreateLocalWorkspaceInput {
  readonly name: string;
  readonly id?: string;
  readonly adminHandle?: string;
  readonly port?: number;
}

export interface AddRemoteWorkspaceInput {
  readonly name: string;
  readonly url: string;
  readonly token: string;
  readonly id?: string;
}

export interface HostApiService {
  readonly capabilities: HostCapabilities;
  readonly listWorkspaces: () => Effect.Effect<WorkspaceList, HostApiError>;
  readonly createLocalWorkspace: (
    input: CreateLocalWorkspaceInput,
  ) => Effect.Effect<WorkspaceSummary, HostApiError>;
  readonly addRemoteWorkspace: (
    input: AddRemoteWorkspaceInput,
  ) => Effect.Effect<WorkspaceSummary, HostApiError>;
  readonly setActiveWorkspace: (
    workspaceId: string,
  ) => Effect.Effect<WorkspaceList, HostApiError>;
  readonly removeWorkspace: (
    workspaceId: string,
    deleteLocalData?: boolean,
  ) => Effect.Effect<WorkspaceList, HostApiError>;
  readonly upsertRuntimeAgentToken: (
    workspaceId: string,
    tokenName: string,
    token: string,
  ) => Effect.Effect<void, HostApiError>;
  readonly removeRuntimeAgentToken: (
    workspaceId: string,
    tokenName: string,
  ) => Effect.Effect<void, HostApiError>;
  readonly getRuntimeSnapshots: () => Effect.Effect<
    Readonly<Record<string, RuntimeSnapshot>>,
    HostApiError
  >;
  readonly startOrReloadRuntime: (
    workspaceId: string,
  ) => Effect.Effect<void, HostApiError>;
  readonly openLogsFolder: () => Effect.Effect<void, HostApiError>;
  readonly openExternalUrl: (url: string) => Effect.Effect<void, HostApiError>;
  readonly stopRuntimeAgent: (
    workspaceId: string,
    tokenName: string,
  ) => Effect.Effect<void, HostApiError>;
  readonly detectInstalledHarnesses: () => Effect.Effect<
    ReadonlyArray<HarnessStatus>,
    HostApiError
  >;
  readonly getWorktreeSettings: (
    workspaceId: string,
  ) => Effect.Effect<WorktreeSettingsDto, HostApiError>;
  readonly updateWorktreeSettings: (
    workspaceId: string,
    input: UpdateWorktreeSettingsInput,
  ) => Effect.Effect<WorktreeSettingsDto, HostApiError>;
  readonly listWorktrees: (
    workspaceId: string,
  ) => Effect.Effect<ReadonlyArray<ManagedWorktreeStatus>, HostApiError>;
  readonly createWorktree: (
    workspaceId: string,
    input: CreateWorktreeInput,
  ) => Effect.Effect<ManagedWorktree, HostApiError>;
  readonly getWorktreeDiff: (
    workspaceId: string,
    idOrThread: string,
  ) => Effect.Effect<WorktreeDiff, HostApiError>;
  readonly removeWorktree: (
    workspaceId: string,
    idOrThread: string,
    opts?: { force?: boolean; deleteBranch?: boolean },
  ) => Effect.Effect<ManagedWorktree, HostApiError>;
  readonly pruneWorktrees: (
    workspaceId: string,
    opts?: { mergedOnly?: boolean; olderThanDays?: number },
  ) => Effect.Effect<PruneWorktreesResult, HostApiError>;
  readonly openWorktreeIn: (
    path: string,
    target: "terminal" | "editor" | "finder",
  ) => Effect.Effect<void, HostApiError>;
  readonly getChannelProjects: (
    workspaceId: string,
  ) => Effect.Effect<Readonly<Record<string, string>>, HostApiError>;
  readonly setChannelProject: (
    workspaceId: string,
    channelId: string,
    projectPath: string | null,
  ) => Effect.Effect<Readonly<Record<string, string>>, HostApiError>;
  readonly inspectDirectoryGit: (
    path: string,
  ) => Effect.Effect<DirectoryGitInfo, HostApiError>;
  readonly pickDirectory: (
    defaultPath?: string,
  ) => Effect.Effect<string | null, HostApiError>;
}

export class HostApi extends Context.Tag("@relaypod/HostApi")<
  HostApi,
  HostApiService
>() {}

export type TauriInvokeFn = (
  cmd: string,
  args?: Record<string, unknown>,
) => Promise<unknown>;

function decodeHost<A, I>(
  schema: Schema.Schema<A, I, never>,
  raw: unknown,
): Effect.Effect<A, DecodeError> {
  return Schema.decodeUnknown(schema)(raw).pipe(
    Effect.mapError(
      (cause) =>
        new DecodeError({
          message: `Failed to decode HostApi response: ${cause.message}`,
          cause,
        }),
    ),
  );
}

/**
 * Desktop `HostApi` Layer backed by Tauri v2 in-process IPC commands (`host_*`).
 */
export function makeTauriHostLayer(
  invoke: TauriInvokeFn,
): Layer.Layer<HostApi> {
  const call = (command: string, args?: Record<string, unknown>) =>
    Effect.tryPromise({
      try: () => invoke(command, args),
      catch: (cause) =>
        new HostError({
          command,
          message: cause instanceof Error ? cause.message : String(cause),
          cause,
        }),
    });

  const service: HostApiService = {
    capabilities: {
      localWorkspaces: true,
      agentRuntime: true,
      harnessDetection: true,
      worktrees: true,
    },
    listWorkspaces: () =>
      call("host_list_workspaces").pipe(
        Effect.flatMap((raw) => decodeHost(WorkspaceListSchema, raw)),
      ),
    createLocalWorkspace: (input) =>
      call("host_create_local_workspace", { input }).pipe(
        Effect.flatMap((raw) => decodeHost(WorkspaceSummarySchema, raw)),
      ),
    addRemoteWorkspace: (input) =>
      call("host_add_remote_workspace", { input }).pipe(
        Effect.flatMap((raw) => decodeHost(WorkspaceSummarySchema, raw)),
      ),
    setActiveWorkspace: (workspaceId) =>
      call("host_set_active_workspace", { workspaceId }).pipe(
        Effect.flatMap((raw) => decodeHost(WorkspaceListSchema, raw)),
      ),
    removeWorkspace: (workspaceId, deleteLocalData = false) =>
      call("host_remove_workspace", { workspaceId, deleteLocalData }).pipe(
        Effect.flatMap((raw) => decodeHost(WorkspaceListSchema, raw)),
      ),
    upsertRuntimeAgentToken: (workspaceId, tokenName, token) =>
      call("host_upsert_runtime_agent_token", {
        workspaceId,
        tokenName,
        token,
      }).pipe(Effect.asVoid),
    removeRuntimeAgentToken: (workspaceId, tokenName) =>
      call("host_remove_runtime_agent_token", { workspaceId, tokenName }).pipe(
        Effect.asVoid,
      ),
    getRuntimeSnapshots: () =>
      call("host_get_runtime_snapshots").pipe(
        Effect.flatMap((raw) =>
          decodeHost(
            Schema.Record({
              key: Schema.String,
              value: RuntimeSnapshotSchema,
            }),
            raw,
          ),
        ),
      ),
    startOrReloadRuntime: (workspaceId) =>
      call("host_start_or_reload_runtime", { workspaceId }).pipe(Effect.asVoid),
    openLogsFolder: () => call("host_open_logs_folder").pipe(Effect.asVoid),
    openExternalUrl: (url) =>
      call("host_open_external_url", { url }).pipe(Effect.asVoid),
    stopRuntimeAgent: (workspaceId, tokenName) =>
      call("host_stop_runtime_agent", { workspaceId, tokenName }).pipe(
        Effect.asVoid,
      ),
    detectInstalledHarnesses: () =>
      call("host_detect_installed_harnesses").pipe(
        Effect.flatMap((raw) =>
          decodeHost(Schema.Array(HarnessStatusSchema), raw),
        ),
      ),
    getWorktreeSettings: (workspaceId) =>
      call("host_get_worktree_settings", { workspaceId }).pipe(
        Effect.flatMap((raw) => decodeHost(WorktreeSettingsDtoSchema, raw)),
      ),
    updateWorktreeSettings: (workspaceId, input) =>
      call("host_update_worktree_settings", { workspaceId, input }).pipe(
        Effect.flatMap((raw) => decodeHost(WorktreeSettingsDtoSchema, raw)),
      ),
    listWorktrees: (workspaceId) =>
      call("host_list_worktrees", { workspaceId }).pipe(
        Effect.flatMap((raw) =>
          decodeHost(Schema.Array(ManagedWorktreeStatusSchema), raw),
        ),
      ),
    createWorktree: (workspaceId, input) =>
      call("host_create_worktree", { workspaceId, input }).pipe(
        Effect.flatMap((raw) => decodeHost(ManagedWorktreeSchema, raw)),
      ),
    getWorktreeDiff: (workspaceId, idOrThread) =>
      call("host_get_worktree_diff", { workspaceId, idOrThread }).pipe(
        Effect.flatMap((raw) => decodeHost(WorktreeDiffSchema, raw)),
      ),
    removeWorktree: (workspaceId, idOrThread, opts) =>
      call("host_remove_worktree", {
        workspaceId,
        idOrThread,
        force: opts?.force ?? false,
        deleteBranch: opts?.deleteBranch ?? false,
      }).pipe(Effect.flatMap((raw) => decodeHost(ManagedWorktreeSchema, raw))),
    pruneWorktrees: (workspaceId, opts) =>
      call("host_prune_worktrees", {
        workspaceId,
        mergedOnly: opts?.mergedOnly ?? true,
        olderThanDays: opts?.olderThanDays ?? 0,
      }).pipe(
        Effect.flatMap((raw) => decodeHost(PruneWorktreesResultSchema, raw)),
      ),
    openWorktreeIn: (path, target) =>
      call("host_open_worktree_in", { path, target }).pipe(Effect.asVoid),
    getChannelProjects: (workspaceId) =>
      call("host_get_channel_projects", { workspaceId }).pipe(
        Effect.flatMap((raw) =>
          decodeHost(
            Schema.Record({ key: Schema.String, value: Schema.String }),
            raw,
          ),
        ),
      ),
    setChannelProject: (workspaceId, channelId, projectPath) =>
      call("host_set_channel_project", {
        workspaceId,
        channelId,
        projectPath,
      }).pipe(
        Effect.flatMap((raw) =>
          decodeHost(
            Schema.Record({ key: Schema.String, value: Schema.String }),
            raw,
          ),
        ),
      ),
    inspectDirectoryGit: (path) =>
      call("host_inspect_directory_git", { path }).pipe(
        Effect.flatMap((raw) => decodeHost(DirectoryGitInfoSchema, raw)),
      ),
    pickDirectory: (defaultPath) =>
      call("host_pick_directory", { defaultPath: defaultPath ?? null }).pipe(
        Effect.flatMap((raw) =>
          decodeHost(Schema.NullOr(Schema.String), raw),
        ),
      ),
  };

  return Layer.succeed(HostApi, service);
}

export interface KeyValueStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

const BROWSER_STORAGE_KEY = "relaypod.v2.workspaces";

function slugifyId(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 64);
}

/**
 * Browser / non-desktop `HostApi` Layer backed by `localStorage` (or an in-memory map).
 * Supports remote workspaces only; local workspaces & Agent Runtime report unsupported.
 */
export function makeBrowserHostLayer(
  storage?: KeyValueStorage,
): Layer.Layer<HostApi> {
  const memory = new Map<string, string>();
  const store: KeyValueStorage = storage ?? {
    getItem: (k) => memory.get(k) ?? null,
    setItem: (k, v) => {
      memory.set(k, v);
    },
  };

  const readState = (): WorkspaceList => {
    const raw = store.getItem(BROWSER_STORAGE_KEY);
    if (!raw) {
      return { active_workspace: "", workspaces: [] };
    }
    try {
      return Schema.decodeUnknownSync(WorkspaceListSchema)(JSON.parse(raw));
    } catch {
      return { active_workspace: "", workspaces: [] };
    }
  };

  const writeState = (next: WorkspaceList): WorkspaceList => {
    store.setItem(BROWSER_STORAGE_KEY, JSON.stringify(next));
    return next;
  };

  const unsupported = (capability: string) =>
    Effect.fail(
      new UnsupportedCapabilityError({
        capability,
        message: `${capability} is only available in the RelayPod desktop app`,
      }),
    );

  const service: HostApiService = {
    capabilities: {
      localWorkspaces: false,
      agentRuntime: false,
      harnessDetection: false,
      worktrees: false,
    },
    listWorkspaces: () => Effect.sync(readState),
    createLocalWorkspace: () => unsupported("localWorkspaces"),
    addRemoteWorkspace: (input) =>
      Effect.sync(() => {
        const current = readState();
        const id = slugifyId(input.id ?? input.name) || "remote";
        const entry: WorkspaceSummary = {
          id,
          name: input.name.trim() || id,
          kind: "remote",
          url: input.url.trim().replace(/\/+$/, ""),
          token: input.token.trim(),
          runtime_enabled: false,
          watched_agent_count: 0,
        };
        const workspaces = [
          ...current.workspaces.filter((w) => w.id !== id),
          entry,
        ];
        writeState({
          active_workspace: current.active_workspace || id,
          workspaces,
        });
        return entry;
      }),
    setActiveWorkspace: (workspaceId) =>
      Effect.sync(() => {
        const current = readState();
        return writeState({
          active_workspace: workspaceId,
          workspaces: current.workspaces,
        });
      }),
    removeWorkspace: (workspaceId) =>
      Effect.sync(() => {
        const current = readState();
        const workspaces = current.workspaces.filter(
          (w) => w.id !== workspaceId,
        );
        const active_workspace =
          current.active_workspace === workspaceId
            ? (workspaces[0]?.id ?? "")
            : current.active_workspace;
        return writeState({ active_workspace, workspaces });
      }),
    upsertRuntimeAgentToken: () => unsupported("agentRuntime"),
    removeRuntimeAgentToken: () => unsupported("agentRuntime"),
    getRuntimeSnapshots: () => Effect.succeed({}),
    startOrReloadRuntime: () => unsupported("agentRuntime"),
    openLogsFolder: () => unsupported("agentRuntime"),
    openExternalUrl: (url) =>
      Effect.sync(() => {
        if (typeof window !== "undefined") {
          window.open(url, "_blank", "noopener,noreferrer");
        }
      }),
    stopRuntimeAgent: () => unsupported("agentRuntime"),
    detectInstalledHarnesses: () => Effect.succeed([]),
    getWorktreeSettings: () => unsupported("worktrees"),
    updateWorktreeSettings: () => unsupported("worktrees"),
    listWorktrees: () => Effect.succeed([]),
    createWorktree: () => unsupported("worktrees"),
    getWorktreeDiff: () => unsupported("worktrees"),
    removeWorktree: () => unsupported("worktrees"),
    pruneWorktrees: () => unsupported("worktrees"),
    openWorktreeIn: () => unsupported("worktrees"),
    getChannelProjects: () => Effect.succeed({}),
    setChannelProject: () => unsupported("worktrees"),
    inspectDirectoryGit: () =>
      Effect.succeed({
        is_git_repo: false,
        repo_name: null,
        branch: null,
        dirty_files: 0,
      }),
    pickDirectory: () => Effect.succeed(null),
  };

  return Layer.succeed(HostApi, service);
}

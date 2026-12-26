import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Effect, Fiber, Layer, ManagedRuntime, Stream } from "effect";
import {
  type AddRemoteWorkspaceInput,
  applyWsEvent,
  type ApprovalDecision,
  channelDraftKey,
  type CreateChannelInput,
  type CreateIdentityInput,
  type CreateLocalWorkspaceInput,
  type CreateWorktreeInput,
  type DirectoryGitInfo,
  emptyWorkspaceStoreState,
  type HarnessWithAvailability,
  HostApi,
  type HostCapabilities,
  makeBrowserHostLayer,
  makeTauriHostLayer,
  type ManagedWorktree,
  type ManagedWorktreeStatus,
  type Message,
  mergeHarnessAvailability,
  type PruneWorktreesResult,
  type RuntimeSnapshot,
  type SearchHit,
  type SearchMessagesInput,
  setDraft,
  type TerminalSessionSummary,
  threadDraftKey,
  type UpdateIdentityInput,
  type UpdateWorktreeSettingsInput,
  WorkspaceApi,
  WorkspaceApiLive,
  type WorkspaceEndpoint,
  type WorkspaceList,
  type WorkspaceStoreState,
  type WorkspaceSummary,
  type WorktreeDiff,
  type WorktreeSettingsDto,
} from "../api/index.js";
import { ExternalLinkOpenerContext } from "./components/MessageBody.js";

function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

type AppLayer = Layer.Layer<WorkspaceApi | HostApi>;

function buildAppLayer(): AppLayer {
  const hostLayer = isTauriRuntime()
    ? makeTauriHostLayer((cmd, args) => invoke(cmd, args))
    : makeBrowserHostLayer(
        typeof window !== "undefined" ? window.localStorage : undefined,
      );
  return Layer.merge(WorkspaceApiLive, hostLayer);
}

interface WorktreeShell {
  readonly workspaceId: string;
  readonly session: TerminalSessionSummary;
}

export interface FocusedMessageTarget {
  readonly channelId: string;
  readonly threadId: string;
  readonly messageId: string;
  readonly seq: number;
}

export interface RelayPodContextValue {
  readonly capabilities: HostCapabilities;
  readonly workspaces: WorkspaceList;
  readonly activeWorkspace: WorkspaceSummary | null;
  readonly state: WorkspaceStoreState;
  readonly activeChannelId: string | null;
  readonly activeThreadId: string | null;
  readonly threadParents: Readonly<Record<string, Message>>;
  readonly focusedMessage: FocusedMessageTarget | null;
  readonly runtimeSnapshots: Readonly<Record<string, RuntimeSnapshot>>;
  readonly harnesses: ReadonlyArray<HarnessWithAvailability>;
  readonly worktrees: ReadonlyArray<ManagedWorktreeStatus>;
  readonly worktreeSettings: WorktreeSettingsDto | null;
  readonly channelProjects: Readonly<Record<string, string>>;
  readonly terminalSessions: ReadonlyArray<TerminalSessionSummary>;
  readonly activeTerminalId: string | null;
  readonly terminalPanelOpen: boolean;
  readonly switchingTerminalIds: ReadonlySet<string>;
  readonly errorBanner: string | null;
  readonly clearError: () => void;
  readonly selectWorkspace: (workspaceId: string) => Promise<void>;
  readonly createLocalWorkspace: (
    input: CreateLocalWorkspaceInput,
  ) => Promise<void>;
  readonly addRemoteWorkspace: (input: AddRemoteWorkspaceInput) => Promise<void>;
  readonly removeWorkspace: (
    workspaceId: string,
    deleteLocalData?: boolean,
  ) => Promise<void>;
  readonly selectChannel: (channelId: string) => Promise<void>;
  readonly openThread: (messageId: string) => Promise<void>;
  readonly jumpToMessage: (
    channelId: string,
    messageId: string,
    parentId?: string | null,
  ) => Promise<void>;
  readonly searchMessages: (
    input: SearchMessagesInput,
  ) => Promise<ReadonlyArray<SearchHit>>;
  readonly clearFocusedMessage: () => void;
  readonly closeThread: () => void;
  readonly createChannel: (input: CreateChannelInput) => Promise<void>;
  readonly deleteChannel: (channelId: string) => Promise<void>;
  readonly createAgent: (
    input: CreateIdentityInput,
    runLocally: boolean,
  ) => Promise<void>;
  readonly updateAgent: (
    identityId: string,
    input: UpdateIdentityInput,
  ) => Promise<void>;
  readonly deleteIdentity: (identityId: string) => Promise<void>;
  readonly sendMessage: (
    channelId: string,
    body: string,
    parentId?: string | null,
  ) => Promise<void>;
  readonly deleteMessage: (messageId: string) => Promise<void>;
  readonly ackUnread: (unreadId: string) => Promise<void>;
  readonly ackUnreadBatch: (unreadIds: ReadonlyArray<string>) => Promise<void>;
  readonly unackMessage: (messageId: string) => Promise<void>;
  readonly resolveApproval: (
    requestId: string,
    decision: ApprovalDecision,
  ) => Promise<void>;
  readonly updateDraft: (
    key: string,
    value: string | ((draft: string) => string),
  ) => void;
  readonly startOrReloadRuntime: (workspaceId: string) => Promise<void>;
  readonly openLogsFolder: () => Promise<void>;
  readonly stopRuntimeAgent: (
    workspaceId: string,
    tokenName: string,
  ) => Promise<void>;
  readonly refreshRuntimeSnapshots: () => Promise<void>;
  readonly refreshWorktrees: () => Promise<void>;
  readonly refreshWorktreeSettings: () => Promise<void>;
  readonly updateWorktreeSettings: (
    input: UpdateWorktreeSettingsInput,
  ) => Promise<WorktreeSettingsDto>;
  readonly createWorktree: (
    input: CreateWorktreeInput,
  ) => Promise<ManagedWorktree>;
  readonly getWorktreeDiff: (idOrThread: string) => Promise<WorktreeDiff>;
  readonly removeWorktree: (
    idOrThread: string,
    opts?: { force?: boolean; deleteBranch?: boolean },
  ) => Promise<ManagedWorktree>;
  readonly pruneWorktrees: (opts?: {
    mergedOnly?: boolean;
    olderThanDays?: number;
  }) => Promise<PruneWorktreesResult>;
  readonly openWorktreeIn: (
    path: string,
    target: "terminal" | "editor" | "finder",
  ) => Promise<void>;
  readonly setChannelProject: (
    channelId: string,
    projectPath: string | null,
  ) => Promise<void>;
  readonly inspectDirectoryGit: (path: string) => Promise<DirectoryGitInfo>;
  readonly pickDirectory: (defaultPath?: string) => Promise<string | null>;
  readonly forkSessionToTerminal: (input: {
    readonly channelId: string;
    readonly threadId: string;
    readonly identityId: string;
    readonly cols?: number;
    readonly rows?: number;
  }) => void;
  readonly openWorktreeShell: (worktreeId: string, channelId: string) => Promise<void>;
  readonly closeWorktreeShell: (terminalId: string) => Promise<void>;
  readonly switchTerminalToChat: (terminalId: string) => void;
  readonly openTerminalTab: (terminalId: string) => void;
  readonly setActiveTerminalId: (terminalId: string | null) => void;
  readonly closeTerminalPanel: () => void;
  readonly attachTerminal: (terminalId: string) => void;
  readonly detachTerminal: (terminalId: string) => void;
  readonly writeTerminal: (terminalId: string, dataBase64: string) => void;
  readonly resizeTerminal: (
    terminalId: string,
    cols: number,
    rows: number,
  ) => void;
  readonly subscribeTerminalOutput: (
    terminalId: string,
    listener: (dataBase64: string, isSnapshot: boolean) => void,
  ) => () => void;
}

const RelayPodContext = createContext<RelayPodContextValue | null>(null);

export function RelayPodProvider({ children }: { children: React.ReactNode }) {
  const runtimeRef = useRef<ManagedRuntime.ManagedRuntime<
    WorkspaceApi | HostApi,
    never
  > | null>(null);
  if (!runtimeRef.current) {
    runtimeRef.current = ManagedRuntime.make(buildAppLayer());
  }
  const runtime = runtimeRef.current;

  const [capabilities, setCapabilities] = useState<HostCapabilities>({
    localWorkspaces: isTauriRuntime(),
    agentRuntime: isTauriRuntime(),
    harnessDetection: isTauriRuntime(),
    worktrees: isTauriRuntime(),
  });
  const [workspaces, setWorkspaces] = useState<WorkspaceList>({
    active_workspace: "",
    workspaces: [],
  });
  const [state, setState] = useState<WorkspaceStoreState>(
    emptyWorkspaceStoreState,
  );
  const [activeChannelId, setActiveChannelId] = useState<string | null>(null);
  const [activeThreadId, setActiveThreadId] = useState<string | null>(null);
  const [threadParents, setThreadParents] = useState<
    Readonly<Record<string, Message>>
  >({});
  const [focusedMessage, setFocusedMessage] =
    useState<FocusedMessageTarget | null>(null);
  const focusSeqRef = useRef(0);
  const [runtimeSnapshots, setRuntimeSnapshots] = useState<
    Readonly<Record<string, RuntimeSnapshot>>
  >({});
  const [harnesses, setHarnesses] = useState<
    ReadonlyArray<HarnessWithAvailability>
  >(() => mergeHarnessAvailability([]));
  const [worktrees, setWorktrees] = useState<
    ReadonlyArray<ManagedWorktreeStatus>
  >([]);
  const [worktreeSettings, setWorktreeSettings] =
    useState<WorktreeSettingsDto | null>(null);
  const [channelProjects, setChannelProjects] = useState<
    Readonly<Record<string, string>>
  >({});
  const [harnessTerminals, setTerminalSessions] = useState<
    ReadonlyArray<TerminalSessionSummary>
  >([]);
  const [worktreeShells, setWorktreeShells] = useState<
    Readonly<Record<string, WorktreeShell>>
  >({});
  const [activeTerminalId, setActiveTerminalId] = useState<string | null>(null);
  const [terminalPanelOpen, setTerminalPanelOpen] = useState(false);
  const [switchingTerminalIds, setSwitchingTerminalIds] = useState<Set<string>>(
    () => new Set(),
  );
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const wsSenderRef = useRef<
    ((payload: Record<string, unknown>) => boolean) | null
  >(null);
  const terminalOutputListenersRef = useRef<
    Map<string, Set<(dataBase64: string, isSnapshot: boolean) => void>>
  >(new Map());

  const activeWorkspace = useMemo(
    () =>
      workspaces.workspaces.find((w) => w.id === workspaces.active_workspace) ??
      workspaces.workspaces[0] ??
      null,
    [workspaces],
  );

  const activeEndpoint = useMemo<WorkspaceEndpoint | null>(() => {
    if (!activeWorkspace?.url || !activeWorkspace?.token) return null;
    return { url: activeWorkspace.url, token: activeWorkspace.token };
  }, [activeWorkspace]);

  const runEffect = useCallback(
    <A, E>(eff: Effect.Effect<A, E, WorkspaceApi | HostApi>): Promise<A> =>
      runtime.runPromise(eff),
    [runtime],
  );

  const refreshRuntimeSnapshots = useCallback(async () => {
    try {
      const snaps = await runEffect(
        Effect.flatMap(HostApi, (h) => h.getRuntimeSnapshots()),
      );
      setRuntimeSnapshots(snaps);
    } catch {
      // ignore if unsupported
    }
  }, [runEffect]);

  // Initial host bootstrap: capabilities, workspaces, detected harnesses, runtime snapshots
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const result = await runEffect(
          Effect.gen(function* () {
            const host = yield* HostApi;
            const list = yield* host.listWorkspaces();
            const detected = yield* host
              .detectInstalledHarnesses()
              .pipe(Effect.orElseSucceed(() => []));
            const snaps = yield* host
              .getRuntimeSnapshots()
              .pipe(Effect.orElseSucceed(() => ({})));
            return {
              caps: host.capabilities,
              list,
              detected,
              snaps,
            };
          }),
        );
        if (cancelled) return;
        setCapabilities(result.caps);
        setWorkspaces(result.list);
        setHarnesses(mergeHarnessAvailability(result.detected));
        setRuntimeSnapshots(result.snaps);
      } catch (err) {
        if (!cancelled) {
          setErrorBanner(err instanceof Error ? err.message : String(err));
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [runEffect]);

  // Periodically refresh runtime snapshots on desktop
  useEffect(() => {
    if (!capabilities.agentRuntime) return;
    const timer = setInterval(() => {
      void refreshRuntimeSnapshots();
    }, 3000);
    return () => clearInterval(timer);
  }, [capabilities.agentRuntime, refreshRuntimeSnapshots]);

  const workspaceId = activeWorkspace?.id;
  const currentWorkspaceId = useRef(workspaceId);
  currentWorkspaceId.current = workspaceId;

  const terminalSessions = useMemo(
    () => [
      ...harnessTerminals,
      ...Object.values(worktreeShells)
        .filter((shell) => shell.workspaceId === workspaceId)
        .map((shell) => shell.session),
    ],
    [harnessTerminals, worktreeShells, workspaceId],
  );

  useEffect(() => {
    if (terminalSessions.length === 0) setTerminalPanelOpen(false);
  }, [terminalSessions.length]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let cancelled = false;
    let hydrating = true;
    const latestDuringHydration = new Map<string, TerminalSessionSummary>();

    const output = listen<[string, string, boolean]>(
      "worktree-shell-output",
      ({ payload: [id, data, isSnapshot] }) => {
        terminalOutputListenersRef.current.get(id)?.forEach((cb) => cb(data, isSnapshot));
      },
    );
    const state = listen<TerminalSessionSummary>(
      "worktree-shell-state",
      ({ payload: session }) => {
        if (cancelled) return;
        const id = session.terminal_id;
        if (hydrating) latestDuringHydration.set(id, session);
        setWorktreeShells((prev) => {
          const shell = prev[id];
          return shell ? { ...prev, [id]: { ...shell, session } } : prev;
        });
      },
    );

    void Promise.all([output, state])
      .then(() => invoke<WorktreeShell[]>("host_list_worktree_shells"))
      .then((shells) => {
        if (cancelled) return;
        const restored = Object.fromEntries(shells.map((shell) => {
          const id = shell.session.terminal_id;
          return [id, { ...shell, session: latestDuringHydration.get(id) ?? shell.session }];
        }));
        setWorktreeShells((prev) => ({ ...restored, ...prev }));
      })
      .catch((err) => {
        if (!cancelled) setErrorBanner(String(err));
      })
      .finally(() => {
        hydrating = false;
        latestDuringHydration.clear();
      });

    return () => {
      cancelled = true;
      void output.then((unlisten) => unlisten(), () => {});
      void state.then((unlisten) => unlisten(), () => {});
    };
  }, []);

  // Connect & hydrate whenever the active workspace endpoint changes
  useEffect(() => {
    setState(emptyWorkspaceStoreState());
    setActiveChannelId(null);
    setActiveThreadId(null);
    setThreadParents({});
    setFocusedMessage(null);
    setTerminalSessions([]);
    setActiveTerminalId(null);
    setTerminalPanelOpen(false);
    setSwitchingTerminalIds(new Set());
    wsSenderRef.current = null;

    if (!activeEndpoint) return;

    let cancelled = false;
    let wsFiber: Fiber.RuntimeFiber<void, unknown> | null = null;

    setState((prev) => ({ ...prev, connection: "connecting" }));

    void (async () => {
      try {
        const hydrated = await runEffect(
          Effect.gen(function* () {
            const api = yield* WorkspaceApi;
            const [me, channels, identities, unread] = yield* Effect.all(
              [
                api.me(activeEndpoint),
                api.listChannels(activeEndpoint, false),
                api.listIdentities(activeEndpoint),
                api.listUnread(activeEndpoint),
              ],
              { concurrency: "unbounded" },
            );
            const initialChannel = channels[0] ?? null;
            const messages = initialChannel
              ? yield* api.listChannelMessages(
                  activeEndpoint,
                  initialChannel.id,
                  50,
                )
              : [];
            return { me, channels, identities, unread, initialChannel, messages };
          }),
        );

        if (cancelled) return;
        setState((prev) => ({
          ...prev,
          connection: "connected",
          me: hydrated.me,
          channels: hydrated.channels,
          identities: hydrated.identities,
          unread: hydrated.unread,
          messagesByChannel: hydrated.initialChannel
            ? { [hydrated.initialChannel.id]: hydrated.messages }
            : {},
        }));
        if (hydrated.initialChannel) {
          const initialChannelId = hydrated.initialChannel.id;
          setActiveChannelId((prev) => prev ?? initialChannelId);
        }

        // Start supervised Effect WebSocket stream fiber
        wsFiber = runtime.runFork(
          Effect.gen(function* () {
            const api = yield* WorkspaceApi;
            const stream = api.streamEvents(activeEndpoint, {
              onStatus: (status) => {
                if (!cancelled) {
                  setState((prev) => ({ ...prev, connection: status }));
                }
              },
              onSender: (send) => {
                wsSenderRef.current = send;
              },
            });
            yield* Stream.runForEach(stream, (event) =>
              Effect.sync(() => {
                if (cancelled) return;
                switch (event.type) {
                  case "terminal.sessions_snapshot": {
                    setTerminalSessions(event.data);
                    setActiveTerminalId((prev) =>
                      prev && (prev.startsWith("worktree:") || event.data.some((t) => t.terminal_id === prev))
                        ? prev
                        : (event.data[0]?.terminal_id ?? null),
                    );
                    break;
                  }
                  case "terminal.state_changed": {
                    const { session, active } = event.data;
                    if (active) {
                      setTerminalSessions((prev) => {
                        const exists = prev.some(
                          (t) => t.terminal_id === session.terminal_id,
                        );
                        return exists
                          ? prev.map((t) =>
                              t.terminal_id === session.terminal_id
                                ? session
                                : t,
                            )
                          : [...prev, session];
                      });
                    } else {
                      setTerminalSessions((prev) => {
                        const remaining = prev.filter(
                          (t) => t.terminal_id !== session.terminal_id,
                        );
                        setActiveTerminalId((cur) =>
                          cur === session.terminal_id
                            ? (remaining[0]?.terminal_id ?? null)
                            : cur,
                        );
                        return remaining;
                      });
                      setSwitchingTerminalIds((prev) => {
                        if (!prev.has(session.terminal_id)) return prev;
                        const next = new Set(prev);
                        next.delete(session.terminal_id);
                        return next;
                      });
                    }
                    break;
                  }
                  case "terminal.output": {
                    const listeners = terminalOutputListenersRef.current.get(
                      event.data.terminal_id,
                    );
                    listeners?.forEach((cb) => cb(event.data.data_base64, false));
                    break;
                  }
                  case "terminal.buffer_snapshot": {
                    const listeners = terminalOutputListenersRef.current.get(
                      event.data.terminal_id,
                    );
                    listeners?.forEach((cb) => cb(event.data.data_base64, true));
                    break;
                  }
                  case "terminal.error": {
                    setErrorBanner(event.data.message);
                    setSwitchingTerminalIds((prev) => {
                      if (!prev.has(event.data.terminal_id)) return prev;
                      const next = new Set(prev);
                      next.delete(event.data.terminal_id);
                      return next;
                    });
                    break;
                  }
                  default: {
                    setState((prev) => applyWsEvent(prev, event));
                    break;
                  }
                }
              }),
            );
          }),
        );
      } catch (err) {
        if (!cancelled) {
          setState((prev) => ({ ...prev, connection: "reconnecting" }));
          setErrorBanner(
            err instanceof Error ? err.message : "Failed to connect workspace",
          );
        }
      }
    })();

    return () => {
      cancelled = true;
      if (wsFiber) {
        void runtime.runPromise(Fiber.interrupt(wsFiber));
      }
    };
  }, [activeEndpoint, runEffect, runtime]);

  const selectWorkspace = useCallback(
    async (workspaceId: string) => {
      const updated = await runEffect(
        Effect.flatMap(HostApi, (h) => h.setActiveWorkspace(workspaceId)),
      );
      setWorkspaces(updated);
    },
    [runEffect],
  );

  const createLocalWorkspace = useCallback(
    async (input: CreateLocalWorkspaceInput) => {
      const created = await runEffect(
        Effect.flatMap(HostApi, (h) => h.createLocalWorkspace(input)),
      );
      const updated = await runEffect(
        Effect.flatMap(HostApi, (h) => h.setActiveWorkspace(created.id)),
      );
      setWorkspaces(updated);
    },
    [runEffect],
  );

  const addRemoteWorkspace = useCallback(
    async (input: AddRemoteWorkspaceInput) => {
      const added = await runEffect(
        Effect.flatMap(HostApi, (h) => h.addRemoteWorkspace(input)),
      );
      const updated = await runEffect(
        Effect.flatMap(HostApi, (h) => h.setActiveWorkspace(added.id)),
      );
      setWorkspaces(updated);
    },
    [runEffect],
  );

  const removeWorkspace = useCallback(
    async (workspaceId: string, deleteLocalData = false) => {
      const updated = await runEffect(
        Effect.flatMap(HostApi, (h) =>
          h.removeWorkspace(workspaceId, deleteLocalData),
        ),
      );
      setWorkspaces(updated);
    },
    [runEffect],
  );

  const selectChannel = useCallback(
    async (channelId: string) => {
      setActiveChannelId(channelId);
      setActiveThreadId(null);
      setFocusedMessage(null);
      if (!activeEndpoint) return;
      try {
        const msgs = await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            api.listChannelMessages(activeEndpoint, channelId, 50),
          ),
        );
        setState((prev) => ({
          ...prev,
          messagesByChannel: { ...prev.messagesByChannel, [channelId]: msgs },
        }));
      } catch (err) {
        setErrorBanner(err instanceof Error ? err.message : String(err));
      }
    },
    [activeEndpoint, runEffect],
  );

  const openThread = useCallback(
    async (messageId: string) => {
      setActiveThreadId(messageId);
      setFocusedMessage(null);
      if (!activeEndpoint) return;
      try {
        const view = await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            api.getThread(activeEndpoint, messageId),
          ),
        );
        setThreadParents((prev) => ({ ...prev, [view.parent.id]: view.parent }));
        setState((prev) => ({
          ...prev,
          repliesByParent: {
            ...prev.repliesByParent,
            [view.parent.id]: view.replies,
          },
        }));
      } catch (err) {
        setErrorBanner(err instanceof Error ? err.message : String(err));
      }
    },
    [activeEndpoint, runEffect],
  );

  const jumpToMessage = useCallback(
    async (
      channelId: string,
      messageId: string,
      parentId?: string | null,
    ) => {
      const threadId = parentId ?? messageId;
      focusSeqRef.current += 1;
      setActiveChannelId(channelId);
      setActiveThreadId(threadId);
      setFocusedMessage({
        channelId,
        threadId,
        messageId,
        seq: focusSeqRef.current,
      });
      if (!activeEndpoint) return;
      try {
        const [msgs, view] = await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            Effect.all(
              [
                api.listChannelMessages(activeEndpoint, channelId, 50),
                api.getThread(activeEndpoint, threadId),
              ],
              { concurrency: "unbounded" },
            ),
          ),
        );
        setThreadParents((prev) => ({ ...prev, [view.parent.id]: view.parent }));
        setState((prev) => ({
          ...prev,
          messagesByChannel: { ...prev.messagesByChannel, [channelId]: msgs },
          repliesByParent: {
            ...prev.repliesByParent,
            [view.parent.id]: view.replies,
          },
        }));
      } catch (err) {
        setErrorBanner(err instanceof Error ? err.message : String(err));
      }
    },
    [activeEndpoint, runEffect],
  );

  const searchMessages = useCallback(
    async (input: SearchMessagesInput): Promise<ReadonlyArray<SearchHit>> => {
      if (!activeEndpoint) return [];
      return runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.searchMessages(activeEndpoint, input),
        ),
      );
    },
    [activeEndpoint, runEffect],
  );

  const clearFocusedMessage = useCallback(() => setFocusedMessage(null), []);

  const closeThread = useCallback(() => {
    setActiveThreadId(null);
    setFocusedMessage(null);
  }, []);

  const createChannel = useCallback(
    async (input: CreateChannelInput) => {
      if (!activeEndpoint) return;
      const ch = await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.createChannel(activeEndpoint, input),
        ),
      );
      setState((prev) => applyWsEvent(prev, { type: "channel.created", data: ch }));
      setActiveChannelId(ch.id);
    },
    [activeEndpoint, runEffect],
  );

  const deleteChannel = useCallback(
    async (channelId: string) => {
      if (!activeEndpoint) return;
      try {
        await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            api.deleteChannel(activeEndpoint, channelId),
          ),
        );
        setState((prev) =>
          applyWsEvent(prev, {
            type: "channel.deleted",
            data: { channel_id: channelId, unread_removed: {} },
          }),
        );
      } catch (err) {
        setErrorBanner(
          err instanceof Error ? err.message : "Failed to delete channel",
        );
        throw err;
      }
    },
    [activeEndpoint, runEffect],
  );

  // If the active channel disappears (deleted or archived), switch to the next available channel.
  // Wait until initial workspace hydration completes (`state.me !== null`) so a channel selected
  // during startup is never cleared while the channel list is still loading.
  useEffect(() => {
    if (!activeChannelId || state.me === null) return;
    if (state.channels.some((c) => c.id === activeChannelId)) return;
    const nextChannel = state.channels[0] ?? null;
    setActiveThreadId(null);
    setFocusedMessage(null);
    if (nextChannel) {
      void selectChannel(nextChannel.id);
    } else {
      setActiveChannelId(null);
    }
  }, [activeChannelId, state.channels, state.me, selectChannel]);

  const createAgent = useCallback(
    async (input: CreateIdentityInput, runLocally: boolean) => {
      if (!activeEndpoint || !activeWorkspace) return;
      const created = await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.createIdentity(activeEndpoint, input),
        ),
      );
      if (runLocally && capabilities.agentRuntime) {
        await runEffect(
          Effect.gen(function* () {
            const host = yield* HostApi;
            yield* host.upsertRuntimeAgentToken(
              activeWorkspace.id,
              created.identity.handle,
              created.token,
            );
            yield* host.startOrReloadRuntime(activeWorkspace.id);
          }),
        );
        void refreshRuntimeSnapshots();
      }
    },
    [
      activeEndpoint,
      activeWorkspace,
      capabilities.agentRuntime,
      refreshRuntimeSnapshots,
      runEffect,
    ],
  );

  const updateAgent = useCallback(
    async (identityId: string, input: UpdateIdentityInput) => {
      if (!activeEndpoint) return;
      await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.updateIdentity(activeEndpoint, identityId, input),
        ),
      );
    },
    [activeEndpoint, runEffect],
  );

  const deleteIdentity = useCallback(
    async (identityId: string) => {
      if (!activeEndpoint) return;
      await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.deleteIdentity(activeEndpoint, identityId),
        ),
      );
    },
    [activeEndpoint, runEffect],
  );

  const sendMessage = useCallback(
    async (channelId: string, body: string, parentId?: string | null) => {
      if (!activeEndpoint) return;
      const trimmed = body.trim();
      if (!trimmed) return;
      const draftKey = parentId
        ? threadDraftKey(parentId)
        : channelDraftKey(channelId);
      try {
        const posted = await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            api.postMessage(activeEndpoint, channelId, {
              body: trimmed,
              parent_id: parentId ?? null,
            }),
          ),
        );
        setState((prev) =>
          setDraft(
            applyWsEvent(prev, { type: "message.created", data: posted }),
            draftKey,
            "",
          ),
        );
      } catch (err) {
        // Preserve draft on failure
        setErrorBanner(
          err instanceof Error ? err.message : "Failed to send message",
        );
        throw err;
      }
    },
    [activeEndpoint, runEffect],
  );

  const deleteMessage = useCallback(
    async (messageId: string) => {
      if (!activeEndpoint) return;
      await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.deleteMessage(activeEndpoint, messageId),
        ),
      );
    },
    [activeEndpoint, runEffect],
  );

  const ackUnread = useCallback(
    async (unreadId: string) => {
      if (!activeEndpoint) return;
      try {
        await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            api.ackUnread(activeEndpoint, unreadId),
          ),
        );
      } catch (err) {
        setErrorBanner(
          err instanceof Error ? err.message : "Failed to acknowledge message",
        );
      }
    },
    [activeEndpoint, runEffect],
  );

  const ackUnreadBatch = useCallback(
    async (unreadIds: ReadonlyArray<string>) => {
      if (!activeEndpoint) return;
      const failures = await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.ackUnreadBatch(activeEndpoint, unreadIds),
        ),
      );
      const [firstFailure] = failures;
      if (firstFailure) {
        const noun = failures.length === 1 ? "message" : "messages";
        setErrorBanner(
          `Could not acknowledge ${failures.length} ${noun}. ${firstFailure.message}`,
        );
      }
    },
    [activeEndpoint, runEffect],
  );

  const unackMessage = useCallback(
    async (messageId: string) => {
      if (!activeEndpoint) return;
      try {
        await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            api.unackMessage(activeEndpoint, messageId),
          ),
        );
      } catch (err) {
        setErrorBanner(
          err instanceof Error
            ? err.message
            : "Failed to mark message as un-acked",
        );
      }
    },
    [activeEndpoint, runEffect],
  );

  const resolveApproval = useCallback(
    async (requestId: string, decision: ApprovalDecision) => {
      if (!activeEndpoint) return;
      await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.resolveApproval(activeEndpoint, requestId, decision),
        ),
      );
    },
    [activeEndpoint, runEffect],
  );

  const updateDraft = useCallback<RelayPodContextValue["updateDraft"]>(
    (key, value) => {
      setState((prev) => {
        const current = prev.drafts[key] ?? "";
        const next = typeof value === "function" ? value(current) : value;
        return next === current ? prev : setDraft(prev, key, next);
      });
    },
    [],
  );

  const startOrReloadRuntime = useCallback(
    async (workspaceId: string) => {
      await runEffect(
        Effect.flatMap(HostApi, (h) => h.startOrReloadRuntime(workspaceId)),
      );
      await refreshRuntimeSnapshots();
    },
    [refreshRuntimeSnapshots, runEffect],
  );

  const openLogsFolder = useCallback(
    () => runEffect(Effect.flatMap(HostApi, (h) => h.openLogsFolder())),
    [runEffect],
  );

  const desktopExternalLinkOpener = useMemo(
    () =>
      isTauriRuntime()
        ? (url: string) => {
            void runEffect(
              Effect.flatMap(HostApi, (h) => h.openExternalUrl(url)),
            ).catch((err: unknown) => {
              setErrorBanner(
                err instanceof Error
                  ? err.message
                  : `Failed to open external link: ${String(err)}`,
              );
            });
          }
        : null,
    [runEffect],
  );

  const stopRuntimeAgent = useCallback(
    async (workspaceId: string, tokenName: string) => {
      await runEffect(
        Effect.flatMap(HostApi, (h) =>
          h.stopRuntimeAgent(workspaceId, tokenName),
        ),
      );
      await refreshRuntimeSnapshots();
    },
    [refreshRuntimeSnapshots, runEffect],
  );

  const sendWs = useCallback((payload: Record<string, unknown>) => {
    const sender = wsSenderRef.current;
    if (!sender || !sender(payload)) {
      setErrorBanner("Not connected to workspace WebSocket");
      return false;
    }
    return true;
  }, []);

  const forkSessionToTerminal = useCallback(
    (input: {
      readonly channelId: string;
      readonly threadId: string;
      readonly identityId: string;
      readonly cols?: number;
      readonly rows?: number;
    }) => {
      const terminalId = `${input.identityId}:${input.threadId}`;
      const ok = sendWs({
        type: "terminal_open",
        terminal_id: terminalId,
        identity_id: input.identityId,
        channel_id: input.channelId,
        thread_id: input.threadId,
        cols: input.cols ?? 100,
        rows: input.rows ?? 28,
      });
      if (ok) {
        setActiveTerminalId(terminalId);
        setTerminalPanelOpen(true);
      }
    },
    [sendWs],
  );

  const openWorktreeShell = useCallback(
    async (worktreeId: string, channelId: string) => {
      if (!workspaceId) throw new Error("No active workspace");
      const session = await invoke<TerminalSessionSummary>("host_open_worktree_shell", {
        workspaceId, worktreeId, channelId,
      });
      setWorktreeShells((prev) => ({
        ...prev,
        [session.terminal_id]: { workspaceId, session },
      }));
      if (currentWorkspaceId.current === workspaceId) {
        setActiveTerminalId(session.terminal_id);
        setTerminalPanelOpen(true);
      }
    },
    [workspaceId],
  );

  const forgetWorktreeShells = useCallback((terminalIds: readonly string[]) => {
    if (terminalIds.length === 0) return;
    setWorktreeShells((prev) => {
      const next = { ...prev };
      for (const id of terminalIds) delete next[id];
      return next;
    });
    setActiveTerminalId((prev) => prev && terminalIds.includes(prev) ? null : prev);
  }, []);

  const closeWorktreeShell = useCallback(async (terminalId: string) => {
    try {
      await invoke("host_worktree_shell_io", { terminalId, operation: { type: "close" } });
    } catch (err) {
      setErrorBanner(String(err));
      return;
    }
    forgetWorktreeShells([terminalId]);
  }, [forgetWorktreeShells]);

  const switchTerminalToChat = useCallback(
    (terminalId: string) => {
      setSwitchingTerminalIds((prev) => {
        const next = new Set(prev);
        next.add(terminalId);
        return next;
      });
      if (
        !sendWs({
          type: "terminal_switch_to_chat",
          terminal_id: terminalId,
        })
      ) {
        setSwitchingTerminalIds((prev) => {
          const next = new Set(prev);
          next.delete(terminalId);
          return next;
        });
      }
    },
    [sendWs],
  );

  const openTerminalTab = useCallback(
    (terminalId: string) => {
      const existing = terminalSessions.find(
        (t) => t.terminal_id === terminalId,
      );
      if (existing && !existing.alive && existing.harness !== "shell") {
        forkSessionToTerminal({
          channelId: existing.channel_id,
          threadId: existing.thread_id,
          identityId: existing.identity_id,
        });
        return;
      }
      setActiveTerminalId(terminalId);
      setTerminalPanelOpen(true);
    },
    [terminalSessions, forkSessionToTerminal],
  );

  const closeTerminalPanel = useCallback(() => {
    setTerminalPanelOpen(false);
  }, []);

  const attachTerminal = useCallback(
    (terminalId: string) => {
      if (terminalId.startsWith("worktree:")) {
        void invoke("host_worktree_shell_io", { terminalId, operation: { type: "buffer" } })
          .catch((err) => setErrorBanner(String(err)));
        return;
      }
      wsSenderRef.current?.({
        type: "terminal_attach",
        terminal_id: terminalId,
      });
    },
    [],
  );

  const detachTerminal = useCallback((terminalId: string) => {
    if (terminalId.startsWith("worktree:")) return;
    wsSenderRef.current?.({
      type: "terminal_detach",
      terminal_id: terminalId,
    });
  }, []);

  const writeTerminal = useCallback(
    (terminalId: string, dataBase64: string) => {
      if (terminalId.startsWith("worktree:")) {
        void invoke("host_worktree_shell_io", {
          terminalId, operation: { type: "input", data_base64: dataBase64 },
        }).catch((err) => setErrorBanner(String(err)));
        return;
      }
      wsSenderRef.current?.({
        type: "terminal_input",
        terminal_id: terminalId,
        data_base64: dataBase64,
      });
    },
    [],
  );

  const resizeTerminal = useCallback(
    (terminalId: string, cols: number, rows: number) => {
      if (terminalId.startsWith("worktree:")) {
        void invoke("host_worktree_shell_io", {
          terminalId, operation: { type: "resize", cols, rows },
        }).catch((err) => setErrorBanner(String(err)));
        return;
      }
      wsSenderRef.current?.({
        type: "terminal_resize",
        terminal_id: terminalId,
        cols,
        rows,
      });
    },
    [],
  );

  const subscribeTerminalOutput = useCallback(
    (
      terminalId: string,
      listener: (dataBase64: string, isSnapshot: boolean) => void,
    ) => {
      let set = terminalOutputListenersRef.current.get(terminalId);
      if (!set) {
        set = new Set();
        terminalOutputListenersRef.current.set(terminalId, set);
      }
      set.add(listener);
      return () => {
        const cur = terminalOutputListenersRef.current.get(terminalId);
        if (cur) {
          cur.delete(listener);
          if (cur.size === 0) {
            terminalOutputListenersRef.current.delete(terminalId);
          }
        }
      };
    },
    [],
  );

  const worktreeRefreshSequence = useRef(0);
  const refreshWorktrees = useCallback(async () => {
    const wsId = activeWorkspace?.id;
    const sequence = ++worktreeRefreshSequence.current;
    if (!wsId || !capabilities.worktrees) {
      setWorktrees([]);
      return;
    }
    try {
      const list = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) => host.listWorktrees(wsId)),
      );
      if (
        currentWorkspaceId.current === wsId &&
        worktreeRefreshSequence.current === sequence
      ) {
        setWorktrees(list);
      }
    } catch {
      // ignore transient host errors
    }
  }, [activeWorkspace?.id, capabilities.worktrees, runtime]);

  const refreshWorktreeSettings = useCallback(async () => {
    const wsId = activeWorkspace?.id;
    if (!wsId || !capabilities.worktrees) {
      setWorktreeSettings(null);
      return;
    }
    try {
      const cfg = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) => host.getWorktreeSettings(wsId)),
      );
      setWorktreeSettings(cfg);
    } catch {
      // ignore
    }
  }, [activeWorkspace?.id, capabilities.worktrees, runtime]);

  const refreshChannelProjects = useCallback(async () => {
    const wsId = activeWorkspace?.id;
    if (!wsId || !capabilities.worktrees) {
      setChannelProjects({});
      return;
    }
    try {
      const map = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) => host.getChannelProjects(wsId)),
      );
      setChannelProjects(map);
    } catch {
      // ignore
    }
  }, [activeWorkspace?.id, capabilities.worktrees, runtime]);

  useEffect(() => {
    void refreshWorktrees();
    void refreshWorktreeSettings();
    void refreshChannelProjects();
  }, [
    activeWorkspace?.id,
    refreshWorktrees,
    refreshWorktreeSettings,
    refreshChannelProjects,
  ]);

  const updateWorktreeSettings = useCallback(
    async (input: UpdateWorktreeSettingsInput): Promise<WorktreeSettingsDto> => {
      const wsId = activeWorkspace?.id;
      if (!wsId) {
        throw new Error("No active workspace");
      }
      const updated = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) =>
          host.updateWorktreeSettings(wsId, input),
        ),
      );
      setWorktreeSettings(updated);
      return updated;
    },
    [activeWorkspace?.id, runtime],
  );

  const createWorktree = useCallback(
    async (input: CreateWorktreeInput): Promise<ManagedWorktree> => {
      const wsId = activeWorkspace?.id;
      if (!wsId) {
        throw new Error("No active workspace");
      }
      const created = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) => host.createWorktree(wsId, input)),
      );
      await refreshWorktrees();
      return created;
    },
    [activeWorkspace?.id, refreshWorktrees, runtime],
  );

  const getWorktreeDiff = useCallback(
    async (idOrThread: string): Promise<WorktreeDiff> => {
      const wsId = activeWorkspace?.id;
      if (!wsId) {
        throw new Error("No active workspace");
      }
      return runtime.runPromise(
        Effect.flatMap(HostApi, (host) =>
          host.getWorktreeDiff(wsId, idOrThread),
        ),
      );
    },
    [activeWorkspace?.id, runtime],
  );

  const removeWorktree = useCallback(
    async (
      idOrThread: string,
      opts?: { force?: boolean; deleteBranch?: boolean },
    ): Promise<ManagedWorktree> => {
      const wsId = activeWorkspace?.id;
      if (!wsId) {
        throw new Error("No active workspace");
      }
      const removed = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) =>
          host.removeWorktree(wsId, idOrThread, opts),
        ),
      );
      forgetWorktreeShells([`worktree:${removed.id}`]);
      await refreshWorktrees();
      return removed;
    },
    [activeWorkspace?.id, forgetWorktreeShells, refreshWorktrees, runtime],
  );

  const pruneWorktrees = useCallback(
    async (opts?: {
      mergedOnly?: boolean;
      olderThanDays?: number;
    }): Promise<PruneWorktreesResult> => {
      const wsId = activeWorkspace?.id;
      if (!wsId) {
        throw new Error("No active workspace");
      }
      const res = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) => host.pruneWorktrees(wsId, opts)),
      );
      forgetWorktreeShells(res.removed_ids.map((id) => `worktree:${id}`));
      await refreshWorktrees();
      return res;
    },
    [activeWorkspace?.id, forgetWorktreeShells, refreshWorktrees, runtime],
  );

  const openWorktreeIn = useCallback(
    async (
      path: string,
      target: "terminal" | "editor" | "finder",
    ): Promise<void> => {
      await runtime.runPromise(
        Effect.flatMap(HostApi, (host) => host.openWorktreeIn(path, target)),
      );
    },
    [runtime],
  );

  const setChannelProject = useCallback(
    async (channelId: string, projectPath: string | null): Promise<void> => {
      const wsId = activeWorkspace?.id;
      if (!wsId) {
        throw new Error("No active workspace");
      }
      const next = await runtime.runPromise(
        Effect.flatMap(HostApi, (host) =>
          host.setChannelProject(wsId, channelId, projectPath),
        ),
      );
      setChannelProjects(next);
    },
    [activeWorkspace?.id, runtime],
  );

  const inspectDirectoryGit = useCallback(
    async (path: string): Promise<DirectoryGitInfo> => {
      return runtime.runPromise(
        Effect.flatMap(HostApi, (host) => host.inspectDirectoryGit(path)),
      );
    },
    [runtime],
  );

  const pickDirectory = useCallback(
    async (defaultPath?: string): Promise<string | null> => {
      try {
        return await runtime.runPromise(
          Effect.flatMap(HostApi, (host) => host.pickDirectory(defaultPath)),
        );
      } catch {
        return null;
      }
    },
    [runtime],
  );

  const value = useMemo<RelayPodContextValue>(
    () => ({
      capabilities,
      workspaces,
      activeWorkspace,
      state,
      activeChannelId,
      activeThreadId,
      threadParents,
      focusedMessage,
      runtimeSnapshots,
      harnesses,
      worktrees,
      worktreeSettings,
      channelProjects,
      terminalSessions,
      activeTerminalId,
      terminalPanelOpen,
      switchingTerminalIds,
      errorBanner,
      clearError: () => setErrorBanner(null),
      selectWorkspace,
      createLocalWorkspace,
      addRemoteWorkspace,
      removeWorkspace,
      selectChannel,
      openThread,
      jumpToMessage,
      searchMessages,
      clearFocusedMessage,
      closeThread,
      createChannel,
      deleteChannel,
      createAgent,
      updateAgent,
      deleteIdentity,
      sendMessage,
      deleteMessage,
      ackUnread,
      ackUnreadBatch,
      unackMessage,
      resolveApproval,
      updateDraft,
      startOrReloadRuntime,
      openLogsFolder,
      stopRuntimeAgent,
      refreshRuntimeSnapshots,
      refreshWorktrees,
      refreshWorktreeSettings,
      updateWorktreeSettings,
      createWorktree,
      getWorktreeDiff,
      removeWorktree,
      pruneWorktrees,
      openWorktreeIn,
      setChannelProject,
      inspectDirectoryGit,
      pickDirectory,
      forkSessionToTerminal,
      openWorktreeShell,
      closeWorktreeShell,
      switchTerminalToChat,
      openTerminalTab,
      setActiveTerminalId,
      closeTerminalPanel,
      attachTerminal,
      detachTerminal,
      writeTerminal,
      resizeTerminal,
      subscribeTerminalOutput,
    }),
    [
      capabilities,
      workspaces,
      activeWorkspace,
      state,
      activeChannelId,
      activeThreadId,
      threadParents,
      focusedMessage,
      runtimeSnapshots,
      harnesses,
      worktrees,
      worktreeSettings,
      channelProjects,
      terminalSessions,
      activeTerminalId,
      terminalPanelOpen,
      switchingTerminalIds,
      errorBanner,
      selectWorkspace,
      createLocalWorkspace,
      addRemoteWorkspace,
      removeWorkspace,
      selectChannel,
      openThread,
      jumpToMessage,
      searchMessages,
      clearFocusedMessage,
      closeThread,
      createChannel,
      deleteChannel,
      createAgent,
      updateAgent,
      deleteIdentity,
      sendMessage,
      deleteMessage,
      ackUnread,
      ackUnreadBatch,
      unackMessage,
      resolveApproval,
      updateDraft,
      startOrReloadRuntime,
      openLogsFolder,
      stopRuntimeAgent,
      refreshRuntimeSnapshots,
      refreshWorktrees,
      refreshWorktreeSettings,
      updateWorktreeSettings,
      createWorktree,
      getWorktreeDiff,
      removeWorktree,
      pruneWorktrees,
      openWorktreeIn,
      setChannelProject,
      inspectDirectoryGit,
      pickDirectory,
      forkSessionToTerminal,
      openWorktreeShell,
      closeWorktreeShell,
      switchTerminalToChat,
      openTerminalTab,
      closeTerminalPanel,
      attachTerminal,
      detachTerminal,
      writeTerminal,
      resizeTerminal,
      subscribeTerminalOutput,
    ],
  );

  return (
    <RelayPodContext.Provider value={value}>
      <ExternalLinkOpenerContext.Provider value={desktopExternalLinkOpener}>
        {children}
      </ExternalLinkOpenerContext.Provider>
    </RelayPodContext.Provider>
  );
}

export function useRelayPod(): RelayPodContextValue {
  const ctx = useContext(RelayPodContext);
  if (!ctx) {
    throw new Error("useRelayPod must be used within RelayPodProvider");
  }
  return ctx;
}

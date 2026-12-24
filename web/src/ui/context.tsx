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
import { Effect, Fiber, Layer, ManagedRuntime, Stream } from "effect";
import {
  type AddRemoteWorkspaceInput,
  applyWsEvent,
  type ApprovalDecision,
  channelDraftKey,
  type CreateChannelInput,
  type CreateIdentityInput,
  type CreateLocalWorkspaceInput,
  emptyWorkspaceStoreState,
  type HarnessWithAvailability,
  HostApi,
  type HostCapabilities,
  makeBrowserHostLayer,
  makeTauriHostLayer,
  mergeHarnessAvailability,
  type RuntimeSnapshot,
  setDraft,
  threadDraftKey,
  type UpdateIdentityInput,
  WorkspaceApi,
  WorkspaceApiLive,
  type WorkspaceEndpoint,
  type WorkspaceList,
  type WorkspaceStoreState,
  type WorkspaceSummary,
} from "../api/index.js";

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

export interface RelayPodContextValue {
  readonly capabilities: HostCapabilities;
  readonly workspaces: WorkspaceList;
  readonly activeWorkspace: WorkspaceSummary | null;
  readonly state: WorkspaceStoreState;
  readonly activeChannelId: string | null;
  readonly activeThreadId: string | null;
  readonly runtimeSnapshots: Readonly<Record<string, RuntimeSnapshot>>;
  readonly harnesses: ReadonlyArray<HarnessWithAvailability>;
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
  readonly closeThread: () => void;
  readonly createChannel: (input: CreateChannelInput) => Promise<void>;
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
  readonly resolveApproval: (
    requestId: string,
    decision: ApprovalDecision,
  ) => Promise<void>;
  readonly updateDraft: (key: string, value: string) => void;
  readonly startOrReloadRuntime: (workspaceId: string) => Promise<void>;
  readonly stopRuntime: (workspaceId: string) => Promise<void>;
  readonly stopRuntimeAgent: (
    workspaceId: string,
    tokenName: string,
  ) => Promise<void>;
  readonly refreshRuntimeSnapshots: () => Promise<void>;
  readonly focusHerdrPane: (paneId: string) => Promise<void>;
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
  const [runtimeSnapshots, setRuntimeSnapshots] = useState<
    Readonly<Record<string, RuntimeSnapshot>>
  >({});
  const [harnesses, setHarnesses] = useState<
    ReadonlyArray<HarnessWithAvailability>
  >(() => mergeHarnessAvailability([]));
  const [errorBanner, setErrorBanner] = useState<string | null>(null);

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

  // Connect & hydrate whenever the active workspace endpoint changes
  useEffect(() => {
    setState(emptyWorkspaceStoreState());
    setActiveChannelId(null);
    setActiveThreadId(null);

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
          setActiveChannelId(hydrated.initialChannel.id);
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
            });
            yield* Stream.runForEach(stream, (event) =>
              Effect.sync(() => {
                if (!cancelled) {
                  setState((prev) => applyWsEvent(prev, event));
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
      if (!activeEndpoint) return;
      try {
        const view = await runEffect(
          Effect.flatMap(WorkspaceApi, (api) =>
            api.getThread(activeEndpoint, messageId),
          ),
        );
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

  const closeThread = useCallback(() => setActiveThreadId(null), []);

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
      await runEffect(
        Effect.flatMap(WorkspaceApi, (api) =>
          api.ackUnread(activeEndpoint, unreadId),
        ),
      );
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

  const updateDraft = useCallback((key: string, value: string) => {
    setState((prev) => setDraft(prev, key, value));
  }, []);

  const startOrReloadRuntime = useCallback(
    async (workspaceId: string) => {
      await runEffect(
        Effect.flatMap(HostApi, (h) => h.startOrReloadRuntime(workspaceId)),
      );
      await refreshRuntimeSnapshots();
    },
    [refreshRuntimeSnapshots, runEffect],
  );

  const stopRuntime = useCallback(
    async (workspaceId: string) => {
      await runEffect(
        Effect.flatMap(HostApi, (h) => h.stopRuntime(workspaceId)),
      );
      await refreshRuntimeSnapshots();
    },
    [refreshRuntimeSnapshots, runEffect],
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

  const focusHerdrPane = useCallback(
    async (paneId: string) => {
      await runEffect(
        Effect.flatMap(HostApi, (h) => h.focusHerdrPane(paneId)),
      );
    },
    [runEffect],
  );

  const value = useMemo<RelayPodContextValue>(
    () => ({
      capabilities,
      workspaces,
      activeWorkspace,
      state,
      activeChannelId,
      activeThreadId,
      runtimeSnapshots,
      harnesses,
      errorBanner,
      clearError: () => setErrorBanner(null),
      selectWorkspace,
      createLocalWorkspace,
      addRemoteWorkspace,
      removeWorkspace,
      selectChannel,
      openThread,
      closeThread,
      createChannel,
      createAgent,
      updateAgent,
      deleteIdentity,
      sendMessage,
      deleteMessage,
      ackUnread,
      resolveApproval,
      updateDraft,
      startOrReloadRuntime,
      stopRuntime,
      stopRuntimeAgent,
      refreshRuntimeSnapshots,
      focusHerdrPane,
    }),
    [
      capabilities,
      workspaces,
      activeWorkspace,
      state,
      activeChannelId,
      activeThreadId,
      runtimeSnapshots,
      harnesses,
      errorBanner,
      selectWorkspace,
      createLocalWorkspace,
      addRemoteWorkspace,
      removeWorkspace,
      selectChannel,
      openThread,
      closeThread,
      createChannel,
      createAgent,
      updateAgent,
      deleteIdentity,
      sendMessage,
      deleteMessage,
      ackUnread,
      resolveApproval,
      updateDraft,
      startOrReloadRuntime,
      stopRuntime,
      stopRuntimeAgent,
      refreshRuntimeSnapshots,
      focusHerdrPane,
    ],
  );

  return (
    <RelayPodContext.Provider value={value}>{children}</RelayPodContext.Provider>
  );
}

export function useRelayPod(): RelayPodContextValue {
  const ctx = useContext(RelayPodContext);
  if (!ctx) {
    throw new Error("useRelayPod must be used within RelayPodProvider");
  }
  return ctx;
}

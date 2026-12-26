import { Effect, Schema } from "effect";
import { describe, expect, it } from "vitest";
import {
  applyWsEvent,
  buildWsUrl,
  channelDraftKey,
  emptyWorkspaceStoreState,
  getSupportedEfforts,
  HostApi,
  makeBrowserHostLayer,
  makeTauriHostLayer,
  makeWorkspaceApi,
  mergeHarnessAvailability,
  setDraft,
  WsEventSchema,
} from "./index.js";

describe("Effect-TS Schemas & Harness Catalog", () => {
  it("decodes WsEvent payloads matching relaypod-core JSON", () => {
    const activity = Schema.decodeUnknownSync(WsEventSchema)({
      type: "activity.changed",
      data: {
        identity_id: "id-1",
        handle: "codex",
        channel_id: "ch-1",
        thread_id: "t-1",
        active: true,
      },
    });
    expect(activity.type).toBe("activity.changed");
    if (activity.type === "activity.changed") {
      expect(activity.data.state).toBe("working");
    }

    const approval = Schema.decodeUnknownSync(WsEventSchema)({
      type: "approval.requested",
      data: {
        request_id: "req-1",
        identity_id: "id-1",
        handle: "codex",
        channel_id: "ch-1",
        thread_id: null,
        summary: "Run cargo test",
      },
    });
    expect(approval.type).toBe("approval.requested");
  });

  it("applies pending counts per identity and preserves them through identity updates", () => {
    const alice = {
      id: "u1",
      handle: "alice",
      kind: "human" as const,
      owner_id: null,
      created_at: 0,
      unread_count: 0,
      online: true,
      busy: false,
      is_admin: false,
    };
    const agent = {
      ...alice,
      id: "a1",
      kind: "agent" as const,
      handle: "joel",
      owner_id: alice.id,
      unread_count: 3,
      pending_unread_count: 3,
    };
    const initial = { ...emptyWorkspaceStoreState(), identities: [alice, agent] };
    const snapshot = Schema.decodeUnknownSync(WsEventSchema)({
      type: "unread.pending_counts",
      data: { counts: { u1: 0, a1: 2 } },
    });
    const hydrated = applyWsEvent(initial, snapshot);
    const state = applyWsEvent(hydrated, {
      type: "identity.updated",
      data: { ...agent, handle: "bot", pending_unread_count: undefined },
    });

    expect(state.identities.map((i) => [i.handle, i.pending_unread_count])).toEqual([
      ["alice", 0],
      ["bot", 2],
    ]);
    expect(state.identities.find((i) => i.id === agent.id)?.unread_count).toBe(3);
  });

  it("merges PATH harness detection with curated models & effort levels", () => {
    const merged = mergeHarnessAvailability([
      { id: "claude", binary: "claude", installed: true, path: "/usr/local/bin/claude" },
      { id: "codex", binary: "codex", installed: false, path: null },
    ]);
    const claude = merged.find((h) => h.id === "claude");
    const codex = merged.find((h) => h.id === "codex");
    expect(claude?.installed).toBe(true);
    expect(claude?.path).toBe("/usr/local/bin/claude");
    expect(codex?.installed).toBe(false);
    expect(getSupportedEfforts("claude", "claude-opus-4-6")).toEqual([
      "low",
      "medium",
      "high",
      "max",
    ]);
    expect(getSupportedEfforts("gemini", "gemini-2.5-pro")).toEqual([
      "low",
      "medium",
      "high",
    ]);
    expect(merged.some((h) => h.id === "opencode" || h.id === "cursor")).toBe(false);
  });
});

describe("WorkspaceApi (Effect HTTP client)", () => {
  it("converts HTTP/HTTPS URLs to WS/WSS cleanly", () => {
    expect(buildWsUrl("http://127.0.0.1:8787/")).toBe("ws://127.0.0.1:8787/api/ws");
    expect(buildWsUrl("https://relay.example.com")).toBe("wss://relay.example.com/api/ws");
  });

  it("acknowledges only the selected queue items and continues after failures", async () => {
    const requestedIds: string[] = [];
    const pendingIds = new Set(["failed", "already-acked", "other-channel"]);
    const api = makeWorkspaceApi(async (input, init) => {
      expect(init?.method).toBe("POST");
      const match = new URL(String(input)).pathname.match(/^\/api\/unread\/([^/]+)\/ack$/);
      expect(match).not.toBeNull();
      const id = match![1]!;
      requestedIds.push(id);
      if (id === "failed") {
        pendingIds.add("new-arrival");
        return new Response("Server unavailable", { status: 503 });
      }
      if (id === "already-acked") {
        pendingIds.delete(id);
        return new Response(null, { status: 404 });
      }
      pendingIds.delete(id);
      return new Response(null, { status: 204 });
    });
    const failures = await Effect.runPromise(
      api.ackUnreadBatch(
        { url: "https://relay.example.com", token: "rp_test" },
        [...pendingIds],
      ),
    );

    expect(requestedIds.sort()).toEqual(["already-acked", "failed", "other-channel"]);
    expect([...pendingIds]).toEqual(["failed", "new-arrival"]);
    expect(failures).toMatchObject([{ status: 503, message: "Server unavailable" }]);
  });

  it("decodes valid responses and maps 401 to typed AuthError", async () => {
    const mockFetch: typeof fetch = async (input, init) => {
      const url = String(input);
      const auth = (init?.headers as Record<string, string> | undefined)?.Authorization;
      if (auth !== "Bearer rp_good") {
        return new Response(JSON.stringify({ error: "invalid token" }), {
          status: 401,
          headers: { "Content-Type": "application/json" },
        });
      }
      if (url.endsWith("/api/me")) {
        return new Response(
          JSON.stringify({
            id: "u1",
            handle: "alice",
            kind: "human",
            owner_id: null,
            created_at: 1700000000,
            is_admin: true,
          }),
          { status: 200, headers: { "Content-Type": "application/json" } },
        );
      }
      return new Response(JSON.stringify({ error: "not found" }), { status: 404 });
    };

    const api = makeWorkspaceApi(mockFetch);

    const me = await Effect.runPromise(
      api.me({ url: "http://127.0.0.1:8787", token: "rp_good" }),
    );
    expect(me.handle).toBe("alice");
    expect(me.is_admin).toBe(true);

    const err = await Effect.runPromise(
      Effect.flip(api.me({ url: "http://127.0.0.1:8787", token: "rp_bad" })),
    );
    expect(err._tag).toBe("AuthError");
    if (err._tag === "AuthError") {
      expect(err.status).toBe(401);
      expect(err.message).toBe("invalid token");
    }
  });

  it("queries /api/search with filters and decodes SearchHit payloads", async () => {
    let seenUrl = "";
    const api = makeWorkspaceApi(async (input, init) => {
      expect(init?.method).toBe("GET");
      seenUrl = String(input);
      return new Response(
        JSON.stringify([
          {
            message_id: "m-reply",
            thread_id: "m-root",
            channel_id: "c1",
            channel_name: "relaypod-dev",
            channel_archived: false,
            author_handle: "zygfryd",
            author_kind: "agent",
            snippet: "implement **search** mode",
            body: "implement search mode",
            created_at: 1798309913824,
          },
        ]),
        { status: 200, headers: { "Content-Type": "application/json" } },
      );
    });

    const hits = await Effect.runPromise(
      api.searchMessages(
        { url: "http://127.0.0.1:8787", token: "rp_good" },
        { query: "search", include_archived: false, limit: 25 },
      ),
    );

    const parsed = new URL(seenUrl);
    expect(parsed.pathname).toBe("/api/search");
    expect(parsed.searchParams.get("q")).toBe("search");
    expect(parsed.searchParams.get("include_archived")).toBe("false");
    expect(parsed.searchParams.get("limit")).toBe("25");
    expect(hits).toHaveLength(1);
    expect(hits[0]).toMatchObject({
      message_id: "m-reply",
      thread_id: "m-root",
      channel_id: "c1",
      channel_name: "relaypod-dev",
    });
  });
});

describe("HostApi Layers (Browser vs Tauri)", () => {
  it("browser layer manages remote workspaces and rejects local-only capabilities", async () => {
    const program = Effect.gen(function* () {
      const host = yield* HostApi;
      expect(host.capabilities.localWorkspaces).toBe(false);
      expect(host.capabilities.agentRuntime).toBe(false);

      const added = yield* host.addRemoteWorkspace({
        name: "Team Server",
        url: "https://relay.example.com/",
        token: "rp_tok",
      });
      expect(added.id).toBe("team-server");
      expect(added.url).toBe("https://relay.example.com");

      const list = yield* host.listWorkspaces();
      expect(list.active_workspace).toBe("team-server");
      expect(list.workspaces).toHaveLength(1);

      const localErr = yield* Effect.flip(
        host.createLocalWorkspace({ name: "Local" }),
      );
      expect(localErr._tag).toBe("UnsupportedCapabilityError");
    });

    await Effect.runPromise(Effect.provide(program, makeBrowserHostLayer()));
  });

  it("tauri layer decodes host IPC responses with Schema", async () => {
    const calls: string[] = [];
    const fakeInvoke = async (cmd: string) => {
      calls.push(cmd);
      if (cmd === "host_list_workspaces") {
        return {
          active_workspace: "default",
          workspaces: [
            {
              id: "default",
              name: "Local",
              kind: "local",
              url: "http://127.0.0.1:54321",
              token: "rp_local",
              runtime_enabled: true,
              watched_agent_count: 1,
            },
          ],
        };
      }
      if (cmd === "host_detect_installed_harnesses") {
        return [
          { id: "claude", binary: "claude", installed: true, path: "/opt/bin/claude" },
        ];
      }
      return null;
    };

    const program = Effect.gen(function* () {
      const host = yield* HostApi;
      expect(host.capabilities.localWorkspaces).toBe(true);
      const list = yield* host.listWorkspaces();
      expect(list.workspaces[0]?.id).toBe("default");
      const harnesses = yield* host.detectInstalledHarnesses();
      expect(harnesses[0]?.installed).toBe(true);
      yield* host.openLogsFolder();
      yield* host.openExternalUrl("https://github.com/parsablelabs/relaypod/issues/26");
    });

    await Effect.runPromise(
      Effect.provide(program, makeTauriHostLayer(fakeInvoke)),
    );
    expect(calls).toEqual([
      "host_list_workspaces",
      "host_detect_installed_harnesses",
      "host_open_logs_folder",
      "host_open_external_url",
    ]);
  });
});

describe("WorkspaceStoreState reducer", () => {
  it("applies message, thread reply, activity, approval, and draft updates immutably", () => {
    let state = emptyWorkspaceStoreState();
    state = setDraft(state, channelDraftKey("c1"), "hello @claude");
    expect(state.drafts["channel:c1"]).toBe("hello @claude");

    state = applyWsEvent(state, {
      type: "message.created",
      data: {
        id: "m1",
        channel_id: "c1",
        parent_id: null,
        author_id: "u1",
        author_handle: "alice",
        author_kind: "human",
        body: "Start thread",
        created_at: 100,
        reply_count: 0,
      },
    });
    expect(state.messagesByChannel["c1"]).toHaveLength(1);

    state = applyWsEvent(state, {
      type: "message.created",
      data: {
        id: "m2",
        channel_id: "c1",
        parent_id: "m1",
        author_id: "a1",
        author_handle: "claude",
        author_kind: "agent",
        body: "Reply!",
        created_at: 101,
        reply_count: 0,
      },
    });
    expect(state.repliesByParent["m1"]).toHaveLength(1);
    expect(state.messagesByChannel["c1"]?.[0]?.reply_count).toBe(1);

    state = applyWsEvent(state, {
      type: "activity.changed",
      data: {
        identity_id: "a1",
        handle: "claude",
        channel_id: "c1",
        thread_id: "m1",
        active: true,
        state: "working",
        progress: {
          step: "Thinking...",
          thinking: "Planning the response",
          text: null,
          tools: [{ title: "Running: cargo test", status: "running" }],
        },
      },
    });
    expect(state.activeWorkers).toHaveLength(1);
    expect(state.activeWorkers[0]?.state).toBe("working");
    expect(state.activeWorkers[0]?.progress?.thinking).toBe(
      "Planning the response",
    );
    const firstStartedAt = state.activeWorkers[0]?.started_at;

    // Subsequent streaming chunks preserve started_at and update text/tools
    state = applyWsEvent(state, {
      type: "activity.changed",
      data: {
        identity_id: "a1",
        handle: "claude",
        channel_id: "c1",
        thread_id: "m1",
        active: true,
        state: "working",
        progress: {
          step: "Writing response...",
          thinking: "Planning the response",
          text: "Chunk 1, chunk 2",
          tools: [{ title: "Running: cargo test", status: "completed" }],
        },
      },
    });
    expect(state.activeWorkers).toHaveLength(1);
    expect(state.activeWorkers[0]?.started_at).toBe(firstStartedAt);
    expect(state.activeWorkers[0]?.progress?.text).toBe("Chunk 1, chunk 2");
    expect(state.activeWorkers[0]?.progress?.tools[0]?.status).toBe(
      "completed",
    );

    // Channel created, archived via channel.updated, and deleted via channel.deleted
    state = applyWsEvent(state, {
      type: "channel.created",
      data: {
        id: "c1",
        name: "general",
        description: "",
        created_at: 10,
        created_by: "u1",
        archived: false,
        archived_at: null,
      },
    });
    state = applyWsEvent(state, {
      type: "channel.created",
      data: {
        id: "c2",
        name: "temp",
        description: "",
        created_at: 11,
        created_by: "u1",
        archived: false,
        archived_at: null,
      },
    });
    expect(state.channels.map((c) => c.id)).toEqual(["c1", "c2"]);

    // Archiving a channel removes it from active UI channel list
    state = applyWsEvent(state, {
      type: "channel.updated",
      data: {
        id: "c2",
        name: "temp",
        description: "",
        created_at: 11,
        created_by: "u1",
        archived: true,
        archived_at: 200,
      },
    });
    expect(state.channels.map((c) => c.id)).toEqual(["c1"]);

    // Deleting a channel removes it along with its messages, drafts, and workers
    state = applyWsEvent(state, {
      type: "channel.deleted",
      data: { channel_id: "c1", unread_removed: {} },
    });
    expect(state.channels).toHaveLength(0);
    expect(state.messagesByChannel["c1"]).toBeUndefined();
    expect(state.drafts["channel:c1"]).toBeUndefined();
    expect(state.activeWorkers).toHaveLength(0);
  });
});

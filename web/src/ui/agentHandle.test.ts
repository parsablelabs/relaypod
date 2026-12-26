import { describe, expect, it } from "vitest";
import type { ActiveWorker, Identity } from "../api/index.js";
import { agentHandleAction, appendMention } from "./agentHandle.js";

const agent: Identity = {
  id: "agent-1",
  handle: "builder",
  kind: "agent",
  owner_id: null,
  created_at: 0,
  unread_count: 0,
  online: true,
  busy: false,
  is_admin: false,
};

const worker: ActiveWorker = {
  identity_id: agent.id,
  handle: agent.handle,
  channel_id: "other-channel",
  thread_id: "active-thread",
  state: "working",
  pane_id: null,
  detail: null,
  progress: null,
  started_at: 2,
};

describe("agent handle actions", () => {
  it("uses the displayed pending queue when available and falls back to unread", () => {
    expect(agentHandleAction({ ...agent, unread_count: 2, pending_unread_count: 0 }, []))
      .toEqual({ kind: "mention" });
    expect(agentHandleAction({ ...agent, pending_unread_count: 1 }, [])).toBeNull();
    expect(agentHandleAction({ ...agent, unread_count: 1 }, [])).toBeNull();
  });

  it("opens the agent's newest active thread regardless of its queue count", () => {
    const workers = [
      { ...worker, thread_id: "older-thread", started_at: 1 },
      worker,
      { ...worker, identity_id: "other-agent", started_at: 3 },
    ];
    for (const pending_unread_count of [0, 2]) {
      expect(agentHandleAction({ ...agent, busy: true, pending_unread_count }, workers))
        .toEqual({ kind: "activity", worker });
    }
  });

  it("does not insert a mention while a busy agent's activity is loading", () => {
    expect(agentHandleAction({ ...agent, busy: true }, [])).toBeNull();
  });
});

describe("appending a channel mention", () => {
  it("preserves the draft and adds each clicked handle once", () => {
    const draft = appendMention("Help with this?", "builder");
    expect(draft).toBe("Help with this? @builder ");
    expect(appendMention(draft, "reviewer")).toBe("Help with this? @builder @reviewer ");
    expect(appendMention(draft, "builder")).toBe(draft);
    expect(appendMention("", "builder")).toBe("@builder ");
  });

  it("detects full mentions case-insensitively without matching longer handles or emails", () => {
    expect(appendMention("Hi (@BUILDER)!", "builder")).toBe("Hi (@BUILDER)!");
    const draft = "@builder-2 @builder_bot user@builder.example\n";
    expect(appendMention(draft, "builder")).toBe(draft + "@builder ");
  });
});

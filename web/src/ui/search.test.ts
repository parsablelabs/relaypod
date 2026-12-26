import { describe, expect, it } from "vitest";
import type { SearchHit } from "../api/index.js";
import {
  createSearchRequestTracker,
  formatSearchTimestamp,
  parseSearchSnippet,
  searchHitToJumpTarget,
} from "./search.js";

function makeHit(overrides: Partial<SearchHit> = {}): SearchHit {
  return {
    message_id: "m1",
    thread_id: "m1",
    channel_id: "c1",
    channel_name: "general",
    channel_archived: false,
    author_handle: "alice",
    author_kind: "human",
    snippet: "hello **world**",
    body: "hello world",
    created_at: 1700000000000,
    ...overrides,
  };
}

describe("parseSearchSnippet", () => {
  it("returns empty array for empty input", () => {
    expect(parseSearchSnippet("")).toEqual([]);
  });

  it("returns plain text when no highlight markers are present", () => {
    expect(parseSearchSnippet("plain snippet with *single* stars")).toEqual([
      { text: "plain snippet with *single* stars", highlighted: false },
    ]);
  });

  it("splits FTS5 **...** highlight spans cleanly", () => {
    expect(
      parseSearchSnippet("...implement **search** for **threads** now"),
    ).toEqual([
      { text: "...implement ", highlighted: false },
      { text: "search", highlighted: true },
      { text: " for ", highlighted: false },
      { text: "threads", highlighted: true },
      { text: " now", highlighted: false },
    ]);
  });

  it("handles adjacent highlights and empty markers safely", () => {
    expect(parseSearchSnippet("**foo****bar**")).toEqual([
      { text: "foo", highlighted: true },
      { text: "bar", highlighted: true },
    ]);
    expect(parseSearchSnippet("a **** b")).toEqual([
      { text: "a ", highlighted: false },
      { text: " b", highlighted: false },
    ]);
  });

  it("keeps unclosed ** markers as plain text", () => {
    expect(parseSearchSnippet("before **unclosed")).toEqual([
      { text: "before **unclosed", highlighted: false },
    ]);
  });
});

describe("searchHitToJumpTarget", () => {
  it("maps top-level hits with parentId=null and isReply=false", () => {
    const target = searchHitToJumpTarget(
      makeHit({
        channel_id: "ch-1",
        message_id: "msg-root",
        thread_id: "msg-root",
      }),
    );
    expect(target).toEqual({
      channelId: "ch-1",
      messageId: "msg-root",
      parentId: null,
      isReply: false,
    });
  });

  it("maps reply hits with parentId=thread_id and isReply=true", () => {
    const target = searchHitToJumpTarget(
      makeHit({
        channel_id: "ch-2",
        message_id: "msg-reply",
        thread_id: "msg-root",
      }),
    );
    expect(target).toEqual({
      channelId: "ch-2",
      messageId: "msg-reply",
      parentId: "msg-root",
      isReply: true,
    });
  });
});

describe("formatSearchTimestamp", () => {
  it("formats millisecond timestamps and supports seconds fallback", () => {
    const now = new Date(2026, 4, 15, 14, 0, 0);
    const sameDayMs = new Date(2026, 4, 15, 9, 30, 0).getTime();
    const olderDaySec = Math.floor(
      new Date(2025, 11, 20, 8, 15, 0).getTime() / 1000,
    );

    expect(formatSearchTimestamp(sameDayMs, now).length).toBeGreaterThan(0);
    expect(formatSearchTimestamp(olderDaySec, now)).toContain("2025");
    expect(formatSearchTimestamp(Number.NaN, now)).toBe("");
  });
});

describe("createSearchRequestTracker", () => {
  it("tracks the latest request and invalidates superseded or cancelled requests", () => {
    const tracker = createSearchRequestTracker();
    const first = tracker.next();
    expect(tracker.isCurrent(first)).toBe(true);

    const second = tracker.next();
    expect(tracker.isCurrent(first)).toBe(false);
    expect(tracker.isCurrent(second)).toBe(true);

    tracker.invalidate();
    expect(tracker.isCurrent(second)).toBe(false);
  });
});

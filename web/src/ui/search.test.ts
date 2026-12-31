import { afterEach, describe, expect, it, vi } from "vitest";
import type { SearchHit, SearchMessagesInput } from "../api/index.js";
import {
  createMessageSearchController,
  createSearchRequestTracker,
  formatSearchTimestamp,
  parseSearchSnippet,
  SEARCH_DEBOUNCE_MS,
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

interface Deferred<T> {
  readonly promise: Promise<T>;
  readonly resolve: (value: T) => void;
  readonly reject: (reason?: unknown) => void;
}

function createDeferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

async function flushMicrotasks(): Promise<void> {
  await Promise.resolve();
  await Promise.resolve();
}

afterEach(() => {
  vi.useRealTimers();
});

describe("parseSearchSnippet", () => {
  it("returns empty array for empty input", () => {
    expect(parseSearchSnippet("")).toEqual([]);
  });

  it("returns plain text when no highlight markers are present", () => {
    expect(
      parseSearchSnippet(
        "plain snippet with *single* stars",
        "plain snippet with *single* stars",
      ),
    ).toEqual([
      { text: "plain snippet with *single* stars", highlighted: false },
    ]);
  });

  it("splits FTS5 **...** highlight spans cleanly when body has no literal **", () => {
    expect(
      parseSearchSnippet(
        "...implement **search** for **threads** now",
        "Let us implement search for threads now",
      ),
    ).toEqual([
      { text: "...implement ", highlighted: false },
      { text: "search", highlighted: true },
      { text: " for ", highlighted: false },
      { text: "threads", highlighted: true },
      { text: " now", highlighted: false },
    ]);
  });

  it("keeps unclosed ** markers as plain text", () => {
    expect(parseSearchSnippet("before **unclosed")).toEqual([
      { text: "before **unclosed", highlighted: false },
    ]);
  });

  it("falls back to plain body excerpt when literal **bold** causes ****keyword****", () => {
    const body = "Check **keyword** and keep formatting intact";
    const snippet = "Check ****keyword**** and keep formatting intact";
    expect(parseSearchSnippet(snippet, body)).toEqual([
      { text: body, highlighted: false },
    ]);
  });

  it("does not highlight unrelated literal **bold** text when body contains **", () => {
    const body = "See **unrelated** note about keyword here";
    const snippet = "See **unrelated** note about **keyword** here";
    expect(parseSearchSnippet(snippet, body)).toEqual([
      { text: body, highlighted: false },
    ]);
  });

  it("preserves ellipsis window from body when truncated snippet has ambiguous **", () => {
    const body =
      "Long intro before the window. Check **keyword** inside middle window. Long outro after.";
    const snippet = "...Check ****keyword**** inside middle window...";
    expect(parseSearchSnippet(snippet, body)).toEqual([
      {
        text: "...Check **keyword** inside middle window...",
        highlighted: false,
      },
    ]);
  });

  it("preserves literal ** at the leading and trailing edges of a plain-text excerpt", () => {
    expect(
      parseSearchSnippet("****keyword**** tail", "**keyword** tail"),
    ).toEqual([{ text: "**keyword** tail", highlighted: false }]);

    expect(
      parseSearchSnippet("head ****keyword****", "head **keyword**"),
    ).toEqual([{ text: "head **keyword**", highlighted: false }]);

    expect(parseSearchSnippet("****keyword****", "**keyword**")).toEqual([
      { text: "**keyword**", highlighted: false },
    ]);

    expect(
      parseSearchSnippet(
        "...****keyword**** tail",
        "prefix **other** **keyword** tail",
      ),
    ).toEqual([{ text: "...**keyword** tail", highlighted: false }]);
  });

  it("falls back to plain snippet when **** appears without body", () => {
    expect(parseSearchSnippet("Check ****keyword**** here")).toEqual([
      { text: "Check ****keyword**** here", highlighted: false },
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

describe("createMessageSearchController", () => {
  it("invalidates query A when edited to B so A resolving during B debounce cannot publish hits or clear loading", async () => {
    vi.useFakeTimers();

    const deferredByQuery = new Map<string, Deferred<ReadonlyArray<SearchHit>>>();
    const calledQueries: string[] = [];
    const searchFn = (input: SearchMessagesInput) => {
      calledQueries.push(input.query);
      const d = createDeferred<ReadonlyArray<SearchHit>>();
      deferredByQuery.set(input.query, d);
      return d.promise;
    };

    const controller = createMessageSearchController(searchFn);
    controller.open();
    controller.setQuery("alpha");

    // Advance debounce so query A is in flight.
    vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);
    expect(calledQueries).toEqual(["alpha"]);
    expect(controller.getSnapshot().isLoading).toBe(true);

    // Edit input to B while A is still in flight.
    controller.setQuery("beta");
    expect(controller.getSnapshot()).toMatchObject({
      query: "beta",
      executedQuery: "",
      hits: [],
      isLoading: true,
      error: null,
    });

    // Query A resolves DURING B's debounce window — must be ignored!
    deferredByQuery
      .get("alpha")!
      .resolve([makeHit({ message_id: "m-alpha", body: "alpha match" })]);
    await flushMicrotasks();

    expect(controller.getSnapshot()).toMatchObject({
      query: "beta",
      executedQuery: "",
      hits: [],
      isLoading: true,
      error: null,
    });

    // Now B's debounce fires and resolves.
    vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);
    expect(calledQueries).toEqual(["alpha", "beta"]);

    const betaHit = makeHit({ message_id: "m-beta", body: "beta match" });
    deferredByQuery.get("beta")!.resolve([betaHit]);
    await flushMicrotasks();

    expect(controller.getSnapshot()).toMatchObject({
      query: "beta",
      executedQuery: "beta",
      hits: [betaHit],
      isLoading: false,
      error: null,
    });
  });

  it("ignores a rejected response from query A after input changes to B", async () => {
    vi.useFakeTimers();

    const deferredByQuery = new Map<string, Deferred<ReadonlyArray<SearchHit>>>();
    const controller = createMessageSearchController((input) => {
      const d = createDeferred<ReadonlyArray<SearchHit>>();
      deferredByQuery.set(input.query, d);
      return d.promise;
    });

    controller.open();
    controller.setQuery("alpha");
    vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);

    controller.setQuery("beta");
    deferredByQuery.get("alpha")!.reject(new Error("network timeout"));
    await flushMicrotasks();

    expect(controller.getSnapshot()).toMatchObject({
      query: "beta",
      executedQuery: "",
      hits: [],
      isLoading: true,
      error: null,
    });
  });

  it("clears previous settled hits immediately when the query is edited", async () => {
    vi.useFakeTimers();

    const alphaHit = makeHit({ message_id: "m-alpha", body: "alpha" });
    const controller = createMessageSearchController(async () => [alphaHit]);

    controller.open();
    controller.setQuery("alpha");
    vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);
    await flushMicrotasks();

    expect(controller.getSnapshot().hits).toEqual([alphaHit]);
    expect(controller.getSnapshot().executedQuery).toBe("alpha");

    controller.setQuery("alpha-2");
    expect(controller.getSnapshot()).toMatchObject({
      query: "alpha-2",
      executedQuery: "",
      hits: [],
      isLoading: true,
      error: null,
    });
  });

  it("cancels pending debounce and in-flight responses on reset()", async () => {
    vi.useFakeTimers();

    const pending = createDeferred<ReadonlyArray<SearchHit>>();
    const searchFn = vi.fn(() => pending.promise);
    const controller = createMessageSearchController(searchFn);

    controller.open();
    controller.setQuery("pending-debounce");
    controller.reset();

    vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS * 2);
    expect(searchFn).not.toHaveBeenCalled();

    // Now test in-flight cancellation via reset().
    controller.open();
    controller.setQuery("in-flight");
    controller.submitNow();
    expect(searchFn).toHaveBeenCalledTimes(1);

    controller.reset();
    pending.resolve([makeHit()]);
    await flushMicrotasks();

    expect(controller.getSnapshot()).toEqual({
      isOpen: false,
      query: "",
      executedQuery: "",
      hits: [],
      isLoading: false,
      error: null,
    });
  });
});

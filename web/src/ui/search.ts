import type { SearchHit, SearchMessagesInput } from "../api/index.js";

export interface SnippetSegment {
  readonly text: string;
  readonly highlighted: boolean;
}

export interface SearchJumpTarget {
  readonly channelId: string;
  readonly messageId: string;
  readonly parentId: string | null;
  readonly isReply: boolean;
}

export interface MessageSearchSnapshot {
  readonly isOpen: boolean;
  readonly query: string;
  readonly executedQuery: string;
  readonly hits: ReadonlyArray<SearchHit>;
  readonly isLoading: boolean;
  readonly error: string | null;
}

export const SEARCH_DEBOUNCE_MS = 200;
export const SEARCH_RESULT_LIMIT = 50;

export function emptyMessageSearchSnapshot(): MessageSearchSnapshot {
  return {
    isOpen: false,
    query: "",
    executedQuery: "",
    hits: [],
    isLoading: false,
    error: null,
  };
}

/**
 * Strips all `**` markers from `text` while recording each remaining
 * character's original index in `text`.
 */
function stripDoubleStarsWithIndexMap(text: string): {
  readonly stripped: string;
  readonly originalIndices: ReadonlyArray<number>;
} {
  let stripped = "";
  const originalIndices: number[] = [];
  let i = 0;
  while (i < text.length) {
    if (text[i] === "*" && text[i + 1] === "*") {
      i += 2;
      continue;
    }
    stripped += text[i];
    originalIndices.push(i);
    i += 1;
  }
  return { stripped, originalIndices };
}

/**
 * Recovers a plain-text excerpt from `body` matching the window covered by
 * `snippet` when literal `**` characters in `body` make FTS5 `**` markers
 * ambiguous (e.g. `****keyword****` or unrelated `**bold**`).
 */
function extractPlainSnippetFromBody(snippet: string, body: string): string {
  const hasLeadingEllipsis = snippet.startsWith("...");
  const hasTrailingEllipsis = snippet.endsWith("...") && snippet.length > 3;

  let inner = snippet;
  if (hasLeadingEllipsis) inner = inner.slice(3);
  if (hasTrailingEllipsis && inner.endsWith("...")) inner = inner.slice(0, -3);

  const strippedSnippet = inner.replaceAll("**", "");
  if (strippedSnippet.length === 0) return body;

  const { stripped: strippedBody, originalIndices } =
    stripDoubleStarsWithIndexMap(body);
  const matchIdx = strippedBody.indexOf(strippedSnippet);
  if (matchIdx === -1) return body;

  let startInBody = originalIndices[matchIdx];
  let endInBody = originalIndices[matchIdx + strippedSnippet.length - 1];
  if (startInBody === undefined || endInBody === undefined) return body;

  // Preserve literal `**` directly touching the excerpt's edges.
  while (startInBody >= 2 && body.slice(startInBody - 2, startInBody) === "**") {
    startInBody -= 2;
  }
  while (
    endInBody + 2 < body.length &&
    body.slice(endInBody + 1, endInBody + 3) === "**"
  ) {
    endInBody += 2;
  }

  const slice = body.slice(startInBody, endInBody + 1);
  return `${hasLeadingEllipsis ? "..." : ""}${slice}${hasTrailingEllipsis ? "..." : ""}`;
}

/**
 * Parses an FTS5 search snippet where matches are wrapped in `**...**`
 * into plain and highlighted segments without invoking HTML or markdown parsing.
 *
 * When literal `**` characters in `body` (or consecutive `****` markers in
 * `snippet`) make the `**` highlight delimiters ambiguous, falls back to plain
 * text so literal Markdown never corrupts or mis-highlights results.
 */
export function parseSearchSnippet(
  snippet: string,
  body?: string,
): ReadonlyArray<SnippetSegment> {
  if (snippet.length === 0) return [];

  const isAmbiguous =
    (body !== undefined && body.includes("**")) || snippet.includes("****");
  if (isAmbiguous) {
    const plain =
      body !== undefined ? extractPlainSnippetFromBody(snippet, body) : snippet;
    return plain.length > 0 ? [{ text: plain, highlighted: false }] : [];
  }

  const segments: SnippetSegment[] = [];
  let cursor = 0;

  while (cursor < snippet.length) {
    const start = snippet.indexOf("**", cursor);
    if (start === -1) {
      segments.push({ text: snippet.slice(cursor), highlighted: false });
      break;
    }

    const end = snippet.indexOf("**", start + 2);
    if (end === -1) {
      // Unclosed marker — emit the remainder verbatim as plain text.
      segments.push({ text: snippet.slice(cursor), highlighted: false });
      break;
    }

    if (start > cursor) {
      segments.push({ text: snippet.slice(cursor, start), highlighted: false });
    }

    const matched = snippet.slice(start + 2, end);
    if (matched.length > 0) {
      segments.push({ text: matched, highlighted: true });
    }

    cursor = end + 2;
  }

  return segments;
}

/**
 * Maps a `SearchHit` to the parameters expected by `jumpToMessage`.
 */
export function searchHitToJumpTarget(hit: SearchHit): SearchJumpTarget {
  const isReply = hit.message_id !== hit.thread_id;
  return {
    channelId: hit.channel_id,
    messageId: hit.message_id,
    parentId: isReply ? hit.thread_id : null,
    isReply,
  };
}

/**
 * Formats a `SearchHit.created_at` timestamp (milliseconds since epoch, with
 * seconds fallback for legacy/test fixtures) for display in search results.
 */
export function formatSearchTimestamp(
  createdAt: number,
  now: Date = new Date(),
): string {
  const millis = createdAt < 1e11 ? createdAt * 1000 : createdAt;
  const date = new Date(millis);
  if (Number.isNaN(date.getTime())) return "";

  const sameDay =
    date.getFullYear() === now.getFullYear() &&
    date.getMonth() === now.getMonth() &&
    date.getDate() === now.getDate();

  if (sameDay) {
    return date.toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  const sameYear = date.getFullYear() === now.getFullYear();
  return date.toLocaleString([], {
    month: "short",
    day: "numeric",
    ...(sameYear ? {} : { year: "numeric" }),
    hour: "2-digit",
    minute: "2-digit",
  });
}

/**
 * Monotonic request tracker used to discard stale async search responses
 * when a newer query or cancellation has occurred.
 */
export interface SearchRequestTracker {
  readonly next: () => number;
  readonly isCurrent: (seq: number) => boolean;
  readonly invalidate: () => void;
}

export function createSearchRequestTracker(): SearchRequestTracker {
  let seq = 0;
  return {
    next: () => {
      seq += 1;
      return seq;
    },
    isCurrent: (candidate: number) => candidate === seq,
    invalidate: () => {
      seq += 1;
    },
  };
}

export interface MessageSearchController {
  readonly getSnapshot: () => MessageSearchSnapshot;
  readonly subscribe: (
    listener: (snapshot: MessageSearchSnapshot) => void,
  ) => () => void;
  readonly setSearchMessages: (
    fn: (input: SearchMessagesInput) => Promise<ReadonlyArray<SearchHit>>,
  ) => void;
  readonly open: () => void;
  readonly reset: () => void;
  readonly setQuery: (query: string) => void;
  readonly submitNow: () => void;
}

/**
 * Framework-agnostic debounced search state machine.
 *
 * Guarantees:
 * - Editing the query immediately invalidates any in-flight search request and
 *   clears stale hits/errors so previous-query results can never remain
 *   actionable or overwrite the pending query's loading state.
 * - `reset()` cancels pending timers, invalidates in-flight requests, and
 *   returns all fields to their clean closed state (shared by explicit close
 *   and workspace changes).
 */
export function createMessageSearchController(
  initialSearchMessages: (
    input: SearchMessagesInput,
  ) => Promise<ReadonlyArray<SearchHit>>,
  debounceMs: number = SEARCH_DEBOUNCE_MS,
): MessageSearchController {
  let searchMessages = initialSearchMessages;
  let snapshot: MessageSearchSnapshot = emptyMessageSearchSnapshot();
  const listeners = new Set<(next: MessageSearchSnapshot) => void>();
  const tracker = createSearchRequestTracker();
  let debounceTimer: ReturnType<typeof setTimeout> | null = null;

  const emit = (next: MessageSearchSnapshot) => {
    snapshot = next;
    listeners.forEach((listener) => listener(snapshot));
  };

  const clearPendingTimer = () => {
    if (debounceTimer !== null) {
      clearTimeout(debounceTimer);
      debounceTimer = null;
    }
  };

  const runSearch = async (rawQuery: string) => {
    const trimmed = rawQuery.trim();
    const seq = tracker.next();

    if (trimmed.length === 0) {
      emit({
        ...snapshot,
        executedQuery: "",
        hits: [],
        isLoading: false,
        error: null,
      });
      return;
    }

    emit({
      ...snapshot,
      executedQuery: "",
      hits: [],
      isLoading: true,
      error: null,
    });

    try {
      const results = await searchMessages({
        query: trimmed,
        include_archived: false,
        limit: SEARCH_RESULT_LIMIT,
      });
      if (!tracker.isCurrent(seq)) return;
      emit({
        ...snapshot,
        executedQuery: trimmed,
        hits: results,
        isLoading: false,
        error: null,
      });
    } catch (err) {
      if (!tracker.isCurrent(seq)) return;
      emit({
        ...snapshot,
        executedQuery: "",
        hits: [],
        isLoading: false,
        error: err instanceof Error ? err.message : "Search failed",
      });
    }
  };

  const reset = () => {
    clearPendingTimer();
    tracker.invalidate();
    emit(emptyMessageSearchSnapshot());
  };

  const open = () => {
    if (snapshot.isOpen) return;
    emit({ ...snapshot, isOpen: true });
  };

  const setQuery = (nextQuery: string) => {
    clearPendingTimer();
    const trimmed = nextQuery.trim();

    if (!snapshot.isOpen) {
      emit({ ...snapshot, query: nextQuery });
      return;
    }

    if (trimmed.length === 0) {
      tracker.invalidate();
      emit({
        ...snapshot,
        query: nextQuery,
        executedQuery: "",
        hits: [],
        isLoading: false,
        error: null,
      });
      return;
    }

    // If the normalized query already matches settled results without an error,
    // keep the current results without firing a redundant search.
    if (
      !snapshot.isLoading &&
      snapshot.error === null &&
      snapshot.executedQuery === trimmed
    ) {
      emit({ ...snapshot, query: nextQuery });
      return;
    }

    // Invalidate any in-flight request for the previous query and clear stale
    // hits/errors immediately so they cannot become actionable or overwrite
    // the new query's loading state during debounce.
    tracker.invalidate();
    emit({
      ...snapshot,
      query: nextQuery,
      executedQuery: "",
      hits: [],
      isLoading: true,
      error: null,
    });

    debounceTimer = setTimeout(() => {
      debounceTimer = null;
      void runSearch(trimmed);
    }, debounceMs);
  };

  const submitNow = () => {
    clearPendingTimer();
    if (!snapshot.isOpen) return;
    void runSearch(snapshot.query);
  };

  return {
    getSnapshot: () => snapshot,
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    setSearchMessages: (fn) => {
      searchMessages = fn;
    },
    open,
    reset,
    setQuery,
    submitNow,
  };
}

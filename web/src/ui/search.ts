import type { SearchHit } from "../api/index.js";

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

/**
 * Parses an FTS5 search snippet where matches are wrapped in `**...**`
 * into plain and highlighted segments without invoking HTML or markdown parsing.
 */
export function parseSearchSnippet(
  snippet: string,
): ReadonlyArray<SnippetSegment> {
  if (snippet.length === 0) return [];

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

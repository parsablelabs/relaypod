import { Effect, SubscriptionRef } from "effect";
import type {
  ActivityProgress,
  ActivityState,
  ApprovalRequest,
  Channel,
  Identity,
  Message,
  UnreadItem,
  WsEvent,
} from "./schemas.js";

export interface ActiveWorker {
  readonly identity_id: string;
  readonly handle: string;
  readonly channel_id: string;
  readonly thread_id: string | null;
  readonly state: ActivityState;
  readonly pane_id: string | null;
  readonly detail: string | null;
  readonly progress: ActivityProgress | null;
  readonly started_at: number;
}

export type ConnectionStatus =
  | "disconnected"
  | "connecting"
  | "connected"
  | "reconnecting";

export interface WorkspaceStoreState {
  readonly connection: ConnectionStatus;
  readonly me: Identity | null;
  readonly channels: ReadonlyArray<Channel>;
  readonly identities: ReadonlyArray<Identity>;
  readonly messagesByChannel: Readonly<Record<string, ReadonlyArray<Message>>>;
  readonly repliesByParent: Readonly<Record<string, ReadonlyArray<Message>>>;
  readonly unread: ReadonlyArray<UnreadItem>;
  readonly activeWorkers: ReadonlyArray<ActiveWorker>;
  readonly approvals: ReadonlyArray<ApprovalRequest>;
  /** In-memory message drafts keyed by `channel:<id>` or `thread:<parentId>`. */
  readonly drafts: Readonly<Record<string, string>>;
}

export function emptyWorkspaceStoreState(): WorkspaceStoreState {
  return {
    connection: "disconnected",
    me: null,
    channels: [],
    identities: [],
    messagesByChannel: {},
    repliesByParent: {},
    unread: [],
    activeWorkers: [],
    approvals: [],
    drafts: {},
  };
}

export function channelDraftKey(channelId: string): string {
  return `channel:${channelId}`;
}

export function threadDraftKey(parentId: string): string {
  return `thread:${parentId}`;
}

export function setDraft(
  state: WorkspaceStoreState,
  key: string,
  value: string,
): WorkspaceStoreState {
  const nextDrafts = { ...state.drafts };
  if (value.length === 0) {
    delete nextDrafts[key];
  } else {
    nextDrafts[key] = value;
  }
  return { ...state, drafts: nextDrafts };
}

function upsertById<T extends { readonly id: string }>(
  list: ReadonlyArray<T>,
  item: T,
): ReadonlyArray<T> {
  const idx = list.findIndex((existing) => existing.id === item.id);
  if (idx === -1) return [...list, item];
  const copy = list.slice();
  copy[idx] = item;
  return copy;
}

/**
 * Pure reducer applying a server `WsEvent` to `WorkspaceStoreState`.
 */
export function applyWsEvent(
  state: WorkspaceStoreState,
  event: WsEvent,
): WorkspaceStoreState {
  switch (event.type) {
    case "message.created": {
      const msg = event.data;
      if (msg.parent_id === null) {
        const existing = state.messagesByChannel[msg.channel_id] ?? [];
        const updated = upsertById(existing, msg);
        return {
          ...state,
          messagesByChannel: {
            ...state.messagesByChannel,
            [msg.channel_id]: updated,
          },
        };
      } else {
        const parentId = msg.parent_id;
        const existingReplies = state.repliesByParent[parentId] ?? [];
        const alreadyExists = existingReplies.some((r) => r.id === msg.id);
        const updatedReplies = upsertById(existingReplies, msg);

        // Bump parent's reply_count in channel feed if this reply is new
        const channelMsgs = state.messagesByChannel[msg.channel_id];
        const nextMessagesByChannel =
          channelMsgs && !alreadyExists
            ? {
                ...state.messagesByChannel,
                [msg.channel_id]: channelMsgs.map((m) =>
                  m.id === parentId
                    ? { ...m, reply_count: (m.reply_count ?? 0) + 1 }
                    : m,
                ),
              }
            : state.messagesByChannel;

        return {
          ...state,
          messagesByChannel: nextMessagesByChannel,
          repliesByParent: {
            ...state.repliesByParent,
            [parentId]: updatedReplies,
          },
        };
      }
    }

    case "message.deleted": {
      const { message_id, channel_id, parent_id } = event.data;
      if (parent_id === null) {
        const existing = state.messagesByChannel[channel_id] ?? [];
        const nextReplies = { ...state.repliesByParent };
        delete nextReplies[message_id];
        return {
          ...state,
          messagesByChannel: {
            ...state.messagesByChannel,
            [channel_id]: existing.filter((m) => m.id !== message_id),
          },
          repliesByParent: nextReplies,
          unread: state.unread.filter((u) => u.message_id !== message_id),
        };
      } else {
        const existingReplies = state.repliesByParent[parent_id] ?? [];
        const removed = existingReplies.some((r) => r.id === message_id);
        const channelMsgs = state.messagesByChannel[channel_id];
        const nextMessagesByChannel =
          channelMsgs && removed
            ? {
                ...state.messagesByChannel,
                [channel_id]: channelMsgs.map((m) =>
                  m.id === parent_id
                    ? {
                        ...m,
                        reply_count: Math.max(0, (m.reply_count ?? 0) - 1),
                      }
                    : m,
                ),
              }
            : state.messagesByChannel;

        return {
          ...state,
          messagesByChannel: nextMessagesByChannel,
          repliesByParent: {
            ...state.repliesByParent,
            [parent_id]: existingReplies.filter((r) => r.id !== message_id),
          },
          unread: state.unread.filter((u) => u.message_id !== message_id),
        };
      }
    }

    case "channel.created":
    case "channel.updated": {
      const ch = event.data;
      if (ch.archived) {
        const nextMsgs = { ...state.messagesByChannel };
        delete nextMsgs[ch.id];
        return {
          ...state,
          channels: state.channels.filter((c) => c.id !== ch.id),
          messagesByChannel: nextMsgs,
        };
      }
      return {
        ...state,
        channels: upsertById(state.channels, ch),
      };
    }

    case "channel.deleted": {
      const { channel_id } = event.data;
      const nextMsgs = { ...state.messagesByChannel };
      delete nextMsgs[channel_id];
      const nextDrafts = { ...state.drafts };
      delete nextDrafts[channelDraftKey(channel_id)];
      return {
        ...state,
        channels: state.channels.filter((c) => c.id !== channel_id),
        messagesByChannel: nextMsgs,
        unread: state.unread.filter((u) => u.channel_id !== channel_id),
        activeWorkers: state.activeWorkers.filter(
          (w) => w.channel_id !== channel_id,
        ),
        approvals: state.approvals.filter((a) => a.channel_id !== channel_id),
        drafts: nextDrafts,
      };
    }

    case "identity.created":
    case "identity.updated": {
      const updated = event.data;
      const existing = state.identities.find((i) => i.id === updated.id);
      return {
        ...state,
        identities: upsertById(state.identities, {
          ...updated,
          pending_unread_count:
            existing?.pending_unread_count ?? updated.pending_unread_count,
        }),
        me: state.me?.id === updated.id ? updated : state.me,
      };
    }

    case "identity.deleted": {
      const { identity_id } = event.data;
      return {
        ...state,
        identities: state.identities.filter((i) => i.id !== identity_id),
        activeWorkers: state.activeWorkers.filter(
          (w) => w.identity_id !== identity_id,
        ),
        approvals: state.approvals.filter((a) => a.identity_id !== identity_id),
      };
    }

    case "presence.changed": {
      const { identity_id, online } = event.data;
      return {
        ...state,
        identities: state.identities.map((i) =>
          i.id === identity_id ? { ...i, online } : i,
        ),
        activeWorkers: online
          ? state.activeWorkers
          : state.activeWorkers.filter((w) => w.identity_id !== identity_id),
      };
    }

    case "activity.changed": {
      const d = event.data;
      const existing = state.activeWorkers.find(
        (w) =>
          w.identity_id === d.identity_id &&
          w.channel_id === d.channel_id &&
          w.thread_id === d.thread_id,
      );
      const filtered = state.activeWorkers.filter(
        (w) =>
          !(
            w.identity_id === d.identity_id &&
            w.channel_id === d.channel_id &&
            w.thread_id === d.thread_id
          ),
      );
      const nextWorkers = d.active
        ? [
            ...filtered,
            {
              identity_id: d.identity_id,
              handle: d.handle,
              channel_id: d.channel_id,
              thread_id: d.thread_id,
              state: d.state,
              pane_id: d.pane_id ?? null,
              detail: d.detail ?? null,
              progress: d.progress ?? null,
              started_at: existing?.started_at ?? Date.now(),
            },
          ]
        : filtered;
      const isBusy = nextWorkers.some((w) => w.identity_id === d.identity_id);
      return {
        ...state,
        activeWorkers: nextWorkers,
        identities: state.identities.map((i) =>
          i.id === d.identity_id ? { ...i, busy: isBusy } : i,
        ),
      };
    }

    case "approval.requested": {
      const req = event.data;
      const filtered = state.approvals.filter(
        (a) => a.request_id !== req.request_id,
      );
      return {
        ...state,
        approvals: [...filtered, req],
      };
    }

    case "approval.resolved": {
      return {
        ...state,
        approvals: state.approvals.filter(
          (a) => a.request_id !== event.data.request_id,
        ),
      };
    }

    case "unread.pending_counts": {
      const { counts } = event.data;
      return {
        ...state,
        identities: state.identities.map((i) => ({
          ...i,
          pending_unread_count: counts[i.id] ?? i.pending_unread_count,
        })),
      };
    }

    case "unread.created": {
      const item = event.data;
      const isForMe = state.me !== null && item.identity_id === state.me.id;
      const nextUnread = isForMe ? upsertById(state.unread, item) : state.unread;
      return {
        ...state,
        unread: nextUnread,
        identities: state.identities.map((i) =>
          i.id === item.identity_id
            ? { ...i, unread_count: (i.unread_count ?? 0) + 1 }
            : i,
        ),
      };
    }

    case "unread.acked": {
      const { unread_id, identity_id } = event.data;
      return {
        ...state,
        unread: state.unread.filter((u) => u.id !== unread_id),
        identities: state.identities.map((i) =>
          i.id === identity_id
            ? { ...i, unread_count: Math.max(0, (i.unread_count ?? 0) - 1) }
            : i,
        ),
      };
    }

    default:
      return state;
  }
}

/**
 * Creates a reactive Effect `SubscriptionRef` holding `WorkspaceStoreState`.
 */
export function makeWorkspaceStoreRef(): Effect.Effect<
  SubscriptionRef.SubscriptionRef<WorkspaceStoreState>
> {
  return SubscriptionRef.make(emptyWorkspaceStoreState());
}

import { useEffect, useMemo, useRef, useState } from "react";
import { MessageSquare, X } from "lucide-react";
import { threadDraftKey } from "../../api/index.js";
import { useRelayPod } from "../context.js";
import { AgentHandleMenu } from "./AgentHandleMenu.js";
import { AgentStreamCard } from "./AgentStreamCard.js";
import { Composer } from "./Composer.js";
import { MessageBody } from "./MessageBody.js";
import {
  MessageContextMenu,
  type MessageContextMenuState,
} from "./MessageContextMenu.js";

interface ThreadDrawerProps {
  readonly widthPct: number;
}

export function ThreadDrawer({ widthPct }: ThreadDrawerProps) {
  const {
    capabilities,
    activeWorkspace,
    runtimeSnapshots,
    state,
    activeChannelId,
    activeThreadId,
    threadParents,
    focusedMessage,
    closeThread,
    sendMessage,
    updateDraft,
    stopRuntimeAgent,
  } = useRelayPod();

  const scrollRef = useRef<HTMLDivElement | null>(null);
  const stickToBottomRef = useRef(true);
  const handledFocusSeqRef = useRef<number | null>(null);
  const lastTriggerByThreadRef = useRef<Record<string, string>>({});
  const lastAutoPrefillByThreadRef = useRef<Record<string, string>>({});
  const [highlightedMessageId, setHighlightedMessageId] = useState<
    string | null
  >(null);
  const [contextMenu, setContextMenu] =
    useState<MessageContextMenuState | null>(null);

  const threadWorkers =
    activeThreadId && activeChannelId
      ? state.activeWorkers.filter(
          (w) =>
            w.channel_id === activeChannelId && w.thread_id === activeThreadId,
        )
      : [];

  const replies = activeThreadId
    ? (state.repliesByParent[activeThreadId] ?? [])
    : [];

  const channelMessages = activeChannelId
    ? (state.messagesByChannel[activeChannelId] ?? [])
    : [];
  const parent = activeThreadId
    ? (channelMessages.find((m) => m.id === activeThreadId) ??
      threadParents[activeThreadId] ??
      null)
    : null;

  const unreadMessageIds = useMemo(
    () => new Set(state.unread.map((u) => u.message_id)),
    [state.unread],
  );

  // Latest handle that responded in this thread (excluding the current user)
  const latestResponder = useMemo(() => {
    const all = parent ? [parent, ...replies] : replies;
    for (let i = all.length - 1; i >= 0; i--) {
      const m = all[i];
      if (!m) continue;
      if (!state.me || m.author_id !== state.me.id) {
        return { messageId: m.id, handle: m.author_handle };
      }
    }
    return null;
  }, [parent, replies, state.me]);

  // Auto-prefill the latest responding handle into the thread composer when empty
  useEffect(() => {
    if (!activeThreadId || !latestResponder) return;
    const trigger = `${activeThreadId}:${latestResponder.messageId}`;
    if (lastTriggerByThreadRef.current[activeThreadId] === trigger) return;
    lastTriggerByThreadRef.current[activeThreadId] = trigger;

    const key = threadDraftKey(activeThreadId);
    const nextMention = `@${latestResponder.handle} `;
    const currentDraft = state.drafts[key] ?? "";
    const prevAuto = lastAutoPrefillByThreadRef.current[activeThreadId];
    if (currentDraft === "" || currentDraft === prevAuto) {
      lastAutoPrefillByThreadRef.current[activeThreadId] = nextMention;
      updateDraft(key, nextMention);
    }
  }, [activeThreadId, latestResponder, state.drafts, updateDraft]);

  // Track a lightweight streaming signature so auto-scroll follows incoming chunks
  const streamSignature = threadWorkers
    .map(
      (w) =>
        `${w.identity_id}:${w.state}:${w.progress?.step ?? ""}:${w.progress?.thinking?.length ?? 0}:${w.progress?.text?.length ?? 0}:${w.progress?.tools?.length ?? 0}:${w.detail?.length ?? 0}`,
    )
    .join("|");

  useEffect(() => {
    const el = scrollRef.current;
    if (
      el &&
      stickToBottomRef.current &&
      !(
        focusedMessage &&
        focusedMessage.threadId === activeThreadId &&
        handledFocusSeqRef.current !== focusedMessage.seq
      )
    ) {
      el.scrollTop = el.scrollHeight;
    }
  }, [activeThreadId, replies.length, streamSignature, focusedMessage]);

  // Scroll to the target message when jumping into this thread from Unread Queue
  useEffect(() => {
    if (!focusedMessage || focusedMessage.threadId !== activeThreadId) return;
    if (handledFocusSeqRef.current === focusedMessage.seq) return;
    const container = scrollRef.current;
    if (!container) return;
    const targetEl = container.querySelector<HTMLElement>(
      `[data-message-id="${CSS.escape(focusedMessage.messageId)}"]`,
    );
    if (!targetEl) return;
    stickToBottomRef.current = false;
    handledFocusSeqRef.current = focusedMessage.seq;
    targetEl.scrollIntoView({ block: "center", behavior: "smooth" });
    setHighlightedMessageId(focusedMessage.messageId);
  }, [focusedMessage, activeThreadId, parent?.id, replies.length]);

  useEffect(() => {
    if (!highlightedMessageId) return;
    const timer = window.setTimeout(() => {
      setHighlightedMessageId(null);
    }, 2000);
    return () => window.clearTimeout(timer);
  }, [highlightedMessageId]);

  if (!activeThreadId || !activeChannelId) return null;

  const draftKey = threadDraftKey(activeThreadId);
  const draft = state.drafts[draftKey] ?? "";
  const activeRuntimeSnap = activeWorkspace
    ? runtimeSnapshots[activeWorkspace.id]
    : undefined;

  const handleScroll = () => {
    const el = scrollRef.current;
    if (!el) return;
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    stickToBottomRef.current = distanceFromBottom < 120;
  };

  const handleSend = async () => {
    if (!draft.trim()) return;
    stickToBottomRef.current = true;
    await sendMessage(activeChannelId, draft, activeThreadId);
    if (latestResponder) {
      const nextMention = `@${latestResponder.handle} `;
      lastAutoPrefillByThreadRef.current[activeThreadId] = nextMention;
      updateDraft(draftKey, nextMention);
    }
  };

  const openMessageContextMenu = (
    e: React.MouseEvent,
    messageId: string,
  ) => {
    e.preventDefault();
    setContextMenu({ x: e.clientX, y: e.clientY, messageId });
  };

  return (
    <aside
      style={{ width: `${widthPct}%` }}
      className="flex min-w-[260px] shrink-0 flex-col bg-zinc-900/60"
    >
      <div className="flex items-center justify-between border-b border-zinc-800/90 px-4 py-3">
        <div className="flex items-center gap-2 text-xs font-semibold text-zinc-100">
          <MessageSquare className="h-3.5 w-3.5 text-blue-400" />
          <span>Thread</span>
        </div>
        <button
          type="button"
          onClick={closeThread}
          className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <div
        ref={scrollRef}
        onScroll={handleScroll}
        className="flex-1 overflow-y-auto p-4 space-y-4"
      >
        {parent && (
          <div
            data-message-id={parent.id}
            onContextMenu={(e) => openMessageContextMenu(e, parent.id)}
            className={`border-b border-zinc-800/80 pb-4 transition-colors ${
              highlightedMessageId === parent.id
                ? "rounded-lg bg-blue-500/15 p-3 ring-2 ring-blue-400/70"
                : unreadMessageIds.has(parent.id)
                  ? "rounded-lg bg-blue-500/5 p-3 ring-1 ring-blue-500/20"
                  : ""
            }`}
          >
            <div className="mb-1 flex items-center gap-2 text-xs">
              {parent.author_kind === "agent" ? (
                <AgentHandleMenu
                  identityId={parent.author_id}
                  handle={parent.author_handle}
                  channelId={activeChannelId}
                  threadId={activeThreadId}
                />
              ) : (
                <span className="font-semibold text-zinc-100">
                  @{parent.author_handle}
                </span>
              )}
              <span className="text-[11px] text-zinc-500">
                {new Date(parent.created_at * 1000).toLocaleTimeString([], {
                  hour: "2-digit",
                  minute: "2-digit",
                })}
              </span>
              {unreadMessageIds.has(parent.id) && (
                <span className="rounded bg-blue-500/15 px-1.5 py-0.5 text-[10px] font-medium text-blue-300">
                  Un-acked
                </span>
              )}
            </div>
            <MessageBody body={parent.body} />
          </div>
        )}

        <div className="space-y-3">
          {replies.map((reply) => {
            const isUnread = unreadMessageIds.has(reply.id);
            const isHighlighted = highlightedMessageId === reply.id;
            return (
              <div
                key={reply.id}
                data-message-id={reply.id}
                onContextMenu={(e) => openMessageContextMenu(e, reply.id)}
                className={`rounded-lg p-3 transition-colors ${
                  isHighlighted
                    ? "bg-blue-500/15 ring-2 ring-blue-400/70"
                    : isUnread
                      ? "bg-blue-500/5 ring-1 ring-blue-500/20"
                      : "bg-zinc-950/50"
                }`}
              >
                <div className="mb-1 flex items-center gap-2 text-xs">
                  {reply.author_kind === "agent" ? (
                    <AgentHandleMenu
                      identityId={reply.author_id}
                      handle={reply.author_handle}
                      channelId={activeChannelId}
                      threadId={activeThreadId}
                    />
                  ) : (
                    <span className="font-semibold text-zinc-100">
                      @{reply.author_handle}
                    </span>
                  )}
                  <span className="text-[11px] text-zinc-500">
                    {new Date(reply.created_at * 1000).toLocaleTimeString([], {
                      hour: "2-digit",
                      minute: "2-digit",
                    })}
                  </span>
                  {isUnread && (
                    <span className="rounded bg-blue-500/15 px-1.5 py-0.5 text-[10px] font-medium text-blue-300">
                      Un-acked
                    </span>
                  )}
                </div>
                <MessageBody body={reply.body} />
              </div>
            );
          })}
          {threadWorkers.map((worker) => {
            const localTarget =
              worker.state === "working"
                ? activeRuntimeSnap?.targets.find(
                    (t) =>
                      (t.identity_id === worker.identity_id ||
                        t.handle === worker.handle ||
                        t.token_name === worker.handle) &&
                      t.phase.kind === "working",
                  )
                : undefined;
            return (
              <AgentStreamCard
                key={`${worker.identity_id}:${worker.thread_id ?? ""}`}
                worker={worker}
                onStop={
                  capabilities.agentRuntime && activeWorkspace && localTarget
                    ? () =>
                        void stopRuntimeAgent(
                          activeWorkspace.id,
                          localTarget.token_name,
                        )
                    : undefined
                }
              />
            );
          })}
        </div>
      </div>

      <Composer
        value={draft}
        onChange={(next) => updateDraft(draftKey, next)}
        onSubmit={handleSend}
        identities={state.identities}
        placeholder="Reply in thread… (type @ to mention)"
      />

      <MessageContextMenu
        menu={contextMenu}
        onClose={() => setContextMenu(null)}
      />
    </aside>
  );
}

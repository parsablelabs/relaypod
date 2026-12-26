import { Dialog } from "@base-ui/react/dialog";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  FileDiff,
  Folder,
  GitBranch,
  MessageSquare,
  Terminal,
  X,
} from "lucide-react";
import { threadDraftKey, type WorktreeDiff } from "../../api/index.js";
import { useRelayPod } from "../context.js";
import { hasTextSelection } from "../textSelection.js";
import { AcknowledgeButton } from "./AcknowledgeButton.js";
import { AgentHandleMenu } from "./AgentHandleMenu.js";
import { AgentStreamCard } from "./AgentStreamCard.js";
import { Composer } from "./Composer.js";
import { MessageBody } from "./MessageBody.js";
import {
  MessageContextMenu,
  type MessageContextMenuState,
} from "./MessageContextMenu.js";
import { ThreadNavigator } from "./ThreadNavigator.js";
import { WorktreeDiffModal } from "./WorktreeDiffModal.js";

const EMPTY_REPLIES = [] as const;
const JUMP_SCROLL_IDLE_MS = 150;

interface ThreadDrawerProps {
  readonly widthPct: number;
}

export function ThreadDrawer({ widthPct }: ThreadDrawerProps) {
  const {
    capabilities,
    activeWorkspace,
    runtimeSnapshots,
    worktrees,
    refreshWorktrees,
    channelProjects,
    createWorktree,
    getWorktreeDiff,
    removeWorktree,
    openWorktreeIn,
    openWorktreeShell,
    terminalSessions,
    pickDirectory,
    state,
    activeChannelId,
    activeThreadId,
    threadParents,
    focusedMessage,
    closeThread,
    ackUnread,
    sendMessage,
    updateDraft,
    stopRuntimeAgent,
  } = useRelayPod();

  const scrollRef = useRef<HTMLDivElement | null>(null);
  const stickToBottomRef = useRef(true);
  const pendingJumpRef = useRef<{ timer: number; finishAtTop: boolean } | undefined>(undefined);
  const handledFocusSeqRef = useRef<number | null>(null);
  const lastTriggerByThreadRef = useRef<Record<string, string>>({});
  const lastAutoPrefillByThreadRef = useRef<Record<string, string>>({});
  const [highlightedMessageId, setHighlightedMessageId] = useState<
    string | null
  >(null);
  const [navigatedMessageId, setNavigatedMessageId] = useState<string | null>(null);
  const [contextMenu, setContextMenu] =
    useState<MessageContextMenuState | null>(null);
  const [wtMenuOpen, setWtMenuOpen] = useState(false);
  const [wtDiff, setWtDiff] = useState<WorktreeDiff | null>(null);
  const [confirmWorktreeId, setConfirmWorktreeId] = useState<string | null>(null);
  const [wtBusy, setWtBusy] = useState(false);
  const [wtError, setWtError] = useState<string | null>(null);

  const threadWorktree = useMemo(
    () =>
      activeThreadId
        ? (worktrees.find((w) => w.worktree.thread_id === activeThreadId) ??
          null)
        : null,
    [activeThreadId, worktrees],
  );

  const hasThreadWorktree = threadWorktree !== null;
  useEffect(() => {
    if (!capabilities.worktrees || !activeThreadId || hasThreadWorktree) return;

    // MCP runs outside the desktop process, so it cannot update this snapshot directly.
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout>;
    const refresh = async () => {
      await refreshWorktrees();
      if (!cancelled) timer = setTimeout(refresh, 3000);
    };
    void refresh();
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [activeThreadId, capabilities.worktrees, hasThreadWorktree, refreshWorktrees]);

  const threadWorkers =
    activeThreadId && activeChannelId
      ? state.activeWorkers.filter(
          (w) =>
            w.channel_id === activeChannelId && w.thread_id === activeThreadId,
        )
      : [];

  const replies = activeThreadId
    ? (state.repliesByParent[activeThreadId] ?? EMPTY_REPLIES)
    : EMPTY_REPLIES;

  const channelMessages = activeChannelId
    ? (state.messagesByChannel[activeChannelId] ?? [])
    : [];
  const parent = activeThreadId
    ? (channelMessages.find((m) => m.id === activeThreadId) ??
      threadParents[activeThreadId] ??
      null)
    : null;

  const messages = useMemo(
    () => (parent ? [parent, ...replies] : replies),
    [parent, replies],
  );
  const firstMessageId = messages[0]?.id;

  const unreadIdsByMessageId = useMemo(
    () => new Map(state.unread.map((item) => [item.message_id, item.id])),
    [state.unread],
  );
  const parentUnreadId = parent
    ? unreadIdsByMessageId.get(parent.id)
    : undefined;

  // Latest handle that responded in this thread (excluding the current user)
  const latestResponder = useMemo(() => {
    for (let i = messages.length - 1; i >= 0; i--) {
      const m = messages[i];
      if (!m) continue;
      if (!state.me || m.author_id !== state.me.id) {
        return { messageId: m.id, handle: m.author_handle };
      }
    }
    return null;
  }, [messages, state.me]);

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

  const clearJumpScrollTimer = useCallback(() => {
    window.clearTimeout(pendingJumpRef.current?.timer);
    pendingJumpRef.current = undefined;
  }, []);

  useEffect(() => {
    stickToBottomRef.current = true;
    setNavigatedMessageId(null);
    return clearJumpScrollTimer;
  }, [activeThreadId, clearJumpScrollTimer]);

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

  const waitForJumpToSettle = useCallback((finishAtTop: boolean) => {
    // Smooth scrolling emits intermediate events near the starting edge.
    // Wait for scrolling to settle, including jumps that don't move the viewport.
    clearJumpScrollTimer();
    const timer = window.setTimeout(() => {
      pendingJumpRef.current = undefined;
      const el = scrollRef.current;
      if (!el) return;
      if (finishAtTop && el.scrollTop > 0) {
        // The animation may stop early without another scroll event.
        el.scrollTo({ top: 0, behavior: "instant" });
        return;
      }
      // A jump to the bottom can resume following. A jump near it stays put.
      if (el.scrollHeight - el.clientHeight - el.scrollTop <= 1) {
        stickToBottomRef.current = true;
      }
    }, JUMP_SCROLL_IDLE_MS);
    pendingJumpRef.current = { timer, finishAtTop };
  }, [clearJumpScrollTimer]);

  const jumpToMessage = useCallback((messageId: string) => {
    const viewport = scrollRef.current;
    if (!viewport) return false;
    const target = viewport.querySelector<HTMLElement>(
      `[data-message-id="${CSS.escape(messageId)}"]`,
    );
    if (!target) return false;

    stickToBottomRef.current = false;
    const jumpToTop = messageId === firstMessageId;
    const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const behavior = reduceMotion ? "instant" : "smooth";
    waitForJumpToSettle(jumpToTop && !reduceMotion);
    if (jumpToTop) {
      viewport.scrollTo({ top: 0, behavior });
    } else {
      target.scrollIntoView({ block: "center", behavior });
    }
    setHighlightedMessageId(messageId);
    setNavigatedMessageId(messageId);
    return true;
  }, [firstMessageId, waitForJumpToSettle]);

  // Scroll to the target message when jumping into this thread from Unread Queue
  useEffect(() => {
    if (!focusedMessage || focusedMessage.threadId !== activeThreadId) return;
    if (handledFocusSeqRef.current === focusedMessage.seq) return;
    if (jumpToMessage(focusedMessage.messageId)) {
      handledFocusSeqRef.current = focusedMessage.seq;
    }
  }, [focusedMessage, activeThreadId, messages, jumpToMessage]);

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
    const pendingJump = pendingJumpRef.current;
    if (pendingJump) {
      waitForJumpToSettle(pendingJump.finishAtTop);
      return;
    }
    // Keep the destination selected until the viewport moves after the jump.
    setNavigatedMessageId(null);
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    stickToBottomRef.current = distanceFromBottom < 120;
  };

  const handleSend = async () => {
    if (!draft.trim()) return;
    stickToBottomRef.current = true;
    setNavigatedMessageId(null);
    if (pendingJumpRef.current) {
      clearJumpScrollTimer();
      // Supersede an in-flight smooth jump before the reply arrives.
      const el = scrollRef.current;
      if (el) el.scrollTop = el.scrollHeight;
    }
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
    if (hasTextSelection(e.currentTarget)) return;
    e.preventDefault();
    setContextMenu({ x: e.clientX, y: e.clientY, messageId });
  };

  const handleIsolateWorktree = async () => {
    if (!activeThreadId || !activeChannelId) return;
    setWtError(null);
    // Use the channel's configured default project directory, or let the user pick one.
    const channelProject = channelProjects[activeChannelId];
    const repoPath = channelProject ?? (await pickDirectory());
    if (!repoPath) return;
    setWtBusy(true);
    try {
      await createWorktree({
        threadId: activeThreadId,
        repoPath,
        baseRef: "HEAD",
        carryChanges: true,
        slug: parent?.body.slice(0, 32),
      });
    } catch (err) {
      setWtError(err instanceof Error ? err.message : String(err));
    } finally {
      setWtBusy(false);
    }
  };

  const handleOpenWtDiff = async () => {
    if (!threadWorktree) return;
    setWtError(null);
    setWtMenuOpen(false);
    try {
      const diff = await getWorktreeDiff(threadWorktree.worktree.id);
      setWtDiff(diff);
    } catch (err) {
      setWtError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleOpenWorktreeShell = async () => {
    if (!threadWorktree || !activeChannelId) return;
    setWtMenuOpen(false);
    setWtError(null);
    try {
      await openWorktreeShell(threadWorktree.worktree.id, activeChannelId);
    } catch (err) {
      setWtError(err instanceof Error ? err.message : String(err));
    }
  };

  const settleBlocked = threadWorkers.length > 0
    ? "Wait for the active agent turn to finish before settling."
    : terminalSessions.some((session) => session.thread_id === activeThreadId && session.alive)
      ? "Close the active terminal session before settling."
      : null;

  const handleSettleWorktree = async () => {
    if (!threadWorktree || wtBusy) return;
    setConfirmWorktreeId(null);
    if (settleBlocked) {
      setWtError(settleBlocked);
      return;
    }
    setWtError(null);
    setWtBusy(true);
    try {
      await removeWorktree(threadWorktree.worktree.id, {
        force: false,
        deleteBranch: false,
      });
    } catch (err) {
      setWtError(err instanceof Error ? err.message : String(err));
    } finally {
      setWtBusy(false);
    }
  };

  return (
    <aside
      style={{ width: `${widthPct}%` }}
      className="relative flex min-w-[260px] shrink-0 flex-col bg-zinc-900/60"
    >
      <div className="flex items-center justify-between gap-2 border-b border-zinc-800/90 px-4 py-3">
        <div className="flex min-w-0 items-center gap-2 text-xs font-semibold text-zinc-100">
          <MessageSquare className="h-3.5 w-3.5 shrink-0 text-blue-400" />
          <span>Thread</span>
          {capabilities.worktrees && threadWorktree && (
            <div className="relative">
              <button
                type="button"
                onClick={() => setWtMenuOpen((v) => !v)}
                className="flex max-w-[220px] items-center gap-1.5 rounded-md border border-blue-500/40 bg-blue-500/10 px-2 py-0.5 font-mono text-[11px] font-medium text-blue-200 hover:bg-blue-500/20"
                title={threadWorktree.worktree.worktree_path}
              >
                <GitBranch className="h-3 w-3 shrink-0 text-blue-400" />
                <span className="truncate">
                  {threadWorktree.worktree.branch}
                </span>
                {threadWorktree.dirty_files > 0 && (
                  <span className="shrink-0 text-[10px] text-amber-300">
                    •{threadWorktree.dirty_files}
                  </span>
                )}
              </button>
              {wtMenuOpen && (
                <div className="absolute left-0 top-full z-40 mt-1 w-64 rounded-lg border border-zinc-700 bg-zinc-900 p-2 shadow-xl">
                  <div className="mb-2 border-b border-zinc-800 pb-2">
                    <div className="truncate font-mono text-[11px] font-semibold text-zinc-100">
                      {threadWorktree.worktree.branch}
                    </div>
                    <div className="truncate font-mono text-[10px] text-zinc-500">
                      {threadWorktree.worktree.worktree_path}
                    </div>
                  </div>
                  <div className="flex flex-col gap-1 text-xs">
                    <button
                      type="button"
                      onClick={() => void handleOpenWtDiff()}
                      className="flex items-center gap-2 rounded px-2 py-1 text-left text-zinc-200 hover:bg-zinc-800"
                    >
                      <FileDiff className="h-3.5 w-3.5 text-blue-400" />
                      View Diff
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleOpenWorktreeShell()}
                      className="flex items-center gap-2 rounded px-2 py-1 text-left text-zinc-200 hover:bg-zinc-800"
                    >
                      <Terminal className="h-3.5 w-3.5 text-zinc-400" />
                      Open in Terminal
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setWtMenuOpen(false);
                        void openWorktreeIn(
                          threadWorktree.worktree.worktree_path,
                          "finder",
                        );
                      }}
                      className="flex items-center gap-2 rounded px-2 py-1 text-left text-zinc-200 hover:bg-zinc-800"
                    >
                      <Folder className="h-3.5 w-3.5 text-zinc-400" />
                      Open Folder
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}
          {capabilities.worktrees && (
            <button
              type="button"
              disabled={wtBusy}
              onClick={() => {
                if (!threadWorktree) {
                  void handleIsolateWorktree();
                  return;
                }
                setWtMenuOpen(false);
                setWtError(settleBlocked);
                if (!settleBlocked) setConfirmWorktreeId(threadWorktree.worktree.id);
              }}
              className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2 py-0.5 text-[11px] font-medium text-zinc-300 hover:border-zinc-600 hover:text-zinc-100 disabled:opacity-50"
            >
              <GitBranch className="h-3 w-3 text-zinc-400" />
              {threadWorktree
                ? (wtBusy ? "Settling…" : "Settle Worktree")
                : (wtBusy ? "Creating…" : "Isolate in Worktree")}
            </button>
          )}
        </div>
        <button
          type="button"
          onClick={closeThread}
          className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <ThreadNavigator
        messages={messages}
        navigatedMessageId={navigatedMessageId}
        scrollRef={scrollRef}
        onScroll={handleScroll}
        onScrollInput={clearJumpScrollTimer}
        onNavigate={jumpToMessage}
      >
        {parent && (
          <div
            data-message-id={parent.id}
            onContextMenu={
              parentUnreadId
                ? undefined
                : (e) => openMessageContextMenu(e, parent.id)
            }
            className={`border-b border-zinc-800/80 pb-4 transition-colors ${parentUnreadId ? "p-3" : ""} ${
              highlightedMessageId === parent.id
                ? "rounded-lg bg-blue-500/15 ring-2 ring-blue-400/70"
                : parentUnreadId
                  ? "rounded-lg bg-blue-500/5 ring-1 ring-blue-500/20"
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
              {parentUnreadId && (
                <AcknowledgeButton
                  iconOnly
                  onAcknowledge={() => void ackUnread(parentUnreadId)}
                />
              )}
            </div>
            <MessageBody body={parent.body} />
          </div>
        )}

        <div className="space-y-3">
          {replies.map((reply) => {
            const unreadId = unreadIdsByMessageId.get(reply.id);
            const isHighlighted = highlightedMessageId === reply.id;
            return (
              <div
                key={reply.id}
                data-message-id={reply.id}
                onContextMenu={
                  unreadId
                    ? undefined
                    : (e) => openMessageContextMenu(e, reply.id)
                }
                className={`rounded-lg p-3 transition-colors ${
                  isHighlighted
                    ? "bg-blue-500/15 ring-2 ring-blue-400/70"
                    : unreadId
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
                  {unreadId && (
                    <AcknowledgeButton
                      iconOnly
                      onAcknowledge={() => void ackUnread(unreadId)}
                    />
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
      </ThreadNavigator>

      <Dialog.Root
        open={confirmWorktreeId !== null && confirmWorktreeId === threadWorktree?.worktree.id}
        onOpenChange={(open) => !open && setConfirmWorktreeId(null)}
      >
        <Dialog.Portal>
          <Dialog.Backdrop className="fixed inset-0 z-50 bg-black/60" />
          <Dialog.Popup className="fixed left-1/2 top-1/2 z-50 w-[min(440px,calc(100vw-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-xl border border-zinc-800 bg-zinc-900 p-5 text-zinc-100 shadow-xl">
            <Dialog.Title className="text-sm font-semibold">Settle worktree?</Dialog.Title>
            <Dialog.Description className="mt-2 text-sm text-zinc-300">
              This removes the managed checkout and keeps the branch for local checkout.
              Future turns use the channel’s working directory.
            </Dialog.Description>
            <div className="mt-4 flex justify-end gap-2 text-xs">
              <Dialog.Close className="rounded-md px-3 py-2 text-zinc-300 hover:bg-zinc-800">
                Cancel
              </Dialog.Close>
              <button
                type="button"
                onClick={() => void handleSettleWorktree()}
                className="rounded-md bg-blue-600 px-3 py-2 font-medium hover:bg-blue-500"
              >
                Settle Worktree
              </button>
            </div>
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>

      {wtError && (
        <div className="flex items-center justify-between border-t border-red-500/30 bg-red-500/10 px-3 py-1.5 text-[11px] text-red-200">
          <span className="break-words" role="alert">{wtError}</span>
          <button
            type="button"
            onClick={() => setWtError(null)}
            className="ml-2 rounded p-0.5 hover:bg-red-500/20"
          >
            <X className="h-3 w-3" />
          </button>
        </div>
      )}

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

      <WorktreeDiffModal diff={wtDiff} onClose={() => setWtDiff(null)} />
    </aside>
  );
}

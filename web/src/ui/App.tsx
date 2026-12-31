import React, {
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  AlertCircle,
  Archive,
  Hash,
  MessageSquare,
  ShieldAlert,
  Square,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import {
  channelDraftKey,
  type Channel,
  type Identity,
  type SearchHit,
} from "../api/index.js";
import { agentHandleAction, appendMention } from "./agentHandle.js";
import { RelayPodProvider, useRelayPod } from "./context.js";
import { searchHitToJumpTarget } from "./search.js";
import { hasTextSelection } from "./textSelection.js";
import { useMessageSearch } from "./useMessageSearch.js";
import { AcknowledgeButton } from "./components/AcknowledgeButton.js";
import { AgentHandleMenu } from "./components/AgentHandleMenu.js";
import { AgentModal } from "./components/AgentModal.js";
import {
  AgentStreamCard,
  AgentStreamPreview,
} from "./components/AgentStreamCard.js";
import { ChannelSettingsModal } from "./components/ChannelSettingsModal.js";
import { Composer } from "./components/Composer.js";
import { DeleteMessageDialog } from "./components/DeleteMessageDialog.js";
import { MessageBody } from "./components/MessageBody.js";
import {
  MessageContextMenu,
  type MessageContextMenuState,
} from "./components/MessageContextMenu.js";
import { SearchResultsView } from "./components/SearchResultsView.js";
import { SettingsPage } from "./components/SettingsPage.js";
import { Sidebar } from "./components/Sidebar.js";
import { TerminalPanel } from "./components/TerminalPanel.js";
import { ThreadDrawer } from "./components/ThreadDrawer.js";
import { TopBarSearch } from "./components/TopBarSearch.js";
import { WorkspaceModal } from "./components/WorkspaceModal.js";
import { WorkspaceRail } from "./components/WorkspaceRail.js";

function RelayPodShell() {
  const {
    capabilities,
    activeWorkspace,
    state,
    activeChannelId,
    activeThreadId,
    focusedMessage,
    runtimeSnapshots,
    terminalSessions,
    terminalPanelOpen,
    openTerminalTab,
    errorBanner,
    clearError,
    selectChannel,
    openThread,
    jumpToMessage,
    searchMessages,
    createChannel,
    deleteChannel,
    sendMessage,
    deleteMessage,
    ackUnread,
    ackUnreadBatch,
    resolveApproval,
    updateDraft,
    stopRuntimeAgent,
  } = useRelayPod();

  const sidebarId = useId();
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [showUnread, setShowUnread] = useState(false);
  const [isAcknowledgingAll, setIsAcknowledgingAll] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [showWorkspaceModal, setShowWorkspaceModal] = useState(false);
  const [showAgentModal, setShowAgentModal] = useState(false);
  const [editingAgent, setEditingAgent] = useState<Identity | null>(null);
  const [showCreateChannel, setShowCreateChannel] = useState(false);
  const [editingChannelSettings, setEditingChannelSettings] =
    useState<Channel | null>(null);
  const [newChannelName, setNewChannelName] = useState("");
  const [newChannelDesc, setNewChannelDesc] = useState("");
  const [deletingChannel, setDeletingChannel] = useState<Channel | null>(null);
  const [isDeletingChannel, setIsDeletingChannel] = useState(false);
  const [messageToDeleteId, setMessageToDeleteId] = useState<string | null>(null);
  const [highlightedFeedMessageId, setHighlightedFeedMessageId] = useState<
    string | null
  >(null);
  const [threadWidthPct, setThreadWidthPct] = useState(50);
  const [isResizingThread, setIsResizingThread] = useState(false);
  const [contextMenu, setContextMenu] =
    useState<MessageContextMenuState | null>(null);
  const contentSplitRef = useRef<HTMLDivElement | null>(null);
  const channelComposerRef = useRef<HTMLTextAreaElement | null>(null);
  const feedScrollRef = useRef<HTMLDivElement | null>(null);
  const feedStickToBottomRef = useRef(true);
  const feedScrollTopRef = useRef(0);
  const savedFeedChannelIdRef = useRef<string | null>(null);
  const prevSearchOpenRef = useRef(false);
  const handledFeedFocusSeqRef = useRef<number | null>(null);
  const prevThreadOpenRef = useRef(false);

  // Always start thread panel at 50% when opened
  useEffect(() => {
    const isOpen = activeThreadId !== null;
    if (isOpen && !prevThreadOpenRef.current) {
      setThreadWidthPct(50);
    }
    prevThreadOpenRef.current = isOpen;
  }, [activeThreadId]);

  useEffect(() => {
    if (!isResizingThread) return;
    const handlePointerMove = (e: PointerEvent) => {
      const container = contentSplitRef.current;
      if (!container) return;
      const rect = container.getBoundingClientRect();
      if (rect.width <= 0) return;
      const rawPct = ((rect.right - e.clientX) / rect.width) * 100;
      setThreadWidthPct(Math.min(75, Math.max(25, rawPct)));
    };
    const handlePointerUp = () => setIsResizingThread(false);
    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";
    return () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };
  }, [isResizingThread]);

  const activeChannel =
    state.channels.find((c) => c.id === activeChannelId) ?? null;
  const messages = activeChannelId
    ? (state.messagesByChannel[activeChannelId] ?? [])
    : [];
  const messageToDelete = messageToDeleteId
    ? messages.find((msg) => msg.id === messageToDeleteId)
    : undefined;
  const workspaceId = activeWorkspace?.id;
  const isWorkspaceHydrated = activeWorkspace !== null && state.me !== null;
  const search = useMessageSearch({
    workspaceId,
    searchMessages,
  });

  useEffect(() => {
    setMessageToDeleteId(null);
    feedStickToBottomRef.current = true;
    feedScrollTopRef.current = 0;
  }, [workspaceId, activeChannelId]);

  const unreadThreadIds = useMemo(
    () => new Set(state.unread.map((item) => item.parent_id ?? item.message_id)),
    [state.unread],
  );
  const draftKey = activeChannelId ? channelDraftKey(activeChannelId) : "";
  const draft = draftKey ? (state.drafts[draftKey] ?? "") : "";

  const activeRuntimeSnap = activeWorkspace
    ? runtimeSnapshots[activeWorkspace.id]
    : undefined;

  const channelWorkers = activeChannelId
    ? state.activeWorkers.filter((w) => w.channel_id === activeChannelId)
    : [];
  const channelLevelWorkers = channelWorkers.filter((w) => w.thread_id === null);

  const channelStreamSignature = channelWorkers
    .map(
      (w) =>
        `${w.identity_id}:${w.thread_id ?? ""}:${w.state}:${w.progress?.step ?? ""}:${w.progress?.thinking?.length ?? 0}:${w.progress?.text?.length ?? 0}`,
    )
    .join("|");

  useEffect(() => {
    const el = feedScrollRef.current;
    if (
      el &&
      feedStickToBottomRef.current &&
      !showUnread &&
      !search.isOpen &&
      !(focusedMessage && focusedMessage.channelId === activeChannelId)
    ) {
      el.scrollTop = el.scrollHeight;
    }
  }, [
    activeChannelId,
    messages.length,
    channelStreamSignature,
    showUnread,
    search.isOpen,
    focusedMessage,
  ]);

  // Scroll the main channel feed to the thread root when jumping from Unread Queue or Search
  useEffect(() => {
    if (
      showUnread ||
      search.isOpen ||
      !focusedMessage ||
      focusedMessage.channelId !== activeChannelId
    ) {
      return;
    }
    if (handledFeedFocusSeqRef.current === focusedMessage.seq) return;
    const container = feedScrollRef.current;
    if (!container) return;
    const targetEl = container.querySelector<HTMLElement>(
      `[data-message-id="${CSS.escape(focusedMessage.threadId)}"]`,
    );
    if (!targetEl) return;
    feedStickToBottomRef.current = false;
    handledFeedFocusSeqRef.current = focusedMessage.seq;
    targetEl.scrollIntoView({ block: "center", behavior: "smooth" });
    setHighlightedFeedMessageId(focusedMessage.threadId);
  }, [focusedMessage, activeChannelId, messages, showUnread, search.isOpen]);

  useEffect(() => {
    if (!highlightedFeedMessageId) return;
    const timer = window.setTimeout(() => {
      setHighlightedFeedMessageId(null);
    }, 2000);
    return () => window.clearTimeout(timer);
  }, [highlightedFeedMessageId]);

  // Preserve the channel feed's reading position when dismissing search mode
  // without jumping to a result.
  useLayoutEffect(() => {
    const wasSearchOpen = prevSearchOpenRef.current;
    prevSearchOpenRef.current = search.isOpen;
    if (!wasSearchOpen || search.isOpen || showUnread) return;
    const hasPendingFocus =
      focusedMessage !== null &&
      focusedMessage.channelId === activeChannelId &&
      handledFeedFocusSeqRef.current !== focusedMessage.seq;
    if (hasPendingFocus) return;
    const el = feedScrollRef.current;
    if (!el) return;
    if (savedFeedChannelIdRef.current !== activeChannelId) {
      el.scrollTop = el.scrollHeight;
      return;
    }
    el.scrollTop = feedStickToBottomRef.current
      ? el.scrollHeight
      : feedScrollTopRef.current;
  }, [search.isOpen, showUnread, focusedMessage, activeChannelId]);

  const handleFeedScroll = () => {
    if (showUnread) return;
    const el = feedScrollRef.current;
    if (!el) return;
    feedScrollTopRef.current = el.scrollTop;
    savedFeedChannelIdRef.current = activeChannelId;
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    feedStickToBottomRef.current = distanceFromBottom < 120;
  };

  const handleOpenSearch = () => {
    if (!isWorkspaceHydrated) return;
    if (!showUnread && feedScrollRef.current) {
      feedScrollTopRef.current = feedScrollRef.current.scrollTop;
      savedFeedChannelIdRef.current = activeChannelId;
    }
    setShowUnread(false);
    search.open();
  };

  const handleSelectSearchHit = (hit: SearchHit) => {
    const target = searchHitToJumpTarget(hit);
    setShowUnread(false);
    void jumpToMessage(target.channelId, target.messageId, target.parentId);
  };

  const handleAgentClick = (agent: Identity) => {
    const action = agentHandleAction(agent, state.activeWorkers);
    if (!action) return;

    if (action.kind === "activity") {
      search.close();
      setShowUnread(false);
      const { channel_id, thread_id } = action.worker;
      if (thread_id) {
        if (channel_id === activeChannelId) {
          void openThread(thread_id);
        } else {
          void jumpToMessage(channel_id, thread_id);
        }
      } else {
        void selectChannel(channel_id);
      }
      return;
    }

    if (!draftKey) return;
    search.close();
    setShowUnread(false);
    updateDraft(draftKey, (current) => appendMention(current, agent.handle));
    requestAnimationFrame(() => {
      const textarea = channelComposerRef.current;
      if (!textarea) return;
      textarea.focus();
      const end = textarea.value.length;
      textarea.setSelectionRange(end, end);
    });
  };

  const handleSend = async () => {
    if (!activeChannelId || !draft.trim()) return;
    feedStickToBottomRef.current = true;
    await sendMessage(activeChannelId, draft, null);
  };

  const handleCreateChannel = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newChannelName.trim()) return;
    await createChannel({
      name: newChannelName.trim().replace(/^#+/, ""),
      description: newChannelDesc.trim(),
    });
    setNewChannelName("");
    setNewChannelDesc("");
    setShowCreateChannel(false);
    search.close();
    setShowUnread(false);
  };

  const handleAckAll = async () => {
    setIsAcknowledgingAll(true);
    try {
      await ackUnreadBatch(state.unread.map((item) => item.id));
    } finally {
      setIsAcknowledgingAll(false);
    }
  };

  const handleConfirmDeleteChannel = async () => {
    if (!deletingChannel || isDeletingChannel) return;
    setIsDeletingChannel(true);
    try {
      await deleteChannel(deletingChannel.id);
      setDeletingChannel(null);
    } catch {
      // Error banner is shown by context
    } finally {
      setIsDeletingChannel(false);
    }
  };

  return (
    <div className="flex h-full w-full overflow-hidden bg-zinc-950 text-zinc-100">
      <WorkspaceRail
        sidebarId={sidebarId}
        sidebarOpen={sidebarOpen}
        onToggleSidebar={() => setSidebarOpen((open) => !open)}
        onOpenAddWorkspace={() => setShowWorkspaceModal(true)}
        settingsOpen={showSettings}
        onToggleSettings={() => setShowSettings((v) => !v)}
      />

      <Sidebar
        id={sidebarId}
        open={sidebarOpen}
        onOpenCreateChannel={() => setShowCreateChannel(true)}
        onOpenChannelSettings={(ch) => setEditingChannelSettings(ch)}
        onOpenCreateAgent={() => {
          setEditingAgent(null);
          setShowAgentModal(true);
        }}
        onAgentClick={handleAgentClick}
        onEditAgent={(agent) => {
          setEditingAgent(agent);
          setShowAgentModal(true);
        }}
        onSelectChannel={(channelId) => {
          search.close();
          setShowUnread(false);
          void selectChannel(channelId);
        }}
        onToggleUnread={() => {
          search.close();
          setShowUnread((v) => !v);
        }}
        showUnread={showUnread}
      />

      {/* Workspace Content + Bottom Terminal Drawer */}
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
      {/* Main + Thread Split Area */}
      <div ref={contentSplitRef} className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
      {/* Main Column */}
      <main className="flex min-w-0 flex-1 flex-col">
        {/* Top Bar */}
        <header className="flex items-center justify-between gap-3 border-b border-zinc-800/90 bg-zinc-950/90 px-4 py-2.5">
          <div className="flex min-w-0 items-center gap-2">
            {showUnread ? (
              <h1 className="text-sm font-semibold text-zinc-100">
                Unread Queue ({state.unread.length})
              </h1>
            ) : activeChannel ? (
              <>
                <Hash className="h-4 w-4 shrink-0 text-zinc-500" />
                <h1 className="truncate text-sm font-semibold text-zinc-100">
                  {activeChannel.name}
                </h1>
                {activeChannel.description && !search.isOpen && (
                  <span className="hidden truncate text-xs text-zinc-500 sm:inline">
                    — {activeChannel.description}
                  </span>
                )}
              </>
            ) : (
              <h1 className="text-sm font-semibold text-zinc-400">
                {activeWorkspace ? "Select a channel" : "No workspace connected"}
              </h1>
            )}
          </div>
          <div className="flex min-w-0 items-center justify-end gap-2">
            {showUnread && (
              <button
                type="button"
                onClick={() => void handleAckAll()}
                disabled={isAcknowledgingAll || state.unread.length === 0}
                className="shrink-0 rounded-md bg-zinc-800 px-2 py-1 text-xs font-medium text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
              >
                {isAcknowledgingAll ? "Acknowledging…" : "Ack All"}
              </button>
            )}
            <TopBarSearch
              isOpen={search.isOpen}
              query={search.query}
              isLoading={search.isLoading}
              disabled={!isWorkspaceHydrated}
              onOpen={handleOpenSearch}
              onClose={search.close}
              onQueryChange={search.setQuery}
              onSubmit={search.submitNow}
            />
          </div>
        </header>

        {/* Error Banner */}
        {errorBanner && (
          <div className="flex items-center justify-between border-b border-red-500/30 bg-red-500/10 px-4 py-2 text-xs text-red-300">
            <span className="flex items-center gap-2">
              <AlertCircle className="h-3.5 w-3.5 shrink-0" />
              {errorBanner}
            </span>
            <button
              type="button"
              onClick={clearError}
              className="rounded p-0.5 hover:bg-red-500/20"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {/* Pending Approvals Banner */}
        {state.approvals.length > 0 && (
          <div className="border-b border-amber-500/30 bg-amber-500/10 px-4 py-2 space-y-2">
            {state.approvals.map((req) => (
              <div
                key={req.request_id}
                className="flex flex-wrap items-center justify-between gap-2 text-xs"
              >
                <div className="flex items-center gap-2 text-amber-200">
                  <ShieldAlert className="h-3.5 w-3.5 shrink-0 text-amber-400" />
                  <span className="font-semibold">@{req.handle}</span>
                  <span>{req.summary}</span>
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() =>
                      void resolveApproval(req.request_id, "approve")
                    }
                    className="rounded bg-emerald-600 px-2 py-0.5 text-[11px] font-medium text-white hover:bg-emerald-500"
                  >
                    Approve
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void resolveApproval(
                        req.request_id,
                        "approve_for_session",
                      )
                    }
                    className="rounded bg-blue-600 px-2 py-0.5 text-[11px] font-medium text-white hover:bg-blue-500"
                  >
                    Session
                  </button>
                  <button
                    type="button"
                    onClick={() => void resolveApproval(req.request_id, "deny")}
                    className="rounded bg-zinc-800 px-2 py-0.5 text-[11px] font-medium text-zinc-300 hover:bg-zinc-700"
                  >
                    Deny
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}

        {/* Inline Create Channel Bar */}
        {showCreateChannel && (
          <form
            onSubmit={handleCreateChannel}
            className="flex flex-wrap items-center gap-2 border-b border-zinc-800 bg-zinc-900/70 px-4 py-2.5"
          >
            <input
              type="text"
              value={newChannelName}
              onChange={(e) => setNewChannelName(e.target.value)}
              placeholder="channel-name"
              className="rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-100 focus:border-blue-500 focus:outline-none"
            />
            <input
              type="text"
              value={newChannelDesc}
              onChange={(e) => setNewChannelDesc(e.target.value)}
              placeholder="Optional description"
              className="flex-1 rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-100 focus:border-blue-500 focus:outline-none"
            />
            <button
              type="submit"
              className="rounded-lg bg-blue-600 px-3 py-1 text-xs font-medium text-white hover:bg-blue-500"
            >
              Create
            </button>
            <button
              type="button"
              onClick={() => setShowCreateChannel(false)}
              className="rounded-lg px-2 py-1 text-xs text-zinc-400 hover:text-zinc-200"
            >
              Cancel
            </button>
          </form>
        )}

        {/* Feed, Search Results, or Unread Queue */}
        {isWorkspaceHydrated && search.isOpen ? (
          <SearchResultsView
            query={search.query}
            executedQuery={search.executedQuery}
            hits={search.hits}
            isLoading={search.isLoading}
            error={search.error}
            selectedMessageId={focusedMessage?.messageId ?? null}
            onSelectHit={handleSelectSearchHit}
            onRetry={search.submitNow}
          />
        ) : (
        <div
          ref={feedScrollRef}
          onScroll={handleFeedScroll}
          className="flex-1 overflow-y-auto px-5 py-4 space-y-4"
        >
          {!activeWorkspace ? (
            <div className="flex h-full flex-col items-center justify-center text-center space-y-3">
              <p className="text-sm text-zinc-400">
                Connect a remote RelayPod server or create a local workspace to
                get started.
              </p>
              <button
                type="button"
                onClick={() => setShowWorkspaceModal(true)}
                className="rounded-lg bg-blue-600 px-4 py-2 text-xs font-medium text-white hover:bg-blue-500"
              >
                Add Workspace
              </button>
            </div>
          ) : showUnread ? (
            state.unread.length === 0 ? (
              <div className="py-12 text-center text-xs text-zinc-500">
                You're all caught up.
              </div>
            ) : (
              state.unread.map((item) => (
                <div
                  key={item.id}
                  role="button"
                  tabIndex={0}
                  onClick={(e) => {
                    if (e.detail !== 0 && hasTextSelection(e.currentTarget)) return;
                    setShowUnread(false);
                    void jumpToMessage(
                      item.channel_id,
                      item.message_id,
                      item.parent_id,
                    );
                  }}
                  onKeyDown={(e) => {
                    if (e.target !== e.currentTarget) return;
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      setShowUnread(false);
                      void jumpToMessage(
                        item.channel_id,
                        item.message_id,
                        item.parent_id,
                      );
                    }
                  }}
                  className="cursor-pointer rounded-xl border border-zinc-800 bg-zinc-900/60 p-3.5 space-y-2 transition-colors hover:border-zinc-700 hover:bg-zinc-900"
                >
                  <div className="flex items-center justify-between text-xs">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-zinc-400">
                        #{item.channel_name}
                      </span>
                      <span className="font-semibold text-zinc-100">
                        @{item.author_handle}
                      </span>
                      <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-400">
                        {item.reason}
                      </span>
                    </div>
                    <AcknowledgeButton
                      onAcknowledge={() => void ackUnread(item.id)}
                    />
                  </div>
                  <MessageBody body={item.body} />
                </div>
              ))
            )
          ) : (
            messages.map((msg) => {
              const isUnread = unreadThreadIds.has(msg.id);
              const isHighlighted = highlightedFeedMessageId === msg.id;
              return (
              <article
                key={msg.id}
                data-message-id={msg.id}
                onContextMenu={(e) => {
                  if (hasTextSelection(e.currentTarget)) return;
                  e.preventDefault();
                  setContextMenu({
                    x: e.clientX,
                    y: e.clientY,
                    messageId: msg.id,
                  });
                }}
                className={`group rounded-xl px-3 py-2 transition-colors hover:bg-zinc-900/60 ${
                  isHighlighted
                    ? "bg-blue-500/15 ring-2 ring-blue-400/70"
                    : isUnread
                      ? "bg-blue-500/5 ring-1 ring-blue-500/20"
                      : ""
                }`}
              >
                <div className="mb-1 flex items-center justify-between">
                  <div className="flex items-center gap-2 text-xs">
                    {msg.author_kind === "agent" ? (
                      <AgentHandleMenu
                        identityId={msg.author_id}
                        handle={msg.author_handle}
                        channelId={msg.channel_id}
                        threadId={msg.parent_id ?? msg.id}
                      />
                    ) : (
                      <span className="font-semibold text-zinc-100">
                        @{msg.author_handle}
                      </span>
                    )}
                    <span className="text-[11px] text-zinc-500">
                      {new Date(msg.created_at * 1000).toLocaleTimeString([], {
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </span>
                    {isUnread && (
                      <span
                        title="Thread has unacknowledged messages"
                        className="rounded bg-blue-500/15 px-1.5 py-0.5 text-[10px] font-medium text-blue-300"
                      >
                        Un-acked
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                    <button
                      type="button"
                      onClick={() => void openThread(msg.id)}
                      className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                      title="Open thread"
                    >
                      <MessageSquare className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => setMessageToDeleteId(msg.id)}
                      className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-red-400"
                      title="Delete message"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
                <MessageBody body={msg.body} />
                <div className="mt-2 flex flex-wrap items-center gap-1.5">
                  {(msg.reply_count ?? 0) > 0 && (
                    <button
                      type="button"
                      onClick={() => void openThread(msg.id)}
                      className="inline-flex items-center gap-1.5 rounded-md bg-blue-500/10 px-2 py-0.5 text-[11px] font-medium text-blue-300 hover:bg-blue-500/20"
                    >
                      <MessageSquare className="h-3 w-3" />
                      {msg.reply_count}{" "}
                      {msg.reply_count === 1 ? "reply" : "replies"}
                    </button>
                  )}
                  {terminalSessions
                    .filter((t) => t.thread_id === msg.id && t.harness !== "shell")
                    .map((t) => (
                      <button
                        key={t.terminal_id}
                        type="button"
                        onClick={() => openTerminalTab(t.terminal_id)}
                        title={`@${t.handle} is in Terminal mode — click to open terminal`}
                        className="inline-flex items-center gap-1 rounded-md bg-emerald-500/15 px-2 py-0.5 text-[11px] font-medium text-emerald-300 ring-1 ring-emerald-500/30 hover:bg-emerald-500/25"
                      >
                        <Terminal className="h-3 w-3" />
                        <span>@{t.handle} TUI</span>
                      </button>
                    ))}
                </div>
                {channelWorkers
                  .filter((w) => w.thread_id === msg.id)
                  .map((w) => (
                    <AgentStreamPreview
                      key={`${w.identity_id}:${w.thread_id ?? ""}`}
                      worker={w}
                      onClick={() => void openThread(msg.id)}
                    />
                  ))}
              </article>
              );
            })
          )}
          {!showUnread &&
            activeWorkspace &&
            channelLevelWorkers.map((worker) => {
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
                  key={`${worker.identity_id}:channel`}
                  worker={worker}
                  onStop={
                    capabilities.agentRuntime && localTarget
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
        )}

        {/* Active Workers Strip */}
        {state.activeWorkers.length > 0 && (
          <div className="flex flex-wrap items-center gap-2 border-t border-zinc-800/80 bg-zinc-900/40 px-4 py-1.5 text-[11px] text-zinc-400">
            {state.activeWorkers.map((w) => {
              const localTarget =
                w.state === "working"
                  ? activeRuntimeSnap?.targets.find(
                      (t) =>
                        (t.identity_id === w.identity_id ||
                          t.handle === w.handle ||
                          t.token_name === w.handle) &&
                        t.phase.kind === "working",
                    )
                  : undefined;
              return (
                <span
                  key={`${w.identity_id}:${w.channel_id}:${w.thread_id ?? ""}`}
                  className="inline-flex items-center gap-1.5 rounded-full bg-zinc-800/80 px-2.5 py-0.5"
                >
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      w.state === "blocked"
                        ? "bg-amber-400"
                        : "bg-emerald-400 animate-pulse"
                    }`}
                  />
                  <span className="text-zinc-200">@{w.handle}</span>
                  <span className="max-w-[200px] truncate">
                    {w.progress?.step ?? w.state}
                  </span>
                  {capabilities.agentRuntime && activeWorkspace && localTarget && (
                    <button
                      type="button"
                      title={`Stop @${w.handle}`}
                      onClick={() =>
                        void stopRuntimeAgent(
                          activeWorkspace.id,
                          localTarget.token_name,
                        )
                      }
                      className="ml-1 inline-flex items-center gap-0.5 rounded bg-red-500/20 px-1.5 py-0.5 text-[10px] font-medium text-red-300 hover:bg-red-500/30"
                    >
                      <Square className="h-2.5 w-2.5" />
                      Stop
                    </button>
                  )}
                </span>
              );
            })}
          </div>
        )}

        {/* Composer */}
        {!showUnread && !search.isOpen && activeChannel && (
          <Composer
            textareaRef={channelComposerRef}
            value={draft}
            onChange={(next) => updateDraft(draftKey, next)}
            onSubmit={handleSend}
            identities={state.identities}
            placeholder={`Message #${activeChannel.name}… (type @ to mention an agent)`}
          />
        )}
      </main>

      {activeThreadId && (
        <>
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Resize thread panel"
            onPointerDown={() => setIsResizingThread(true)}
            onDoubleClick={() => setThreadWidthPct(50)}
            className={`w-1 shrink-0 cursor-col-resize transition-colors ${
              isResizingThread
                ? "bg-blue-500"
                : "bg-zinc-800/90 hover:bg-blue-500/60"
            }`}
          />
          <ThreadDrawer widthPct={threadWidthPct} />
        </>
      )}
      </div>

      {/* VS Code-style Bottom Terminal Drawer */}
      <TerminalPanel />

      {terminalSessions.length > 0 && !terminalPanelOpen && (
        <div className="flex items-center justify-between border-t border-zinc-800 bg-zinc-900/90 px-3 py-1 text-xs">
          <div className="flex items-center gap-1.5 overflow-x-auto">
            {terminalSessions.map((t) => (
              <button
                key={t.terminal_id}
                type="button"
                title={
                  t.harness === "shell"
                    ? "Open worktree terminal"
                    : t.alive
                    ? `Open @${t.handle} terminal`
                    : `Re-open @${t.handle} terminal session`
                }
                onClick={() => openTerminalTab(t.terminal_id)}
                className="inline-flex items-center gap-1.5 rounded bg-zinc-800/80 px-2 py-0.5 text-[11px] font-medium text-emerald-300 hover:bg-zinc-800"
              >
                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
                <Terminal className="h-3 w-3" />
                <span>{t.harness === "shell" ? t.handle : `@${t.handle}`}</span>
              </button>
            ))}
          </div>
          <span className="text-[10px] text-zinc-500">
            Terminal sessions active
          </span>
        </div>
      )}
      </div>

      <SettingsPage
        open={showSettings}
        onClose={() => setShowSettings(false)}
      />

      <ChannelSettingsModal
        channel={editingChannelSettings}
        onArchiveChannel={(ch) => setDeletingChannel(ch)}
        onClose={() => setEditingChannelSettings(null)}
      />

      <MessageContextMenu
        menu={contextMenu}
        onClose={() => setContextMenu(null)}
      />

      <WorkspaceModal
        open={showWorkspaceModal}
        onClose={() => setShowWorkspaceModal(false)}
      />
      <AgentModal
        open={showAgentModal}
        editing={editingAgent}
        onClose={() => {
          setShowAgentModal(false);
          setEditingAgent(null);
        }}
      />

      {messageToDelete && (
        <DeleteMessageDialog
          key={messageToDelete.id}
          message={messageToDelete}
          onDelete={deleteMessage}
          onClose={() => setMessageToDeleteId((id) => id === messageToDelete.id ? null : id)}
        />
      )}

      {deletingChannel && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs"
          onClick={() => {
            if (!isDeletingChannel) setDeletingChannel(null);
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="delete-channel-title"
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-sm rounded-2xl border border-zinc-800 bg-zinc-900 p-5 shadow-2xl space-y-4"
          >
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-2">
                <Archive className="h-4 w-4 shrink-0 text-red-400" />
                <h2
                  id="delete-channel-title"
                  className="text-sm font-semibold text-zinc-100"
                >
                  Archive #{deletingChannel.name}?
                </h2>
              </div>
              <button
                type="button"
                disabled={isDeletingChannel}
                onClick={() => setDeletingChannel(null)}
                className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200 disabled:opacity-50"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <p className="text-xs leading-relaxed text-zinc-400">
              If this channel contains messages, it will be archived and hidden
              from the sidebar while preserving its history. If it has no
              messages, it will be removed.
            </p>
            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                type="button"
                disabled={isDeletingChannel}
                onClick={() => setDeletingChannel(null)}
                className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs font-medium text-zinc-300 hover:bg-zinc-800 disabled:opacity-50"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={isDeletingChannel}
                onClick={() => void handleConfirmDeleteChannel()}
                className="rounded-lg bg-red-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-red-500 disabled:opacity-50"
              >
                {isDeletingChannel ? "Archiving…" : "Archive channel"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export function App() {
  return (
    <RelayPodProvider>
      <RelayPodShell />
    </RelayPodProvider>
  );
}

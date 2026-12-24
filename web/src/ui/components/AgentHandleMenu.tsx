import { useEffect, useRef, useState } from "react";
import { Loader2, MessageSquare, Terminal } from "lucide-react";
import { useRelayPod } from "../context.js";

interface AgentHandleMenuProps {
  readonly identityId: string;
  readonly handle: string;
  readonly channelId: string;
  readonly threadId: string;
}

const SUPPORTED_TUI_HARNESSES = new Set([
  "claude",
  "claude-code",
  "codex",
  "agy",
]);

export function AgentHandleMenu({
  identityId,
  handle,
  channelId,
  threadId,
}: AgentHandleMenuProps) {
  const {
    capabilities,
    activeWorkspace,
    state,
    runtimeSnapshots,
    terminalSessions,
    switchingTerminalIds,
    forkSessionToTerminal,
    switchTerminalToChat,
    openTerminalTab,
  } = useRelayPod();

  const [menuOpen, setMenuOpen] = useState(false);
  const [forking, setForking] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);

  const terminalSession = terminalSessions.find(
    (s) =>
      (s.identity_id === identityId || s.handle === handle) &&
      s.thread_id === threadId,
  );
  const isTerminalMode = Boolean(terminalSession);
  const isSwitching = terminalSession
    ? switchingTerminalIds.has(terminalSession.terminal_id)
    : false;

  const identity = state.identities.find(
    (i) => i.id === identityId || i.handle === handle,
  );
  const harness = identity?.agent_config?.harness?.toLowerCase() ?? "";
  const activeSnap = activeWorkspace
    ? runtimeSnapshots[activeWorkspace.id]
    : undefined;
  const isLocalRuntimeAgent = Boolean(
    activeSnap?.targets.some(
      (t) =>
        t.identity_id === identityId ||
        t.handle === handle ||
        t.token_name === handle,
    ),
  );
  const canForkToTerminal =
    capabilities.agentRuntime &&
    isLocalRuntimeAgent &&
    SUPPORTED_TUI_HARNESSES.has(harness);

  useEffect(() => {
    if (!menuOpen) return;
    const handleClickOutside = (e: MouseEvent) => {
      if (
        containerRef.current &&
        !containerRef.current.contains(e.target as Node)
      ) {
        setMenuOpen(false);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuOpen(false);
    };
    window.addEventListener("mousedown", handleClickOutside);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("mousedown", handleClickOutside);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [menuOpen]);

  const handleHandleClick = () => {
    if (terminalSession) {
      openTerminalTab(terminalSession.terminal_id);
    }
    setMenuOpen((prev) => !prev);
  };

  const handleSwitchToTerminal = async () => {
    if (!canForkToTerminal || forking) return;
    setForking(true);
    try {
      await forkSessionToTerminal({
        channelId,
        threadId,
        identityId: identity?.id ?? identityId,
        handle,
        harness,
        cwd: identity?.agent_config?.cwd ?? null,
        model: identity?.agent_config?.model ?? null,
        effort: identity?.agent_config?.effort ?? null,
        args: identity?.agent_config?.args ?? null,
      });
      setMenuOpen(false);
    } finally {
      setForking(false);
    }
  };

  const handleSwitchToChat = async () => {
    if (!terminalSession || isSwitching) return;
    setMenuOpen(false);
    await switchTerminalToChat(terminalSession.terminal_id);
  };

  return (
    <div ref={containerRef} className="relative inline-flex items-center gap-1.5">
      <button
        type="button"
        onClick={handleHandleClick}
        title={
          isTerminalMode
            ? `@${handle} is in Terminal mode — click to open terminal or switch mode`
            : `Click to switch @${handle} between Chat and Terminal mode`
        }
        className="inline-flex items-center gap-1 rounded px-1 -mx-1 font-semibold text-violet-300 transition-colors hover:bg-zinc-800/80 hover:text-violet-200"
      >
        <span>@{handle}</span>
      </button>

      {isTerminalMode && terminalSession && (
        <button
          type="button"
          onClick={() => openTerminalTab(terminalSession.terminal_id)}
          title="Session is in Terminal mode — click to open terminal"
          className="inline-flex items-center gap-1 rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300 ring-1 ring-emerald-500/30 transition-colors hover:bg-emerald-500/25"
        >
          <Terminal className="h-2.5 w-2.5" />
          <span>TUI</span>
        </button>
      )}

      {menuOpen && (
        <div className="absolute top-full left-0 z-30 mt-1 w-56 rounded-xl border border-zinc-800 bg-zinc-900 p-1.5 shadow-xl">
          <div className="flex items-center justify-between px-2 py-1 text-[10px] font-semibold tracking-wider text-zinc-500 uppercase">
            <span>@{handle} session</span>
            <span
              className={`rounded px-1.5 py-0.5 font-mono text-[9px] ${
                isTerminalMode
                  ? "bg-emerald-500/15 text-emerald-300"
                  : "bg-blue-500/15 text-blue-300"
              }`}
            >
              {isTerminalMode ? "TUI" : "Chat"}
            </span>
          </div>

          <div className="mt-1 space-y-0.5">
            {isTerminalMode && terminalSession ? (
              <>
                <button
                  type="button"
                  onClick={() => {
                    openTerminalTab(terminalSession.terminal_id);
                    setMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-xs text-zinc-200 transition-colors hover:bg-zinc-800"
                >
                  <Terminal className="h-3.5 w-3.5 text-emerald-400" />
                  <span>Show Terminal</span>
                </button>
                <button
                  type="button"
                  disabled={isSwitching}
                  onClick={() => void handleSwitchToChat()}
                  className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-xs text-blue-300 transition-colors hover:bg-blue-500/15 disabled:opacity-50"
                >
                  {isSwitching ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <MessageSquare className="h-3.5 w-3.5" />
                  )}
                  <span>
                    {isSwitching
                      ? "Summarizing & switching…"
                      : "Switch to Chat Mode"}
                  </span>
                </button>
              </>
            ) : (
              <button
                type="button"
                disabled={!canForkToTerminal || forking}
                onClick={() => void handleSwitchToTerminal()}
                className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-xs text-zinc-200 transition-colors hover:bg-zinc-800 disabled:cursor-not-allowed disabled:opacity-50"
              >
                {forking ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin text-emerald-400" />
                ) : (
                  <Terminal className="h-3.5 w-3.5 text-emerald-400" />
                )}
                <div className="min-w-0 flex-1">
                  <div>
                    {forking ? "Forking to Terminal…" : "Switch to Terminal"}
                  </div>
                  {!canForkToTerminal && (
                    <div className="text-[10px] text-zinc-500">
                      {!capabilities.agentRuntime
                        ? "Desktop app required"
                        : !isLocalRuntimeAgent
                          ? "Runs on a remote host"
                          : "Supported for Claude, Codex & Antigravity"}
                    </div>
                  )}
                </div>
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

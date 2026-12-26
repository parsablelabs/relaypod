import "@xterm/xterm/css/xterm.css";
import { useCallback, useEffect, useRef, useState } from "react";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal as XTerm } from "@xterm/xterm";
import { ChevronDown, Loader2, MessageSquare, Terminal, X } from "lucide-react";
import { useRelayPod } from "../context.js";

function base64ToUint8Array(b64: string): Uint8Array {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function stringToBase64(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]!);
  }
  return btoa(binary);
}

export function TerminalPanel() {
  const {
    state,
    terminalSessions,
    activeTerminalId,
    terminalPanelOpen,
    switchingTerminalIds,
    openTerminalTab,
    closeTerminalPanel,
    switchTerminalToChat,
    closeWorktreeShell,
    attachTerminal,
    detachTerminal,
    writeTerminal,
    resizeTerminal,
    subscribeTerminalOutput,
  } = useRelayPod();

  const [heightPx, setHeightPx] = useState(320);
  const [resizing, setResizing] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const xtermRef = useRef<XTerm | null>(null);
  const fitRef = useRef<FitAddon | null>(null);

  const activeSession =
    terminalSessions.find((t) => t.terminal_id === activeTerminalId) ??
    terminalSessions[0] ??
    null;

  const isSwitching = activeSession
    ? switchingTerminalIds.has(activeSession.terminal_id)
    : false;

  // Vertical drag-to-resize (VS Code bottom drawer style)
  const handleResizePointerDown = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      e.preventDefault();
      const startY = e.clientY;
      const startHeight = heightPx;
      setResizing(true);

      const onMove = (moveEvent: MouseEvent) => {
        const delta = startY - moveEvent.clientY;
        const maxHeight = Math.max(260, Math.floor(window.innerHeight * 0.72));
        const next = Math.min(maxHeight, Math.max(180, startHeight + delta));
        setHeightPx(next);
      };
      const onUp = () => {
        setResizing(false);
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", onUp);
      };
      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
    },
    [heightPx],
  );

  const shellExitedRef = useRef(false);
  shellExitedRef.current = activeSession?.harness === "shell" && !activeSession.alive;

  // Mount & wire xterm.js whenever the panel is open and activeSession changes
  useEffect(() => {
    if (!terminalPanelOpen || !activeSession || !containerRef.current) {
      return;
    }

    const terminalId = activeSession.terminal_id;
    const term = new XTerm({
      cursorBlink: true,
      fontSize: 12.5,
      fontFamily:
        'ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, monospace',
      theme: {
        background: "#09090b",
        foreground: "#e4e4e7",
        cursor: "#34d399",
        selectionBackground: "#27272a",
      },
      scrollback: 5000,
    });
    const fitAddon = new FitAddon();
    term.loadAddon(fitAddon);
    term.open(containerRef.current);
    fitAddon.fit();
    term.focus();

    xtermRef.current = term;
    fitRef.current = fitAddon;

    let disposed = false;

    // Subscribe to live output and buffer snapshots
    const unsubscribe = subscribeTerminalOutput(
      terminalId,
      (dataBase64, isSnapshot) => {
        if (disposed || !dataBase64) return;
        if (isSnapshot) {
          term.reset();
        }
        term.write(base64ToUint8Array(dataBase64));
      },
    );

    // Attach to replay existing PTY ring buffer & subscribe to live output
    attachTerminal(terminalId);

    // Notify host of initial dimensions
    if (!shellExitedRef.current) resizeTerminal(terminalId, term.cols, term.rows);

    // Forward keystrokes to the active PTY
    const dataSub = term.onData((data) => {
      if (shellExitedRef.current) return;
      writeTerminal(terminalId, stringToBase64(data));
    });

    // Fit & resize PTY on container size changes
    const observer = new ResizeObserver(() => {
      if (disposed) return;
      try {
        fitAddon.fit();
        if (!shellExitedRef.current) resizeTerminal(terminalId, term.cols, term.rows);
      } catch {
        // Ignore transient layout errors
      }
    });
    observer.observe(containerRef.current);

    return () => {
      disposed = true;
      observer.disconnect();
      dataSub.dispose();
      unsubscribe();
      detachTerminal(terminalId);
      term.dispose();
      xtermRef.current = null;
      fitRef.current = null;
    };
  }, [
    terminalPanelOpen,
    activeSession?.terminal_id,
    attachTerminal,
    detachTerminal,
    resizeTerminal,
    subscribeTerminalOutput,
    writeTerminal,
  ]);

  if (!terminalPanelOpen || !activeSession) return null;

  const channelNameFor = (channelId: string) =>
    state.channels.find((c) => c.id === channelId)?.name ?? "thread";

  return (
    <section
      style={{ height: `${heightPx}px` }}
      className="flex shrink-0 flex-col border-t border-zinc-800 bg-zinc-950"
    >
      {/* Drag Resize Handle */}
      <div
        role="separator"
        aria-orientation="horizontal"
        aria-label="Resize terminal panel"
        onMouseDown={handleResizePointerDown}
        className={`h-1 w-full cursor-row-resize transition-colors ${
          resizing ? "bg-emerald-500/60" : "bg-transparent hover:bg-zinc-700/80"
        }`}
      />

      {/* Tab & Action Header */}
      <div className="flex items-center justify-between gap-2 border-b border-zinc-800/90 bg-zinc-900/80 px-2.5 py-1.5">
        <div className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
          {terminalSessions.map((session) => {
            const active = session.terminal_id === activeSession.terminal_id;
            const tabSwitching = switchingTerminalIds.has(session.terminal_id);
            return (
              <button
                key={session.terminal_id}
                type="button"
                onClick={() => openTerminalTab(session.terminal_id)}
                className={`inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1 text-xs transition-colors ${
                  active
                    ? "bg-zinc-800 font-medium text-zinc-100 ring-1 ring-zinc-700"
                    : "text-zinc-400 hover:bg-zinc-800/60 hover:text-zinc-200"
                }`}
              >
                <span
                  className={`h-1.5 w-1.5 rounded-full ${
                    tabSwitching
                      ? "bg-blue-400 animate-pulse"
                      : session.alive
                        ? "bg-emerald-400"
                        : "bg-zinc-500"
                  }`}
                />
                <Terminal className="h-3 w-3 text-emerald-400" />
                <span>{session.harness === "shell" ? session.handle : `@${session.handle}`}</span>
                <span className="font-mono text-[10px] text-zinc-500">
                  #{channelNameFor(session.channel_id)}
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          {activeSession.harness === "shell" ? (
            <button
              type="button"
              title="Close worktree terminal"
              aria-label="Close worktree terminal"
              onClick={() => void closeWorktreeShell(activeSession.terminal_id)}
              className="rounded-md p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <X className="h-4 w-4" />
            </button>
          ) : (
            <button
              type="button"
              disabled={isSwitching}
              onClick={() => void switchTerminalToChat(activeSession.terminal_id)}
              title="Fork terminal session back to chat and post a delta summary"
              className="inline-flex items-center gap-1.5 rounded-md bg-blue-500/15 px-2.5 py-1 text-xs font-medium text-blue-300 ring-1 ring-blue-500/30 transition-colors hover:bg-blue-500/25 disabled:opacity-50"
            >
              {isSwitching ? (
                <Loader2 className="h-3 w-3 animate-spin" />
              ) : (
                <MessageSquare className="h-3 w-3" />
              )}
            <span>{isSwitching ? "Switching…" : "Switch to Chat"}</span>
            </button>
          )}
          <button
            type="button"
            onClick={closeTerminalPanel}
            title="Hide terminal panel"
            className="rounded-md p-1 text-zinc-400 transition-colors hover:bg-zinc-800 hover:text-zinc-100"
          >
            <ChevronDown className="h-4 w-4" />
          </button>
        </div>
      </div>

      {/* xterm.js Viewport */}
      <div className="relative min-h-0 flex-1 overflow-hidden p-1.5">
        <div ref={containerRef} className="h-full w-full" />
      </div>
    </section>
  );
}

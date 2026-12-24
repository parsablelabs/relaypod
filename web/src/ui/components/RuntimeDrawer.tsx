import { Play, RefreshCw, Square, Terminal, X } from "lucide-react";
import { useRelayPod } from "../context.js";

interface RuntimeDrawerProps {
  readonly open: boolean;
  readonly onClose: () => void;
}

export function RuntimeDrawer({ open, onClose }: RuntimeDrawerProps) {
  const {
    capabilities,
    activeWorkspace,
    runtimeSnapshots,
    startOrReloadRuntime,
    stopRuntime,
    stopRuntimeAgent,
  } = useRelayPod();

  if (!open || !capabilities.agentRuntime || !activeWorkspace) return null;

  const snap = runtimeSnapshots[activeWorkspace.id];

  return (
    <aside className="flex w-80 shrink-0 flex-col border-l border-zinc-800/90 bg-zinc-900/70">
      <div className="flex items-center justify-between border-b border-zinc-800/90 px-3.5 py-3">
        <div className="flex items-center gap-2 text-xs font-semibold text-zinc-100">
          <Terminal className="h-3.5 w-3.5 text-emerald-400" />
          <span>Agent Runtime</span>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="flex items-center gap-2 border-b border-zinc-800/80 px-3.5 py-2.5">
        <button
          type="button"
          onClick={() => void startOrReloadRuntime(activeWorkspace.id)}
          className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500/15 px-2.5 py-1.5 text-xs font-medium text-emerald-300 hover:bg-emerald-500/25"
        >
          {snap?.running ? (
            <>
              <RefreshCw className="h-3 w-3" /> Reload
            </>
          ) : (
            <>
              <Play className="h-3 w-3" /> Start
            </>
          )}
        </button>
        {snap?.running && (
          <button
            type="button"
            onClick={() => void stopRuntime(activeWorkspace.id)}
            className="inline-flex items-center gap-1.5 rounded-lg bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-300 hover:bg-zinc-700"
          >
            <Square className="h-3 w-3" /> Stop
          </button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto p-3.5 space-y-4">
        {snap?.last_error && (
          <div className="rounded-lg border border-red-500/40 bg-red-500/10 p-2.5 text-xs text-red-300">
            {snap.last_error}
          </div>
        )}

        <div>
          <div className="mb-1.5 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">
            Local Agents ({snap?.targets.length ?? 0})
          </div>
          <div className="space-y-1.5">
            {snap?.targets.map((t) => {
              const isStopped = t.phase.kind === "stopped";
              return (
                <div
                  key={t.token_name}
                  className="rounded-lg border border-zinc-800 bg-zinc-950/60 px-2.5 py-2 text-xs"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate font-medium text-zinc-200">
                      @{t.handle ?? t.token_name}
                    </span>
                    <div className="flex items-center gap-1.5">
                      <span
                        className={`font-mono text-[10px] ${
                          isStopped
                            ? "text-zinc-500"
                            : t.phase.kind === "working"
                              ? "text-amber-400"
                              : t.phase.kind === "blocked"
                                ? "text-orange-400"
                                : t.phase.kind === "error"
                                  ? "text-red-400"
                                  : "text-emerald-400"
                        }`}
                      >
                        {t.phase.kind}
                      </span>
                      {t.phase.kind === "working" && (
                        <button
                          type="button"
                          title={`Stop @${t.handle ?? t.token_name}`}
                          onClick={() =>
                            void stopRuntimeAgent(
                              activeWorkspace.id,
                              t.token_name,
                            )
                          }
                          className="inline-flex items-center gap-1 rounded bg-red-500/15 px-1.5 py-0.5 text-[10px] font-medium text-red-300 hover:bg-red-500/25"
                        >
                          <Square className="h-2.5 w-2.5" />
                          Stop
                        </button>
                      )}
                    </div>
                  </div>
                  {(t.harness || t.runner) && (
                    <div className="mt-0.5 font-mono text-[10px] text-zinc-500">
                      {[t.runner, t.harness].filter(Boolean).join(" · ")}
                    </div>
                  )}
                </div>
              );
            })}
            {(!snap || snap.targets.length === 0) && (
              <p className="text-xs text-zinc-500">
                No agents configured in this workspace's Agent Runtime.
              </p>
            )}
          </div>
        </div>

        <div>
          <div className="mb-1.5 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">
            Recent Logs
          </div>
          <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-2.5 font-mono text-[11px] leading-relaxed text-zinc-400 space-y-1 max-h-72 overflow-y-auto">
            {snap?.recent_logs.length ? (
              snap.recent_logs.map((line, i) => <div key={i}>{line}</div>)
            ) : (
              <div className="text-zinc-600">No logs yet.</div>
            )}
          </div>
        </div>
      </div>
    </aside>
  );
}

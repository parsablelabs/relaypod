import { useState } from "react";
import { FolderOpen, RefreshCw } from "lucide-react";
import { useRelayPod } from "../context.js";

export function RuntimeSettings() {
  const {
    activeWorkspace,
    runtimeSnapshots,
    startOrReloadRuntime,
    openLogsFolder,
  } = useRelayPod();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const workspaceId = activeWorkspace?.id;
  const snapshot = workspaceId ? runtimeSnapshots[workspaceId] : undefined;
  const failures = snapshot?.targets.flatMap((target) =>
    target.phase.kind === "error"
      ? [{ label: target.handle ?? target.token_name, message: target.phase.message }]
      : [],
  );
  const canRetry =
    Boolean(snapshot?.last_error || failures?.length) ||
    (!snapshot?.running && Boolean(activeWorkspace?.watched_agent_count));

  const runAction = async (action: () => Promise<void>) => {
    setPending(true);
    setError(null);
    try {
      await action();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setPending(false);
    }
  };

  return (
    <section className="space-y-4 rounded-xl border border-zinc-800 bg-zinc-900/60 p-5">
      <h2 className="text-sm font-semibold text-zinc-100">Agent Runtime</h2>
      {workspaceId && (
        <p className="text-xs text-zinc-400">
          {snapshot?.running ? "Running" : "Stopped"}
        </p>
      )}
      {(error || snapshot?.last_error) && (
        <p role="alert" className="break-words text-xs text-red-300">
          {error || snapshot?.last_error}
        </p>
      )}
      {!!failures?.length && (
        <ul className="space-y-1 break-words text-xs text-red-300">
          {failures.map(({ label, message }) => (
            <li key={label}>@{label} · {message}</li>
          ))}
        </ul>
      )}
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          disabled={pending}
          onClick={() => void runAction(openLogsFolder)}
          className="inline-flex items-center gap-1.5 rounded-lg bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-100 hover:bg-zinc-700 disabled:opacity-50"
        >
          <FolderOpen className="h-3.5 w-3.5" />
          Open Logs Folder
        </button>
        {workspaceId && canRetry && (
          <button
            type="button"
            disabled={pending}
            onClick={() => void runAction(() => startOrReloadRuntime(workspaceId))}
            className="inline-flex items-center gap-1.5 rounded-lg bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-100 hover:bg-zinc-700 disabled:opacity-50"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Retry Runtime
          </button>
        )}
      </div>
    </section>
  );
}

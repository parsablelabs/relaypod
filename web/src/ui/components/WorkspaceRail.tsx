import { Globe, Laptop, Plus, Settings } from "lucide-react";
import { useRelayPod } from "../context.js";

interface WorkspaceRailProps {
  readonly onOpenAddWorkspace: () => void;
  readonly settingsOpen: boolean;
  readonly onToggleSettings: () => void;
}

export function WorkspaceRail({
  onOpenAddWorkspace,
  settingsOpen,
  onToggleSettings,
}: WorkspaceRailProps) {
  const { workspaces, activeWorkspace, selectWorkspace } = useRelayPod();

  return (
    <aside className="flex w-14 shrink-0 flex-col items-center gap-2 border-r border-zinc-800/90 bg-zinc-950 py-3">
      {workspaces.workspaces.map((ws) => {
        const isActive = ws.id === activeWorkspace?.id;
        const initials = ws.name.trim().slice(0, 2).toUpperCase() || "RP";
        return (
          <button
            key={ws.id}
            type="button"
            title={`${ws.name} (${ws.kind})`}
            onClick={() => void selectWorkspace(ws.id)}
            className={`group relative flex h-10 w-10 items-center justify-center rounded-xl border text-xs font-semibold transition-all ${
              isActive
                ? "border-blue-500/80 bg-blue-500/15 text-blue-200 shadow-sm"
                : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
            }`}
          >
            <span>{initials}</span>
            <span
              className={`absolute -right-1 -bottom-1 flex h-4 w-4 items-center justify-center rounded-full border border-zinc-950 ${
                ws.kind === "local"
                  ? "bg-emerald-500/20 text-emerald-400"
                  : "bg-violet-500/20 text-violet-300"
              }`}
            >
              {ws.kind === "local" ? (
                <Laptop className="h-2.5 w-2.5" />
              ) : (
                <Globe className="h-2.5 w-2.5" />
              )}
            </span>
          </button>
        );
      })}

      <button
        type="button"
        title="Add Local or Remote Workspace"
        onClick={onOpenAddWorkspace}
        className="mt-1 flex h-10 w-10 items-center justify-center rounded-xl border border-dashed border-zinc-700 text-zinc-400 transition-colors hover:border-zinc-500 hover:bg-zinc-900 hover:text-zinc-100"
      >
        <Plus className="h-4 w-4" />
      </button>

      <button
        type="button"
        title="Settings"
        onClick={onToggleSettings}
        className={`mt-auto flex h-10 w-10 items-center justify-center rounded-xl border transition-colors ${
          settingsOpen
            ? "border-blue-500/80 bg-blue-500/15 text-blue-200"
            : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:border-zinc-700 hover:text-zinc-100"
        }`}
      >
        <Settings className="h-4 w-4" />
      </button>
    </aside>
  );
}

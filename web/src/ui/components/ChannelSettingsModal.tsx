import React, { useEffect, useState } from "react";
import { Dialog } from "@base-ui/react/dialog";
import {
  Archive,
  Check,
  FolderGit2,
  FolderOpen,
  GitBranch,
  Hash,
  RotateCcw,
  X,
} from "lucide-react";
import type { Channel, DirectoryGitInfo } from "../../api/index.js";
import { useRelayPod } from "../context.js";

interface ChannelSettingsModalProps {
  readonly channel: Channel | null;
  readonly onArchiveChannel: (channel: Channel) => void;
  readonly onClose: () => void;
}

export function ChannelSettingsModal({
  channel,
  onArchiveChannel,
  onClose,
}: ChannelSettingsModalProps) {
  const {
    capabilities,
    state,
    channelProjects,
    setChannelProject,
    inspectDirectoryGit,
    pickDirectory,
  } = useRelayPod();

  const canArchive = Boolean(
    channel &&
      state.me?.kind === "human" &&
      (state.me.is_admin || channel.created_by === state.me.id),
  );

  const open = channel !== null;
  const [projectPath, setProjectPath] = useState("");
  const [gitInfo, setGitInfo] = useState<DirectoryGitInfo | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!channel) return;
    setError(null);
    setSaved(false);
    setProjectPath(channelProjects[channel.id] ?? "");
  }, [channel, channelProjects]);

  // Live-inspect git repo & currently checked-out branch whenever path changes
  useEffect(() => {
    const trimmed = projectPath.trim();
    if (!open || !trimmed || !capabilities.worktrees) {
      setGitInfo(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void inspectDirectoryGit(trimmed).then((info) => {
        if (!cancelled) setGitInfo(info);
      });
    }, 200);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open, projectPath, capabilities.worktrees, inspectDirectoryGit]);

  const handleBrowse = async () => {
    const picked = await pickDirectory(projectPath.trim() || undefined);
    if (picked) {
      setProjectPath(picked);
    }
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!channel) return;
    setSaving(true);
    setError(null);
    try {
      await setChannelProject(channel.id, projectPath.trim() || null);
      setSaved(true);
      setTimeout(() => {
        setSaved(false);
        onClose();
      }, 350);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/60 backdrop-blur-[2px]" />
        <Dialog.Popup className="fixed top-1/2 left-1/2 z-50 w-[min(520px,calc(100vw-2rem))] max-h-[88vh] -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-2xl border border-zinc-800 bg-zinc-900 p-5 text-zinc-100 shadow-2xl">
          <div className="mb-4 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Hash className="h-4 w-4 text-blue-400" />
              <Dialog.Title className="text-sm font-semibold text-zinc-100">
                {channel ? `#${channel.name} Settings` : "Channel Settings"}
              </Dialog.Title>
            </div>
            <Dialog.Close className="rounded-lg p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100">
              <X className="h-4 w-4" />
            </Dialog.Close>
          </div>

          <form onSubmit={handleSave} className="space-y-4">
            {error && (
              <div className="rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-200">
                {error}
              </div>
            )}

            {!capabilities.worktrees && (
              <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-200">
                Local project mapping is only available in the RelayPod desktop
                app.
              </div>
            )}

            <fieldset
              disabled={!capabilities.worktrees || saving}
              className="space-y-3 disabled:opacity-60"
            >
              <div>
                <label className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-zinc-300">
                  <FolderGit2 className="h-3.5 w-3.5 text-blue-400" />
                  Default project / working directory
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={projectPath}
                    onChange={(e) => setProjectPath(e.target.value)}
                    placeholder="Defaults to workspace worktrees directory"
                    className="flex-1 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 font-mono text-xs text-zinc-100 placeholder:text-zinc-500 focus:border-blue-500 focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={() => void handleBrowse()}
                    className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs text-zinc-200 hover:bg-zinc-800"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    Browse…
                  </button>
                  {projectPath.trim() !== "" && (
                    <button
                      type="button"
                      title="Clear channel project mapping"
                      onClick={() => setProjectPath("")}
                      className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>
                <p className="mt-1.5 text-[11px] leading-relaxed text-zinc-400">
                  All agents mentioned in this channel run in this folder,
                  picking up whatever branch is currently checked out. Use{" "}
                  <span className="font-medium text-zinc-300">
                    Isolate in Worktree
                  </span>{" "}
                  inside any thread to separate changes onto its own branch.
                </p>
              </div>

              {projectPath.trim() !== "" && gitInfo && (
                <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2 text-xs">
                  {gitInfo.is_git_repo ? (
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-medium text-zinc-200">
                        {gitInfo.repo_name ?? "Git repo"}
                      </span>
                      {gitInfo.branch && (
                        <span className="inline-flex items-center gap-1 rounded bg-blue-500/15 px-1.5 py-0.5 font-mono text-[11px] text-blue-300">
                          <GitBranch className="h-3 w-3" />
                          {gitInfo.branch}
                        </span>
                      )}
                      {gitInfo.dirty_files > 0 ? (
                        <span className="text-[11px] text-amber-300">
                          {gitInfo.dirty_files} uncommitted change(s)
                        </span>
                      ) : (
                        <span className="text-[11px] text-emerald-400">
                          clean
                        </span>
                      )}
                    </div>
                  ) : (
                    <span className="text-[11px] text-zinc-400">
                      Not a git repository (agents will still run in this
                      folder).
                    </span>
                  )}
                </div>
              )}
            </fieldset>

            <div className="flex items-center justify-end gap-2 border-t border-zinc-800 pt-3">
              {canArchive && channel && (
                <button
                  type="button"
                  onClick={() => {
                    onClose();
                    onArchiveChannel(channel);
                  }}
                  className="mr-auto inline-flex items-center gap-1.5 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-1.5 text-xs font-medium text-red-300 hover:border-red-500/50 hover:bg-red-500/20"
                >
                  <Archive className="h-3.5 w-3.5" />
                  Archive
                </button>
              )}
              {saved && (
                <span className="flex items-center gap-1 text-xs text-emerald-400">
                  <Check className="h-3.5 w-3.5" />
                  Saved
                </span>
              )}
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg border border-zinc-700 px-3.5 py-1.5 text-xs font-medium text-zinc-300 hover:bg-zinc-800"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={!capabilities.worktrees || saving}
                className="rounded-lg bg-blue-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-blue-500 disabled:opacity-50"
              >
                {saving ? "Saving…" : "Save"}
              </button>
            </div>
          </form>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

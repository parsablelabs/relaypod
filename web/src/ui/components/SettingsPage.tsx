import React, { useEffect, useState } from "react";
import { Dialog } from "@base-ui/react/dialog";
import {
  Check,
  FileDiff,
  Folder,
  FolderOpen,
  GitBranch,
  RefreshCw,
  RotateCcw,
  Settings,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import type { ManagedWorktreeStatus, WorktreeDiff } from "../../api/index.js";
import { useRelayPod } from "../context.js";
import { DeleteConfirmation, type Deletion } from "./DeleteConfirmation.js";
import { RuntimeSettings } from "./RuntimeSettings.js";
import { WorktreeDiffModal } from "./WorktreeDiffModal.js";

interface SettingsPageProps {
  readonly open: boolean;
  readonly onClose: () => void;
}

type SettingsCategoryId = "worktrees" | "runtime";

interface SettingsCategory {
  readonly id: SettingsCategoryId;
  readonly label: string;
  readonly icon: React.ComponentType<{ className?: string }>;
}

const SETTINGS_CATEGORIES: ReadonlyArray<SettingsCategory> = [
  { id: "worktrees", label: "Worktrees", icon: GitBranch },
  { id: "runtime", label: "Agent Runtime", icon: Terminal },
];

export function SettingsPage({ open, onClose }: SettingsPageProps) {
  const {
    capabilities,
    activeWorkspace,
    worktrees,
    worktreeSettings,
    refreshWorktrees,
    refreshWorktreeSettings,
    updateWorktreeSettings,
    getWorktreeDiff,
    removeWorktree,
    pruneWorktrees,
    openWorktreeIn,
    pickDirectory,
  } = useRelayPod();

  const [activeCategory, setActiveCategory] =
    useState<SettingsCategoryId>("worktrees");
  const [worktreesDir, setWorktreesDir] = useState("");
  const [branchPrefix, setBranchPrefix] = useState("rp/");
  const [autoPruneMerged, setAutoPruneMerged] = useState(false);
  const [autoPruneDays, setAutoPruneDays] = useState(7);
  const [saving, setSaving] = useState(false);
  const [savedNotice, setSavedNotice] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [activeDiff, setActiveDiff] = useState<WorktreeDiff | null>(null);
  const [deletion, setDeletion] = useState<{
    workspaceId: string | undefined;
    request: Deletion;
  } | null>(null);
  const pruneCandidates = worktrees.filter((status) =>
    !status.exists_on_disk ||
    (status.merged && status.dirty_files === 0 && status.untracked_files === 0),
  );

  useEffect(() => {
    if (!open) return;
    void refreshWorktreeSettings();
    void refreshWorktrees();
  }, [open, activeWorkspace?.id, refreshWorktreeSettings, refreshWorktrees]);

  useEffect(() => {
    if (!worktreeSettings) return;
    setWorktreesDir(worktreeSettings.worktrees_dir ?? "");
    setBranchPrefix(worktreeSettings.branch_prefix);
    setAutoPruneMerged(worktreeSettings.auto_prune_merged);
    setAutoPruneDays(worktreeSettings.auto_prune_after_days);
  }, [worktreeSettings]);

  const handleBrowse = async () => {
    const picked = await pickDirectory(
      worktreesDir.trim() ||
        worktreeSettings?.resolved_worktrees_dir ||
        undefined,
    );
    if (picked) {
      setWorktreesDir(picked);
    }
  };

  const handleResetPath = () => {
    setWorktreesDir("");
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setErrorMsg(null);
    setSavedNotice(false);
    try {
      await updateWorktreeSettings({
        worktreesDir: worktreesDir.trim() || null,
        branchPrefix: branchPrefix.trim() || "rp/",
        autoPruneMerged,
        autoPruneAfterDays: Math.max(0, Number(autoPruneDays) || 7),
      });
      setSavedNotice(true);
      setTimeout(() => setSavedNotice(false), 2500);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const requestPrune = () => {
    const worktreeIds = pruneCandidates.map(({ worktree }) => worktree.id);
    if (worktreeIds.length === 0) return;
    setDeletion({
      workspaceId: activeWorkspace?.id,
      request: {
        title: `Delete ${worktreeIds.length} worktree ${worktreeIds.length === 1 ? "record" : "records"}?`,
        description: "This deletes the listed clean, merged checkouts and attempts to delete their local branches. Missing checkouts are removed from the registry. Worktrees that become ineligible will be skipped.",
        details: (
          <ul className="mt-3 max-h-40 list-disc space-y-1 overflow-y-auto pl-5 text-sm text-zinc-300">
            {pruneCandidates.map(({ worktree, exists_on_disk }) => (
              <li key={worktree.id} className="break-words">
                {worktree.branch} {exists_on_disk ? "" : "(missing checkout)"}
                <span className="block text-xs text-zinc-400">{worktree.worktree_path}</span>
              </li>
            ))}
          </ul>
        ),
        confirm: async () => {
          setErrorMsg(null);
          setStatusMsg(null);
          const result = await pruneWorktrees(worktreeIds);
          setStatusMsg(
            `Pruned ${result.removed_ids.length} merged worktree(s), ${result.pruned_orphans} orphan(s)${
              result.skipped_dirty_ids.length > 0
                ? `, skipped ${result.skipped_dirty_ids.length} dirty`
                : ""
            }.`,
          );
        },
      },
    });
  };

  const requestRemove = (status: ManagedWorktreeStatus) => {
    const { id, branch, worktree_path } = status.worktree;
    const isDirty = status.dirty_files > 0 || status.untracked_files > 0;
    setDeletion({
      workspaceId: activeWorkspace?.id,
      request: {
        title: `Delete worktree ${branch}?`,
        description: isDirty
          ? "This deletes the checkout and permanently discards its uncommitted and untracked changes. The local branch is kept."
          : "This deletes the checkout and its RelayPod record. The local branch is kept.",
        details: <p className="mt-3 break-words text-xs text-zinc-400">{worktree_path}</p>,
        confirm: async () => {
          setErrorMsg(null);
          await removeWorktree(id, { force: isDirty, deleteBranch: false });
        },
      },
    });
  };

  const handleInspectDiff = async (id: string) => {
    setErrorMsg(null);
    try {
      const diff = await getWorktreeDiff(id);
      setActiveDiff(diff);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Dialog.Root
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          setActiveDiff(null);
          setDeletion(null);
          onClose();
        }
      }}
    >
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/60 backdrop-blur-[2px]" />
        <Dialog.Popup className="fixed top-1/2 left-1/2 z-50 flex h-[min(640px,85vh)] w-[min(820px,calc(100vw-2rem))] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-2xl border border-zinc-800 bg-zinc-900 text-zinc-100 shadow-2xl">
          {/* Header */}
          <div className="flex shrink-0 items-center justify-between border-b border-zinc-800 px-5 py-3.5">
            <div className="flex items-center gap-2">
              <Settings className="h-4 w-4 text-blue-400" />
              <Dialog.Title className="text-sm font-semibold text-zinc-100">
                Settings
              </Dialog.Title>
              {activeWorkspace && (
                <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400">
                  {activeWorkspace.name}
                </span>
              )}
            </div>
            <Dialog.Close className="rounded-lg p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100">
              <X className="h-4 w-4" />
            </Dialog.Close>
          </div>

          {/* Two-pane body: left categories rail + right content */}
          <div className="flex min-h-0 flex-1 overflow-hidden">
            <nav
              aria-label="Settings categories"
              className="flex w-44 shrink-0 flex-col gap-1 border-r border-zinc-800 bg-zinc-950/50 p-3"
            >
              {SETTINGS_CATEGORIES.filter(
                (cat) => cat.id !== "runtime" || capabilities.agentRuntime,
              ).map((cat) => {
                const Icon = cat.icon;
                const active = activeCategory === cat.id;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    onClick={() => setActiveCategory(cat.id)}
                    className={`flex items-center gap-2 rounded-lg px-2.5 py-2 text-left text-xs font-medium transition-colors ${
                      active
                        ? "bg-blue-500/15 text-blue-200"
                        : "text-zinc-400 hover:bg-zinc-800/60 hover:text-zinc-200"
                    }`}
                  >
                    <Icon
                      className={`h-3.5 w-3.5 shrink-0 ${
                        active ? "text-blue-400" : "text-zinc-500"
                      }`}
                    />
                    <span className="truncate">{cat.label}</span>
                  </button>
                );
              })}
            </nav>

            <div className="flex-1 overflow-y-auto p-5">
              {activeCategory === "runtime" && <RuntimeSettings />}
              {activeCategory === "worktrees" && (
                <div className="flex flex-col gap-5">
          {!capabilities.worktrees && (
            <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-xs text-amber-200">
              Git worktree management is only available in the RelayPod desktop
              app.
            </div>
          )}

          {errorMsg && (
            <div className="rounded-xl border border-red-500/40 bg-red-500/10 px-4 py-2.5 text-xs text-red-200">
              {errorMsg}
            </div>
          )}
          {statusMsg && (
            <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-xs text-emerald-200">
              {statusMsg}
            </div>
          )}

          {/* Worktree Settings Form */}
          <form
            onSubmit={handleSave}
            className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-5 space-y-5"
          >
            <div>
              <div className="flex items-center gap-2">
                <GitBranch className="h-4 w-4 text-blue-400" />
                <h2 className="text-sm font-semibold text-zinc-100">
                  Git Worktrees
                </h2>
              </div>
              <p className="mt-1 text-xs text-zinc-400">
                Configure where per-thread git worktrees are stored, branch
                naming, and cleanup. All collaborators on the same thread share
                that thread's worktree.
              </p>
            </div>

            <fieldset
              disabled={!capabilities.worktrees || saving}
              className="space-y-4 disabled:opacity-60"
            >
              {/* Worktrees Root Directory */}
              <div>
                <label className="mb-1.5 block text-xs font-medium text-zinc-300">
                  Worktrees storage path
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={worktreesDir}
                    onChange={(e) => setWorktreesDir(e.target.value)}
                    placeholder={
                      worktreeSettings?.default_worktrees_dir ??
                      "~/.local/share/relaypod/workspaces/default/worktrees"
                    }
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
                  {worktreesDir.trim() !== "" && (
                    <button
                      type="button"
                      onClick={handleResetPath}
                      title="Reset to default workspace worktrees directory"
                      className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Reset
                    </button>
                  )}
                </div>
                <p className="mt-1 text-[11px] text-zinc-500">
                  Active path:{" "}
                  <span className="font-mono text-zinc-400">
                    {worktreesDir.trim() ||
                      worktreeSettings?.resolved_worktrees_dir ||
                      "Default"}
                  </span>
                </p>
              </div>

              {/* Branch Prefix & Auto-Prune */}
              <div className="grid grid-cols-2 gap-4">
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-zinc-300">
                    Branch prefix
                  </label>
                  <input
                    type="text"
                    value={branchPrefix}
                    onChange={(e) => setBranchPrefix(e.target.value)}
                    placeholder="rp/"
                    className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 font-mono text-xs text-zinc-100 focus:border-blue-500 focus:outline-none"
                  />
                </div>
                <div>
                  <label className="mb-1.5 block text-xs font-medium text-zinc-300">
                    Auto-prune idle threshold (days)
                  </label>
                  <input
                    type="number"
                    min={0}
                    max={365}
                    value={autoPruneDays}
                    onChange={(e) => setAutoPruneDays(Number(e.target.value))}
                    className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-xs text-zinc-100 focus:border-blue-500 focus:outline-none"
                  />
                </div>
              </div>

              <label className="flex cursor-pointer items-center gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950/60 px-3 py-2.5 text-xs text-zinc-300">
                <input
                  type="checkbox"
                  checked={autoPruneMerged}
                  onChange={(e) => setAutoPruneMerged(e.target.checked)}
                  className="h-3.5 w-3.5 accent-blue-500"
                />
                <span>
                  Automatically prune clean, merged worktrees older than the
                  threshold
                </span>
              </label>
            </fieldset>

            <div className="flex items-center justify-end gap-3 border-t border-zinc-800 pt-4">
              {savedNotice && (
                <span className="flex items-center gap-1 text-xs text-emerald-400">
                  <Check className="h-3.5 w-3.5" />
                  Saved
                </span>
              )}
              <button
                type="submit"
                disabled={!capabilities.worktrees || saving}
                className="rounded-lg bg-blue-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-blue-500 disabled:opacity-50"
              >
                {saving ? "Saving…" : "Save Settings"}
              </button>
            </div>
          </form>

          {/* Managed Worktrees List */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-5">
            <div className="mb-4 flex items-center justify-between gap-2">
              <div>
                <h2 className="text-sm font-semibold text-zinc-100">
                  Managed Worktrees ({worktrees.length})
                </h2>
                <p className="text-xs text-zinc-400">
                  Active per-thread git worktrees tracked for this workspace.
                </p>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void refreshWorktrees()}
                  className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-300 hover:bg-zinc-800"
                >
                  <RefreshCw className="h-3 w-3" />
                  Refresh
                </button>
                <button
                  type="button"
                  disabled={!capabilities.worktrees || pruneCandidates.length === 0}
                  onClick={requestPrune}
                  className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-xs text-zinc-300 hover:bg-zinc-800 disabled:opacity-50"
                >
                  <Trash2 className="h-3 w-3" />
                  Prune Merged
                </button>
              </div>
            </div>

            {worktrees.length === 0 ? (
              <div className="rounded-lg border border-dashed border-zinc-800 py-8 text-center text-xs text-zinc-500">
                No managed worktrees yet. Use "Isolate in Worktree" in any
                thread or set policy to Per Thread.
              </div>
            ) : (
              <div className="space-y-2.5">
                {worktrees.map((st) => {
                  const isDirty = st.dirty_files > 0 || st.untracked_files > 0;
                  return (
                    <div
                      key={st.worktree.id}
                      className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3"
                    >
                      <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="font-mono text-xs font-semibold text-blue-300">
                              {st.worktree.branch}
                            </span>
                            <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-300">
                              {st.worktree.repo_name}
                            </span>
                            {isDirty ? (
                              <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] text-amber-300">
                                {st.dirty_files} modified
                                {st.untracked_files > 0
                                  ? `, ${st.untracked_files} untracked`
                                  : ""}
                              </span>
                            ) : st.merged ? (
                              <span className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] text-emerald-300">
                                clean · merged
                              </span>
                            ) : (
                              <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-400">
                                clean
                              </span>
                            )}
                            {(st.ahead > 0 || st.behind > 0) && (
                              <span className="font-mono text-[10px] text-zinc-400">
                                +{st.ahead} -{st.behind}
                              </span>
                            )}
                          </div>
                          <div className="mt-1 truncate font-mono text-[11px] text-zinc-500">
                            {st.worktree.worktree_path}
                          </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-1">
                          <button
                            type="button"
                            title="View git diff"
                            onClick={() =>
                              void handleInspectDiff(st.worktree.id)
                            }
                            className="rounded-md border border-zinc-800 p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                          >
                            <FileDiff className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            title="Open in Terminal"
                            onClick={() =>
                              void openWorktreeIn(
                                st.worktree.worktree_path,
                                "terminal",
                              )
                            }
                            className="rounded-md border border-zinc-800 p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                          >
                            <Terminal className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            title="Open in Finder / Explorer"
                            onClick={() =>
                              void openWorktreeIn(
                                st.worktree.worktree_path,
                                "finder",
                              )
                            }
                            className="rounded-md border border-zinc-800 p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                          >
                            <Folder className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            title={
                              isDirty
                                ? "Force remove dirty worktree"
                                : "Remove worktree"
                            }
                            onClick={() => requestRemove(st)}
                            className="rounded-md border border-zinc-800 p-1.5 text-zinc-400 hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-300"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
                </div>
              )}
            </div>
          </div>

          <DeleteConfirmation
            deletion={open && deletion?.workspaceId === activeWorkspace?.id
              ? deletion?.request ?? null
              : null}
            onClose={() => setDeletion(null)}
          />
          <WorktreeDiffModal
            diff={activeDiff}
            onClose={() => setActiveDiff(null)}
          />
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

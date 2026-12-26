import { FileDiff, X } from "lucide-react";
import type { WorktreeDiff } from "../../api/index.js";

interface WorktreeDiffModalProps {
  readonly diff: WorktreeDiff | null;
  readonly onClose: () => void;
}

export function WorktreeDiffModal({ diff, onClose }: WorktreeDiffModalProps) {
  if (!diff) return null;

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-[60] flex items-center justify-center bg-black/70 p-4 backdrop-blur-[2px]"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="flex max-h-[80vh] w-full max-w-3xl flex-col overflow-hidden rounded-xl border border-zinc-700 bg-zinc-900 shadow-2xl"
      >
        <div className="flex items-center justify-between border-b border-zinc-800 px-4 py-3">
          <div className="flex items-center gap-2">
            <FileDiff className="h-4 w-4 text-blue-400" />
            <span className="font-mono text-xs font-semibold text-zinc-100">
              {diff.branch}
            </span>
            <span className="text-[11px] text-zinc-400">
              ({diff.dirty_files} modified)
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="flex-1 overflow-auto bg-zinc-950 p-4 font-mono text-[11px] leading-relaxed text-zinc-200">
          {diff.stat && (
            <pre className="mb-3 border-b border-zinc-800 pb-3 whitespace-pre-wrap text-zinc-400">
              {diff.stat}
            </pre>
          )}
          <pre className="whitespace-pre-wrap">
            {diff.diff.trim() || "No uncommitted tracked changes."}
          </pre>
        </div>
      </div>
    </div>
  );
}

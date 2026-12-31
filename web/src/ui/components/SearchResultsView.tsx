import { AlertCircle, CornerDownRight, Loader2, MessageSquare, Search } from "lucide-react";
import type { SearchHit } from "../../api/index.js";
import {
  formatSearchTimestamp,
  parseSearchSnippet,
  searchHitToJumpTarget,
} from "../search.js";
import { hasTextSelection } from "../textSelection.js";

interface SearchResultsViewProps {
  readonly query: string;
  readonly executedQuery: string;
  readonly hits: ReadonlyArray<SearchHit>;
  readonly isLoading: boolean;
  readonly error: string | null;
  readonly selectedMessageId?: string | null;
  readonly onSelectHit: (hit: SearchHit) => void;
  readonly onRetry: () => void;
}

export function SearchResultsView({
  query,
  executedQuery,
  hits,
  isLoading,
  error,
  selectedMessageId = null,
  onSelectHit,
  onRetry,
}: SearchResultsViewProps) {
  const trimmedQuery = query.trim();

  if (trimmedQuery.length === 0) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-2 px-5 py-12 text-center">
        <Search className="h-6 w-6 text-zinc-600" />
        <p className="text-xs text-zinc-400">
          Enter keywords to search messages and thread replies across channels.
        </p>
      </div>
    );
  }

  if (error) {
    return (
      <div className="flex-1 overflow-y-auto px-5 py-6">
        <div className="flex items-center justify-between gap-3 rounded-xl border border-red-500/30 bg-red-500/10 p-3.5 text-xs text-red-200">
          <span className="flex items-center gap-2">
            <AlertCircle className="h-4 w-4 shrink-0 text-red-400" />
            {error}
          </span>
          <button
            type="button"
            onClick={onRetry}
            className="shrink-0 rounded-md bg-red-500/20 px-2.5 py-1 font-medium text-red-100 hover:bg-red-500/30"
          >
            Retry
          </button>
        </div>
      </div>
    );
  }

  const hasFreshResults =
    !isLoading && executedQuery.length > 0 && executedQuery === trimmedQuery;

  if (isLoading || !hasFreshResults) {
    return (
      <div className="flex flex-1 items-center justify-center gap-2 px-5 py-12 text-xs text-zinc-400">
        <Loader2 className="h-4 w-4 animate-spin text-blue-400" />
        <span>Searching…</span>
      </div>
    );
  }

  if (hits.length === 0) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-1.5 px-5 py-12 text-center">
        <p className="text-xs text-zinc-400">
          No messages matched{" "}
          <span className="font-medium text-zinc-200">“{executedQuery}”</span>.
        </p>
        <p className="text-[11px] text-zinc-500">
          Try a different keyword or fewer terms.
        </p>
      </div>
    );
  }

  return (
    <div className="flex-1 overflow-y-auto px-5 py-4 space-y-3">
      <div className="flex items-center justify-between text-[11px] text-zinc-400">
        <span>
          {hits.length} {hits.length === 1 ? "result" : "results"} for “
          {executedQuery}”
        </span>
      </div>

      {hits.map((hit) => {
        const target = searchHitToJumpTarget(hit);
        const segments = parseSearchSnippet(hit.snippet || hit.body, hit.body);
        const timestamp = formatSearchTimestamp(hit.created_at);
        const isSelected = selectedMessageId === hit.message_id;

        return (
          <div
            key={hit.message_id}
            role="button"
            tabIndex={0}
            aria-current={isSelected ? "true" : undefined}
            onClick={(e) => {
              if (e.detail !== 0 && hasTextSelection(e.currentTarget)) return;
              onSelectHit(hit);
            }}
            onKeyDown={(e) => {
              if (e.target !== e.currentTarget) return;
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                onSelectHit(hit);
              }
            }}
            className={`cursor-pointer rounded-xl border p-3.5 space-y-2 transition-colors focus:border-blue-500 focus:outline-none ${
              isSelected
                ? "border-blue-500/60 bg-blue-500/10 hover:border-blue-500/70 hover:bg-blue-500/15"
                : "border-zinc-800 bg-zinc-900/60 hover:border-zinc-700 hover:bg-zinc-900"
            }`}
          >
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
              <div className="flex min-w-0 items-center gap-2">
                <span className="font-mono text-zinc-400">
                  #{hit.channel_name}
                </span>
                <span className="font-semibold text-zinc-100">
                  @{hit.author_handle}
                </span>
                {target.isReply ? (
                  <span className="inline-flex items-center gap-1 rounded bg-blue-500/10 px-1.5 py-0.5 text-[10px] font-medium text-blue-300">
                    <CornerDownRight className="h-2.5 w-2.5" />
                    Reply
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400">
                    <MessageSquare className="h-2.5 w-2.5" />
                    Thread
                  </span>
                )}
              </div>
              {timestamp && (
                <span className="shrink-0 text-[11px] text-zinc-500">
                  {timestamp}
                </span>
              )}
            </div>

            <p className="whitespace-pre-wrap break-words text-xs leading-relaxed text-zinc-300">
              {segments.map((seg, idx) =>
                seg.highlighted ? (
                  <mark
                    key={idx}
                    className="rounded bg-blue-500/25 px-0.5 font-medium text-blue-100"
                  >
                    {seg.text}
                  </mark>
                ) : (
                  <span key={idx}>{seg.text}</span>
                ),
              )}
            </p>
          </div>
        );
      })}
    </div>
  );
}

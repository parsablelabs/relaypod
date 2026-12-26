import { useEffect, useRef, useState } from "react";
import {
  Brain,
  Check,
  ChevronDown,
  ChevronRight,
  Loader2,
  ShieldAlert,
  Square,
  XCircle,
} from "lucide-react";
import type { ActiveWorker } from "../../api/index.js";
import { MessageBody } from "./MessageBody.js";

function formatElapsed(startedAt: number, now: number): string {
  const secs = Math.max(0, Math.floor((now - startedAt) / 1000));
  if (secs < 60) return `${secs}s`;
  const mins = Math.floor(secs / 60);
  const rem = secs % 60;
  return `${mins}m ${rem}s`;
}

function useElapsedTick(startedAt: number): string {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);
  return formatElapsed(startedAt, now);
}

interface AgentStreamCardProps {
  readonly worker: ActiveWorker;
  readonly onStop?: () => void;
}

export function AgentStreamCard({ worker, onStop }: AgentStreamCardProps) {
  const elapsed = useElapsedTick(worker.started_at);
  const progress = worker.progress;
  const thinking = progress?.thinking ?? null;
  const streamingText = progress?.text ?? null;
  const tools = progress?.tools ?? [];
  const step = progress?.step ?? null;
  const isBlocked = worker.state === "blocked";

  // Keep thinking expanded while the agent is still thinking; allow manual toggle.
  const [thinkingToggle, setThinkingToggle] = useState<boolean | null>(null);
  const thinkingExpanded =
    thinkingToggle !== null ? thinkingToggle : !streamingText;

  const thinkingScrollRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    const el = thinkingScrollRef.current;
    if (el && thinkingExpanded) {
      el.scrollTop = el.scrollHeight;
    }
  }, [thinking, thinkingExpanded]);

  const fallbackDetail =
    !progress && worker.detail && !isBlocked ? worker.detail : null;

  const statusLabel = isBlocked
    ? "Waiting for approval"
    : step || (streamingText ? "Responding..." : thinking ? "Thinking..." : "Working...");

  return (
    <div
      className={`rounded-xl border p-3 transition-colors ${
        isBlocked
          ? "border-amber-500/40 bg-amber-500/5"
          : "border-emerald-500/25 bg-zinc-950/75"
      }`}
    >
      {/* Header */}
      <div className="mb-2 flex items-center justify-between gap-2 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <span
            className={`h-2 w-2 shrink-0 rounded-full ${
              isBlocked
                ? "bg-amber-400"
                : "bg-emerald-400 animate-pulse"
            }`}
          />
          <span className="font-semibold text-zinc-100">@{worker.handle}</span>
          <span
            className={`truncate rounded-full px-2 py-0.5 text-[11px] ${
              isBlocked
                ? "bg-amber-500/15 text-amber-300"
                : "bg-zinc-800/90 text-zinc-300"
            }`}
          >
            {statusLabel}
          </span>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <span className="font-mono text-[10px] text-zinc-500">{elapsed}</span>
          {onStop && !isBlocked && (
            <button
              type="button"
              title={`Stop @${worker.handle}`}
              onClick={onStop}
              className="inline-flex items-center gap-1 rounded bg-red-500/15 px-1.5 py-0.5 text-[10px] font-medium text-red-300 hover:bg-red-500/25"
            >
              <Square className="h-2.5 w-2.5" />
              Stop
            </button>
          )}
        </div>
      </div>

      {/* Blocked approval notice */}
      {isBlocked && worker.detail && (
        <div className="mb-2 flex items-start gap-2 rounded-lg border border-amber-500/25 bg-amber-500/10 px-2.5 py-2 text-xs text-amber-200">
          <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
          <pre className="whitespace-pre-wrap font-mono text-[11px] leading-relaxed text-amber-100/90">
            {worker.detail}
          </pre>
        </div>
      )}

      {/* Streaming Thinking Block */}
      {thinking && (
        <div className="mb-2 rounded-lg border border-zinc-800/90 bg-zinc-900/60">
          <button
            type="button"
            onClick={() => setThinkingToggle(!thinkingExpanded)}
            className="flex w-full items-center gap-1.5 px-2.5 py-1.5 text-left text-[11px] font-medium text-zinc-400 hover:text-zinc-200"
          >
            {thinkingExpanded ? (
              <ChevronDown className="h-3 w-3 shrink-0" />
            ) : (
              <ChevronRight className="h-3 w-3 shrink-0" />
            )}
            <Brain className="h-3 w-3 shrink-0 text-violet-400" />
            <span>{streamingText ? "Thought process" : "Thinking"}</span>
            {!streamingText && !isBlocked && (
              <Loader2 className="ml-auto h-3 w-3 animate-spin text-violet-400" />
            )}
          </button>
          {thinkingExpanded && (
            <div
              ref={thinkingScrollRef}
              className="max-h-44 overflow-y-auto border-t border-zinc-800/70 px-2.5 py-2 text-xs italic leading-relaxed text-zinc-400 whitespace-pre-wrap break-words"
            >
              {thinking}
              {!streamingText && !isBlocked && (
                <span className="ml-0.5 inline-block h-3 w-1.5 align-middle bg-violet-400/80 animate-pulse" />
              )}
            </div>
          )}
        </div>
      )}

      {/* Tool Steps */}
      {tools.length > 0 && (
        <div className="mb-2 space-y-1 rounded-lg border border-zinc-800/80 bg-zinc-900/40 px-2.5 py-2">
          {tools.slice(-6).map((tool, idx) => (
            <div
              key={`${tool.title}-${idx}`}
              className="flex items-center gap-2 text-[11px]"
            >
              {tool.status === "running" ? (
                <Loader2 className="h-3 w-3 shrink-0 animate-spin text-blue-400" />
              ) : tool.status === "failed" ? (
                <XCircle className="h-3 w-3 shrink-0 text-red-400" />
              ) : (
                <Check className="h-3 w-3 shrink-0 text-emerald-400/80" />
              )}
              <span
                className={`truncate font-mono ${
                  tool.status === "running"
                    ? "text-zinc-200"
                    : tool.status === "failed"
                      ? "text-red-300"
                      : "text-zinc-500"
                }`}
              >
                {tool.title}
              </span>
            </div>
          ))}
        </div>
      )}

      {/* Streaming Assistant Text */}
      {streamingText ? (
        <div className="relative">
          <MessageBody body={streamingText} />
          {!isBlocked && (
            <span
              aria-hidden="true"
              className="mt-1 inline-block h-3.5 w-1.5 rounded-xs bg-emerald-400/80 animate-pulse"
            />
          )}
        </div>
      ) : fallbackDetail ? (
        <div className="text-xs leading-relaxed text-zinc-300 whitespace-pre-wrap break-words">
          {fallbackDetail}
        </div>
      ) : !thinking && tools.length === 0 && !isBlocked ? (
        <div className="flex items-center gap-2 py-1 text-xs text-zinc-400">
          <Loader2 className="h-3.5 w-3.5 animate-spin text-emerald-400" />
          <span>Starting turn…</span>
        </div>
      ) : null}
    </div>
  );
}

interface AgentStreamPreviewProps {
  readonly worker: ActiveWorker;
  readonly onClick: () => void;
}

export function AgentStreamPreview({
  worker,
  onClick,
}: AgentStreamPreviewProps) {
  const elapsed = useElapsedTick(worker.started_at);
  const progress = worker.progress;
  const isBlocked = worker.state === "blocked";
  const step =
    progress?.step ??
    (isBlocked
      ? "Waiting for approval"
      : progress?.text
        ? "Responding..."
        : progress?.thinking
          ? "Thinking..."
          : "Working...");

  const previewSource =
    progress?.text ?? progress?.thinking ?? worker.detail ?? null;
  const previewLine = previewSource
    ? previewSource
        .split("\n")
        .map((l) => l.trim())
        .filter(Boolean)
        .slice(-1)[0] ?? null
    : null;

  return (
    <button
      type="button"
      onClick={onClick}
      className={`mt-2 flex w-full flex-col gap-1 rounded-lg border px-2.5 py-2 text-left transition-colors ${
        isBlocked
          ? "border-amber-500/35 bg-amber-500/10 hover:bg-amber-500/15"
          : "border-emerald-500/25 bg-zinc-900/70 hover:border-emerald-500/40 hover:bg-zinc-900"
      }`}
    >
      <div className="flex items-center justify-between gap-2 text-[11px]">
        <div className="flex min-w-0 items-center gap-1.5">
          <span
            className={`h-1.5 w-1.5 shrink-0 rounded-full ${
              isBlocked ? "bg-amber-400" : "bg-emerald-400 animate-pulse"
            }`}
          />
          <span className="font-semibold text-zinc-200">@{worker.handle}</span>
          <span className="truncate text-zinc-400">{step}</span>
        </div>
        <span className="shrink-0 font-mono text-[10px] text-zinc-500">
          {elapsed}
        </span>
      </div>
      {previewLine && (
        <p className="truncate text-xs text-zinc-400 italic">
          {previewLine}
        </p>
      )}
    </button>
  );
}

import { MessageSquare, X } from "lucide-react";
import { threadDraftKey } from "../../api/index.js";
import { useRelayPod } from "../context.js";
import { AgentHandleMenu } from "./AgentHandleMenu.js";
import { Composer } from "./Composer.js";
import { MessageBody } from "./MessageBody.js";

interface ThreadDrawerProps {
  readonly widthPct: number;
}

export function ThreadDrawer({ widthPct }: ThreadDrawerProps) {
  const {
    state,
    activeChannelId,
    activeThreadId,
    closeThread,
    sendMessage,
    updateDraft,
  } = useRelayPod();

  if (!activeThreadId || !activeChannelId) return null;

  const channelMessages = state.messagesByChannel[activeChannelId] ?? [];
  const parent = channelMessages.find((m) => m.id === activeThreadId) ?? null;
  const replies = state.repliesByParent[activeThreadId] ?? [];
  const draftKey = threadDraftKey(activeThreadId);
  const draft = state.drafts[draftKey] ?? "";

  const handleSend = async () => {
    if (!draft.trim()) return;
    await sendMessage(activeChannelId, draft, activeThreadId);
  };

  return (
    <aside
      style={{ width: `${widthPct}%` }}
      className="flex min-w-[260px] shrink-0 flex-col bg-zinc-900/60"
    >
      <div className="flex items-center justify-between border-b border-zinc-800/90 px-4 py-3">
        <div className="flex items-center gap-2 text-xs font-semibold text-zinc-100">
          <MessageSquare className="h-3.5 w-3.5 text-blue-400" />
          <span>Thread</span>
        </div>
        <button
          type="button"
          onClick={closeThread}
          className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {parent && (
          <div className="border-b border-zinc-800/80 pb-4">
            <div className="mb-1 flex items-center gap-2 text-xs">
              {parent.author_kind === "agent" ? (
                <AgentHandleMenu
                  identityId={parent.author_id}
                  handle={parent.author_handle}
                  channelId={activeChannelId}
                  threadId={activeThreadId}
                />
              ) : (
                <span className="font-semibold text-zinc-100">
                  @{parent.author_handle}
                </span>
              )}
              <span className="text-[11px] text-zinc-500">
                {new Date(parent.created_at * 1000).toLocaleTimeString([], {
                  hour: "2-digit",
                  minute: "2-digit",
                })}
              </span>
            </div>
            <MessageBody body={parent.body} />
          </div>
        )}

        <div className="space-y-3">
          {replies.map((reply) => (
            <div key={reply.id} className="rounded-lg bg-zinc-950/50 p-3">
              <div className="mb-1 flex items-center gap-2 text-xs">
                {reply.author_kind === "agent" ? (
                  <AgentHandleMenu
                    identityId={reply.author_id}
                    handle={reply.author_handle}
                    channelId={activeChannelId}
                    threadId={activeThreadId}
                  />
                ) : (
                  <span className="font-semibold text-zinc-100">
                    @{reply.author_handle}
                  </span>
                )}
                <span className="text-[11px] text-zinc-500">
                  {new Date(reply.created_at * 1000).toLocaleTimeString([], {
                    hour: "2-digit",
                    minute: "2-digit",
                  })}
                </span>
              </div>
              <MessageBody body={reply.body} />
            </div>
          ))}
        </div>
      </div>

      <Composer
        value={draft}
        onChange={(next) => updateDraft(draftKey, next)}
        onSubmit={handleSend}
        identities={state.identities}
        placeholder="Reply in thread… (type @ to mention)"
      />
    </aside>
  );
}

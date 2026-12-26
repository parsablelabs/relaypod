import type { ActiveWorker, Identity } from "../api/index.js";

type AgentHandleAction =
  | { readonly kind: "activity"; readonly worker: ActiveWorker }
  | { readonly kind: "mention" };

export function agentHandleAction(
  agent: Identity,
  workers: ReadonlyArray<ActiveWorker>,
): AgentHandleAction | null {
  const worker = workers
    .filter((activity) => activity.identity_id === agent.id)
    .sort((a, b) => b.started_at - a.started_at)[0];
  if (worker) return { kind: "activity", worker };

  const queued = agent.pending_unread_count ?? agent.unread_count;
  return !agent.busy && queued === 0 ? { kind: "mention" } : null;
}

export function appendMention(draft: string, handle: string): string {
  const mentions = draft.matchAll(/(?:^|[^a-zA-Z0-9_-])@([a-zA-Z0-9_-]+)/g);
  for (const [, mentionedHandle] of mentions) {
    if (mentionedHandle?.toLowerCase() === handle.toLowerCase()) return draft;
  }

  const separator = draft && !/\s$/.test(draft) ? " " : "";
  return `${draft}${separator}@${handle} `;
}

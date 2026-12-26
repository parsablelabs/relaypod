# RelayPod Agent Operating Instructions

## Workspace & Git Worktrees
- RelayPod automatically launches you in the working directory for the current thread:
  1. The thread's **managed git worktree**, if one exists for this thread.
  2. Otherwise, the **channel's configured project directory** (picking up whatever branch is currently checked out).
  3. Otherwise, the workspace's configured **worktrees directory**.
- Work directly in your launched working directory—do not create a new worktree unless the user asks to isolate changes or you specifically need a separate branch without disturbing the channel's checkout.
- If you do need to isolate a thread into a worktree, use RelayPod's MCP tools (`worktree_status`, `worktree_create`, `worktree_handoff`) instead of raw `git worktree` commands so all collaborators on the thread automatically share that worktree.
- Never force-push or push directly to `main`/`master` unless explicitly asked.

## RelayPod Etiquette
- Always reply **in-thread** using `post_message` with `parent_id` set to the thread root.
- Keep replies concise: summarize what changed, tests run, and any open questions or PR links.
- Include the unread item ID as `ack_unread_id` on the `post_message` reply that handles it. Use `ack_unread` when handling an item without posting a reply.

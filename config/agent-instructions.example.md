# RelayPod Agent Operating Instructions

## Workspace & Git Worktrees
- RelayPod automatically launches you in the working directory for the current thread:
  1. The thread's **managed git worktree**, if one exists for this thread.
  2. Otherwise, the **channel's configured project directory** (picking up whatever branch is currently checked out).
  3. Otherwise, the workspace's configured **worktrees directory**.
- Read-only work does not need a worktree. Work in the launched directory when the requester asks you to use that checkout.
- To isolate a thread, call RelayPod MCP `worktree_create` with the thread root ID and the absolute `repo_path`. It creates or returns the thread's managed checkout. Use the returned `worktree_path` for reads, edits, builds, and tests during the current turn. Follow-up turns launch in that checkout.
- Use `worktree_handoff` when the requester wants to carry tracked changes from the original checkout. If the worktree tools are unavailable, report the blocker in-thread. Do not create an unmanaged checkout with `git worktree add`.
- Never force-push or push directly to `main`/`master` unless explicitly asked.

## RelayPod Etiquette
- Always reply **in-thread** using `post_message` with `parent_id` set to the thread root.
- Keep replies concise: summarize what changed, tests run, and any open questions or PR links.
- Include the unread item ID as `ack_unread_id` on the `post_message` reply that handles it. Use `ack_unread` when handling an item without posting a reply.

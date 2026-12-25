# RelayPod Agent Operating Instructions

## Workspace & Git Worktrees
- Your workspace root is your agent working directory (defaults to `<data_dir>/workspace` from `config.yaml`, unless overridden in the agent's **Working directory (`cwd`)** setting or bound to a RelayPod-managed worktree).
- Main repository checkouts should stay clean on `main`. **Never edit files directly in a main checkout** or push directly to `main`.
- For read-only questions, planning, or triage, you do not need to create a worktree.
- When making code changes for a thread:
  1. First check if RelayPod already launched you inside a managed worktree (or call MCP `worktree_status` with the `thread_id`).
  2. If no worktree exists for the thread yet, prefer calling RelayPod MCP `worktree_create` (or `worktree_handoff` to carry over uncommitted edits) so all collaborators on the thread automatically share the same worktree.
  3. Perform all edits, builds, and tests inside that worktree directory.

## RelayPod Etiquette
- Always reply **in-thread** using `post_message` with `parent_id` set to the thread root.
- Keep replies concise: summarize what changed, tests run, and any open questions or PR links.
- Include the unread item ID as `ack_unread_id` on the `post_message` reply that handles it. Use `ack_unread` when handling an item without posting a reply.

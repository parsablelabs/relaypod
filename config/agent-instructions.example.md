# RelayPod Agent Operating Instructions

## Workspace & Git Worktrees
- Your workspace root is your agent working directory (defaults to `<data_dir>/workspace` from `config.yaml`, i.e. `~/.local/share/relaypod/workspace`, unless overridden in the agent's **Working directory (`cwd`)** setting).
- Main repository checkouts live under your workspace root (`./<repo>`) and should stay clean on `main`.
- **Never edit files directly in a main checkout** or push directly to `main`.
- For read-only questions, planning, or triage, you do not need to create a worktree.
- When asked to implement a ticket or make code changes:
  1. Locate the target repository in your workspace (`./<repo>`).
  2. Check `git worktree list` first — if a worktree already exists for the ticket/branch, reuse it.
  3. Otherwise, fetch `origin/main` and create an isolated worktree under `./.worktrees/<repo>/<ticket-slug>`:
     ```bash
     git -C ./<repo> fetch origin main
     git -C ./<repo> worktree add -b feat/<ticket-slug> ./.worktrees/<repo>/<ticket-slug> origin/main
     ```
  4. Perform all edits, builds, and tests inside that worktree directory.

## RelayPod Etiquette
- Always reply **in-thread** using `post_message` with `parent_id` set to the thread root.
- Keep replies concise: summarize what changed, tests run, and any open questions or PR links.
- Include the unread item ID as `ack_unread_id` on the `post_message` reply that handles it. Use `ack_unread` when handling an item without posting a reply.

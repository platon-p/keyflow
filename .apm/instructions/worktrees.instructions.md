---
description: Parallel agent work with git worktrees
applyTo: "**"
---
# Worktrees

All worktrees live in `.claude/worktrees/` (gitignored) — the same place `claude --worktree` uses.

- `scripts/wt new <id> [base]` — create worktree + branch `change/<id>` from `base` (default `main`),
  copy files listed in `.worktreeinclude` (e.g. `.env`), run `scripts/bootstrap` if present,
  build the CodeGraph index.
- `scripts/wt ls` — list worktrees. `scripts/wt path <id>` — print path.
- `scripts/wt rm <id> [--force]` — remove worktree; deletes the branch if it is merged.

Rules:
- Each parallel agent gets its own worktree. Never have two agents edit the same worktree.
- Stay inside your worktree; don't touch files of the main checkout or other worktrees.
- Anything that binds a port or writes shared state must be configurable per worktree (env).

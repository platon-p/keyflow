---
description: Core agent workflow for keyflow (spec-driven, one change per worktree)
applyTo: "**"
---
# keyflow — agent workflow

Stack: Tauri 2 + Rust + TypeScript/React, macOS only — see the Stack section.

## Source of truth

- `openspec/specs/` — current behavior of the system. Read the relevant spec before changing behavior.
- `openspec/changes/<id>/` — in-flight changes: `proposal.md`, `design.md`, `tasks.md`, spec deltas.
- `AGENTS.md` / `CLAUDE.md` are **generated** by `apm compile` from `.apm/`. Never edit them by hand —
  edit `.apm/instructions/*.instructions.md` and re-run `apm compile`.

## Change lifecycle

1. **Propose** — `/opsx:propose "<idea>"` creates `openspec/changes/<id>/`. Do not write code before
   the proposal and tasks exist. Trivial fixes (typos, deps bumps, one-line bugs) may skip this.
2. **Isolate** — `scripts/wt new <id>` creates a worktree at `.claude/worktrees/<id>` on branch
   `change/<id>`. Do all implementation work there, never directly on `main`.
3. **Apply** — `/opsx:apply <id>`: work through `tasks.md`, checking boxes as tasks are done.
4. **Verify** — `openspec validate <id> --strict`, then the project checks (below). All must pass.
5. **Archive** — after merge, `/opsx:archive <id>` folds spec deltas into `openspec/specs/`;
   then `scripts/wt rm <id>`.

## Checks

Run from the repo root. `pnpm check` runs all of them.

- Format: `pnpm format:check` (Prettier) and `cargo fmt --manifest-path src-tauri/Cargo.toml --check`
- Lint: `pnpm lint` (ESLint + `tsc --noEmit`) and `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings`
- Test: `cargo test --manifest-path src-tauri/Cargo.toml` (JS test runner not set up yet)
- Run the app: `pnpm tauri dev`

## Rules

- One change = one worktree = one branch = one PR. Don't mix unrelated work.
- Never commit to `main` directly; never force-push shared branches.
- Prefer small, reviewable diffs. If scope grows, update the proposal first (`/opsx:update`).
- Agent dependencies (MCP servers, skills, shared instructions) go through `apm.yml`;
  run `apm install` after editing it. Don't hand-edit `.mcp.json` or `.codex/config.toml`.

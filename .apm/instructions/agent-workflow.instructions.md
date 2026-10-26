---
description: Core agent workflow for keyflow (memory files, one feature per worktree)
applyTo: "**"
---
# keyflow — agent guide

keyflow is a keyboard-first Spotlight/Raycast-like launcher for macOS. Tauri 2 + Rust core
(`src-tauri/`), React + TypeScript UI (`src/`), pnpm. Stack details and conventions: Stack section below.

## Start here

1. Run `scripts/context` (Claude runs it automatically at session start): current branch, worktrees,
   uncommitted changes, feature index.
2. Read `memory/README.md`, then `memory/architecture.md` (module map, decisions, **gotchas**), then the
   memory file of the feature you are touching.

`memory/` is the source of truth for requirements and decisions — one file per feature: the user's
requirements (quoted), agreed behavior, implementation, decisions, open items. AGENTS.md / CLAUDE.md are
**generated** by `apm compile` from `.apm/instructions/`; edit those, never the generated files.

## Workflow

1. **Record** — new feature or changed requirement: create/update its memory file first (Requirements,
   Behavior, planned Implementation, `Status: planned`). Ask the user only about choices that change
   behavior; record the answers. Trivial fixes can skip this but still update the file if behavior
   changes.
2. **Isolate** — `scripts/wt new <id> [base]` → worktree `.claude/worktrees/<id>`, branch `change/<id>`.
   Base on the branch the feature depends on if it isn't in `main` yet (see the index).
3. **Implement** — small, focused diffs. Keep the memory file current: Implementation, Decisions
   (including deviations found while coding), Open (manual checks not done). Set
   `Status: implemented — change/<id>`.
4. **Verify** — `pnpm check` must pass. GUI behavior: list the manual checks under Open; ask the user to
   try them (see gotchas — don't drive the UI with synthetic keystrokes).
5. **Land** — merge into `main` (PR once a remote exists), set `Status: merged`, `scripts/wt rm <id>`.
   When the user moves on to a new topic, that means the previous one is accepted: land it (unless
   checks fail) before starting the new worktree — don't ask. Small follow-ups on the same feature stay
   in its branch.
6. **Try it** — the user tests in a running app: stop it, then `KEYFLOW_DEV_PORT=1430 pnpm dev` in the
   worktree (the installed app must be quit first — single instance). "Install" = `pnpm tauri build`
   on `main`, replace `/Applications/keyflow.app`, quit the running one, `open` it.

## Commands

- Setup: `scripts/bootstrap` (checks Node ≥ 22.12, `pnpm install`).
- Run: `pnpm dev` — env `KEYFLOW_DEV_PORT=1430` (parallel worktrees). The launcher hotkey comes from
  Settings (the user's is ⌃⌥Space, saved in `settings.json`, shared by dev and release builds);
  `KEYFLOW_HOTKEY=…` overrides and locks it. Only one keyflow instance can run (single-instance).
- Check: `pnpm check` = Prettier, ESLint, `tsc`, `cargo fmt --check`, `cargo clippy -D warnings`,
  `cargo test`. Parts: `pnpm format`, `pnpm lint`, `cargo test --manifest-path src-tauri/Cargo.toml --workspace`.
- Build: `pnpm build` (web), `pnpm tauri build` (app bundle).

## Rules

- One feature = one worktree = one branch. Don't mix unrelated work; never commit to `main` directly;
  never force-push shared branches.
- Answer the user in Russian; code, commits and memory files in English.
- Agent dependencies (MCP servers, skills, shared instructions) go through `apm.yml` + `apm install`.
  Don't hand-edit `.mcp.json` or `.codex/config.toml`.

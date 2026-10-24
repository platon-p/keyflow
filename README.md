# keyflow

Keyboard-first launcher for macOS (Spotlight / Raycast style). Tauri 2: Rust core in `src-tauri/`,
React + TypeScript UI in `src/`.

## Requirements

- macOS, Xcode command line tools
- Rust (stable), Node.js >= 22.12, pnpm

## Run

```sh
pnpm install
pnpm dev
```

keyflow lives in the menu bar (no Dock icon). Press **⌥Space** to toggle the launcher.

Environment overrides for dev:

- `KEYFLOW_HOTKEY=ctrl+alt+space pnpm dev` — use a different hotkey (e.g. if Raycast owns ⌥Space,
  or another worktree's instance is running).
- `KEYFLOW_DEV_PORT=1430 pnpm dev` — different Vite port, for running several worktrees at once.

## For contributors and agents

Requirements, behavior and design decisions live in [`memory/`](memory/README.md) — one file per
feature. Agent instructions: `CLAUDE.md` / `AGENTS.md` (generated from `.apm/instructions/`).

## Checks

```sh
pnpm check   # prettier, eslint, tsc, cargo fmt, clippy, cargo test
```

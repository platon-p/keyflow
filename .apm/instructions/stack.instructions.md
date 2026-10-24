---
description: keyflow stack — Tauri 2 (Rust core) + TypeScript/React UI, macOS only
applyTo: "**"
---
# Stack

keyflow is a keyboard-first launcher (Raycast/Spotlight-like) for **macOS only**.

- **Shell:** Tauri 2. Rust core in `src-tauri/`, web UI in `src/`.
- **Rust (`src-tauri/`)** owns everything system-level and performance-sensitive: global hotkeys,
  the launcher panel window (own `NSPanel` code in `src-tauri/src/panel.rs`, no plugin), app/file indexing, fuzzy search
  (`nucleo`), launching/executing commands, macOS APIs (`objc2-*` crates).
- **TypeScript (`src/`)** owns rendering only: React 19 + React Compiler, Vite, strict TS,
  CSS Modules + CSS variables. Headless primitives (Base UI / Radix) when menus/popovers are needed; no
  styled component kits. No business logic that needs
  OS access — call Rust through typed Tauri commands (`invoke`).
- **Package manager:** pnpm. Don't add npm/yarn/bun lockfiles.

## Conventions

- Every Tauri command has a matching typed wrapper in `src/lib/ipc.ts`; components never call
  `invoke` directly.
- Keyboard first: every action must be reachable without a mouse; new UI ships with its shortcuts.
- Latency matters: the panel window is created once at startup and only shown/hidden. Search must not
  block the main thread — do it in Rust, off the UI thread.
- Request macOS permissions (Accessibility, etc.) lazily, at the moment a feature needs them.
- `unsafe` Objective-C interop lives only in dedicated modules (e.g. `panel.rs`) behind a safe API;
  AppKit calls run on the main thread.
- Rust: no `unwrap()`/`expect()` outside tests and startup; return `Result` and surface errors to the UI.
- TS: no `any`; function components and hooks; no manual `memo`/`useCallback` (the compiler handles it).

## Testing (early stage)

- Keep tests to the bare minimum: only logic that silently breaks (e.g. search ranking).
  No UI/component tests, no tests for OS glue — verify those by running the app.
- Don't add tests "for coverage"; don't block a task on writing tests unless `tasks.md` asks for one.
- Keep logic in pure functions so tests are cheap to add when the project matures.

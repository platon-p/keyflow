# Proposal

## Why

keyflow has no code yet. We need the smallest end-to-end launcher that proves the core loop —
press a hotkey, type, hit Enter, an app opens — on the chosen stack (Tauri 2, Rust core,
TypeScript/React UI), together with the project checks every later change will rely on.

## What Changes

- Bootstrap a Tauri 2 project: Rust core in `src-tauri/`, React + Vite + strict TypeScript UI in
  `src/`, pnpm as package manager.
- The app runs as a menu bar (accessory) app: no Dock icon, a menu bar item with "Show keyflow" and
  "Quit".
- A global hotkey (Option+Space, fixed in this change) toggles a floating launcher panel that does
  not steal focus from the frontmost app and hides when it loses key status.
- The panel has a search field with fuzzy search over installed applications from `/Applications`,
  `/System/Applications` (including `Utilities`) and `~/Applications`.
- Keyboard navigation: ↑/↓ and Ctrl+N/Ctrl+P move the selection, Enter launches the selected app
  and hides the panel, Esc clears the query or hides the panel.
- Quick open: Cmd+1…9 opens the Nth visible result; holding Cmd for 100 ms shows the numbers on the
  rows.
- Project checks wired up: `pnpm check` running Prettier, ESLint, `tsc --noEmit`,
  `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`. Tests are kept to the essentials
  (ranking only); the rest is verified manually.

### Out of scope

- Extensions / plugin API.
- Settings UI, rebinding the hotkey, launch at login.
- File search, calculator, commands other than launching apps.
- Ranking by usage frequency (results are ranked by match score only).
- Auto-update, code signing, notarization, distribution builds.
- Windows and Linux support.

## Capabilities

### New Capabilities

- `launcher-panel`: the launcher window — global hotkey toggling, focus behavior, search field and
  keyboard navigation of results.
- `app-search`: discovering installed applications, fuzzy-matching them against a query and
  launching the chosen one.
- `app-shell`: how keyflow runs on macOS — menu bar presence, no Dock icon, single instance, quit.

### Modified Capabilities

_None — no existing specs._

## Impact

- New code: `src-tauri/` (Rust crate, Tauri config, capabilities), `src/` (React UI),
  `package.json`, lint/format/test config.
- New dependencies: Tauri 2 and plugins (`global-shortcut`, `single-instance`),
  `nucleo-matcher`, `objc2` family (the panel window is implemented in-house, no panel plugin); React, Vite, ESLint, Prettier.
- `scripts/bootstrap` added so new worktrees get `pnpm install` automatically.

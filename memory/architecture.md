# Architecture

Status: current

## Requirements

- «Хочу создать свой raycast/spotlight, называется keyflow. Основная идея — управление через клавиатуру
  и шорткаты. Платформа — macOS.»
- Stack chosen together with the user: **Tauri 2 + Rust + TypeScript**, UI on **React**.
- «Тестов на данном этапе проекта будет очень мало, только самое самое необходимое, чтобы не
  спотыкаться о них.»
- The panel window code is ours, not a plugin («может тогда сделаем этот panel.rs у себя сами?»).

## Stack

- Tauri 2 (tao 0.37 underneath). Rust core in `src-tauri/`: hotkey, windows, AppKit interop, app index,
  search, persistence. Everything OS-level or performance-sensitive lives here.
- UI in `src/`: React 19 + React Compiler (Babel preset via `@rolldown/plugin-babel`), Vite 8, strict
  TS, CSS Modules + CSS variables (light/dark). UI only renders and forwards input; it talks to Rust only
  through `src/lib/ipc.ts`.
- macOS only. pnpm. Node ≥ 22.12 (Vite 8).

## Module map (Rust, `src-tauri/src/`)

| Module        | Role                                                                                                                                                |
| ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib.rs`      | Builder: plugins (single-instance first), managed state, Edit-only app menu, setup, window events, command registration                             |
| `panel.rs`    | Launcher window as a non-activating `NSPanel` (class swap), show/hide/toggle, positioning                                                           |
| `hotkey.rs`   | All global shortcuts: launcher hotkey (⌥Space, settings, `KEYFLOW_HOTKEY`) + per-command shortcuts; one `sync` re-registers all                     |
| `tray.rs`     | Menu bar item: Show / (Hotkey unavailable) / Settings… / Quit; rebuilt on hotkey change                                                             |
| `apps/`       | `scan` (discover `.app`s), `launch` (NSWorkspace), `icon` (PNG data URLs, cached), `AppIndex` (background rescan)                                   |
| `plugins/`    | Plugin platform: `Command`, `Plugin` trait, `Plugins` registry, `rank` (nucleo), `usage` (frecency); plugins `apps`, `system_settings`, `clipboard` |
| `commands.rs` | Thin `#[tauri::command]`s: `search`, `run_command`, `app_icon`, `hide_panel`, settings/extensions commands                                          |

Window drag (see window-drag.md): `drag.rs`, `geometry.rs`, `screens.rs`, `macos.rs` (shared AppKit
helpers), `guides.rs`, `positions.rs`, `drag_out.rs`. Usage ranking: `plugins/usage.rs`.
Settings (see settings.md): `settings.rs` (store, `settings.json`), `settings_window.rs`.

UI: `src/App.tsx` (state + keyboard handling), `src/components/{SearchField,ResultList,ResultRow}`,
`src/lib/{ipc,navigation,shortcut}.ts`, `src/guides/` (Vite entry `guides.html`), `src/settings/`
(Vite entry `settings.html`).

## Decisions

- **Tauri over Electron / pure Rust UI / Swift.** Small, fast, Rust for system work, web UI for fast
  iteration. Swift would be the best pure-macOS choice but has no good extension story.
- **React over Solid/Svelte** (researched): search runs in Rust, so render speed isn't the bottleneck; a
  future Raycast-style extension API wants React components; AI agents write React best; Solid is
  mid-2.0 transition. Own result list instead of `cmdk` (cmdk filters/ranks itself and is stale).
- **Own `NSPanel` instead of `tauri-nspanel`.** Tauri creates a tao `NSWindow` (`TaoWindow`, 536 bytes:
  NSWindow 528 + tao ivars). We swap its class to `KeyflowPanel` (NSPanel subclass, `canBecomeKeyWindow
= YES`, no ivars) with raw `objc2::ffi::object_setClass` — objc2's safe `set_class` asserts equal
  sizes. NSPanel adds no ivars to NSWindow, the allocation stays 536, so tao's ivars stay valid. Style
  `NonactivatingPanel`, level pop-up menu, `CanJoinAllSpaces | FullScreenAuxiliary | Transient`. Show =
  `orderFrontRegardless` + `makeKeyWindow` (never activate the app). Hide on `WindowEvent::Focused(false)`
  (tao's delegate stays in place). `tauri-nspanel` remains the fallback if the swap breaks after a Tauri
  upgrade — re-test window behavior after every Tauri bump.
- **Native vibrancy** (`windowEffects: popover, state: active` in `tauri.conf.json`). CSS
  `backdrop-filter` only sees the page, not the desktop; `state: active` is required because keyflow is
  never the active app (otherwise the material looks static/flat).
- **App menu = Edit submenu only.** No Quit item, so Cmd+Q can't kill the launcher; Edit keeps
  Cmd+C/V/X/A working in the search field.
- **Shortcuts match `KeyboardEvent.code`** (physical keys) so they work in any layout — the user types
  in a Russian layout.
- **Unsafe AppKit interop only in dedicated modules** behind a safe API; AppKit calls on the main
  thread.
- **Testing:** only logic that silently degrades (ranking, snapping geometry) gets unit tests; the rest
  is verified by running the app.

## Gotchas

- **Single instance:** a second keyflow process (e.g. `pnpm dev` in another worktree) exits and shows
  the first one's panel. Stop the running dev instance before starting another.
- **Hotkey conflicts:** Carbon hotkeys don't fail when _another app_ (Raycast!) owns the combo — both
  fire and the other app steals focus, hiding our panel. The user runs Raycast; use
  `KEYFLOW_HOTKEY=ctrl+alt+space pnpm dev`.
- **Don't send synthetic keystrokes** (osascript/System Events) to test: the user is usually working on
  the machine and keys land in their apps. Verify GUI behavior by asking the user, or only when the panel
  provably has focus.
- **Node:** the user's nvm default (22.2) is too old for Vite 8; Homebrew Node is newer — prefix
  commands with `export PATH=/opt/homebrew/bin:$PATH` if `node -v` < 22.12. `scripts/bootstrap` checks.
- **Linker warning** "object file was built for newer macOS version" comes from Homebrew's Rust; harmless.
- **Global-shortcut `register`/`unregister` block on the main thread.** Never hold a lock the main
  thread may need while calling them from another thread; don't call them from the main thread while
  another thread might be inside them (see `hotkey.rs`).
- **No git remote yet** — PRs can't be opened until one is added.

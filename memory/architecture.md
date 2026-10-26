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

| Module               | Role                                                                                                                                                        |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `lib.rs`             | Builder: plugins (single-instance first), managed state, Edit-only app menu, setup, window events, commands                                                 |
| `panel.rs`           | Launcher window as a non-activating `NSPanel` (class swap), show/hide/toggle, positioning                                                                   |
| `hotkey.rs`          | All global shortcuts: launcher hotkey + per-command shortcuts; `sync` re-registers all; pause/resume                                                        |
| `tray.rs`            | Menu bar item: Show / (Hotkey unavailable) / Settings… / Quit; rebuilt on hotkey change                                                                     |
| `settings.rs`        | `settings.json` store (hotkey, hidden commands, disabled plugins, command shortcuts; v1→v2 migration)                                                       |
| `settings_window.rs` | Settings window show/hide (regular window, created hidden at startup)                                                                                       |
| `apps/`              | `scan` (discover `.app`s), `launch` / `hide` (NSWorkspace), `icon` (PNG data URLs, cached), `AppIndex`                                                      |
| `plugins/`           | Platform: `Command`, `Action`, `Plugin` trait, `Plugins` registry, `run`, `rank`, `usage`, `history`                                                        |
| `plugins/apps.rs` …  | Plugins: `apps`, `system_settings`, `clipboard/` (`store` SQLite, `pasteboard`, `favicon`), `qr`, `quicklinks`, `calculator`, `window_management`, `emojis` |
| `toast.rs`           | Click-through toast window (HUD at the bottom of the cursor's screen), `toast::show` from any thread                                                        |
| `http.rs`            | Blocking HTTP GET through NSURLSession (favicons, exchange rates)                                                                                           |
| `ax.rs`              | Unsafe Accessibility (AXUIElement) boundary: focused window frame of another app                                                                            |
| `vision.rs`          | Unsafe Vision boundary: QR codes in an image file                                                                                                           |
| `commands.rs`        | Thin `#[tauri::command]`s; typed wrappers in `src/lib/ipc.ts`                                                                                               |
| `macos.rs`           | Shared unsafe AppKit/CG boundary: frames, haptics, `open_url`, Accessibility check, posting ⌘V                                                              |
| `drag_out.rs`        | Native drag sessions out of the panel (`Payload::Files` / `Text`)                                                                                           |

Window drag (see window-drag.md): `drag.rs`, `geometry.rs`, `screens.rs`, `guides.rs`, `positions.rs`.

UI (`src/`): `App.tsx` (command list state, keyboard, views), `components/` (`SearchField`,
`ResultList`, `ResultRow`, `ActionPanel` — the ⌘K popup), `clipboard/ClipboardView.tsx` (a command
view), `settings/` (`Settings`, `General`, `Extensions` tree table, `useShortcutRecorder`), `guides/`,
`lib/` (`ipc`, `navigation`, `shortcut` — specs/format/match, `useIcon` — icon cache + `builtin:` SVGs,
`format`). `toast/`. Vite entries: `index.html`, `guides.html`, `settings.html`, `toast.html`.

## Data on disk

All in `~/Library/Application Support/com.keyflow.app/` (config and data dir are the same), shared by
dev and release builds: `settings.json`, `positions.json`, `usage.json` (frecency), `history.jsonl`
(append-only run log), `clipboard.sqlite` + `clipboard-images/`, `clipboard-favicons/`, `quicklinks.json`, `exchange-rates.json`, `emoji-recent.json`.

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
- **Icon sizes** («сделай бейджи и иконки одинакового размера. сейчас badge < app icon < custom
  command icon»): app icons carry the macOS margin (body 824/1024 → ~26 px of a 32 px slot), so our
  own icons (`builtin:` SVGs, favicons) are drawn with the same margin (inset viewBox in
  `useIcon`; favicons wrapped in a rounded SVG), and the panel's Cmd hint badges are 26 px.
- **Unsafe AppKit interop only in dedicated modules** behind a safe API; AppKit calls on the main
  thread.
- **Testing:** only logic that silently degrades (ranking, snapping geometry, migrations, clipboard
  store, favicon `<link>` parsing) gets unit tests; the rest is verified by running the app.

## Gotchas

- **Single instance:** a second keyflow process (e.g. `pnpm dev` in another worktree) exits and shows
  the first one's panel. Stop the running dev instance before starting another.
- **Hotkey conflicts:** Carbon hotkeys don't fail when _another app_ (Raycast!) owns the combo — both
  fire and the other app steals focus, hiding our panel. The user runs Raycast; their keyflow hotkey is
  ⌃⌥Space (in `settings.json`). `KEYFLOW_HOTKEY` overrides it but also locks the recorder in Settings.
- **Old builds vs migrated data:** a build older than a data migration misreads the new format (an old
  build once wiped migrated `usage.json`). Don't run old `.app`s / stale worktrees against the live data
  dir; reinstall from `main` instead.
- **Accessibility is per binary:** clipboard paste (posted ⌘V) needs it; `target/debug/keyflow` and
  `/Applications/keyflow.app` are granted separately (macOS may need a keyflow restart after granting).
- **TCC "responsible process":** macOS attributes permissions (Screen Recording, likely Accessibility
  too) of a process started from a terminal to the terminal app — `pnpm dev` launched from the agent
  runs under iTerm2, so granting `target/debug/keyflow` does nothing; grant iTerm instead (or test from
  an `.app` started with `open`). The installed app is its own responsible process.
- **Screenshots:** the agent's terminal has no Screen Recording permission (`screencapture` of a window
  fails) — ask the user what they see.
- **Focus after dismiss with Raycast:** known won't-fix (see launcher.md).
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

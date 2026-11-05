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

## Module map (Rust)

`src-tauri/` is a Cargo workspace: the app crate (`src/`), shared crates (`crates/`) and one crate
per plugin (`plugins/`). Dependencies only point down: app → plugins → `keyflow-plugin` +
`keyflow-macos`. A plugin never depends on the app or another plugin.

| Crate / module                 | Role                                                                                                                                                                                                                                                                                           |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/keyflow-plugin`        | Plugin API: `Plugin` trait, `Command`, `Action`, `After`, `default_actions`, `command_id`, `now_secs`; `Host` trait (open view, hide panel, toast, commands changed, plugin enabled) + `host(app)`                                                                                             |
| `crates/keyflow-macos`         | All `unsafe` macOS interop: AppKit/CG (crate root: frames, haptics, `open_url`, Accessibility, posting ⌘V, `os_version`), `pasteboard`, `vision`, `ax`, `http` (NSURLSession GET), `screens`, `geometry` (snapping, unit-tested), `drag_out` (`Payload::Files` / `Text`), `icon` (`IconCache`) |
| `plugins/<name>` (`keyflow-…`) | `apps` (`AppIndex`, `scan`, `launch`), `system-settings`, `calculator`, `clipboard` (`store` SQLite, `favicon`), `emojis`, `quicklinks`, `qr`, `window-management`, `notes` (`store` `.md` files, Notes window)                                                                                |
| app `lib.rs`                   | Builder: plugins (single-instance first), managed state (incl. `HostState`), Edit-only app menu, setup, window events, commands                                                                                                                                                                |
| app `host.rs`                  | `AppHost`: the app's `Host` on top of the panel, toasts and settings                                                                                                                                                                                                                           |
| app `plugins/`                 | Platform: `Plugins` registry, `run`, `refresh_apps`, `rank`, `usage`, `history`, `OpenView` event                                                                                                                                                                                              |
| app `panel.rs`                 | Launcher window as a non-activating `NSPanel` (class swap), show/hide/toggle, positioning                                                                                                                                                                                                      |
| app `hotkey.rs`                | All global shortcuts: launcher hotkey + per-command shortcuts; `sync` re-registers all; pause/resume                                                                                                                                                                                           |
| app `tray.rs`                  | Menu bar item: Show / (Hotkey unavailable) / Settings… / Quit; rebuilt on hotkey change                                                                                                                                                                                                        |
| app `settings.rs`              | `settings.json` store (hotkey, hidden commands, disabled plugins, command shortcuts; v1→v2 migration)                                                                                                                                                                                          |
| app `settings_window.rs`       | Settings window show/hide (regular window, created hidden at startup)                                                                                                                                                                                                                          |
| app `toast.rs`                 | Click-through toast window (HUD at the bottom of the cursor's screen), `toast::show` from any thread                                                                                                                                                                                           |
| app `commands.rs`              | Thin `#[tauri::command]`s (plugins' too); typed wrappers in `src/lib/ipc.ts`                                                                                                                                                                                                                   |

Window drag (see window-drag.md): app `drag.rs`, `guides.rs`, `positions.rs`; `keyflow-macos`
`geometry`, `screens`.

UI (`src/`): `App.tsx` (command list state, keyboard, views), `components/` (`SearchField`,
`ResultList`, `ResultRow`, `ActionPanel` — the ⌘K popup), `clipboard/ClipboardView.tsx` (a command
view), `notes/` (Notes window, Manage Notes view, shared Tiptap `editor.ts`), `settings/` (`Settings`, `General`, `Extensions` tree table, `useShortcutRecorder`), `guides/`,
`lib/` (`ipc`, `navigation`, `shortcut` — specs/format/match, `useIcon` — icon cache + `builtin:` SVGs,
`format`). `toast/`. Vite entries: `index.html`, `guides.html`, `settings.html`, `toast.html`, `notes.html`.

## Data on disk

All in `~/Library/Application Support/com.keyflow.app/` (config and data dir are the same), shared by
dev and release builds: `settings.json`, `positions.json`, `usage.json` (frecency), `history.jsonl`
(append-only run log), `clipboard.sqlite` + `clipboard-images/`, `clipboard-favicons/`, `quicklinks.json`, `exchange-rates.json`, `emoji-recent.json`, `notes/` (one `<id>.md` per note), `notes-window.json` (Notes window: always on top, frame).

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
  thread. Everything except the panel/guides/toast window setup lives in `keyflow-macos`.
- **Crates for boundaries** («ради границ»): each plugin is its own crate depending only on
  `keyflow-plugin` and `keyflow-macos`, so the compiler enforces that plugins don't reach into the
  app or each other. What a plugin needs from the app goes through the `Host` trait (managed
  `HostState`, `keyflow_plugin::host(app)`), not through `Plugin` method parameters — the trait's
  signatures stayed as they were. Plugins' Tauri commands stay thin wrappers in the app's
  `commands.rs`. `AppIndex::refresh` takes a `done(changed)` callback so usage pruning (app logic)
  stays in the app. `pnpm check` runs clippy/tests with `--workspace` (cargo defaults to the root
  package only).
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

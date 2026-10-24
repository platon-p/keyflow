# Tasks

## 1. Project scaffold and tooling

- [x] 1.1 Record the stack in `.apm/instructions/stack.instructions.md`, fill the Checks section, run `apm compile`; verify `CLAUDE.md` contains the Stack section and the check commands
- [x] 1.2 Scaffold Tauri 2 + React + TS with `pnpm create tauri-app`, trim to the layout in design.md (`src-tauri/src/{lib,main,commands}.rs`, `src/{main,App}.tsx`, `src/lib/`); verify `pnpm tauri dev` opens a window
- [x] 1.3 Enable strict TS, add Prettier and ESLint flat config (typescript-eslint strict, react-hooks); verify `pnpm format:check` and `pnpm lint` exit 0 on the scaffold
- [x] 1.4 Add `pnpm check` running the JS checks plus `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` via `--manifest-path src-tauri/Cargo.toml`; verify it exits 0 (no JS test runner yet — add Vitest with the first TS test)
- [x] 1.5 Make the dev port configurable via `KEYFLOW_DEV_PORT` (Vite + `tauri dev --config` devUrl) behind `pnpm dev`; verify `KEYFLOW_DEV_PORT=1430 pnpm dev` serves on 1430
- [x] 1.6 Add executable `scripts/bootstrap` running `pnpm install`; verify `scripts/wt new tmp-check` installs deps in the new worktree, then `scripts/wt rm tmp-check --force`

## 2. App shell (menu bar utility)

- [x] 2.1 Set `ActivationPolicy::Accessory` and `LSUIElement` in `Info.plist`; verify running the app shows no Dock icon and no Cmd+Tab entry
- [x] 2.2 Replace the default macOS app menu with an Edit-only menu (no Quit; copy/paste keep working); verify Cmd+Q from the app no longer quits via the menu
- [x] 2.3 Add `tray.rs`: menu bar item with "Show keyflow  ⌥Space" and "Quit keyflow"; verify Show opens the panel and Quit exits the process
- [x] 2.4 Add `tauri-plugin-single-instance` whose callback shows the panel; verify opening the built `.app` twice leaves one process and shows the panel

## 3. Launcher panel window

- [x] 3.1 Declare the hidden, borderless, transparent 750×475 `panel` window; in `panel.rs` swap its class to our `KeyflowPanel` (NSPanel subclass, `canBecomeKeyWindow = YES`) and set non-activating style mask, pop-up level, CanJoinAllSpaces + FullScreenAuxiliary + Transient; verify on launch no window appears and, once shown, the field accepts typing while the previous app stays active in the menu bar
- [x] 3.2 Implement `panel::{show, hide, toggle}` with positioning on the cursor's monitor (centered, top at 20% of height) and emit `panel-shown` on show; verify on a two-monitor setup (or by moving the cursor across Spaces) the panel appears on the cursor's screen
- [x] 3.3 Hide on `WindowEvent::Focused(false)` (reported by tao's delegate, which we keep); verify clicking another window hides the panel
- [x] 3.4 Add `hotkey.rs` registering Option+Space to `toggle`; on failure keep running and show a disabled "Hotkey ⌥Space unavailable" tray item; verify toggle works, and that with the shortcut pre-claimed by another app the tray item appears
- [x] 3.5 Add `hide_panel` command; verify calling it from the devtools console hides the panel

## 4. App discovery and search (Rust)

- [x] 4.1 Add `apps/scan.rs`: walk given roots at depth 1–2, skip bundle internals, dedupe, display name via `NSFileManager.displayNameAtPath`; verify manually that Safari, an app from `/Applications/Utilities` and one from `~/Applications` are found
- [x] 4.2 Add `AppIndex` (`Arc<RwLock<Vec<AppEntry>>>`) with background rescan at startup and on every panel show, emitting `index-updated`; verify manually that copying an app into `~/Applications` makes it searchable after reopening the panel
- [x] 4.3 Add `apps/rank.rs` with `nucleo-matcher`: score desc → shorter name → alphabetical, empty query alphabetical, max 50; verify unit tests for the spec scenarios ("vsc" → Visual Studio Code, "term" ranks Terminal over Alternative Remote, no match → empty, empty query → alphabetical, cap at 50)
- [x] 4.4 Add `search(query, requestId)` command returning `{ requestId, results }`; verify via devtools that `search("saf")` returns Safari first

## 5. Launch and icons (Rust)

- [x] 5.1 Add `apps/launch.rs` using `NSWorkspace.openApplicationAtURL` with activation; return an error if the path no longer exists; verify Calculator launches when closed, comes to front when running (single process), and a deleted path yields an error
- [x] 5.2 Add `launch(id)` command that hides the panel on success; verify the panel hides and the app is frontmost
- [x] 5.3 Add `app_icon(path)` returning a cached 64×64@2x PNG data URL from `NSWorkspace.iconForFile`; verify icons render in the result list

## 6. Launcher UI (TypeScript)

- [x] 6.1 Add `src/lib/ipc.ts` with typed wrappers for all commands and events; verify `pnpm lint` passes and no other file imports `@tauri-apps/api`
- [x] 6.2 Add `src/lib/navigation.ts` pure reducer (reset, up, down, clamp, no wrap); verify manually in the panel (covered by 7.3)
- [x] 6.3 Build `SearchField`, `ResultList`, `ResultRow` (name, icon with placeholder, selected state, `scrollIntoView` nearest, "No results" state); verify visually: results, selection highlight, "No results" state
- [x] 6.4 Wire `App.tsx`: search on every keystroke with stale-response dropping by `requestId`, re-query on `index-updated`, reset + focus on `panel-shown`; verify fast typing never shows results for an older query
- [x] 6.5 Add the window keydown handler: ↑/Ctrl+P, ↓/Ctrl+N, Enter (launch; no-op when empty; show inline error on failure), Esc (clear, then hide), Cmd+Q (hide); verify each key manually (covered by 7.3)
- [x] 6.6 Style the panel with system font, rounded translucent container and `prefers-color-scheme` light/dark; verify visually in both appearances

## 7. Quick open by number

- [x] 7.1 Track the topmost visible row in `ResultList` (on scroll) and add Cmd+1…9 to the keydown handler opening `firstVisible + n - 1` (no-op past the end); verify Cmd+3 opens the third visible app, and after scrolling Cmd+1 opens the new top row
- [x] 7.2 Show number hints (square badge on the right of the first nine visible rows) after Cmd is held 100 ms; hide on Cmd release, panel blur and panel show; verify a quick Cmd+A shows no hints and a hold does

## 8. Verification

- [x] 8.1 Run `openspec validate scaffold-launcher --strict`; verify it passes
- [x] 8.2 Run `pnpm check`; verify format, lint, TS, cargo fmt, clippy and cargo test all pass
- [ ] 8.3 Manual checklist against the specs in `pnpm tauri dev`: hotkey from another app shows panel with focus in the field; editor stays the active app and receives keys after hide; panel appears over a full-screen app; warm show feels instant (< 100 ms, check with a log timestamp); reopen shows empty query; Esc clears then hides; Enter launches; click outside hides; no Dock icon; second launch reuses the instance; Cmd+Q and Cmd+W hide instead of quitting; Cmd+C/V work in the field; Quit from the tray exits; Cmd+1…9 opens visible rows and hints appear after a 100 ms Cmd hold; app icons render; light and dark appearance look right
- [x] 8.4 Update `README.md` with how to run (`pnpm install`, `pnpm dev`) and the checks; verify the commands run as written

## Workflow follow-up

- Commit on `change/scaffold-launcher`, open one PR, merge after review.
- Run `/opsx:archive scaffold-launcher` to fold the specs into `openspec/specs/`, then `scripts/wt rm scaffold-launcher`.

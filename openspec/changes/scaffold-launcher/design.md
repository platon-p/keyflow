# Design

## Context

The repo has only agent tooling (OpenSpec, APM, worktree scripts) — no application code. The stack is
fixed by `.apm/instructions/stack.instructions.md`: Tauri 2, Rust core in `src-tauri/`, React + strict
TypeScript UI in `src/`, pnpm, macOS only. Requirements are in `specs/launcher-panel`, `specs/app-search`
and `specs/app-shell`; motivation and scope in `proposal.md`.

## Goals / Non-Goals

**Goals:**
- A layout and module boundaries that later changes (extensions, settings, more result sources) can grow
  into without restructuring.
- Rust owns all OS work and search; the UI is a thin view over typed IPC.
- Minimal tests: only ranking (`rank.rs`) gets unit tests — it is the one piece that silently degrades.
  Everything else is verified by running the app against the manual checklist. Logic stays in pure
  functions (`rank.rs`, `scan.rs`, `navigation.ts`) so tests are cheap to add later.

**Non-Goals:**
- A generic "result provider" plugin abstraction — there is exactly one source (apps). Introduce the
  abstraction when the second source arrives.
- Persisted state of any kind (no settings file, no usage history, no on-disk cache).
- Visual design polish beyond a clean, readable list; theming follows system light/dark via CSS.

## Decisions

### Project layout

```
src-tauri/
  src/main.rs          # calls keyflow_lib::run()
  src/lib.rs           # builder: plugins, setup, command registration
  src/panel.rs         # NSPanel conversion, show/hide/toggle, positioning
  src/tray.rs          # menu bar item + menu
  src/hotkey.rs        # global shortcut registration, error reporting to tray
  src/apps/mod.rs      # AppEntry, AppIndex (Arc<RwLock<Vec<AppEntry>>>)
  src/apps/scan.rs     # filesystem discovery (roots passed in → testable)
  src/apps/rank.rs     # fuzzy match + tie-breaking (pure)
  src/apps/launch.rs   # NSWorkspace open
  src/commands.rs      # #[tauri::command] fns — thin, delegate to modules
src/
  main.tsx, App.tsx
  lib/ipc.ts           # typed wrappers over invoke/listen (only place that imports @tauri-apps/api)
  lib/navigation.ts    # pure reducer: selection index, moves, clamping
  components/SearchField.tsx, ResultList.tsx, ResultRow.tsx
```

Scaffolded with `pnpm create tauri-app` (React + TS template), then trimmed to this shape.

### Window: one pre-created NSPanel, our own `panel.rs` (no plugin)

A single window `panel` is declared in `tauri.conf.json` (`visible: false`, `decorations: false`,
`transparent: true`, `resizable: false`, fixed 750×475, `skipTaskbar: true`). In `setup`, `panel.rs`
takes its `NSWindow` (`WebviewWindow::ns_window()`) and, with `objc2` / `objc2-app-kit`, on the main
thread:

- swaps the object's class at runtime (raw `objc2::ffi::object_setClass`) to `KeyflowPanel` — an
  `NSPanel` subclass declared with `define_class!` that returns `YES` from `canBecomeKeyWindow` (a
  borderless panel otherwise can never take keyboard input). NSPanel adds no ivars to NSWindow (both
  528 bytes); tao's `TaoWindow` is larger (536, its own ivars), and the object keeps that allocation, so
  tao's ivars stay valid. objc2's safe `set_class` asserts equal sizes, hence the raw call;
- sets style mask `Borderless | NonactivatingPanel`, level `NSPopUpMenuWindowLevel`, collection behavior
  `CanJoinAllSpaces | FullScreenAuxiliary | Transient`, `hidesOnDeactivate = NO`;
- hides the panel on Tauri's `WindowEvent::Focused(false)`. tao's window delegate stays in place and
  reports `windowDidResignKey` as that event, so no delegate or notification observer of our own is
  needed.

`show` = position + `orderFrontRegardless` + `makeKeyWindow` (never `NSApp.activate`, so the frontmost
app stays active); `hide` = `orderOut`. All AppKit calls go through `run_on_main_thread`. The `unsafe`
code is confined to `panel.rs` (~150–250 lines) behind a safe `show/hide/toggle/is_visible` API. The
webview is never destroyed, which is what makes warm show < 100 ms possible.

*Alternatives:* a plain Tauri window with `set_focus` activates keyflow, pulls the user out of their
app and does not appear over full-screen apps — it violates the launcher-panel spec. The community
plugin `tauri-nspanel` does the same class swap, but is a git-only dependency coupled to Tauri
internals and maintained by one person; the panel is core to the product's feel, so we own this code.
Its source is a useful reference for edge cases (check its license before copying anything verbatim).

Positioning: on each show, find the monitor containing the cursor (`cursor_position` +
`available_monitors`), center horizontally, put the top edge at 20% of that monitor's height.

Background: native vibrancy through `windowEffects` (`popover`, `state: active`, radius 12) in
`tauri.conf.json`. `state: active` matters: keyflow is never the active app, and the default
"follows window active state" renders the inactive (static, flat) material. CSS `backdrop-filter`
can't be used — inside the webview it only sees the page, not the desktop.

### Activation policy and Cmd+Q

`ActivationPolicy::Accessory` in `setup`, plus `LSUIElement = true` in `Info.plist` so the Dock icon
never flashes on launch. Tauri's default macOS app menu (which binds Cmd+Q to Quit) is replaced with a
menu that has only an Edit submenu (undo/redo/cut/copy/paste/select all) — without it, Cmd+C/V/X/A stop
working in the search field; the UI handles Cmd+Q in its keydown handler and calls `hide_panel`. Quitting goes only
through the tray menu (`app.exit(0)`).

### Hotkey: `tauri-plugin-global-shortcut`

Registered from Rust in `setup` (not from JS), so it exists before the webview loads. It uses Carbon
`RegisterEventHotKey`, which needs no Accessibility permission. If registration fails, the error is
stored and the tray menu shows a disabled "Hotkey ⌥Space unavailable" item. The default is Option+Space; the
`KEYFLOW_HOTKEY` env var (e.g. `ctrl+alt+space`) overrides it for dev builds, so keyflow can run next to
Raycast or another worktree's instance. A settings UI for rebinding is out of scope.

Limitation: Carbon hotkeys don't fail when *another app* (e.g. Raycast) registers the same combination —
both get it, and the other app's window steals focus, which hides our panel. So "hotkey unavailable" is
only shown when registration itself fails; detecting cross-app conflicts is left for the settings change.

### Single instance: `tauri-plugin-single-instance`

Its callback (fired in the running instance when a second one starts) calls `panel::show`.

### App discovery

`scan(roots: &[PathBuf]) -> Vec<AppEntry>` walks each root at depth 1 and 2 (`Foo.app`, `Vendor/Foo.app`)
and does not descend into `.app` bundles. Display name comes from `NSFileManager.displayNameAtPath`
(via `objc2-foundation`), which returns the localized name without `.app` — matching what Finder shows.
Entries are deduplicated by bundle path. `AppEntry { id, name, path }`, where `id` is the path.

Freshness: a full rescan runs in a background thread at startup and again every time the panel is
shown. A rescan of a few hundred bundles takes a few ms; the swap into the `RwLock` is atomic, and the
UI re-queries when it receives an `index-updated` event. This meets "no later than the next show"
without file watching.

*Alternatives:* FSEvents via `notify` — more moving parts for no user-visible gain at this size;
`NSMetadataQuery` (Spotlight index) — breaks when Spotlight indexing is off and is async/run-loop bound.
Either can replace `scan` later behind the same `AppIndex`.

### Icons

Command `app_icon(path) -> String` returns a PNG data URL (64×64 @2x) rendered through
`NSWorkspace.iconForFile`. Results are cached in memory (`HashMap<PathBuf, String>`) for the process
lifetime. The UI requests icons only for rendered rows and shows a placeholder until they arrive, so
icons never delay results.

### Search: `nucleo-matcher`, synchronous, in Rust

`search(query) -> Vec<AppResult>` is an async Tauri command, so it runs off the main thread. It scores
every entry with `nucleo_matcher::Matcher` (case-insensitive, smart normalization) — for ≤1,000 short
names this is well under 1 ms, so the threaded `nucleo` crate is unnecessary. Ordering:
score desc → name length asc → name asc (case-insensitive); empty query → alphabetical. Truncate to 50.
`rank.rs` takes `&[AppEntry]` and a query and is pure, so the spec's ranking scenarios become unit tests.

The UI does not debounce: every keystroke invokes `search`. A monotonically increasing request id is
sent with each call and stale responses are dropped, so out-of-order replies cannot overwrite newer
results.

### Launch

`launch(id)` checks that the path still exists (else returns an error the UI shows inline), then calls
`NSWorkspace.openApplicationAtURL:configuration:completionHandler:` with `activates = true` — that
launches a closed app or brings a running one forward without a second instance. On success the panel is
hidden from Rust before returning.

*Alternative:* spawning `/usr/bin/open -a` — simpler, but adds process spawn latency and loses
structured errors.

### IPC surface

Commands: `search(query, requestId)`, `launch(id)`, `app_icon(path)`, `hide_panel()`.
Events (Rust → UI): `panel-shown` (UI clears the query, focuses the input, re-queries),
`index-updated` (re-run the current query). All wrapped in `src/lib/ipc.ts` with TS types that mirror
the `serde` structs (written by hand; codegen such as `tauri-specta` is deferred until the surface grows).

### UI and keyboard handling

`App.tsx` owns `query`, `results`, `selected`, `error`. One `keydown` handler on the window maps keys
to actions: ↑/Ctrl+P, ↓/Ctrl+N, Enter, Esc, Cmd+Q. Selection logic lives in `lib/navigation.ts` as a
pure reducer (`reset`, `up`, `down`, clamp to `[0, len-1]`, no wrap) The selected row
calls `scrollIntoView({ block: "nearest" })`. Styling is plain CSS with system font and
`prefers-color-scheme`; a transparent window with a rounded, blurred-looking container.

UI stack: React 19 with React Compiler enabled in the Vite React plugin (no manual `memo`/`useCallback`),
CSS Modules + CSS custom properties for theming, `useState`/`useReducer` for state. The result list is a
hand-written component (`role="listbox"` / `option`, `aria-activedescendant`), not `cmdk`: cmdk filters
and ranks on its own, which duplicates nucleo, and is barely maintained. No virtualization yet — the list
is capped at 50 rows; add `@tanstack/react-virtual` when a source returns more.

*Alternatives:* Solid and Svelte 5 re-render faster, but the bottleneck (matching) is in Rust anyway, and
a Raycast-style extension API will want React components — keeping the host on React shares prop types
and the component model with a future extension SDK. Solid is also mid-transition to 2.0.

### Quick open by number

Numbers are relative to the viewport (Alfred-style), not to the list: `ResultList` computes the
topmost visible row from row `offsetTop` vs. `scrollTop` in its `onScroll` handler and reports it to
`App`, which maps Cmd+`Digit1`…`Digit9` (by `KeyboardEvent.code`, so it works in any keyboard layout)
to `firstVisible + n - 1`. Hints: a `Meta` keydown starts a 100 ms timer that sets `showHints`; `Meta`
keyup, window `blur` and `panel-shown` clear it. Rows with `index - firstVisible` in 0…8 render a
badge.

### Tooling and checks

- Prettier, ESLint (flat config, `typescript-eslint` strict + `react-hooks`), `tsc --noEmit`.
  No JS test runner yet; Vitest is added together with the first TS test.
- `package.json` scripts: `format`, `format:check`, `lint` (eslint + tsc), `check` (all JS checks
  plus `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` via `--manifest-path`).
- Dev server port defaults to 1420 and is overridable via `KEYFLOW_DEV_PORT`; `pnpm dev` passes the
  matching `devUrl` to `tauri dev --config`, so parallel worktrees can run side by side.
- `scripts/bootstrap` runs `pnpm install` (invoked automatically by `scripts/wt new`).

## Risks / Trade-offs

- [Runtime class swap of a tao-created window could conflict with tao's own `NSWindow` subclass
  overrides, or break on a Tauri upgrade] → keep all of it in `panel.rs`; verify the 7.3 window checklist
  after every Tauri bump; `tauri-nspanel` remains a fallback if the swap proves fragile.
- [`unsafe` Objective-C interop: wrong thread or wrong selector crashes at runtime] → every AppKit call
  via `run_on_main_thread`; only typed `objc2-app-kit` bindings, no raw `msg_send!` where a binding exists.
- [Option+Space is used by some apps/input sources] → the app stays usable from the tray and says the
  hotkey is unavailable; rebinding comes in the settings change.
- [`transparent: true` requires `macOSPrivateApi`, which rules out the Mac App Store] → acceptable;
  distribution is out of scope and direct distribution is the likely path.
- [Rescanning on every show does redundant work] → measured cost is milliseconds and it runs off the UI
  thread; switch to FSEvents if indexing grows (e.g. file search).
- [Window behaviors (focus, Spaces, full-screen) cannot be unit-tested] → covered by an explicit manual
  verification checklist in tasks, mapped to spec scenarios.
- [Unsigned dev builds] → macOS may prompt on first launch; irrelevant for `tauri dev`.

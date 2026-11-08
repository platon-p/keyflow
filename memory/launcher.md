# Launcher (panel, search, menu bar app)

Status: implemented — change/panel-ready

## Requirements

- Spotlight/Raycast-like launcher, keyboard-first, macOS.
- «Сделай закрытие по cmd w».
- Background must reflect what's behind the panel live («подложка будто бы запоминает фон при
  открытии»).
- «ввести в строку поиска текст, cmd+w, открыть снова» must not briefly show the old query or view.
  Agreed fix: prepare the next UI state while concealed and reveal only after rendering.

- «поиск `tel` выдаёт telegram — круто. сделай чтобы `еуд` (соответствующие буквы на клаве в другой
  раскладке) давал тот же результат»

## Behavior

- Menu bar app: no Dock icon, not in Cmd+Tab. Menu bar item: "Show keyflow ⌥Space", "Hotkey ⌥Space
  unavailable" (only if registration failed), "Quit keyflow". Single instance: launching again shows the
  running instance's panel. Starts hidden.
- Global hotkey ⌥Space (dev override `KEYFLOW_HOTKEY`, e.g. `ctrl+alt+space`) toggles a floating panel
  (750×475) on the screen under the cursor: centered horizontally, top edge at 20% of screen height.
  The panel never activates keyflow: the previous app stays active and gets keys again after hiding;
  it appears over full-screen apps and on every Space. Clicking outside hides it.
- Each show: empty query, search field focused, index rescanned in the background. The first visible
  frame must contain the prepared state; reopening after Clipboard History must not flash that view.
- Search: apps from `/Applications`, `/System/Applications` (+ one subfolder level, e.g. Utilities)
  and `~/Applications`, localized display names, icons. Fuzzy, case-insensitive; best match first,
  prefix/word-start above scattered, ties → shorter name → A–Z. Max 50 results. Empty query → A–Z.
  "No results" when nothing matches.
- Keys: ↑/↓ and Ctrl+P/Ctrl+N move (no wrap, selection reset to first on every query change, selected
  row scrolled into view); Enter opens the app (or focuses it if running) and hides the panel; Esc
  clears the query, then hides; Cmd+W and Cmd+Q hide (never quit). Click on a row opens it. Launch
  errors (app deleted) show inline.

- The query also matches as if typed in the other layout, both ways (Russian ЙЦУКЕН ↔ US QWERTY,
  same physical keys incl. `ё х ъ ж э б ю`): `еуд` finds Telegram, `nthv` finds a Russian title.
  The better of the two scores counts. Everywhere `rank` is used (main search, Search Quicklinks).

## Implementation

- `panel.rs` emits `panel-prepare` with an opening id and optional target view. React resets root
  state, replaces old search results and remounts a directly opened view for that session. After
  commit and two animation frames it acknowledges `panel_ready`; Rust reveals and focuses the panel.
  Hide cancels pending openings; stale acknowledgements are ignored. The initial subscription also
  reads any pending preparation so early hotkeys are not lost. Visible view navigation keeps its stack.

- Rust: `panel.rs`, `hotkey.rs`, `tray.rs`, `apps/{scan,rank,launch,icon,mod}.rs`, `commands.rs`.
  Index = `Arc<Vec<AppEntry>>` behind a `RwLock`, rescanned on a thread at startup and on every show;
  emits `index-updated` if the set changed. `search` is an async command (off the main thread);
  responses carry a `requestId` and the UI drops stale ones.
- Ranking: `nucleo-matcher` `Pattern::parse(.., CaseMatching::Ignore, Normalization::Smart)`.
- Launch: `NSWorkspace.openApplicationAtURL` with `activates = true`; path checked first.
- Icons: `NSWorkspace.iconForFile` → 128 px PNG data URL, cached per path in Rust and as promises in
  `ipc.ts`; rows request icons on mount.
- UI: `App.tsx` owns query/results/selection; keydown on the panel root; events `panel-prepare`,
  `index-updated`.

## Decisions

- Prepare in a fully transparent, mouse-ignoring panel without taking keyboard focus, then reveal it
  after the render acknowledgement. A scratch native WKWebView probe confirmed that an ordered-out
  window runs timers but no animation frames; ordering it in at alpha 0 allows both frames to run.
- No automated UI/OS-glue regression test: it would not assert the native first visible frame.
  The user's minimal manual repro (query → ⌘W → reopen) is the acceptance check.

- Rescan on every show instead of FSEvents/NSMetadataQuery: a few ms, no watcher complexity; meets
  "new/removed apps visible on next show".
- Data-URL icons over a custom protocol: simplest; fine at ≤ 50 rows.
- No virtualization: list capped at 50.
- Tray icon is the default app icon for now (not a template icon).

## Open

- Manual regression check for `change/panel-ready`: query → ⌘W → reopen; query → launch → reopen;
  Clipboard History → paste → reopen; direct Clipboard History shortcut; rapid open/close.

- **Known issue, won't fix (for now):** after the panel is dismissed (⌘W / Esc / hotkey), typing
  sometimes goes nowhere when the previous app was Raycast (it hides its panel when keyflow opens but
  stays the active app, with no window). Tried (branch `change/hide-focus`, dropped): resigning first
  responder on hide, re-activating `frontmostApplication`, activating the owner of the front on-screen
  window (`CGWindowListCopyWindowInfo`) incl. self-activate + `yieldActivationToApplication` (macOS 14
  cooperative activation) — the user still reproduced it. User: «у raycast такая же проблема. думаю
  не стоит тратить на это время».

- Manual check by the user still pending for: Enter launches, Esc/Cmd+W/Cmd+Q, tray menu, icons, light
  and dark appearance, full-screen app, panel over other Spaces.
- Typing with a non-Latin layout finds nothing for Latin app names (e.g. «сафари»); layout-aware search
  is a possible future feature.

# Launcher (panel, search, menu bar app)

Status: implemented — change/hide-focus (focus return fix; the rest merged)

## Requirements

- Spotlight/Raycast-like launcher, keyboard-first, macOS.
- «Сделай закрытие по cmd w».
- Background must reflect what's behind the panel live («подложка будто бы запоминает фон при
  открытии»).

## Behavior

- Menu bar app: no Dock icon, not in Cmd+Tab. Menu bar item: "Show keyflow ⌥Space", "Hotkey ⌥Space
  unavailable" (only if registration failed), "Quit keyflow". Single instance: launching again shows the
  running instance's panel. Starts hidden.
- Global hotkey ⌥Space (dev override `KEYFLOW_HOTKEY`, e.g. `ctrl+alt+space`) toggles a floating panel
  (750×475) on the screen under the cursor: centered horizontally, top edge at 20% of screen height.
  The panel never activates keyflow: the previous app stays active and gets keys again after hiding;
  it appears over full-screen apps and on every Space. Clicking outside hides it.
- Each show: empty query, search field focused, index rescanned in the background.
- Search: apps from `/Applications`, `/System/Applications` (+ one subfolder level, e.g. Utilities)
  and `~/Applications`, localized display names, icons. Fuzzy, case-insensitive; best match first,
  prefix/word-start above scattered, ties → shorter name → A–Z. Max 50 results. Empty query → A–Z.
  "No results" when nothing matches.
- Keys: ↑/↓ and Ctrl+P/Ctrl+N move (no wrap, selection reset to first on every query change, selected
  row scrolled into view); Enter opens the app (or focuses it if running) and hides the panel; Esc
  clears the query, then hides; Cmd+W and Cmd+Q hide (never quit). Click on a row opens it. Launch
  errors (app deleted) show inline.

## Implementation

- Rust: `panel.rs`, `hotkey.rs`, `tray.rs`, `apps/{scan,rank,launch,icon,mod}.rs`, `commands.rs`.
  Index = `Arc<Vec<AppEntry>>` behind a `RwLock`, rescanned on a thread at startup and on every show;
  emits `index-updated` if the set changed. `search` is an async command (off the main thread);
  responses carry a `requestId` and the UI drops stale ones.
- Ranking: `nucleo-matcher` `Pattern::parse(.., CaseMatching::Ignore, Normalization::Smart)`.
- Launch: `NSWorkspace.openApplicationAtURL` with `activates = true`; path checked first.
- Icons: `NSWorkspace.iconForFile` → 128 px PNG data URL, cached per path in Rust and as promises in
  `ipc.ts`; rows request icons on mount.
- UI: `App.tsx` owns query/results/selection; keydown on the panel root; events `panel-shown`,
  `index-updated`.

## Decisions

- **Returning focus on hide** — bug: «после cmd+w с непустым инпутом текст в другом окне не всегда
  вводится… воспроизводится когда прошлое приложение - raycast… raycast закрывается при открытии
  другого приложения. в том числе keyflow». Ordering the key non-activating panel out gives key
  status back to the _active_ app — Raycast, which hid its panel when keyflow opened and has no
  window, so typing went nowhere. Re-activating `frontmostApplication` didn't help (it is Raycast).
  Fix in `panel.rs`: `dismiss` (Esc / ⌘W / ⌘Q via `hide_panel`, hotkey toggle) activates the owner of
  the frontmost on-screen layer-0 window that isn't ours (`macos::front_window_owner`, via
  `CGWindowListCopyWindowInfo` — owner pid and layer need no Screen Recording permission). Every hide
  also makes the window resign first responder (restored on `show`). Plain `hide` (after launching,
  on focus loss, opening Settings) doesn't touch activation — it would race with the app being opened.

- Rescan on every show instead of FSEvents/NSMetadataQuery: a few ms, no watcher complexity; meets
  "new/removed apps visible on next show".
- Data-URL icons over a custom protocol: simplest; fine at ≤ 50 rows.
- No virtualization: list capped at 50.
- Tray icon is the default app icon for now (not a template icon).

## Open

- Manual: with Raycast (and another app) as the previous app, type in the panel, ⌘W / Esc / hotkey →
  typing goes to the previous app; opening an app from the panel still brings that app to the front;
  ⌘, still focuses Settings; reopening the panel, typing works.

- Manual check by the user still pending for: Enter launches, Esc/Cmd+W/Cmd+Q, tray menu, icons, light
  and dark appearance, full-screen app, panel over other Spaces.
- Typing with a non-Latin layout finds nothing for Latin app names (e.g. «сафари»); layout-aware search
  is a possible future feature.

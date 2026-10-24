# Design

## Context

From `scaffold-launcher`: `hotkey.rs` registers one shortcut at startup (Option+Space, or
`KEYFLOW_HOTKEY`) through `tauri-plugin-global-shortcut`; `tray.rs` builds its menu once;
`apps::rank` ranks `AppIndex` entries; the only window is the non-activating `panel` NSPanel; the app
runs with `ActivationPolicy::Accessory`. Nothing is persisted. Requirements: this change's `specs/`.

Parallel changes touch nearby code: `panel-window-drag` adds a `guides.html` Vite entry and
`usage-ranking` changes `rank()`'s signature. Expect small merge conflicts in `vite.config.ts`,
`lib.rs` and `commands::search`; whichever lands later adapts.

## Goals / Non-Goals

**Goals:**
- Changes apply instantly (no restart, no Save button) and persist.
- The settings window behaves like a normal Mac settings window while keyflow stays a menu bar app.

**Non-Goals:**
- A generic settings framework/schema; two typed fields are enough for now.

## Decisions

### Settings model and storage

`Settings { hotkey: String, hidden_apps: BTreeSet<String> }` (hotkey in the plugin's text format, e.g.
`"alt+Space"`; apps by bundle path), stored as `settings.json` (`{ "version": 1, ... }`) in
`app_config_dir()`. Managed state `Settings` behind a `RwLock`; every change writes the file atomically
(temp + rename). Missing/corrupt/unknown version → defaults, logged.

`KEYFLOW_HOTKEY` keeps working for dev: if set, it wins over the saved hotkey and General shows the
field disabled with a note "Overridden by KEYFLOW_HOTKEY".

### Hotkey changes at runtime

`hotkey.rs` gets `set(app, shortcut) -> Result<(), String>`: register the new shortcut first, and only
if that succeeds unregister the old one and update the current value (so a failure leaves the old one
working). The global-shortcut handler compares against the *current* shortcut stored in state instead
of a constant. Recording: the settings UI captures keys itself (webview `keydown`), so the current
global hotkey must not fire meanwhile — `hotkey::pause()` unregisters it on record start and
`resume()` re-registers on cancel/blur; a successful record calls `set`.

Validation of a recorded combo happens in the UI (needs ⌘/⌥/⌃, or F1–F20 alone) and again in Rust
(parse via the plugin's `Shortcut: FromStr`). Key names come from `KeyboardEvent.code` (layout
independent), mapped to the plugin's code names (`KeyK`, `Space`, `Digit1`, `F5`, …).

### Tray menu

`tray::refresh(app)` rebuilds the menu (`Show keyflow  <hotkey>`, optional "Hotkey unavailable",
`Settings…`, separator, `Quit`) and `set_menu`s it on the existing tray icon; called at startup and after
every hotkey change.

### Settings window

Declared in `tauri.conf.json` as `settings`: hidden at startup, titled, closable, not resizable,
~640×460, `title: "keyflow Settings"`, loads `settings.html` (second Vite entry via
`build.rolldownOptions.input`). Unlike the panel it *is* a normal activating window: opening it calls
`NSApp.activate` (through Tauri `show()` + `set_focus()`), which is expected for settings. Opening hides
the panel first. Closing (red button or Cmd+W) is intercepted (`CloseRequested` → `prevent_close` +
`hide`) so the webview stays alive and reopening is instant; when it hides we don't need to restore
the previous app — macOS activates the next app itself.

The app keeps `ActivationPolicy::Accessory`: no Dock icon even while settings are open (like Raycast).
Cmd+W/Cmd+, work through the window's own keydown handler; Edit menu items (copy/paste in the filter
field) already exist.

Opening from the panel: Cmd+, in `App.tsx` → `invoke("open_settings")`.

### Apps section

Command `settings_apps()` returns all indexed apps (name, path, `hidden`) — from `AppIndex`, *not*
filtered — sorted A–Z; `set_app_hidden(path, hidden)` updates settings. Icons reuse `app_icon`. The
filter is client-side (a few hundred rows, plain substring, case-insensitive). The list re-fetches on
`index-updated`. No virtualization (same as the panel list; revisit if it stutters).

### Search filtering

`commands::search` drops entries whose path is in `hidden_apps` before ranking, so the 50-result cap
applies to visible apps only. The index itself is unchanged.

### UI structure

`src/settings/main.tsx` + `Settings.tsx` (sidebar + section switch, Cmd+1/Cmd+2), `General.tsx`
(`ShortcutRecorder`), `Apps.tsx`. Shared: `src/lib/ipc.ts` gains typed wrappers for the new commands
(still the only module importing `@tauri-apps/api`); shortcut formatting (`⌃⌥⇧⌘` + key) in
`src/lib/shortcut.ts`, also used by the tray label logic's TS counterpart. Styling reuses the panel's
CSS variables (light/dark) but with an opaque window background.

### Tests

Per the minimal-tests policy: none required. The recorder's code→shortcut mapping is the only piece
that could silently break; it is small and checked manually.

## Risks / Trade-offs

- [`set_focus` on an accessory app might not bring the window in front on some macOS versions] →
  fall back to `NSApp.activateIgnoringOtherApps` via objc2 in a `macos`-style helper.
- [Pausing the global hotkey while recording: if the window loses focus mid-recording the hotkey could
  stay paused] → resume on window `blur` and on close.
- [Hidden-by-path breaks if an app moves] → it simply reappears; acceptable.
- [Merge conflicts with the parallel changes] → small and mechanical (see Context).

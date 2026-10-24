# Proposal

## Why

Two things users need to change are hard-coded: the global hotkey (Option+Space collides with Raycast,
ChatGPT and input-source switching) and which apps appear in results (helpers, uninstallers and
duplicate apps clutter the list). A settings window makes both adjustable without env vars or code.

Branched from `change/scaffold-launcher`; it modifies requirements that change introduces, so
`scaffold-launcher` must be archived first.

## What Changes

- A **Settings window**: a regular macOS window, separate from the launcher panel, opened from a new
  "Settings…" menu bar item and with Cmd+, in the panel. Only one instance; reopening brings it to the
  front. Two sections in a sidebar:
  - **General** (default section): the global hotkey with a shortcut recorder — click, press a new
    combination, it takes effect immediately; Esc cancels; "Reset to ⌥Space".
  - **Apps**: every installed app with its icon and a checkbox "show in results", plus a filter field.
    Unchecking hides the app from search results immediately.
- Settings persist in `settings.json` in the app config dir.
- The hotkey is no longer fixed: the configured combination (default Option+Space) is registered, and
  the menu bar item shows the current one.

### Out of scope

- Other settings (launch at login, theme, panel size, search folders).
- Hiding apps from the panel directly (e.g. a context action on a result).
- Multiple hotkeys or per-command hotkeys.
- Import/export or sync of settings.

## Capabilities

### New Capabilities

- `settings`: the settings window, its sections, the shortcut recorder and the app visibility list,
  and persistence of settings.

### Modified Capabilities

- `launcher-panel`: the toggle hotkey is the configured one (default Option+Space) instead of always
  Option+Space; Cmd+, in the panel opens settings.
- `app-search`: apps marked hidden in settings are excluded from results.
- `app-shell`: the menu bar menu gains "Settings…".

## Impact

- Rust: `settings.rs` (load/save `settings.json`, apply), `hotkey.rs` re-registers at runtime and can
  pause while recording, `tray.rs` rebuilds its menu with the current hotkey and a Settings item, search
  filters hidden apps, new commands for the settings window.
- UI: a second Vite entry `settings.html` with React views (sidebar, shortcut recorder, app list).
- Tauri config: a `settings` window (hidden, regular titled window) and its capability file.
- No new third-party dependencies.

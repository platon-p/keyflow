# Settings window

Status: planned (no code yet)

## Requirements

- «Сделай экран настройки. Это в отдельном окне.
  Главный экран: шорткат.
  Второй экран: там можно у каждого элемента поставить галочку, включать ли в выдачу.»

## Behavior (agreed plan)

- One Settings window, separate from the panel; opened from a "Settings…" menu bar item or Cmd+, in the
  panel (panel hides). Reopening brings the same window forward; Cmd+W / red button closes (hides).
  No Dock icon even while it's open.
- Sidebar: **General** (default) and **Apps**; Cmd+1 / Cmd+2 switch.
- General: current hotkey + recorder. Click → record; needs ⌘/⌥/⌃ (Shift alone not enough) or an
  F-key alone; applies immediately (menu bar label updates); Esc cancels; plain key → hint; system
  rejection → old hotkey kept + message; "Reset to ⌥Space". While recording the global hotkey is paused.
  If `KEYFLOW_HOTKEY` is set, the field is disabled with a note.
- Apps: all installed apps A–Z with icon, name, "show in results" checkbox and a filter field. Unchecked
  apps disappear from results (query and empty list) immediately; new apps visible by default.
- Persisted in `settings.json` (app config dir); corrupt/missing → defaults.

## Implementation (planned)

- `settings.rs` (store), `hotkey.rs` runtime `set` (register new first, then unregister old) +
  `pause/resume`, `tray::refresh`, commands `open_settings`, `set_hotkey`, `settings_apps`,
  `set_app_hidden`; `search` filters hidden apps before ranking (so the 50 cap counts visible apps).
- `settings` window in `tauri.conf.json` (normal activating window; close → hide), `settings.html`
  second Vite entry, `src/settings/{Settings,General,Apps}.tsx`, `src/lib/shortcut.ts`.

## Decisions

- Instant apply, no Save button.
- Hidden apps keyed by bundle path (a moved app reappears — acceptable).
- No tests (policy).

## Open

- Builds on `main`, which already has usage ranking (`search` passes usage into `rank`) and window
  drag (`guides.html` is already a second Vite entry — add `settings.html` next to it).

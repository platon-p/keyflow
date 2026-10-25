# Settings window

Status: merged

## Requirements

- «Сделай экран настройки. Это в отдельном окне.
  Главный экран: шорткат.
  Второй экран: там можно у каждого элемента поставить галочку, включать ли в выдачу.»

## Behavior (agreed plan)

> The Apps section was replaced by **Extensions** (plugins and their commands) — see plugins.md.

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

## Implementation

- Rust: `settings.rs` (store: `hotkey: Option<String>` in global-hotkey spec format, `hiddenApps`
  set of bundle paths; atomic write via tmp + rename), `settings_window.rs` (`open` hides the panel,
  shows + focuses the window, emits `settings-shown`; `close` hides and resumes the hotkey).
  `hotkey.rs` is now managed state `Hotkey` (current shortcut, registered, paused, overridden) with
  `set` (validate → register new → unregister old → save → `tray::refresh`), `pause`, `resume`.
  `tray.rs` builds the menu from that state and has `refresh` + a "Settings…" item.
- Commands: `open_settings`, `close_settings`, `hotkey_info`, `set_hotkey`, `pause_hotkey`,
  `resume_hotkey`, `settings_apps`, `set_app_hidden` (emits `index-updated`, so an open panel re-runs
  its query). `search` drops hidden apps before `rank`.
- Window `settings` in `tauri.conf.json` (titled, 1020×720 — «сделай окно настроек в 1.5 раза больше» —, min 840×540, hidden at start, no min/max buttons),
  capability `capabilities/settings.json`, Vite entry `settings.html`.
- UI: `src/settings/{Settings,General,Apps}.tsx`, `src/lib/shortcut.ts` (KeyboardEvent → spec, label and
  client-side validation), panel `Cmd+,` in `App.tsx`.
- Keyboard: Settings `⌘1`/`⌘2` sections, `⌘W` close. General: the recorder button is focused on open;
  `↵`/click starts recording. Apps: filter field focused; `↑↓`/`⌃N⌃P` select, `↵` (or click) toggles,
  `esc` clears the filter.

## Decisions

- Instant apply, no Save button.
- Hidden apps keyed by bundle path (a moved app reappears — acceptable).
- No tests (policy).
- Validation lives in both places: TS rejects plain keys without leaving recording mode (hint);
  Rust validates again and is authoritative. Saved hotkey is `None` when it equals ⌥Space.
- The plugin's global handler toggles the panel for any registered shortcut (only ours is ever
  registered) instead of comparing ids — avoids taking the `Hotkey` lock on the main thread, which
  would deadlock with `set` (plugin `register` blocks on the main thread). For the same reason hotkey
  commands are `async` and `settings_window::close` resumes the hotkey on a spawned thread.
- Recording listens on `window` (capture phase), not on the recorder button: in WebKit a clicked
  button doesn't take focus, so its key events never fired (found in manual testing — clicking the
  recorder did nothing). Cancelled on Esc and on window blur (resumes the hotkey).
- Regular titled window (not overlay title bar): no drag-region permission plumbing needed.
- Same native vibrancy as the panel («Экран настроек тоже с таким background должен быть»):
  `transparent`, `windowEffects: popover, state: active` (looks the same even when the window is
  inactive, like the panel). The system title bar stays opaque — `titleBarStyle: Transparent` was
  tried and dropped («у окна верхний бар (системный) почему то прозрачный»).
  `settings.css` tints with the panel's `--bg`; sidebar, fields and the sticky table header are
  translucent tints (header ~85% + backdrop blur so rows don't read through).
- `hotkey_info.unavailable` = not registered and not paused; shown as a red note in General and as
  the "Hotkey … unavailable" menu item, which disappears after a successful change.

## Open

Manual checks (not done — run `pnpm dev` **without** `KEYFLOW_HOTKEY` to test the recorder; with it
the field is disabled):

- Menu bar "Settings…" and `Cmd+,` in the panel open the window; panel hides; no Dock icon; reopening
  brings the same window forward; `⌘W` / red button hide it.
- Recorder: ⌃⌥Space applies immediately and the menu bar label updates; old combo stops working;
  plain `A` shows the hint and keeps recording; Esc cancels; "Reset to ⌥Space" works; the new hotkey
  survives a restart.
- `KEYFLOW_HOTKEY=ctrl+alt+space pnpm dev` → field disabled with the note.
- Apps: unchecking an app removes it from results (query and empty list), survives restart; filter,
  ↑↓ and ↵ work.
- After closing Settings, focus returns to the previous app (not verified; an accessory app hiding its
  last window may leave nothing focused — if so, call `NSApp.hide` after hiding).

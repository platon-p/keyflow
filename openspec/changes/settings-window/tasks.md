# Tasks

## 1. Settings store

- [ ] 1.1 Add `settings.rs`: `Settings { hotkey, hidden_apps }`, load at startup from `settings.json` in the app config dir (missing/corrupt → defaults + log), atomic save on change, managed state; verify a fresh start creates no errors and editing settings writes the file

## 2. Runtime hotkey

- [ ] 2.1 Refactor `hotkey.rs` to a current-shortcut state with `set` (register new first, then unregister old), `pause`/`resume`; startup uses `KEYFLOW_HOTKEY` > saved > Option+Space; handler compares with the current shortcut; verify changing the hotkey via the command makes the new combo toggle the panel and the old one stop
- [ ] 2.2 Add `tray::refresh` rebuilding the menu with the current hotkey label, "Hotkey unavailable" when needed, and a "Settings…" item; call it at startup and after hotkey changes; verify the menu shows the new hotkey and "Settings…"

## 3. Settings window shell

- [ ] 3.1 Declare the hidden `settings` window and a second Vite entry `settings.html` with its capability file; add `open_settings` (hide panel, show + focus, General) and close-to-hide; verify "Settings…" in the tray and Cmd+, in the panel open the same single window, and Cmd+W/red button hide it
- [ ] 3.2 Build the sidebar layout with General/Apps and Cmd+1/Cmd+2 switching, light/dark styling; verify switching by click and shortcut

## 4. General: shortcut recorder

- [ ] 4.1 Add `src/lib/shortcut.ts` (code → plugin key name, formatting with ⌃⌥⇧⌘) and the `ShortcutRecorder`: click → pause hotkey and record; valid combo → `set_hotkey`; plain key → hint; Esc/blur → cancel + resume; registration error → message, old hotkey kept; "Reset to ⌥Space"; disabled with a note when `KEYFLOW_HOTKEY` is set; verify recording ⌃Space works from another app, Esc cancels, "K" alone is rejected, reset restores ⌥Space

## 5. Apps visibility

- [ ] 5.1 Add `settings_apps` and `set_app_hidden` commands; filter hidden apps in `commands::search` before ranking; verify hiding "Chess" removes it from panel results (query and empty list) and unhiding brings it back
- [ ] 5.2 Build the Apps section: A–Z list with icon, name, checkbox, client-side filter field, refresh on `index-updated`; verify toggling updates results immediately and the filter narrows the list

## 6. Verification

- [ ] 6.1 Run `openspec validate settings-window --strict`; verify it passes (INFO lines about missing target specs are expected until `scaffold-launcher` is archived)
- [ ] 6.2 Run `pnpm check`; verify format, lint, TS, cargo fmt, clippy and cargo test all pass
- [ ] 6.3 Manual pass over the spec scenarios in `pnpm dev` (open from tray and Cmd+,, single instance, Cmd+W, section switching, record/cancel/reject/reset hotkey, hide/show apps, persistence across restart) plus regression: panel still never activates keyflow

## Workflow follow-up

- Archive `scaffold-launcher` first. `panel-window-drag` also MODIFIES "Global hotkey toggles the panel": whichever of the two archives second must merge both edits into that requirement before archiving.
- Resolve small conflicts with `usage-ranking` (`commands::search`, `rank`) and `panel-window-drag` (`vite.config.ts`, `lib.rs`) when merging.

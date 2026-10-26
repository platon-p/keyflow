# Keyboard layout on open

Status: merged

## Requirements

- «Сделай в настройках автопереключение раскладки `-`/`en`/`ru` при открытии root search»
- When the panel hides: «Возвращать прежнюю» — restore the layout that was active before.

## Behavior

- General → "Keyboard layout on open": `—` (default, off) / `EN` / `RU`; instant apply, saved in
  `settings.json` (`layoutOnOpen`).
- Applies only when root search opens: launcher hotkey, menu bar "Show", a second launch. Opening the
  panel straight into a view (Clipboard History / Quicklinks command shortcuts) leaves the layout
  alone.
- On open: remember the current input source, select the first enabled keyboard input source whose
  primary language is `en` / `ru` (ABC or U.S. — whichever the user has). None enabled → nothing.
- On hide: switch back to the remembered source, unless the user changed the layout while the panel
  was open.

## Implementation

- `src-tauri/src/input_source.rs`: unsafe Carbon TIS boundary (`TISCreateInputSourceList`,
  `TISCopyCurrentKeyboardInputSource`, `TISSelectInputSource`); `switch_to(language)` / `restore()`,
  main thread only; remembers (previous id, selected id).
- `settings.rs`: `layout_on_open: Option<Layout>` (`"en"`/`"ru"`).
- `panel.rs`: `show_root` (switches) for hotkey toggle, tray Show and single-instance; `show` (views)
  doesn't; `hide` restores.
- Commands `layout_on_open` / `set_layout_on_open`, wrappers in `ipc.ts`; a `<select>` in
  `General.tsx`.

## Decisions

- Sources are matched by primary language among the _enabled_ ones, not
  `TISCopyInputSourceForLanguage`, so the user's own layout (ABC vs U.S.) is picked.
- The select has `appearance: none` and an SVG chevron: WebKit's native `<select>` look (gradient,
  shadow) didn't match the buttons («combobox с какими-то странными тенями»).
- Restore compares source ids: if the current source isn't the one we selected, the user switched
  manually — keep theirs.

## Open

Manual checks:

- EN: from a Russian layout, hotkey → panel types English; Esc → Russian is back.
- Switch layout manually inside the panel, hide → the manual choice stays.
- Clipboard History shortcut → layout unchanged.
- `—` → no switching. Setting survives a restart.

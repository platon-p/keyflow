# Plugins

Status: merged

## Requirements

- «Keyflow это платформа для плагинов. Плагины содержат команды. Тогда можно текущее состояние
  представить как плагин Apps с командами равными приложению.»
- «Сделай еще один плагин - элементы системных настроек. например, displays/wallpaper/wifi открывают
  соответствующие разделы настроек.»
- Clarified with the user:
  - Settings window: one **Extensions** section (Raycast-like) — every plugin with its own checkbox,
    its commands below it with their own checkboxes; the filter searches all commands.
  - Empty query: **everything mixed** — frecent commands first, then all commands of all plugins A–Z.
  - System Settings pane names: **English only** (no Russian aliases, no extra keywords).

## Behavior

- Search results are commands from all enabled plugins, ranked together (fuzzy on the title, usage
  boost as before). Each row shows the command's icon, title and, on the right, its kind
  ("Application" / "System Settings").
- Enter / click / Cmd+1…9 runs the command and hides the panel; usage is counted per command.
- **Apps** plugin: one command per installed app (same discovery as before), runs = open the app.
  Only app rows can be dragged out as files.
- **System Settings** plugin: one command per System Settings pane (Wi-Fi, Bluetooth, Network,
  Displays, Wallpaper, Sound, Keyboard, …); runs = open System Settings on that pane. Panes whose
  extension is not installed on this Mac are left out. Icons are the ones the System Settings sidebar
  shows (user request: «у них всех одинаковые иконки… можно ли достать иконку которая отображается в
  разделе настроек?»).
- Settings → Extensions (replaces Apps, `⌘2`) is a tree table — «сделай настройки extensions в виде
  таблички. колонки: name, type (plugin/command), enabled… команды всё также остаются дочерними
  элементами плагина. и ноду плагина можно fold». Columns Name / Type (Plugin, Command) / Enabled.
  Command rows are children of their plugin row (indented, with icon); plugin rows have a chevron and
  start unfolded («дерево по умолчанию раскрыто»).
- Disabling a plugin removes all its commands from results; re-enabling restores every command's own
  state from before («после его включения стейт его команд должен быть как до выключения») — the
  plugin flag and per-command flags are stored separately; command checkboxes stay as they were
  (dimmed) while the plugin is off.
- Keyboard — focus is either on the table (default when the section opens) or in the filter field:
  - Table: ↑↓ select; ← on a command → its plugin, ← on an unfolded plugin → fold (not while
    filtering — matches always show); → on a folded plugin → unfold, on an unfolded one → first
    command; **Space** («Пробел делает toggle enabled») or ↵ toggles Enabled; typing a character jumps
    into the filter; Esc clears the filter.
  - **⌘L** focuses the filter field and selects its text; while Cmd is held a `⌘L` hint shows at the
    right edge of the field («cmd + l - фокус на строке поиска (и на cmd показывается подсказка с
    шорткатом, справа, в строке поиска)»).
  - Filter field: ↑/↓ move focus to the table, keeping the selected row (the first one after the
    filter changes) — «на вверх/вниз при фокусе в поиске переводи фокус на элементы… возврат… на cmd
    l»; ↵ toggles (Space types a space); Esc clears the text, a second Esc returns to the table.
  - Mouse: click selects (and focuses the table), chevron or double-click folds, checkbox toggles
    (the chevron/checkbox never take focus, so Space can't double-toggle).
- Previously hidden apps and usage history carry over.
- Later additions: **Clipboard** plugin (clipboard-history.md) — its command opens a panel _view_
  (`Plugin::opens_view`); per-command global shortcuts (command-shortcuts.md); plugin actions (actions.md).

## Implementation

- `src-tauri/src/plugins/`: `mod.rs` (`Command`, `Plugin` trait, `Plugins` registry: list, run by
  id, existence check), `rank.rs` and `usage.rs` moved from `apps/` and keyed by command id,
  `apps.rs` (wraps `AppIndex`), `system_settings.rs` (curated pane table → `x-apple.systempreferences:`
  URLs).
- Command id = `<plugin>:<key>` (`apps:/Applications/Safari.app`, `system-settings:displays`).
- `settings.json` v2: `hiddenCommands`, `disabledPlugins`; v1 `hiddenApps` migrated. `usage.json`
  keys starting with `/` migrated to `apps:` ids on load.
- Commands: `search` → commands, `run_command` (replaces `launch`), `extensions`,
  `set_plugin_enabled`, `set_command_hidden` (replace `settings_apps` / `set_app_hidden`).
- UI: `src/settings/Extensions.tsx` + `Extensions.module.css` (`<table role="treegrid">`, sticky
  header, fold state in component state — not persisted).
- UI: `ResultRow` renders a command (title, muted subtitle on the right; drag-out only when `file`
  is set); `src/settings/Extensions.tsx` replaces `Apps.tsx`.
- Search builds the merged command list per query (all plugins, sorted by title) and filters disabled
  plugins / hidden commands before `rank`, so the 50 cap counts visible commands.
- System Settings panes are opened with `NSWorkspace openURL` (`macos::open_url`); the table lives in
  `plugins/system_settings.rs` (43 panes; presence checked against
  `/System/Library/ExtensionKit/Extensions/<bundle>` at startup).

## Decisions

- Built-in plugins are Rust modules implementing one trait; the registry is the seam for external
  (e.g. TS) plugins later — not designed yet.
- Pane list is curated (title + extension bundle id), not discovered: the extensions' own display
  names are unreliable (`WiFiSettings`, empty, internal names).
- Pane icons: `NSWorkspace iconForFile` on the extension bundle (`….appex`) returns the sidebar icon
  (IconServices renders `ISGraphicIconConfiguration`). Battery's extension has none, so its icon is
  the `com.apple.graphic-icon.battery` type's (`iconForFileType`, deprecated but avoids the UTType
  bindings). Icon keys are a path or `type:<uti>` (`IconCache`).
- Folding Apps (~300 rows) felt slow: rows now get only stable props (state objects + setters) so the
  compiler's cached output lets unchanged rows bail out, and `useIcon` (`src/lib/useIcon.ts`) renders
  already loaded icons on mount instead of one extra state update per row (also used by the panel).
  No virtualization yet — revisit if still slow in a release build.
- Plugin rows in Settings have no icon yet (plugins don't declare one).
- Usage migration has a unit test (it silently loses history if broken); the rest is OS glue.

## Open

Manual checks (not done):

- Typing `displays`, `wallpaper`, `wifi` shows the pane with "System Settings" on the right; ↵ opens
  System Settings on that pane (verify a few bundle ids, esp. Wi-Fi, Battery, Siri, Touch ID).
- Empty query lists apps and panes mixed A–Z after frecent ones; running a pane counts as usage.
- Settings → Extensions: unchecking "System Settings" removes all panes from results; unchecking one
  command hides it; state survives restart; previously hidden apps are still hidden; usage history kept.
- App rows still drag out; pane rows don't.

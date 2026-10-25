# Command actions (⌘K)

Status: implemented — change/action-number (number hints); rest merged

## Requirements

- «по cmd+k открывается внизу tooltip с действиями для команды. по действиям можно навигироваться
  вверх/вниз. справа у элементов показываются шорткаты. также в тултипе есть ввод (поиск по
  действиям)»
- «дефолтное действие: Open command; Enter (значок). для приложений: надпись оверрайдится на
  `Open application`»
- «ctrl+x - disable»

- «добавь в тултипы вариант вызова по номеру … как в root search есть подсказка на cmd с номером,
  так же в тултипе. это не как альтернативный шорткат»

## Behavior

- ⌘K in the panel opens an actions popup for the selected result, anchored at the bottom right above
  the footer; ⌘K again, Esc or a click outside closes it and focus returns to the search field.
- The popup lists the command's actions with their shortcut on the right, and has a filter field
  ("Search actions…") that has focus while it's open. ↑↓ (⌃N/⌃P) select, ↵ runs the selected action,
  typing filters by title.
- Actions (every command): **Open command** (↵) — for apps the title is **Open application** — and
  **Disable** (⌃X), which hides the command from results (same as unchecking it in Settings →
  Extensions).
- Apps also have **Hide application** (⌘H), second in the list — «добавь для приложений действие
  hide в тултип, шорткат cmd+h»: hides every running instance of the app and closes the panel; error
  "The app isn't running" otherwise.
- Every command also has **Configure command** (⇧⌘,), last, below a divider — «добавь действие
  `Configure command` на `shift cmd ,`, оно будет после остальных действий и за divider»: opens
  Settings → Extensions with the command selected (filter cleared, its plugin unfolded, table focused).
- The popup opens scrolled to the top: the first actions are always visible, the last ones may need
  scrolling.
- Action shortcuts also work without the popup, on the selected result (↵ already opens; ⌃X disables).
- Footer shows `⌘K Actions`.
- Hover highlights an action (and a result row in the panel) with a lighter tint but doesn't move
  the selection («на hover элемент должен подсвечиваться (но не выделяться)»).

- Number hints, as in the result list: holding Cmd ≥ 100 ms shows badges 1…9 on the first nine
  (filtered) actions, over their shortcuts, which dim; ⌘1…9 runs that action. Same pop-in animation;
  release Cmd / blur hides them. Applies to every ⌘K popup (panel, Clipboard History).

## Implementation

- Rust: `plugins::Action { id, title, shortcut }`; `Plugin::open_title()` (default "Open command",
  Apps "Open application") and `Plugin::actions()` (default: open + disable); `Command.actions`
  filled by the registry. `run_action(id, action)` command: `disable` → hide command (+
  `index-updated`). `open` keeps going through `run_command` (usage + run log).
- UI: `src/components/ActionPanel.tsx` (+ `.module.css`, `--popover-bg` in `styles.css`: a nearly
  opaque blurred backing, since it floats over the results). Shortcut specs in global-hotkey format
  (`Enter`, `control+KeyX`) formatted/matched in `src/lib/shortcut.ts` (`formatShortcut`,
  `matchesShortcut`, physical keys). `App.tsx` keeps `{command, index}` of the open popup, so a
  results refresh while it's open can't retarget the action.
- The popup stops propagation of every key, so the panel's own shortcuts (⌘1…9, Cmd-hold hints)
  don't fire while it's open; opening it cancels the hint timer. Exception: window-level ⌘W / ⌘Q
  (hide the panel) and ⌘, (Settings) pass through («cmd+w в том меню тоже должен работать»); the
  popup is reset on the next panel show.

## Decisions

- `Action.group`: the registry appends `CONFIGURE_ACTION` (group 1) to every command's actions;
  `ActionPanel` draws a divider where the group changes. `run_action("configure")` opens Settings and
  emits `configure-command` (id) to it; `Settings.tsx` switches to Extensions and passes a `reveal`
  request (adjusted during render, cleared when switching sections by hand).
- Plugin-specific actions: `Plugin::actions()` (default `default_actions(open_title)`) +
  `Plugin::run_action(key, action)`; `run_action` handles `disable` itself (panel stays open and
  refreshes) and delegates the rest to the plugin, then hides the panel. Apps: `apps::hide` matches
  running apps by canonical bundle path.

- Actions come from Rust per command so plugins can add their own later.

## Open

Manual checks (not done):

- ⌘K on a result opens the popup above the footer with "Open application" (apps) / "Open command"
  (System Settings) + ↵, and "Disable" + ⌃X; ↑↓ move, ↵ runs, typing filters, Esc / ⌘K / click
  outside closes and the search field has focus again.
- ⌃X with and without the popup hides the command; it's unchecked in Settings → Extensions.
- Opening via the popup counts in usage and `history.jsonl`.

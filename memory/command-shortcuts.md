# Command shortcuts

Status: implemented — change/shortcut-label

## Requirements

- «В настройках команд добавь колонку shortcut (ввод / удалить). шорткат работает даже когда с
  закрытым окном»

- «в главном поиске рядом с подсказкой номера добавь левее подсказку шортката если существует»
- «показывать шорткат команды не у номера и по cmd, а сразу после имени» — supersedes the previous
  placement: always visible immediately after the command title.

## Behavior

- Settings → Extensions gets a **Shortcut** column. Command rows show their shortcut (e.g. `⌃⌥T`) with
  a × to remove it, or a "Record" button; plugin rows have none.
- Recording works like the launcher hotkey recorder (General): click (or ⌘R on the selected row) →
  "Type a shortcut…"; needs ⌘/⌥/⌃ or an F-key alone; Esc / window blur cancels; plain key → hint.
  While recording all global shortcuts are paused, so pressing an already bound combo reaches the
  recorder. ⌘⌫ (or ×) removes the selected command's shortcut.
- A combo already used by the launcher hotkey or another command is rejected with a message naming
  the owner; one the system refuses is rejected too (the old shortcut stays).
- The shortcut is global: it runs the command from anywhere, panel open or closed (an open panel
  hides). It works even if the command is unchecked in Extensions — the binding is explicit.
- Runs via shortcut count in usage and are logged to `history.jsonl` with `"via": "shortcut"`
  (no query/position).
- Saved in `settings.json` (`commandShortcuts`: command id → spec).
- **Apps toggle:** an app's shortcut pressed while that app is frontmost hides it (like ⌘H) instead
  — «для приложений нажатие при активном окне этого приложения, действие hide (cmd+h)». A hide isn't
  counted in usage or the run log.
- The recorder hint / error is a fixed one-line status above the table (always rendered), so it
  doesn't shift the table — «надпись … то существует то нет, от этого двигается всё что под ней».

- Panel: a row with a global shortcut always shows its label (e.g. `⌃⌥T`) in a badge immediately
  after the command title. Long titles truncate while the shortcut stays visible. Cmd still shows
  only the number hint over the icon (see quick-open.md).

## Implementation

- `ResultRow` renders the shortcut in a title/shortcut flex group, outside the conditional number
  overlay. The badge shares the number hint's appearance without its animation; only the title
  shrinks when space is limited.

- `hotkey.rs` manages all global shortcuts: launcher + per-command. One `sync` re-registers
  everything (unregister all → register launcher and command shortcuts unless paused) and rebuilds a
  shortcut-id → target map that the plugin handler reads (separate `RwLock`, never held while
  registering — the plugin blocks on the main thread).
- `plugins::run` (shared by `run_command` and the handler): run + usage + history.
  `Plugin::run_from_shortcut` (default = `run`) returns whether it counts as a run; Apps overrides it
  with `apps::hide_if_frontmost` (compares canonical bundle paths — Safari runs from a cryptex) →
  `NSRunningApplication.hide()`. Its return value is ignored: it reported `false` while the app did
  hide, and the fallback launch brought the app straight back («срабатывают оба действия»).
- Commands: `set_command_shortcut(id, spec | null)`; `extensions` returns each command's shortcut
  label. UI: `src/settings/useShortcutRecorder.ts` (hook: pause/resume, window-level key capture,
  validation hint) shared by General and Extensions; the Shortcut cell shows the label (click →
  re-record) + ×, or a dashed "Record" button — always visible, highlighted on hover («shortcut /
  record должны показываться всегда а не только на hover; но элемент должен реагировать на hover»).
- `history.jsonl` lines from shortcuts: `{"ts", "id", "via": "shortcut"}` (`query`/`position`
  omitted) — `plugins::Origin`.

- `Command.shortcut` (label) is filled by `search` from `Hotkey::command_labels`; the panel
  re-searches on show, so a shortcut set in Settings appears the next time the panel opens.

## Decisions

- Re-register everything on every change (`sync`) instead of incremental register/unregister: a
  handful of shortcuts, and it makes pause/resume, conflicts and rollback trivially consistent.
- The handler no longer toggles the panel for any shortcut; it looks the shortcut up in the target
  map (a lock separate from the state lock, so no deadlock with registering).
- Keyboard: ⌘R record / ⌘⌫ remove on the selected command row (Enter/Space already toggle Enabled,
  plain letters jump into the filter).
- Shortcut runs ignore Enabled (explicit binding) — decided without asking; easy to flip.

## Open

Manual checks (not done):

- Shortcut visible immediately after the title without Cmd; long title truncates without hiding
  the shortcut; holding Cmd adds only the number overlay and Cmd+number still opens the command.

- Record ⌃⌥T for an app in Extensions → it opens from anywhere with the panel closed; the label
  shows in the table and survives restart; × / ⌘⌫ removes it and the combo stops working.
- Recording the launcher hotkey or another command's combo → error naming the owner; a plain key →
  hint, recording continues; Esc / switching apps cancels and all shortcuts work again.
- Changing the launcher hotkey in General still works (now via the shared recorder) and refuses a
  combo used by a command.
- App shortcut pressed while the app is in front → it hides; pressed again → it comes back.
- An app opened by shortcut comes to the front (macOS cooperative activation from a background app).

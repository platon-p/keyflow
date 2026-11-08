# Quick open by number

Status: implemented — change/shortcut-label

## Requirements

- «Сделай взаимодействие с элементом списка по cmd+<1..9>.»
- «По cmd через задержку 100ms справа у элементов появляются их номера (в квадратике).»
- «Добавь анимацию на возникновение этих чиселок.»
- «сделай чтобы номерок на cmd затемнял только иконку а не всю строку».

## Behavior

- Cmd+1…9 opens the 1st…9th **visible** row, counted from the topmost visible row (Alfred-style:
  after scrolling, Cmd+1 is the new top row). No row for that number → nothing happens.
- Holding Cmd ≥ 100 ms shows a small square badge with the number on the right of each of the first
  nine visible rows. Release Cmd, panel blur or panel show hides them. A quick Cmd+A shows nothing.
- Badges pop in (100 ms, slight overshoot, scale + 4 px slide) staggered 10 ms per row from the top;
  no animation with "Reduce motion".
- Number badges sit at the **left edge**, over the row's icon (the number centered on it);
  only the icon dims (opacity 0.18, same stagger). Global shortcuts are always visible after the
  title (see command-shortcuts.md). Earlier: «сделай подсказку number (и shortcut) с левой стороны. левее number, дальше шорткат»,
  clarified: over the icon, not pushing the row. (Before: over the subtitle on the right — «Пусть
  анимация номеров будет поверх подписи … с небольшим затемнением второго».) Slide-in from the left.

## Implementation

- `ResultList` computes the topmost visible row in `onScroll` (a row counts once half of it is in
  view) and reports it to `App`; `App` maps `Digit1…Digit9` (by `KeyboardEvent.code`) to
  `firstVisible + n − 1`. Meta keydown starts a 100 ms timer → `showHints`; Meta keyup / blur /
  `panel-shown` clear it. `ResultRow` renders `<kbd>` with `--hint-index` for the stagger.

## Decisions

- Numbers relative to the viewport, not the list (the list holds up to 50 rows, ~8 visible).
- Physical key codes so Cmd+digit works in any layout.

## Open

- Not tried by hand yet (Cmd+3, hold-Cmd hints, animation feel).
- Hold Cmd: only the icon dims; the title, global shortcut and subtitle retain their usual opacity.

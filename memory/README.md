# Project memory

The source of truth for **what keyflow must do and why it is built the way it is**. One file per
feature (a group of related user requirements). Read the relevant file before changing a feature;
update it in the same commit as the code.

## Index

| File                                         | Feature                                                                       | Status                                 |
| -------------------------------------------- | ----------------------------------------------------------------------------- | -------------------------------------- |
| [architecture.md](architecture.md)           | Stack, module map, cross-cutting technical decisions, gotchas                 | current                                |
| [raycast-import.md](raycast-import.md)       | Import Raycast quicklinks and notes                                           | merged                                 |
| [build-label.md](build-label.md)             | Optional development build label and test handoff                             | merged                                 |
| [running-indicator.md](running-indicator.md) | Running app indicator in search results                                       | merged |
| [launcher.md](launcher.md)                   | Menu bar app, hotkey panel, app search & launch, keyboard navigation          | merged                                 |
| [quick-open.md](quick-open.md)               | Cmd+1…9 quick open, number hints with animation                               | merged                                 |
| [window-drag.md](window-drag.md)             | Movable panel, guides, snapping + haptics, remembered position, drag apps out | merged                                 |
| [usage-ranking.md](usage-ranking.md)         | Frequently used apps ranked higher (frecency), run log                        | merged                                 |
| [query-history.md](query-history.md)         | Recall previous root search queries                                           | merged                                 |
| [settings.md](settings.md)                   | Settings window: General (hotkey recorder), Extensions table, look            | merged                                 |
| [clipboard-history.md](clipboard-history.md) | Clipboard History plugin: text/images/files, paste, pin, drag, favicons       | merged                                 |
| [command-shortcuts.md](command-shortcuts.md) | Global per-command shortcuts, Shortcut column in Extensions, panel hint       | merged                                 |
| [actions.md](actions.md)                     | ⌘K actions popup: open / hide / disable / configure, shortcuts, filter        | merged                                 |
| [plugins.md](plugins.md)                     | Plugin platform: commands, views; Apps / System Settings plugins; Extensions  | merged                                 |
| [qr-code.md](qr-code.md)                     | QR Code plugin: scan a screen area, copy the content; toasts                  | merged                                 |
| [quicklinks.md](quicklinks.md)               | Quicklinks plugin: named links as commands, create/edit form in the panel     | merged                                 |
| [calculator.md](calculator.md)               | Calculator: math, units, currencies as the first result                       | merged                                 |
| [window-management.md](window-management.md) | Window Management: center, maximize, almost maximize, next/previous display   | merged                                 |
| [image-search.md](image-search.md)           | Image Search plugin: clipboard image → Yandex Images in the browser           | merged                                 |
| [layout-on-open.md](layout-on-open.md)       | Switch keyboard layout (EN/RU) when root search opens, restore on hide        | planned                                |
| [emojis.md](emojis.md)                       | Emojis plugin: emoji grid view, ↵ paste, ⌘↵ copy, recently used               | merged                                 |
| [notes.md](notes.md)                         | Notes plugin: floating WYSIWYG markdown note window, Create / Manage Notes    | merged                                 |

Status values: `planned` (agreed, no code), `implemented — <branch>` (code done, manual check may be
pending, not merged into `main`), `merged` (in `main`).

## How to write a memory file

```markdown
# <Feature>

Status: planned | implemented — <branch> | merged

## Requirements

What the user asked for, in their words (quote), plus clarifications they gave.

## Behavior

The agreed, observable behavior — precise enough to verify by hand.

## Implementation

Where it lives (files/modules) and how it works, briefly.

## Decisions

Choices made and why (alternatives rejected). Include deviations discovered while implementing.

## Open

Manual checks not done yet, known limitations, ideas explicitly deferred.
```

Keep files short and factual. Don't restate code; record what the code can't tell you (intent, rejected
options, constraints, what the user said).

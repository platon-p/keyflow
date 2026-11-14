# Query history

Status: merged

## Requirements

- «запросы попадают туда после закрытия окна, например после запуска команды или cmd+w».
- Include a query used to open a view without closing the panel, e.g. `clipb` for Clipboard History.
- Include a calculation such as `2+2` when the panel is closed.
- Start navigating history with ↑ or ⌘P when the root search is empty.

## Behavior

- Remember nonempty root queries when the panel hides or a command opens a view. Consecutive identical entries are stored once.
- ↑ or ⌘P on an empty root search recalls the newest query; repeated presses move to older queries. ↓ or ⌘N moves toward newer queries and back to the empty search. Editing a recalled query exits history navigation.
- When a later result is selected in an empty search, ↑ moves to the preceding result; history starts at the first result.
- Closing the panel while viewing an unchanged history entry does not add it again or change its order. Editing the entry makes it a new query.
- History survives app restarts. Other search fields retain their own keyboard behavior.

## Implementation

- The panel webview stores history in localStorage. Native panel-hide and view-open events record the root query; `App.tsx` handles history navigation.

## Open

- User accepted the history behavior after trying it. Restart persistence remains a manual check.

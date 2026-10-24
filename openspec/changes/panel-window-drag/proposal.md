# Proposal

## Why

The launcher panel is fixed in place and its whole surface is inert: you can't move it out of the way,
can't select text in the search field, and can't hand an app to another place (Dock, Finder, a
terminal) the way Spotlight and Raycast allow. This change makes the panel behave like a real window
while keeping it keyboard-first.

Depends on `scaffold-launcher` (branched from `change/scaffold-launcher`); that change must be archived
first, since this one modifies the `launcher-panel` and `app-search` capabilities it introduces.

## What Changes

- Text in the search field can be selected with the mouse (and copied).
- Every part of the panel that is not the search field or a result row is window surface: dragging it
  moves the panel around the screen.
- While the panel is being dragged, Raycast-style dashed guides appear on that screen: two vertical
  lines where the panel's left and right edges are when it is centered horizontally, and one
  horizontal line at the recommended top edge (20% of the screen height). Near a guide the panel snaps
  to it.
- The position after a drag is remembered per screen, across restarts. Double-clicking the window
  surface resets it to the default position.
- Result rows can be dragged out as files: dropping an app into the Dock, Finder, a terminal, a mail
  draft, etc. behaves like dragging its `.app` bundle from Finder.

### Out of scope

- Resizing the panel.
- Reordering results or favorites by drag.
- Dropping files *into* keyflow.
- Guides for screen edges or other windows; snapping anywhere except the three guides.
- A settings UI for the position (only drag and double-click reset).

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `launcher-panel`: where the panel appears (saved position per screen instead of always the default);
  new requirements for dragging, guides, snapping, position reset and selectable search text.
- `app-search`: app results can be dragged out of the panel as files.

## Impact

- Rust: new `drag` handling for panel moves and snapping, a second always-transparent `guides` window,
  position persistence (JSON in the app config dir), native file drag (`NSDraggingSession`) from the
  webview. `panel::show` uses the saved position.
- UI: pointer handling for window drag and row drag-out, a `guides` view, CSS for selectable input.
- No new third-party dependencies planned.

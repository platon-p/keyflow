# Design

## Context

Built on `scaffold-launcher`: the `panel` window is a tao `NSWindow` whose class is swapped to our
`KeyflowPanel` (`NSPanel`, non-activating) in `src-tauri/src/panel.rs`; it hides on
`WindowEvent::Focused(false)`. Body has `user-select: none` (which also blocks selection in the input).
`panel::show` always positions the panel at the default spot on the cursor's monitor. Requirements are
in this change's `specs/`; motivation in `proposal.md`.

## Goals / Non-Goals

**Goals:**
- Window moves that feel native (no lag, multi-monitor) yet allow snapping, which native
  `performWindowDrag` can't do.
- Nothing in this change may make keyflow the active app or take key status from the panel — that
  would hide it.

**Non-Goals:**
- A general window-management layer; this is specific to the launcher panel.

## Decisions

### Window surface vs. interactive elements

One `pointerdown` handler on the panel root decides: targets inside `input` or `[role=option]` are
ignored (text selection / row handling); everything else starts a window drag. `dblclick` on the same
surface resets the position. The input gets `user-select: text`.

### Moving the panel: custom drag driven from JS, positioned in Rust

*Why not `data-tauri-drag-region` / `startDragging()`:* those call `performWindowDragWithEvent`, where
AppKit owns the loop — no way to snap or to know the live position for the guides.

Flow: `pointerdown` → `setPointerCapture` + `invoke("drag_start")`; each `pointermove` →
`invoke("drag_move")`; `pointerup`/`pointercancel` → `invoke("drag_end")`. AppKit keeps delivering
`mouseDragged` to the webview while the button is down even outside the window, so pointer capture
works across the whole screen. Rust does the math so the UI sends no coordinates: `drag_start` records
the cursor (`app.cursor_position()`) and window origin; `drag_move` computes
`origin + (cursor − start)`, picks the monitor under the cursor, applies snapping, calls
`set_position`, and updates the guides. All in logical points, converted per monitor scale factor.
New module `src-tauri/src/drag.rs` owns this state (`Mutex<Option<DragState>>` in managed state).

Moves are `pointermove`-rate IPC calls (~60–120/s); each is a cheap `setFrameOrigin`. If it ever lags,
the fallback is coalescing in JS with `requestAnimationFrame`.

### Snapping (pure function)

`snap(origin, panel_size, monitor_rect) -> (origin, SnapState { x: bool, y: bool })`:
centered x = `m.x + (m.w − w)/2`, guide y = `m.y + 0.2·m.h`; snap each axis independently when within
8 pt. This is the only unit-tested piece (a few cases), per the minimal-tests policy.

Snapping onto a guide (an axis going from free to snapped) plays
`NSHapticFeedbackManager.defaultPerformer` with the `Alignment` pattern — the same tick Keynote/Figma
give. It's a no-op on mice and trackpads without Force Touch; staying snapped doesn't repeat it.

### Guides: a second, click-through window

Guides must be drawn *outside* the panel, so they live in a second window `guides` declared in
`tauri.conf.json`: hidden, transparent, borderless, `focusable: false`, `skipTaskbar`, ignoring cursor
events (`set_ignore_cursor_events(true)`). It renders `guides.html` — a second Vite entry with a tiny
React view drawing three dashed lines (SVG/CSS), positions received via the `guides-update` event
(`{ left, right, top, snapX, snapY }` in window-local points). Snapped guides use a solid accent
color.

Showing it must not steal key status from the panel: `tauri::Window::show()` calls
`makeKeyAndOrderFront`, so the guides window is ordered in with `orderFrontRegardless` only, one
level below the panel, with the same collection behavior (all Spaces, full-screen auxiliary).
The shared `with_ns_window` helper moves from `panel.rs` to a small `macos.rs` so both windows use
the same unsafe boundary. On `drag_start` (and whenever the cursor changes monitor) the guides window is
resized to cover that monitor; on `drag_end` it is ordered out.

*Alternative:* drawing guides inside an enlarged transparent panel window — would make the panel's
clickable/shadowed area wrong and complicate positioning.

### Position persistence

One screen-independent placement, not per-screen offsets. Absolute offsets put the panel in a
visually different spot on a screen of another resolution (reported during manual testing), so each
axis is stored as either `Guide` (it was snapped: centered / on the top line) or a `Fraction` of the
free space (`(origin − screen.origin) / (screen.size − panel.size)`, 0 = left/top edge, 1 = right/bottom
edge). Applying it to any screen gives the same visual spot: corners stay corners, centered stays
centered. Pure functions `geometry::{placement, place}`, covered by two unit tests.

`positions.json` in `app_config_dir()`: `{ "version": 2, "placement": { "x": "guide" | {"fraction": f},
"y": … } | null }`. Written on `drag_end`, cleared on reset, read once at startup. Unknown versions and
corrupt files are ignored (logged) — never fatal.

*Alternatives:* per-screen absolute offsets (the first implementation) — wrong visual spot on other
resolutions and no position at all on screens never dragged on; `tauri-plugin-store` — a dependency for
one tiny JSON file.

### Drag out as a file

A row starts a file drag after the pointer moves ≥ 4 pt with the button down (below that it stays a
click). JS calls `invoke("drag_app_out", { path })`; Rust (new `src-tauri/src/drag_out.rs`, AppKit
interop) on the main thread:

- builds an `NSDraggingItem` with the bundle's file `NSURL` as pasteboard writer and the app icon
  (`NSWorkspace.iconForFile`) at 48 pt as the drag image, centered on the cursor;
- calls `beginDraggingSessionWithItems:event:source:` on the webview's content view. AppKit requires a
  mouse event: we synthesize a `LeftMouseDragged` `NSEvent` at the current mouse location (by the time
  the IPC call arrives, `NSApp.currentEvent` is no longer guaranteed to be the drag event);
- the source is a small `define_class!` object implementing `NSDraggingSource`
  (`sourceOperationMaskForDraggingContext:` → Copy | Link | Generic), so the Dock, Finder and
  terminals all accept the drop.

The HTML row is `draggable={false}` (and the icon `img` too) so WebKit's own HTML5 drag never starts.

*Alternative:* `tauri-plugin-drag` (CrabNebula) does the same; owning ~100 lines keeps AppKit interop in
one style and avoids another plugin.

## Implementation notes (decisions made while applying)

- **Positioning goes through AppKit, not `set_position`.** tao's `set_outer_position` dispatches
  `setFrameTopLeftPoint:` asynchronously, so a move would land a runloop turn late (and `panel::show`
  would order the panel in before it moved). `macos.rs` gets `set_top_left`/`set_frame`, which take
  tauri's top-left logical coordinates and apply them synchronously; drag, reset, show and the
  guides window all use them.
- **Own logical-point conversion instead of `monitor_from_point`.** tao scales each monitor by its own
  factor and the cursor by the primary monitor's, so physical values aren't comparable on mixed-DPI
  setups. `screens.rs` converts each back with the factor it was scaled by and finds the monitor
  itself.
- **Pure geometry in `geometry.rs`.** `snap()` (with its tests), the default origin and clamping live
  there; `drag.rs` keeps the drag state and the command logic.
- **Guides appear on the first real movement, not on `drag_start`.** Otherwise every click or
  double-click on the surface would flash the guides. A press without movement also saves nothing.
- **The result list's scrollbar is not window surface** (a press there scrolls), though the list's
  padding between rows is.
- **Vite 8:** the second entry uses `build.rolldownOptions.input` (`rollupOptions` is a deprecated
  alias).
- Drag commands are sync (run on the main thread) and still wrap AppKit work in
  `run_on_main_thread`, which runs inline there.

## Risks / Trade-offs

- [The panel hides on focus loss; a drag-out to the Dock/Finder doesn't move key status, but dropping
  onto another app may activate it] → expected (same as Spotlight); the drop is complete by then.
- [Synthesized `NSEvent` for the drag session could be rejected on future macOS] → contained in
  `drag_out.rs`; fallback is `tauri-plugin-drag`.
- [Monitor names can change across macOS versions/cables, orphaning saved positions] → harmless: the
  panel falls back to the default; stale keys are tiny.
- [IPC-per-pointermove could stutter on a busy main thread] → rAF coalescing as fallback.

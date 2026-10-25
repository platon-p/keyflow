# Window Management

Status: implemented — change/window-management

## Requirements

- «Сделай плагин window management. Для начала: `center`, `maximize` (100%), `almost maximize`
  (90%).»

## Behavior

- Plugin **Window Management**, commands **Center**, **Maximize**, **Almost Maximize** (subtitle
  "Window Management", default action "Apply"). They act on the **focused window of the app in
  front** (keyflow's panel never takes that role), from the panel or from a global shortcut.
- All work inside the screen's usable area (no menu bar, no Dock) of the screen the window is on
  (its center; else the screen it overlaps most):
  - Center: same size (shrunk to fit if larger than the area), centered.
  - Maximize: fills the area (not macOS full screen).
  - Almost Maximize: 90% of the area's width and height, centered.
- Needs Accessibility permission: without it macOS is asked and a failure toast says to allow
  keyflow. No window / app refuses → failure toast "Could not move the window" with the reason.

## Implementation

- `src-tauri/src/ax.rs` — unsafe AXUIElement boundary: `Window::focused(pid)`, `frame`,
  `set_frame` (size → position → size, as apps clamp a size to the screen they're still on).
- `src-tauri/src/plugins/window_management.rs` — `target(layout, window, work)` and
  `work_area(window, screens)` are pure (unit-tested); `apply` runs on the main thread.
- `screens::Screen.work` — Tauri's `Monitor::work_area`, converted to logical points like the frame;
  AX coordinates are the same global top-left-origin points.
- UI: `builtin:window-*` icons.

## Decisions

- Accessibility API (what Rectangle / Raycast use); no private APIs.

## Open

Manual checks (not done):

- Each command on a normal window (Safari, Finder) from the panel and from a global shortcut.
- Screen with the Dock at the bottom / side and auto-hide: the area excludes it.
- Second monitor (different scale): the window stays on its screen.
- Without Accessibility for the running binary: prompt + toast (dev build runs under iTerm, see
  architecture gotchas — iTerm needs Accessibility then).

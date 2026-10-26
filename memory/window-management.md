# Window Management

Status: implemented — change/window-displays

## Requirements

- «Сделай плагин window management. Для начала: `center`, `maximize` (100%), `almost maximize`
  (90%).»
- «добавь в window management `next/previous display`». Order: left to right, wrapping around.
  Placement: «дефолтное действие (enter) - пропорционально; `cmd+enter` - тот же размер», then
  swapped: «поменяй primary и secondary action».

## Behavior

- Plugin **Window Management**, commands **Center**, **Maximize**, **Almost Maximize** (subtitle
  "Window Management", default action "Apply"). They act on the **focused window of the app in
  front** (keyflow's panel never takes that role), from the panel or from a global shortcut.
- All work inside the screen's usable area (no menu bar, no Dock) of the screen the window is on
  (its center; else the screen it overlaps most):
  - Center: same size (shrunk to fit if larger than the area), centered.
  - Maximize: fills the area (not macOS full screen).
  - Almost Maximize: 90% of the area's width and height, centered.
- **Next Display** / **Previous Display** move the window to the neighbouring display. Displays are
  ordered left to right by their position in Displays (top to bottom on equal x), wrapping around
  (next from the rightmost goes to the leftmost). The current display is found as above.
  - `↵` "Apply" (and the command's global shortcut): same size in points (shrunk to fit), centered
    on the new display.
  - `⌘↵` "Apply, scale proportionally" (also in ⌘K): position and size scaled from the old work area
    to the new one (a maximized window stays maximized, a left half stays a left half).
  - One display → failure toast "Could not move the window — Only one display".
- Needs Accessibility permission: without it macOS is asked and a failure toast says to allow
  keyflow. No window / app refuses → failure toast "Could not move the window" with the reason.

## Implementation

- `src-tauri/src/ax.rs` — unsafe AXUIElement boundary: `Window::focused(pid)`, `frame`,
  `set_frame` (size → position → size, as apps clamp a size to the screen they're still on).
- `src-tauri/src/plugins/window_management.rs` — `target(layout, window, work)` and
  `work_area(window, screens)` are pure (unit-tested); `apply` runs on the main thread.
  Displays: `neighbor` (order + wrap) and `move_to` (proportional / keep size) — pure, not
  unit-tested on purpose («можно без теста, достаточно зафиксировать в памяти текущее поведение»);
  the behavior above is the spec. The proportional action is `SCALE` (`super+Enter`) via
  `actions` / `run_action`, only on the display commands.
- `screens::Screen.work` — Tauri's `Monitor::work_area`, converted to logical points like the frame;
  AX coordinates are the same global top-left-origin points.
- UI: `builtin:window-*` icons.

## Decisions

- Accessibility API (what Rectangle / Raycast use); no private APIs.

## Open

Manual checks (not done):

- Next / Previous Display with two monitors: wraps around; `↵` keeps the size, centered;
  `⌘↵` keeps the relative layout (maximized stays maximized); one display → toast.

- Each command on a normal window (Safari, Finder) from the panel and from a global shortcut.
- Screen with the Dock at the bottom / side and auto-hide: the area excludes it.
- Second monitor (different scale): the window stays on its screen.
- Without Accessibility for the running binary: prompt + toast (dev build runs under iTerm, see
  architecture gotchas — iTerm needs Accessibility then).

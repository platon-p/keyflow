# Movable panel, guides, drag apps out

Status: implemented — `change/panel-window-drag` (manual check pending; depends on scaffold-launcher)

## Requirements

- «Элементы списка draggable» → drag an app out **as a file** (Dock, Finder, Terminal…), confirmed.
- «Текст в главном инпуте selectable.»
- «Остальное считается окном. Окно можно перетаскивать по экрану. При этом появляются направляющие в
  виде dash line» → «как в Raycast — две вертикальные линии (границы окна, внутри которых окно на
  вертикальной центральной оси) и одна горизонтальная (пунктир по рекомендуемой верхней грани)».
- Position remembered forever (chosen); double-click on the surface resets.
- «Если есть другой экран с другим разрешением, то визуально окно будет расположено в другом месте»
  → position must land in the same visual spot on any screen.
- «Сделай тактильный фидбек на трекпаде при примагничивании к направляющим.»

## Behavior

- Search text is selectable/copyable; selecting doesn't move the panel.
- Everything except the search field and result rows (and the list scrollbar) is window surface:
  dragging moves the panel, across screens too; the panel stays visible and keeps focus.
- During a drag (from the first real movement) dashed guides appear on the screen under the pointer:
  two vertical lines where the panel's edges are when centered, one horizontal line at 20% height.
  They don't intercept the mouse and vanish on release.
- Snap within 8 pt per axis (center / top line); snapped guides turn solid accent color; each new snap
  plays one Force Touch "alignment" haptic tick.
- Saved position: one screen-independent placement per axis — "on the guide" if snapped, else a
  fraction of the free space (0 = left/top edge, 1 = right/bottom edge). Applied to whatever screen the
  panel opens on, clamped fully on screen. Survives restarts. Double-click resets to default and forgets it.
- Dragging a result row ≥ 4 pt starts a native file drag of the `.app` with its icon; a plain click
  still opens the app.

## Implementation

- UI reports pointer down/move/up (`drag_start/move/end`); Rust (`drag.rs`) reads the cursor itself,
  computes `origin + delta`, snaps (`geometry.rs`, unit-tested), moves via AppKit
  (`macos.rs: set_top_left`), updates guides.
- `screens.rs`: own logical-point monitor lookup (tao scales monitors by their own factor and the
  cursor by the primary's).
- `guides.rs` + `guides.html` (second Vite entry, `build.rolldownOptions.input`): transparent,
  click-through, non-focusable window, ordered in with `orderFrontRegardless` one level below the panel.
- `positions.rs`: `positions.json` (`version: 2`, one `Placement`) in the app config dir; corrupt/old →
  ignored.
- `drag_out.rs`: `NSDraggingSource` class, `NSDraggingItem` with the bundle URL + icon, synthesized
  `LeftMouseDragged` event, `beginDraggingSession` on the content view.
- Haptic: `NSHapticFeedbackManager.defaultPerformer` pattern `Alignment` on a free → snapped transition.

## Decisions

- Custom drag instead of `data-tauri-drag-region`/`startDragging`: native drag owns the loop, so no
  snapping and no live position for guides.
- Positioning through AppKit instead of `set_position`: tao applies moves a runloop turn late (lag,
  panel shown before it moved).
- Guides in a separate window: they must be drawn outside the panel. `Window::show()` would make it key
  and hide the panel, hence `orderFrontRegardless`.
- Screen-relative placement replaced the first per-screen absolute offsets after the user reported the
  wrong visual spot on another resolution.
- Own drag-out (~100 lines) instead of `tauri-plugin-drag` (kept as fallback).

## Open

- Never run by hand yet. Riskiest: drag-out (synthesized NSEvent may be rejected; webview may think the
  button is still down), guides window stealing focus, click-through transparency, mixed-DPI screens,
  smoothness with one IPC call per pointermove (fallback: rAF coalescing).

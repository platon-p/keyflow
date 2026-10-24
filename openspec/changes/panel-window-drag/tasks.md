# Tasks

## 1. Window surface and selectable text

- [x] 1.1 Make the search input `user-select: text`; verify text in the field can be selected by mouse and copied with Cmd+C
- [x] 1.2 Add the root `pointerdown`/`dblclick` routing that ignores `input` and `[role=option]` targets; verify (temporary log or breakpoint) that pressing the footer/empty area is classified as window surface and the input/rows are not

## 2. Moving the panel

- [x] 2.1 Move `with_ns_window` to `src-tauri/src/macos.rs` and use it from `panel.rs`; verify `pnpm check` passes and the panel still shows/hides
- [x] 2.2 Add `drag.rs` with `drag_start`/`drag_move`/`drag_end` commands (cursor-delta positioning, monitor under cursor, logical points); wire pointer capture in the UI; verify dragging the footer moves the panel smoothly, also onto a second screen, and the panel stays visible with the input focused
- [x] 2.3 Add pure `snap()` (8 pt, independent axes) with unit tests (centered snap, top-guide snap, no snap 40 pt away) and apply it in `drag_move`; verify `cargo test` passes and the panel snaps when dragged near center/top line

## 3. Guides

- [x] 3.1 Declare the hidden, transparent, borderless, non-focusable `guides` window and a second Vite entry `guides.html` with a React view drawing two vertical and one horizontal dashed line from `guides-update` events (snapped lines highlighted); verify `pnpm build` emits both pages
- [x] 3.2 Show the guides window (orderFrontRegardless, below the panel, click-through, all Spaces) sized to the cursor's monitor on `drag_start`/monitor change, update it on `drag_move`, order it out on `drag_end`; verify guides appear during a drag, follow to a second screen, highlight on snap, vanish on release, and never take focus from the panel

## 4. Position persistence

- [x] 4.1 Add `positions.json` load/save (per-monitor key, offsets relative to monitor, clamped on use, corrupt file ignored); save on `drag_end`; make `panel::show` use it; verify moved position is reused on next show and after restarting keyflow, and an untouched screen still gets the default
- [x] 4.2 Add `reset_position` command on double-click (move to default, forget saved offset); verify double-clicking the footer recenters the panel and the next show uses the default

## 5. Drag apps out as files

- [x] 5.1 Add `drag_out.rs`: `NSDraggingSource` class, `NSDraggingItem` with the bundle URL and icon, synthesized `LeftMouseDragged` event, `beginDraggingSession` on the content view (main thread); expose `drag_app_out(path)`; verify the command builds and a drag session starts from the panel
- [x] 5.2 In `ResultRow`, start `drag_app_out` after ≥ 4 pt of movement with the button down (no click afterwards), keep plain clicks opening the app, set `draggable={false}` on row and icon; verify dragging Calculator to the Dock adds it, dragging into Terminal inserts the path, and a click still opens the app

## 6. Fixes from manual testing

- [x] 6.0 Store one screen-independent placement (guide or fraction of free space per axis) instead of per-screen offsets; unit tests for corner-maps-to-corner and snapped-stays-snapped; verify the panel moved to a corner on one screen opens in the same corner on a screen with another resolution
- [x] 6.1 Alignment haptic (`NSHapticFeedbackManager`, pattern Alignment) when an axis newly snaps; verify one tick per snap on a Force Touch trackpad, none while staying snapped

## 7. Verification

- [x] 7.1 Run `openspec validate panel-window-drag --strict`; verify it passes (the "target spec does not exist" info is expected until `scaffold-launcher` is archived)
- [x] 7.2 Run `pnpm check`; verify format, lint, TS, cargo fmt, clippy and cargo test all pass
- [ ] 7.3 Manual pass over this change's spec scenarios in `pnpm dev` (select text, drag by surface, guides + snap + highlight + haptic tick, multi-screen, persistence across restart and same visual spot on a screen with another resolution, double-click reset, drag-out to Dock/Finder/Terminal, click still opens), plus a regression check that the panel never activates keyflow or hides during these interactions

## Workflow follow-up

- Archive `scaffold-launcher` before this change (its specs must exist for the MODIFIED delta).
- One PR from `change/panel-window-drag`, then `/opsx:archive panel-window-drag` and `scripts/wt rm panel-window-drag`.

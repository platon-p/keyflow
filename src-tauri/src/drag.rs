//! Moving the panel by dragging its surface, with snapping and alignment guides.
//!
//! Native `performWindowDrag` owns the move loop, so it can't snap or report the live position.
//! Instead the UI reports pointer down/move/up and this module positions the panel from the cursor
//! delta. All functions must run on the main thread (sync tauri commands do).

use std::sync::{Mutex, MutexGuard};

use tauri::{AppHandle, Manager};

use crate::positions::Positions;
use crate::{guides, panel};
use keyflow_macos::geometry::{self, Point, Size, SnapState};
use keyflow_macos::screens::{self, Screen};
use keyflow_macos::{self as macos, with_ns_window};

struct DragState {
    start_cursor: Point,
    start_origin: Point,
    size: Size,
    origin: Point,
    snap: SnapState,
    /// Monitor under the cursor at the last move; `None` until the panel actually moved.
    screen: Option<Screen>,
}

/// The drag in progress, if any.
#[derive(Default)]
pub struct Drag(Mutex<Option<DragState>>);

impl Drag {
    fn lock(&self) -> MutexGuard<'_, Option<DragState>> {
        match self.0.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

pub fn start(app: &AppHandle) -> tauri::Result<()> {
    let (origin, size) = screens::window_frame(&panel::window(app)?)?;
    let state = DragState {
        start_cursor: screens::cursor(app)?,
        start_origin: origin,
        size,
        origin,
        snap: SnapState::default(),
        screen: None,
    };
    *app.state::<Drag>().lock() = Some(state);
    Ok(())
}

pub fn update(app: &AppHandle) -> tauri::Result<()> {
    let cursor = screens::cursor(app)?;
    let drag = app.state::<Drag>();
    let mut guard = drag.lock();
    let Some(state) = guard.as_mut() else {
        return Ok(());
    };
    let raw = Point {
        x: state.start_origin.x + cursor.x - state.start_cursor.x,
        y: state.start_origin.y + cursor.y - state.start_cursor.y,
    };
    // A click without movement must not save a position or flash the guides.
    if state.screen.is_none() && raw == state.start_origin {
        return Ok(());
    }
    let Some(screen) = screens::screen_at(app, cursor)? else {
        return Ok(());
    };
    let (origin, snap) = geometry::snap(raw, state.size, screen.rect);
    let screen_changed = state.screen.as_ref() != Some(&screen);
    // Tick the trackpad when an axis newly snaps to its guide.
    if (snap.x && !state.snap.x) || (snap.y && !state.snap.y) {
        macos::haptic_alignment();
    }

    with_ns_window(&panel::window(app)?, |ns_window| {
        macos::set_top_left(ns_window, origin)
    })?;
    // Update the view before (re)showing so a monitor change doesn't flash the old lines.
    guides::update(app, &screen, state.size, snap);
    if screen_changed {
        guides::show(app, &screen)?;
    }
    state.origin = origin;
    state.snap = snap;
    state.screen = Some(screen);
    Ok(())
}

pub fn end(app: &AppHandle) -> tauri::Result<()> {
    let Some(state) = app.state::<Drag>().lock().take() else {
        return Ok(());
    };
    if let Some(screen) = state.screen {
        guides::hide(app)?;
        app.state::<Positions>()
            .save(&screen, state.origin, state.size, state.snap);
    }
    Ok(())
}

/// Moves the panel to the default position on its current monitor and forgets the saved one.
pub fn reset(app: &AppHandle) -> tauri::Result<()> {
    let window = panel::window(app)?;
    let (origin, size) = screens::window_frame(&window)?;
    let center = Point {
        x: origin.x + size.w / 2.0,
        y: origin.y + size.h / 2.0,
    };
    let Some(screen) = screens::screen_at(app, center)? else {
        return Ok(());
    };
    app.state::<Positions>().forget();
    let target = geometry::default_origin(size, screen.rect);
    with_ns_window(&window, |ns_window| macos::set_top_left(ns_window, target))
}

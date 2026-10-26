//! Cursor and monitor lookup in logical points.
//!
//! tao reports physical coordinates, but each monitor's are scaled by its *own* factor and the
//! cursor's by the primary monitor's, so they can't be compared directly on mixed-DPI setups.
//! Converting each back with the factor it was scaled by gives one consistent logical space.

use tauri::{AppHandle, Monitor, WebviewWindow};

use crate::geometry::{Point, Rect, Size};

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// Stable-ish identity for saved positions: name + logical size.
    pub key: String,
    pub rect: Rect,
    /// The part not covered by the menu bar and the Dock.
    pub work: Rect,
}

fn screen(monitor: &Monitor) -> Screen {
    let scale = monitor.scale_factor();
    let pos = monitor.position().to_logical::<f64>(scale);
    let size = monitor.size().to_logical::<f64>(scale);
    let name = monitor.name().map(String::as_str).unwrap_or("unknown");
    let work = monitor.work_area();
    let work_pos = work.position.to_logical::<f64>(scale);
    let work_size = work.size.to_logical::<f64>(scale);
    Screen {
        key: format!("{name}@{}x{}", size.width.round(), size.height.round()),
        rect: Rect {
            x: pos.x,
            y: pos.y,
            w: size.width,
            h: size.height,
        },
        work: Rect {
            x: work_pos.x,
            y: work_pos.y,
            w: work_size.width,
            h: work_size.height,
        },
    }
}

/// All monitors.
pub fn all(app: &AppHandle) -> tauri::Result<Vec<Screen>> {
    Ok(app.available_monitors()?.iter().map(screen).collect())
}

/// The mouse cursor position.
pub fn cursor(app: &AppHandle) -> tauri::Result<Point> {
    let physical = app.cursor_position()?;
    let scale = app
        .primary_monitor()?
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);
    let p = physical.to_logical::<f64>(scale);
    Ok(Point { x: p.x, y: p.y })
}

/// The monitor containing `point`, else the primary monitor.
pub fn screen_at(app: &AppHandle, point: Point) -> tauri::Result<Option<Screen>> {
    let found = app
        .available_monitors()?
        .iter()
        .map(screen)
        .find(|s| s.rect.contains(point));
    match found {
        Some(s) => Ok(Some(s)),
        None => Ok(app.primary_monitor()?.as_ref().map(screen)),
    }
}

/// The monitor under the mouse cursor, else the primary monitor.
pub fn screen_at_cursor(app: &AppHandle) -> tauri::Result<Option<Screen>> {
    screen_at(app, cursor(app)?)
}

/// The window's outer frame.
pub fn window_frame(window: &WebviewWindow) -> tauri::Result<(Point, Size)> {
    let scale = window.scale_factor()?;
    let pos = window.outer_position()?.to_logical::<f64>(scale);
    let size = window.outer_size()?.to_logical::<f64>(scale);
    Ok((
        Point { x: pos.x, y: pos.y },
        Size {
            w: size.width,
            h: size.height,
        },
    ))
}

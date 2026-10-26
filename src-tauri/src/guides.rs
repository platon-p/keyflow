//! The click-through `guides` window that draws the alignment guides while the panel is dragged.
//!
//! It is never made key: `tauri::Window::show()` would call `makeKeyAndOrderFront` and take key
//! status from the panel (which then hides), so it is only ever ordered in with
//! `orderFrontRegardless`. All functions must be called on the main thread.

use objc2_app_kit::{NSPopUpMenuWindowLevel, NSWindowCollectionBehavior};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use keyflow_macos::geometry::{self, Size, SnapState};
use keyflow_macos::screens::Screen;
use keyflow_macos::{self as macos, with_ns_window};

pub const LABEL: &str = "guides";

/// Guide positions in window-local points (the window covers the whole monitor).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GuidesUpdate {
    left: f64,
    right: f64,
    top: f64,
    snap_x: bool,
    snap_y: bool,
}

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL)
        .ok_or(tauri::Error::WindowNotFound)
}

/// Makes the window click-through and puts it just below the panel on every Space.
/// Call once from `setup`.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    with_ns_window(&window(app)?, |ns_window| {
        ns_window.setIgnoresMouseEvents(true);
        ns_window.setLevel(NSPopUpMenuWindowLevel - 1);
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        ns_window.setHasShadow(false);
    })
}

/// Covers `screen` with the window and orders it in without making it key.
pub fn show(app: &AppHandle, screen: &Screen) -> tauri::Result<()> {
    with_ns_window(&window(app)?, |ns_window| {
        macos::set_frame(ns_window, screen.rect);
        ns_window.orderFrontRegardless();
    })
}

/// Sends the guide positions for a panel of `size` on `screen` to the guides view.
pub fn update(app: &AppHandle, screen: &Screen, size: Size, snap: SnapState) {
    let g = geometry::guides(size, screen.rect);
    let left = g.center_x - screen.rect.x;
    let payload = GuidesUpdate {
        left,
        right: left + size.w,
        top: g.top_y - screen.rect.y,
        snap_x: snap.x,
        snap_y: snap.y,
    };
    if let Err(err) = app.emit_to(LABEL, "guides-update", payload) {
        log::warn!("could not update guides: {err}");
    }
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    with_ns_window(&window(app)?, |ns_window| ns_window.orderOut(None))
}

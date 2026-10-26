//! Toasts: a short message in a click-through window near the bottom of the screen under the
//! cursor, shown over every app (keyflow's panel is usually hidden by then) and hidden after a
//! moment. Like the guides window it is never made key, only ordered in.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use objc2_app_kit::{NSPopUpMenuWindowLevel, NSWindowCollectionBehavior};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use keyflow_macos::geometry::Rect;
use keyflow_macos::screens;
use keyflow_macos::{self as macos, with_ns_window};

pub const LABEL: &str = "toast";
const EVENT: &str = "toast";
/// Window size; the toast itself is centered at its bottom and can be narrower.
const WIDTH: f64 = 560.0;
const HEIGHT: f64 = 120.0;
/// Gap between the window's bottom edge and the screen's.
const BOTTOM_GAP: f64 = 110.0;
const DURATION: Duration = Duration::from_millis(2200);

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Success,
    Failure,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Toast {
    /// Changes with every toast, so the view replays its entrance animation.
    id: u64,
    kind: Kind,
    title: String,
    message: Option<String>,
}

/// The latest toast's id; a pending hide only applies while its toast is still the latest.
static LATEST: AtomicU64 = AtomicU64::new(0);

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL)
        .ok_or(tauri::Error::WindowNotFound)
}

/// Makes the window click-through and floating on every Space. Call once from `setup`.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    with_ns_window(&window(app)?, |ns_window| {
        ns_window.setIgnoresMouseEvents(true);
        ns_window.setLevel(NSPopUpMenuWindowLevel);
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        ns_window.setHasShadow(false);
    })
}

/// Shows a toast. Any thread.
pub fn show(app: &AppHandle, kind: Kind, title: &str, message: Option<String>) {
    let id = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
    let toast = Toast {
        id,
        kind,
        title: title.to_owned(),
        message,
    };
    let handle = app.clone();
    let shown = app.run_on_main_thread(move || {
        if let Err(err) = order_in(&handle, &toast) {
            log::warn!("could not show toast: {err}");
        }
    });
    if let Err(err) = shown {
        log::warn!("could not show toast: {err}");
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(DURATION);
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if LATEST.load(Ordering::SeqCst) == id
                && let Err(err) = order_out(&app)
            {
                log::warn!("could not hide toast: {err}");
            }
        });
    });
}

fn order_in(app: &AppHandle, toast: &Toast) -> tauri::Result<()> {
    app.emit_to(LABEL, EVENT, toast)?;
    let Some(screen) = screens::screen_at_cursor(app)? else {
        return Ok(());
    };
    let s = screen.rect;
    let frame = Rect {
        x: s.x + (s.w - WIDTH) / 2.0,
        y: s.y + s.h - BOTTOM_GAP - HEIGHT,
        w: WIDTH,
        h: HEIGHT,
    };
    with_ns_window(&window(app)?, |ns_window| {
        macos::set_frame(ns_window, frame);
        ns_window.orderFrontRegardless();
    })
}

fn order_out(app: &AppHandle) -> tauri::Result<()> {
    with_ns_window(&window(app)?, |ns_window| ns_window.orderOut(None))?;
    // Clear the view so the next toast doesn't flash this one's last frame.
    app.emit_to(LABEL, EVENT, None::<Toast>)
}

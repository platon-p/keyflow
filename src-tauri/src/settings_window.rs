//! The Settings window: a regular window created hidden at startup and only shown/hidden.
//!
//! keyflow stays an accessory app, so the window gets no Dock icon; showing it activates keyflow
//! so it can take keyboard focus.

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::{hotkey, panel};

pub const LABEL: &str = "settings";

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL)
        .ok_or(tauri::Error::WindowNotFound)
}

/// Shows the window (or brings it forward) and hides the panel.
pub fn open(app: &AppHandle) {
    panel::hide(app);
    let result = window(app).and_then(|window| {
        window.show()?;
        window.set_focus()?;
        window.emit_to(LABEL, "settings-shown", ())
    });
    if let Err(err) = result {
        log::warn!("could not open settings: {err}");
    }
}

/// Hides the window. A recorder that was listening is cancelled, so the hotkey is resumed.
pub fn close(app: &AppHandle) {
    if let Err(err) = window(app).and_then(|window| window.hide()) {
        log::warn!("could not close settings: {err}");
    }
    // Off the main thread: registering blocks on it (see `hotkey`).
    let app = app.clone();
    std::thread::spawn(move || hotkey::resume(&app));
}

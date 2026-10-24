//! The launcher window as a non-activating `NSPanel`.
//!
//! Tauri creates the `panel` window as a regular `NSWindow` (tao's `TaoWindow`). At startup we swap
//! its class to `KeyflowPanel`, an `NSPanel` subclass, so it can take keyboard focus without
//! activating keyflow. All `unsafe` AppKit interop for the window lives in this module.

use objc2::runtime::AnyObject;
use objc2::{ClassType, MainThreadOnly, define_class};
use objc2_app_kit::{
    NSPanel, NSPopUpMenuWindowLevel, NSResponder, NSWindow, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_foundation::NSObject;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};

use crate::apps::AppIndex;

pub const LABEL: &str = "panel";

/// Fraction of the monitor height between its top edge and the panel's top edge.
const TOP_OFFSET: f64 = 0.2;

define_class!(
    // SAFETY (class swap in `init`): NSPanel adds no instance variables to NSWindow (both are
    // 528 bytes) and this subclass adds none either. The object stays allocated at TaoWindow's
    // larger size, so tao's own ivars after NSWindow's remain valid and tao can keep reading them.
    // We replace tao's `canBecomeKeyWindow`/`canBecomeMainWindow` and drop its `sendEvent:`
    // override (only used for dragging by the background, which the panel doesn't allow).
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "KeyflowPanel"]
    struct KeyflowPanel;

    impl KeyflowPanel {
        // A borderless panel refuses key status by default; we need it for the search field.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

/// Runs `f` with the window's `NSWindow`. Must be called on the main thread.
fn with_ns_window<R>(window: &WebviewWindow, f: impl FnOnce(&NSWindow) -> R) -> tauri::Result<R> {
    let ptr = window.ns_window()?.cast::<NSWindow>();
    // SAFETY: tauri returns a valid NSWindow pointer that lives as long as `window`.
    let ns_window = unsafe { &*ptr };
    Ok(f(ns_window))
}

/// Converts the `panel` window into a non-activating panel. Call once from `setup`.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let window = panel_window(app)?;
    with_ns_window(&window, |ns_window| {
        let object = (ns_window as *const NSWindow)
            .cast_mut()
            .cast::<AnyObject>();
        // SAFETY: see the layout note on `KeyflowPanel`. Raw `object_setClass` because objc2's
        // `AnyObject::set_class` asserts equal instance sizes, and TaoWindow is larger (536 bytes).
        unsafe {
            objc2::ffi::object_setClass(object, KeyflowPanel::class());
        }
        // SAFETY: the object's class is now KeyflowPanel, an NSPanel subclass.
        let panel = unsafe { &*(ns_window as *const NSWindow).cast::<NSPanel>() };

        panel.setStyleMask(panel.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        panel.setFloatingPanel(true);
        panel.setLevel(NSPopUpMenuWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient,
        );
        panel.setHidesOnDeactivate(false);
        panel.setHasShadow(true);
    })
}

fn panel_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL)
        .ok_or(tauri::Error::WindowNotFound)
}

pub fn is_visible(app: &AppHandle) -> bool {
    panel_window(app)
        .and_then(|w| w.is_visible())
        .unwrap_or(false)
}

/// Shows the panel on the monitor under the cursor and gives it keyboard focus, without
/// activating keyflow.
pub fn show(app: &AppHandle) {
    let Ok(window) = panel_window(app) else {
        return;
    };
    if let Err(err) = position_on_cursor_monitor(app, &window) {
        log::warn!("could not position panel: {err}");
    }
    let w = window.clone();
    let shown = app.run_on_main_thread(move || {
        let _ = with_ns_window(&w, |ns_window| {
            ns_window.orderFrontRegardless();
            ns_window.makeKeyWindow();
        });
    });
    if shown.is_ok() {
        let _ = app.emit("panel-shown", ());
        app.state::<AppIndex>().refresh(app);
    }
}

pub fn hide(app: &AppHandle) {
    let Ok(window) = panel_window(app) else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        let _ = with_ns_window(&window, |ns_window| ns_window.orderOut(None));
    });
}

pub fn toggle(app: &AppHandle) {
    if is_visible(app) {
        hide(app);
    } else {
        show(app);
    }
}

fn position_on_cursor_monitor(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let cursor = app.cursor_position()?;
    let monitor = match app.monitor_from_point(cursor.x, cursor.y)? {
        Some(m) => m,
        None => match window.primary_monitor()? {
            Some(m) => m,
            None => return Ok(()),
        },
    };
    let size = window.outer_size()?;
    let (m_pos, m_size) = (monitor.position(), monitor.size());
    let x = m_pos.x + (m_size.width as i32 - size.width as i32) / 2;
    let y = m_pos.y + (m_size.height as f64 * TOP_OFFSET) as i32;
    window.set_position(PhysicalPosition::new(x, y))
}

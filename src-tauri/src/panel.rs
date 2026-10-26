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
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::apps::AppIndex;
use crate::input_source;
use crate::positions::Positions;
use crate::settings::{Layout, Settings};
use keyflow_macos::geometry::Point;
use keyflow_macos::screens;
use keyflow_macos::{self as macos, with_ns_window};

pub const LABEL: &str = "panel";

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

/// Converts the `panel` window into a non-activating panel. Call once from `setup`.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app)?;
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

pub fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(LABEL)
        .ok_or(tauri::Error::WindowNotFound)
}

pub fn is_visible(app: &AppHandle) -> bool {
    window(app).and_then(|w| w.is_visible()).unwrap_or(false)
}

/// Shows the panel on the monitor under the cursor, at the position saved for that monitor or the
/// default one, and gives it keyboard focus without activating keyflow.
pub fn show(app: &AppHandle) {
    show_with_layout(app, None);
}

/// [`show`] for root search: also switches to the keyboard layout chosen in Settings.
pub fn show_root(app: &AppHandle) {
    let layout = app.state::<Settings>().with(|s| s.layout_on_open);
    show_with_layout(app, layout);
}

fn show_with_layout(app: &AppHandle, layout: Option<Layout>) {
    let Ok(window) = window(app) else {
        return;
    };
    let origin = match target_origin(app, &window) {
        Ok(origin) => origin,
        Err(err) => {
            log::warn!("could not position panel: {err}");
            None
        }
    };
    let w = window.clone();
    let shown = app.run_on_main_thread(move || {
        let _ = with_ns_window(&w, |ns_window| {
            if let Some(origin) = origin {
                macos::set_top_left(ns_window, origin);
            }
            ns_window.orderFrontRegardless();
            ns_window.makeKeyWindow();
        });
        if let Some(layout) = layout {
            input_source::switch_to(layout.language());
        }
    });
    if shown.is_ok() {
        let _ = app.emit("panel-shown", ());
        app.state::<AppIndex>().refresh(app);
    }
}

pub fn hide(app: &AppHandle) {
    let Ok(window) = window(app) else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        let _ = with_ns_window(&window, |ns_window| ns_window.orderOut(None));
        input_source::restore();
    });
}

pub fn toggle(app: &AppHandle) {
    if is_visible(app) {
        hide(app);
    } else {
        show_root(app);
    }
}

fn target_origin(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<Option<Point>> {
    let Some(screen) = screens::screen_at_cursor(app)? else {
        return Ok(None);
    };
    let (_, size) = screens::window_frame(window)?;
    Ok(Some(app.state::<Positions>().origin_for(&screen, size)))
}

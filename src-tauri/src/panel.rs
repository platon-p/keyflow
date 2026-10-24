//! The launcher window as a non-activating `NSPanel`.
//!
//! Tauri creates the `panel` window as a regular `NSWindow` (tao's `TaoWindow`). At startup we swap
//! its class to `KeyflowPanel`, an `NSPanel` subclass, so it can take keyboard focus without
//! activating keyflow. All `unsafe` AppKit interop for the window lives in this module.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, MainThreadOnly, define_class};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSPanel, NSPopUpMenuWindowLevel, NSResponder,
    NSRunningApplication, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::NSObject;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::apps::AppIndex;
use crate::geometry::Point;
use crate::macos::{self, with_ns_window};
use crate::positions::Positions;
use crate::screens;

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
            // Give the web view back the first responder it resigned in `hide`.
            if let Some(responder) = SAVED_RESPONDER.with(|saved| saved.borrow_mut().take()) {
                ns_window.makeFirstResponder(Some(&responder));
            }
        });
    });
    if shown.is_ok() {
        let _ = app.emit("panel-shown", ());
        app.state::<AppIndex>().refresh(app);
    }
}

thread_local! {
    /// The panel's first responder (the web view) while hidden; main thread only.
    static SAVED_RESPONDER: RefCell<Option<Retained<NSResponder>>> = const { RefCell::new(None) };
}

/// Hides the panel because something else takes over (an app or pane was opened, another window got
/// focus, Settings opens). Doesn't touch activation: that would race with the app being opened.
pub fn hide(app: &AppHandle) {
    hide_inner(app, false);
}

/// Hides the panel on the user's request (Esc, ⌘W, the hotkey) and hands the keyboard back to the
/// app they were in.
///
/// Ordering a key non-activating panel out gives key status back to the *active* app, which may have
/// no window left (Raycast hides its panel when keyflow opens but stays active): typing then goes
/// nowhere. So the owner of the frontmost on-screen window is activated explicitly.
pub fn dismiss(app: &AppHandle) {
    hide_inner(app, true);
}

fn hide_inner(app: &AppHandle, return_focus: bool) {
    let Ok(window) = window(app) else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        let _ = with_ns_window(&window, |ns_window| {
            if !ns_window.isVisible() {
                return;
            }
            // End the web view's text input session before the window goes away; `show` restores it.
            let responder = ns_window.firstResponder();
            ns_window.makeFirstResponder(None);
            SAVED_RESPONDER.with(|saved| *saved.borrow_mut() = responder);
            ns_window.orderOut(None);
            if return_focus {
                activate_front_window_owner();
            }
        });
    });
}

/// Activates the app whose window is frontmost on screen, so it becomes key and gets the typing.
///
/// Not `frontmostApplication`: a panel-based app like Raycast stays "frontmost" after hiding its
/// panel (it hides when keyflow opens) and has no window to type into.
fn activate_front_window_owner() {
    let Some(pid) = macos::front_window_owner() else {
        return;
    };
    let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) else {
        return;
    };
    #[allow(deprecated)] // `activate` (macOS 14+) has no options; this one works on every version.
    app.activateWithOptions(NSApplicationActivationOptions::empty());
}

pub fn toggle(app: &AppHandle) {
    if is_visible(app) {
        dismiss(app);
    } else {
        show(app);
    }
}

fn target_origin(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<Option<Point>> {
    let Some(screen) = screens::screen_at_cursor(app)? else {
        return Ok(None);
    };
    let (_, size) = screens::window_frame(window)?;
    Ok(Some(app.state::<Positions>().origin_for(&screen, size)))
}

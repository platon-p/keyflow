//! The launcher window as a non-activating `NSPanel`.
//!
//! Tauri creates the `panel` window as a regular `NSWindow` (tao's `TaoWindow`). At startup we swap
//! its class to `KeyflowPanel`, an `NSPanel` subclass, so it can take keyboard focus without
//! activating keyflow. All `unsafe` AppKit interop for the window lives in this module.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use objc2::runtime::{AnyObject, Bool};
use objc2::{ClassType, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSNormalWindowLevel, NSPanel, NSPopUpMenuWindowLevel, NSResponder, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSObject, NSObjectProtocol};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::input_source;
use crate::positions::Positions;
use crate::settings::{Layout, Settings};
use keyflow_macos::geometry::Point;
use keyflow_macos::screens;
use keyflow_macos::{self as macos, with_ns_window};

pub const LABEL: &str = "panel";

#[derive(Default)]
pub struct ChoosingFile(AtomicBool);

pub fn choosing_file(app: &AppHandle) -> bool {
    app.state::<ChoosingFile>().0.load(Ordering::SeqCst)
}

pub async fn choose_file(app: AppHandle) -> Result<Option<String>, String> {
    if app.state::<ChoosingFile>().0.swap(true, Ordering::SeqCst) {
        return Err("File chooser is already open".to_owned());
    }
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || {
        let result = window(&handle)
            .map_err(|err| err.to_string())
            .and_then(|panel| {
                with_ns_window(&panel, |window| {
                    let previous_level = window.level();
                    window.setLevel(NSNormalWindowLevel);
                    let result = macos::choose_file();
                    window.setLevel(previous_level);
                    window.makeKeyWindow();
                    result
                })
                .map_err(|err| err.to_string())?
            });
        handle
            .state::<ChoosingFile>()
            .0
            .store(false, Ordering::SeqCst);
        let _ = sender.send(result);
    }) {
        app.state::<ChoosingFile>().0.store(false, Ordering::SeqCst);
        return Err(err.to_string());
    }
    tauri::async_runtime::spawn_blocking(move || receiver.recv().map_err(|err| err.to_string())?)
        .await
        .map_err(|err| err.to_string())?
}

#[derive(Clone, Serialize)]
pub struct View {
    view: String,
    id: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Preparation {
    id: u32,
    view: Option<View>,
    #[serde(skip)]
    layout: Option<Layout>,
}

#[derive(Default)]
struct PresentationData {
    generation: u32,
    pending: Option<Preparation>,
}

/// An opening stays pending until React has prepared and rendered the requested screen.
#[derive(Default)]
pub struct Presentation(Mutex<PresentationData>);

impl Presentation {
    fn lock(&self) -> MutexGuard<'_, PresentationData> {
        self.0.lock().unwrap_or_else(|err| err.into_inner())
    }
}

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
        // Adding the style after NSWindow creation may leave click activation enabled.
        // https://github.com/wine-mirror/wine/blob/master/dlls/winemac.drv/cocoa_window.m
        if panel.respondsToSelector(sel!(_setPreventsActivation:)) {
            // SAFETY: this private AppKit setter takes an Objective-C BOOL. The selector is
            // checked above, and with_ns_window runs this call on the main thread.
            unsafe {
                let _: () = msg_send![panel, _setPreventsActivation: Bool::YES];
            }
        }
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
    pending(app).is_some() || window(app).and_then(|w| w.is_visible()).unwrap_or(false)
}

/// Also returned after the UI subscribes, so an early hotkey cannot lose its prepare event.
pub fn pending(app: &AppHandle) -> Option<Preparation> {
    app.state::<Presentation>().lock().pending.clone()
}

/// Prepare root search before revealing the panel, then apply its chosen keyboard layout.
pub fn show_root(app: &AppHandle) {
    let layout = app.state::<Settings>().with(|s| s.layout_on_open);
    prepare(app, None, layout);
}

/// Visible navigation keeps its view stack; a hidden opening prepares the target directly.
pub fn open_view(app: &AppHandle, view: &str, id: Option<&str>) -> Result<(), String> {
    if pending(app).is_none() && window(app).and_then(|w| w.is_visible()).unwrap_or(false) {
        app.emit("open-view", crate::plugins::OpenView { view, id })
            .map_err(|err| err.to_string())
    } else {
        prepare(
            app,
            Some(View {
                view: view.to_owned(),
                id: id.map(str::to_owned),
            }),
            None,
        );
        Ok(())
    }
}

fn prepare(app: &AppHandle, view: Option<View>, layout: Option<Layout>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let preparation = {
            let state = handle.state::<Presentation>();
            let mut data = state.lock();
            data.generation = data.generation.wrapping_add(1);
            let preparation = Preparation {
                id: data.generation,
                view,
                layout,
            };
            data.pending = Some(preparation.clone());
            preparation
        };
        let Ok(window) = window(&handle) else {
            handle.state::<Presentation>().lock().pending = None;
            return;
        };
        let origin = match target_origin(&handle, &window) {
            Ok(origin) => origin,
            Err(err) => {
                log::warn!("could not position panel: {err}");
                None
            }
        };
        // An ordered-out WKWebView suspends animation frames. Order the panel in fully
        // transparent and without keyboard/mouse focus so it can render before being revealed.
        if let Err(err) = with_ns_window(&window, |ns_window| {
            ns_window.setAlphaValue(0.0);
            ns_window.setIgnoresMouseEvents(true);
            if let Some(origin) = origin {
                macos::set_top_left(ns_window, origin);
            }
            ns_window.orderFrontRegardless();
        }) {
            handle.state::<Presentation>().lock().pending = None;
            log::warn!("could not prepare panel window: {err}");
            return;
        }
        if let Err(err) = handle.emit_to(LABEL, "panel-prepare", preparation) {
            hide(&handle);
            log::warn!("could not prepare panel: {err}");
        }
    });
}

/// Accept only the current opening: hide/toggle may have cancelled an earlier UI reply.
pub fn ready(app: &AppHandle, id: u32) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let preparation = {
            let state = handle.state::<Presentation>();
            let mut data = state.lock();
            if data.pending.as_ref().map(|pending| pending.id) != Some(id) {
                return;
            }
            data.pending.take()
        };
        let Some(preparation) = preparation else {
            return;
        };
        let Ok(window) = window(&handle) else {
            return;
        };
        let _ = with_ns_window(&window, |ns_window| {
            ns_window.setIgnoresMouseEvents(false);
            ns_window.setAlphaValue(1.0);
            ns_window.makeKeyWindow();
        });
        if let Some(layout) = preparation.layout {
            input_source::switch_to(layout.language());
        }
        crate::plugins::refresh_apps(&handle);
    });
}

pub fn hide(app: &AppHandle) {
    let Ok(window) = window(app) else {
        return;
    };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        handle.state::<Presentation>().lock().pending = None;
        let _ = handle.emit_to(LABEL, "panel-hidden", ());
        let _ = with_ns_window(&window, |ns_window| {
            ns_window.orderOut(None);
            ns_window.setAlphaValue(1.0);
            ns_window.setIgnoresMouseEvents(false);
        });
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

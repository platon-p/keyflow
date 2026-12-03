//! The shared `unsafe` boundary between tauri windows and AppKit (this module), plus the other
//! macOS APIs keyflow uses: pasteboard, Vision, Accessibility, screens, icons, drag out, HTTP.

pub mod ax;
pub mod drag_out;
pub mod geometry;
pub mod http;
pub mod icon;
pub mod locale;
pub mod pasteboard;
pub mod screens;
pub mod vision;

use objc2::rc::{Retained, autoreleasepool};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer, NSModalResponseOK, NSOpenPanel, NSScreen, NSWindow, NSWorkspace,
};
use objc2_foundation::{
    NSDictionary, NSNumber, NSPoint, NSProcessInfo, NSRect, NSSize, NSString, NSURL,
};
use tauri::WebviewWindow;

use crate::geometry::{Point, Rect};

/// Runs `f` with the window's `NSWindow`. Must be called on the main thread.
pub fn with_ns_window<R>(
    window: &WebviewWindow,
    f: impl FnOnce(&NSWindow) -> R,
) -> tauri::Result<R> {
    debug_assert!(
        MainThreadMarker::new().is_some(),
        "with_ns_window called off the main thread"
    );
    let ptr = window.ns_window()?.cast::<NSWindow>();
    // SAFETY: tauri returns a valid NSWindow pointer that lives as long as `window`.
    let ns_window = unsafe { &*ptr };
    Ok(f(ns_window))
}

/// Height of the primary screen, which anchors AppKit's bottom-left global coordinates.
fn primary_screen_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map(|screen| screen.frame().size.height)
        .unwrap_or(0.0)
}

/// Moves the window so its top-left corner is at `p` (top-left-origin global logical points).
/// Unlike tauri's `set_position`, this takes effect immediately.
pub fn set_top_left(ns_window: &NSWindow, p: Point) {
    let height = primary_screen_height(ns_window.mtm());
    ns_window.setFrameTopLeftPoint(NSPoint::new(p.x, height - p.y));
}

/// Sets the window's frame to `r` (top-left-origin global logical points).
pub fn set_frame(ns_window: &NSWindow, r: Rect) {
    let height = primary_screen_height(ns_window.mtm());
    let frame = NSRect::new(NSPoint::new(r.x, height - r.y - r.h), NSSize::new(r.w, r.h));
    ns_window.setFrame_display(frame, true);
}

/// A Force Touch trackpad "alignment" tick, as when an object snaps to a guide in other apps.
/// No-op without a Force Touch trackpad or when the user disabled haptics.
pub fn haptic_alignment() {
    NSHapticFeedbackManager::defaultPerformer().performFeedbackPattern_performanceTime(
        NSHapticFeedbackPattern::Alignment,
        NSHapticFeedbackPerformanceTime::Now,
    );
}

/// Shows the native file chooser on the main thread. Returns `None` on cancel.
pub fn choose_file() -> Result<Option<String>, String> {
    let mtm = MainThreadMarker::new().ok_or("file chooser must run on the main thread")?;
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    if panel.runModal() != NSModalResponseOK {
        return Ok(None);
    }
    Ok(panel
        .URLs()
        .firstObject()
        .and_then(|url| url.path())
        .map(|path| path.to_string()))
}

/// Opens `url` with its default handler (e.g. a System Settings pane URL).
pub fn open_url(url: &str) -> Result<(), String> {
    autoreleasepool(|_| {
        let ns_url = NSURL::URLWithString(&NSString::from_str(url))
            .ok_or_else(|| format!("invalid URL {url:?}"))?;
        if NSWorkspace::sharedWorkspace().openURL(&ns_url) {
            Ok(())
        } else {
            Err(format!("could not open {url}"))
        }
    })
}

/// Resolves the current default application for a URL or file path.
pub fn default_application(target: &str, is_path: bool) -> Option<String> {
    autoreleasepool(|_| {
        let url = if is_path {
            NSURL::fileURLWithPath(&NSString::from_str(target))
        } else {
            NSURL::URLWithString(&NSString::from_str(target))?
        };
        NSWorkspace::sharedWorkspace()
            .URLForApplicationToOpenURL(&url)?
            .path()
            .map(|path| path.to_string())
    })
}

/// Opens the file or folder at `path` with its default app (a folder in Finder).
pub fn open_path(path: &str) -> Result<(), String> {
    autoreleasepool(|_| {
        let ns_url = NSURL::fileURLWithPath(&NSString::from_str(path));
        if NSWorkspace::sharedWorkspace().openURL(&ns_url) {
            Ok(())
        } else {
            Err(format!("could not open {path}"))
        }
    })
}

// Accessibility: needed to post the ⌘V that pastes a clipboard history item.
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: *const NSDictionary) -> bool;
    fn CGEventSourceCreate(state: i32) -> *mut std::ffi::c_void;
    fn CGEventCreateKeyboardEvent(
        source: *mut std::ffi::c_void,
        key: u16,
        down: bool,
    ) -> *mut std::ffi::c_void;
    fn CGEventSetFlags(event: *mut std::ffi::c_void, flags: u64);
    fn CGEventPost(tap: u32, event: *mut std::ffi::c_void);
    fn CGEventPostToPid(pid: i32, event: *mut std::ffi::c_void);
    fn CFRelease(object: *const std::ffi::c_void);
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

/// Whether keyflow may capture the screen (Screen Recording). If not, asks macOS for it: the first
/// time it shows the permission dialog, later ones do nothing and keep returning `false`.
pub fn screen_capture_allowed() -> bool {
    // SAFETY: plain CoreGraphics calls without arguments.
    unsafe { CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() }
}

/// Whether keyflow may post key events (Accessibility). With `prompt`, macOS shows its "allow in
/// Privacy & Security" dialog if not.
pub fn accessibility_trusted(prompt: bool) -> bool {
    autoreleasepool(|_| {
        let key = NSString::from_str("AXTrustedCheckOptionPrompt");
        let value = NSNumber::new_bool(prompt);
        let options = NSDictionary::from_slices(&[&*key], &[&*value]);
        // SAFETY: a CFDictionary with the documented key; toll-free bridged from NSDictionary.
        unsafe { AXIsProcessTrustedWithOptions(Retained::as_ptr(&options).cast()) }
    })
}

/// The running macOS version as `(major, minor)`, e.g. `(15, 2)`.
pub fn os_version() -> (isize, isize) {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    (version.majorVersion, version.minorVersion)
}

/// Posts ⌘V to the app with keyboard focus, or straight to process `pid` (which then needn't have the
/// keyboard — keyflow's panel can stay key). With `space_first`, a space is typed before it.
/// Requires [`accessibility_trusted`].
pub fn post_paste(pid: Option<i32>, space_first: bool) {
    const KEY_V: u16 = 9; // ANSI "V"; ⌘-shortcuts match it in any layout.
    const KEY_SPACE: u16 = 49;
    const FLAG_COMMAND: u64 = 1 << 20;
    if space_first {
        post_key(pid, KEY_SPACE, 0);
    }
    post_key(pid, KEY_V, FLAG_COMMAND);
}

/// Posts a key press and release (`flags`: CGEventFlags) to the focused app or to process `pid`.
fn post_key(pid: Option<i32>, key: u16, flags: u64) {
    const COMBINED_SESSION_STATE: i32 = 0;
    const HID_EVENT_TAP: u32 = 0;
    // SAFETY: plain CoreGraphics calls; every created object is released once.
    unsafe {
        let source = CGEventSourceCreate(COMBINED_SESSION_STATE);
        for down in [true, false] {
            let event = CGEventCreateKeyboardEvent(source, key, down);
            if event.is_null() {
                continue;
            }
            CGEventSetFlags(event, flags);
            match pid {
                Some(pid) => CGEventPostToPid(pid, event),
                None => CGEventPost(HID_EVENT_TAP, event),
            }
            CFRelease(event);
        }
        if !source.is_null() {
            CFRelease(source);
        }
    }
}

//! The shared `unsafe` boundary between tauri windows and AppKit.

use objc2::rc::Retained;
use objc2::rc::autoreleasepool;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer, NSScreen, NSWindow, NSWorkspace,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSPoint, NSRect, NSSize, NSString, NSURL};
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

// CoreGraphics' window list. The returned CFArray of CFDictionary is toll-free bridged to
// NSArray<NSDictionary>, so it is read through Foundation.
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> *mut NSArray;
}

const ON_SCREEN_ONLY: u32 = 1 << 0;
const EXCLUDE_DESKTOP_ELEMENTS: u32 = 1 << 4;

/// Process id of the app owning the frontmost on-screen regular window (window layer 0) that isn't
/// ours — the window the user sees right under the panel. Needs no permission (only owner pid and
/// layer are read, not titles).
pub fn front_window_owner() -> Option<i32> {
    autoreleasepool(|_| {
        // SAFETY: plain C call; it returns a +1 CFArrayRef (Create rule) or null.
        let raw =
            unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP_ELEMENTS, 0) };
        // SAFETY: non-null result is an owned CFArray, toll-free bridged to NSArray.
        let windows: Retained<NSArray> = unsafe { Retained::from_raw(raw) }?;
        let ours = std::process::id() as i32;
        let number = |info: &NSDictionary, key: &str| -> Option<i64> {
            let value = info.objectForKey(&NSString::from_str(key))?;
            Some(value.downcast::<NSNumber>().ok()?.longLongValue())
        };
        // Front to back.
        windows.iter().find_map(|item| {
            let info = item.downcast::<NSDictionary>().ok()?;
            let pid = number(&info, "kCGWindowOwnerPID")?;
            let layer = number(&info, "kCGWindowLayer")?;
            (layer == 0 && pid != i64::from(ours)).then_some(pid as i32)
        })
    })
}

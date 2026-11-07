//! Native Notes window chrome: show traffic lights only while the pointer is over the window.

use objc2::{AnyThread, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSEvent, NSResponder, NSTrackingArea, NSTrackingAreaOptions, NSView, NSWindow, NSWindowButton,
};
use objc2_foundation::{NSObject, NSRect};
use tauri::{AppHandle, Manager};

use keyflow_macos::with_ns_window;

define_class!(
    // SAFETY: an ordinary NSView subclass; callbacks are delivered by AppKit on the main thread.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "KeyflowNotesHover"]
    struct NotesHover;

    impl NotesHover {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            if let Some(window) = self.window() {
                set_buttons_visible(&window, true);
            }
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            if let Some(window) = self.window() {
                set_buttons_visible(&window, false);
            }
        }
    }
);

fn set_buttons_visible(window: &NSWindow, visible: bool) {
    for kind in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = window.standardWindowButton(kind) {
            button.setHidden(!visible);
        }
    }
}

/// Install once at startup. The content view retains the zero-size owner view and tracking area;
/// the owner doesn't intercept input, and InVisibleRect tracks the whole window through resizes.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let window = app
        .get_webview_window(keyflow_notes::WINDOW)
        .ok_or(tauri::Error::WindowNotFound)?;
    with_ns_window(&window, |window| {
        let Some(content) = window.contentView() else {
            return;
        };
        let owner = NotesHover::alloc(window.mtm()).set_ivars(());
        // SAFETY: initialize the allocated NSView subclass using its superclass initializer.
        let owner: objc2::rc::Retained<NotesHover> =
            unsafe { msg_send![super(owner), initWithFrame: NSRect::ZERO] };
        content.addSubview(&owner);
        // SAFETY: owner implements both tracking callbacks and is retained by the content view.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&owner),
                None,
            )
        };
        content.addTrackingArea(&area);
        set_buttons_visible(window, false);
    })
}

/// Re-evaluate on show/focus too, including when the pointer hasn't moved since the last hide.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || {
        let Some(window) = handle.get_webview_window(keyflow_notes::WINDOW) else {
            return;
        };
        if let Err(err) = with_ns_window(&window, |window| {
            if let Some(content) = window.contentView() {
                let point =
                    content.convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
                let bounds = content.bounds();
                set_buttons_visible(
                    window,
                    (bounds.origin.x..bounds.origin.x + bounds.size.width).contains(&point.x)
                        && (bounds.origin.y..bounds.origin.y + bounds.size.height)
                            .contains(&point.y),
                );
            }
        }) {
            log::warn!("could not refresh Notes window buttons: {err}");
        }
    }) {
        log::warn!("could not schedule Notes window buttons: {err}");
    }
}

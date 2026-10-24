//! Dragging an app out of the panel as a file, like dragging its `.app` bundle from Finder.
//!
//! All `unsafe` AppKit interop for the native drag session lives in this module.

use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource,
    NSEvent, NSEventModifierFlags, NSEventType, NSWindow, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSObject, NSPoint, NSProcessInfo, NSRect, NSSize, NSString, NSURL,
};

/// Edge of the drag image in points.
const ICON_SIZE: f64 = 48.0;

define_class!(
    // SAFETY: NSObject has no subclassing requirements and this class adds no ivars.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "KeyflowDragSource"]
    struct DragSource;

    unsafe impl NSObjectProtocol for DragSource {}

    unsafe impl NSDraggingSource for DragSource {
        // Copy for Finder, Link for the Dock and aliases, Generic for anything else (terminals).
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn source_operation_mask(
            &self,
            _session: &NSDraggingSession,
            _context: NSDraggingContext,
        ) -> NSDragOperation {
            NSDragOperation::Copy | NSDragOperation::Link | NSDragOperation::Generic
        }
    }
);

impl DragSource {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: plain NSObject initializer.
        unsafe { msg_send![super(this), init] }
    }
}

thread_local! {
    // One source for the process lifetime, so it outlives every drag session it serves.
    static SOURCE: OnceCell<Retained<DragSource>> = const { OnceCell::new() };
}

/// Starts a system file drag of the bundle at `path` from `ns_window`, with the app icon under the
/// cursor. Must be called on the main thread while the mouse button is down.
pub fn begin(ns_window: &NSWindow, path: &str) -> Result<(), String> {
    let mtm = ns_window.mtm();
    let view = ns_window.contentView().ok_or("panel has no content view")?;
    let ns_path = NSString::from_str(path);

    let url = NSURL::fileURLWithPath(&ns_path);
    let item = NSDraggingItem::initWithPasteboardWriter(
        NSDraggingItem::alloc(),
        ProtocolObject::from_ref(&*url),
    );

    let icon = NSWorkspace::sharedWorkspace().iconForFile(&ns_path);
    icon.setSize(NSSize::new(ICON_SIZE, ICON_SIZE));
    let in_window = ns_window.mouseLocationOutsideOfEventStream();
    let in_view = view.convertPoint_fromView(in_window, None);
    let frame = NSRect::new(
        NSPoint::new(in_view.x - ICON_SIZE / 2.0, in_view.y - ICON_SIZE / 2.0),
        NSSize::new(ICON_SIZE, ICON_SIZE),
    );
    let contents: &AnyObject = &icon;
    // SAFETY: an NSImage is a valid `contents` for a dragging item.
    unsafe { item.setDraggingFrame_contents(frame, Some(contents)) };

    // AppKit wants the mouse event that started the drag. By the time this IPC call runs,
    // `NSApp.currentEvent` is no longer reliably that event, so synthesize one at the cursor.
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseDragged,
        in_window,
        NSEventModifierFlags::empty(),
        NSProcessInfo::processInfo().systemUptime(),
        ns_window.windowNumber(),
        None,
        0,
        1,
        1.0,
    )
    .ok_or("could not create the drag event")?;

    SOURCE.with(|cell| {
        let source = cell.get_or_init(|| DragSource::new(mtm));
        let session = view.beginDraggingSessionWithItems_event_source(
            &NSArray::from_retained_slice(&[item]),
            &event,
            ProtocolObject::from_ref(&**source),
        );
        session.setAnimatesToStartingPositionsOnCancelOrFail(true);
    });
    Ok(())
}

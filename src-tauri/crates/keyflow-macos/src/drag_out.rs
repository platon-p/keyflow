//! Dragging things out of the panel: an app as its `.app` bundle (like from Finder), clipboard
//! history items as files or text.
//!
//! All `unsafe` AppKit interop for the native drag session lives in this module.

use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource,
    NSEvent, NSEventModifierFlags, NSEventType, NSImage, NSPasteboardWriting, NSWindow,
    NSWorkspace,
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

/// One dragged thing: its pasteboard writer and drag image.
type Part = (
    Retained<ProtocolObject<dyn NSPasteboardWriting>>,
    Retained<NSImage>,
);

/// What a drag carries.
pub enum Payload {
    /// Files (or an app bundle), each with its Finder icon.
    Files(Vec<String>),
    Text(String),
}

/// Starts a system drag of `payload` from `ns_window`, with icons under the cursor. Must be called on
/// the main thread while the mouse button is down.
pub fn begin(ns_window: &NSWindow, payload: &Payload) -> Result<(), String> {
    let mtm = ns_window.mtm();
    let view = ns_window.contentView().ok_or("panel has no content view")?;
    let workspace = NSWorkspace::sharedWorkspace();

    let parts: Vec<Part> = match payload {
        Payload::Files(paths) => paths
            .iter()
            .map(|path| {
                let ns_path = NSString::from_str(path);
                let url = NSURL::fileURLWithPath(&ns_path);
                (
                    ProtocolObject::from_retained(url),
                    workspace.iconForFile(&ns_path),
                )
            })
            .collect(),
        Payload::Text(text) => {
            #[allow(deprecated)] // `iconForContentType` needs the UTType bindings.
            let icon = workspace.iconForFileType(&NSString::from_str("public.plain-text"));
            vec![(
                ProtocolObject::from_retained(NSString::from_str(text)),
                icon,
            )]
        }
    };
    if parts.is_empty() {
        return Err("nothing to drag".to_owned());
    }

    let in_window = ns_window.mouseLocationOutsideOfEventStream();
    let in_view = view.convertPoint_fromView(in_window, None);
    let items: Vec<Retained<NSDraggingItem>> = parts
        .into_iter()
        .enumerate()
        .map(|(i, (writer, icon))| {
            let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), &writer);
            icon.setSize(NSSize::new(ICON_SIZE, ICON_SIZE));
            // Several files fan out a little, like a Finder multi-selection.
            let offset = i as f64 * 6.0;
            let frame = NSRect::new(
                NSPoint::new(
                    in_view.x - ICON_SIZE / 2.0 + offset,
                    in_view.y - ICON_SIZE / 2.0 - offset,
                ),
                NSSize::new(ICON_SIZE, ICON_SIZE),
            );
            let contents: &AnyObject = &icon;
            // SAFETY: an NSImage is a valid `contents` for a dragging item.
            unsafe { item.setDraggingFrame_contents(frame, Some(contents)) };
            item
        })
        .collect();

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
            &NSArray::from_retained_slice(&items),
            &event,
            ProtocolObject::from_ref(&**source),
        );
        session.setAnimatesToStartingPositionsOnCancelOrFail(true);
    });
    Ok(())
}

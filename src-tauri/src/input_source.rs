//! Keyboard input source (layout) switching: the `unsafe` boundary to Carbon's Text Input Sources.
//!
//! Main thread only (TIS selects sources on the main queue).

use std::sync::{Mutex, MutexGuard};

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSNumber, NSString};

// TIS objects are CFTypes, so they can be handled as Objective-C objects (toll-free bridging).
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyInputSourceID: *const NSString;
    static kTISPropertyInputSourceCategory: *const NSString;
    static kTISPropertyInputSourceIsSelectCapable: *const NSString;
    static kTISPropertyInputSourceLanguages: *const NSString;
    static kTISCategoryKeyboardInputSource: *const NSString;
    fn TISCreateInputSourceList(
        properties: *const AnyObject,
        include_all_installed: bool,
    ) -> *mut NSArray<AnyObject>;
    fn TISCopyCurrentKeyboardInputSource() -> *mut AnyObject;
    fn TISGetInputSourceProperty(source: &AnyObject, key: *const NSString) -> *const AnyObject;
    fn TISSelectInputSource(source: &AnyObject) -> i32;
}

/// Set by [`switch_to`] for [`restore`]: the source to go back to and the one we selected (ids).
struct Switched {
    previous: String,
    selected: String,
}

static SWITCHED: Mutex<Option<Switched>> = Mutex::new(None);

/// Selects the first enabled keyboard layout whose primary language is `language` (`"en"`) and
/// remembers the current one for [`restore`]. Does nothing if no such layout is enabled.
pub fn switch_to(language: &str) {
    autoreleasepool(|_| {
        // SAFETY: returns a +1 reference or null.
        let current = unsafe { Retained::from_raw(TISCopyCurrentKeyboardInputSource()) };
        let Some(current_id) = current.as_deref().and_then(id) else {
            return;
        };
        let sources = enabled();
        let Some(target) = sources
            .iter()
            .find(|s| is_keyboard(s) && primary_language(s).as_deref() == Some(language))
        else {
            log::warn!("no enabled keyboard layout for {language:?}");
            return;
        };
        let Some(target_id) = id(&target) else {
            return;
        };
        // Already there: keep a pending restore (the panel may be shown again while visible).
        if current_id == target_id {
            return;
        }
        if select(&target) {
            *lock() = Some(Switched {
                previous: current_id,
                selected: target_id,
            });
        }
    });
}

/// Switches back to the source remembered by [`switch_to`], unless the user changed it since.
pub fn restore() {
    let Some(switched) = lock().take() else {
        return;
    };
    autoreleasepool(|_| {
        // SAFETY: returns a +1 reference or null.
        let current = unsafe { Retained::from_raw(TISCopyCurrentKeyboardInputSource()) };
        if current.as_deref().and_then(id).as_deref() != Some(switched.selected.as_str()) {
            return;
        }
        if let Some(previous) = enabled()
            .iter()
            .find(|s| id(s).as_deref() == Some(switched.previous.as_str()))
        {
            select(&previous);
        }
    });
}

/// The enabled input sources (layouts, input methods, palettes).
fn enabled() -> Retained<NSArray<AnyObject>> {
    // SAFETY: a null filter lists all enabled sources; the array is returned +1.
    unsafe { Retained::from_raw(TISCreateInputSourceList(std::ptr::null(), false)) }
        .unwrap_or_else(NSArray::new)
}

fn select(source: &AnyObject) -> bool {
    // SAFETY: `source` is a TISInputSourceRef from TIS.
    let status = unsafe { TISSelectInputSource(source) };
    if status != 0 {
        log::warn!("TISSelectInputSource failed: {status}");
    }
    status == 0
}

/// A property of `source`, borrowed from it (TIS "get" rule); `T` must match the property's type.
fn property<T>(source: &AnyObject, key: *const NSString) -> Option<&T> {
    // SAFETY: `source` is a TISInputSourceRef and `key` a TIS property key; the value lives as long
    // as the source.
    unsafe { TISGetInputSourceProperty(source, key).cast::<T>().as_ref() }
}

fn id(source: &AnyObject) -> Option<String> {
    // SAFETY: reading an immutable framework constant.
    let key = unsafe { kTISPropertyInputSourceID };
    property::<NSString>(source, key).map(NSString::to_string)
}

fn is_keyboard(source: &AnyObject) -> bool {
    // SAFETY: reading immutable framework constants.
    let (category_key, capable_key, keyboard) = unsafe {
        (
            kTISPropertyInputSourceCategory,
            kTISPropertyInputSourceIsSelectCapable,
            kTISCategoryKeyboardInputSource,
        )
    };
    // SAFETY: a framework constant string.
    let keyboard = unsafe { &*keyboard };
    let category = property::<NSString>(source, category_key);
    let capable = property::<NSNumber>(source, capable_key).is_some_and(NSNumber::as_bool);
    capable && category.is_some_and(|c| c.isEqualToString(keyboard))
}

/// `"en"` for a source whose first language is `en` or `en-…`.
fn primary_language(source: &AnyObject) -> Option<String> {
    // SAFETY: reading an immutable framework constant.
    let key = unsafe { kTISPropertyInputSourceLanguages };
    let languages = property::<NSArray<NSString>>(source, key)?;
    let first = languages.firstObject()?.to_string();
    first.split('-').next().map(str::to_owned)
}

fn lock() -> MutexGuard<'static, Option<Switched>> {
    match SWITCHED.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

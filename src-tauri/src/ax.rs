//! The `unsafe` boundary to the Accessibility API (AXUIElement): reading and setting the frame of
//! another app's focused window. Requires Accessibility permission ([`crate::macos::accessibility_trusted`]).

use std::ffi::c_void;

use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::NSString;

use crate::geometry::Rect;

type CFTypeRef = *const c_void;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

const AX_SUCCESS: i32 = 0;
const AX_VALUE_CGPOINT: u32 = 1;
const AX_VALUE_CGSIZE: u32 = 2;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        attribute: CFTypeRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: CFTypeRef,
        attribute: CFTypeRef,
        value: CFTypeRef,
    ) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> bool;
    fn CFRelease(object: CFTypeRef);
}

/// An owned CoreFoundation reference, released on drop.
struct Owned(CFTypeRef);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: we hold one retain on a non-null CF object.
        unsafe { CFRelease(self.0) }
    }
}

fn owned(ptr: CFTypeRef) -> Option<Owned> {
    (!ptr.is_null()).then_some(Owned(ptr))
}

fn attribute(name: &str) -> Retained<NSString> {
    NSString::from_str(name)
}

/// The focused window of a running app.
pub struct Window(Owned);

impl Window {
    /// The focused window of process `pid`, if it has one.
    pub fn focused(pid: i32) -> Result<Self, String> {
        autoreleasepool(|_| {
            // SAFETY: AX calls with valid arguments; the copied value is owned (Create/Copy rule).
            unsafe {
                let app = owned(AXUIElementCreateApplication(pid)).ok_or("no such app")?;
                let mut window: CFTypeRef = std::ptr::null();
                let name = attribute("AXFocusedWindow");
                let err = AXUIElementCopyAttributeValue(
                    app.0,
                    Retained::as_ptr(&name).cast(),
                    &mut window,
                );
                if err != AX_SUCCESS {
                    return Err("The app in front has no window".to_owned());
                }
                owned(window)
                    .map(Window)
                    .ok_or_else(|| "The app in front has no window".to_owned())
            }
        })
    }

    fn get<T: Default>(&self, name: &str, kind: u32) -> Result<T, String> {
        autoreleasepool(|_| {
            let name_ns = attribute(name);
            let mut value: CFTypeRef = std::ptr::null();
            // SAFETY: valid element and attribute; `T` matches `kind` (CGPoint / CGSize).
            unsafe {
                let err = AXUIElementCopyAttributeValue(
                    (self.0).0,
                    Retained::as_ptr(&name_ns).cast(),
                    &mut value,
                );
                let value = owned(value).filter(|_| err == AX_SUCCESS);
                let value = value.ok_or_else(|| format!("could not read the window's {name}"))?;
                let mut out = T::default();
                if AXValueGetValue(value.0, kind, (&raw mut out).cast()) {
                    Ok(out)
                } else {
                    Err(format!("could not read the window's {name}"))
                }
            }
        })
    }

    fn set<T>(&self, name: &str, kind: u32, value: &T) -> Result<(), String> {
        autoreleasepool(|_| {
            let name_ns = attribute(name);
            // SAFETY: `T` matches `kind`; the created AXValue is released after use.
            unsafe {
                let value = owned(AXValueCreate(kind, (value as *const T).cast()))
                    .ok_or("could not create an AX value")?;
                let err = AXUIElementSetAttributeValue(
                    (self.0).0,
                    Retained::as_ptr(&name_ns).cast(),
                    value.0,
                );
                if err == AX_SUCCESS {
                    Ok(())
                } else {
                    Err(format!("the app refused to change its window ({err})"))
                }
            }
        })
    }

    /// The window's frame in global top-left-origin points.
    pub fn frame(&self) -> Result<Rect, String> {
        let p: CGPoint = self.get("AXPosition", AX_VALUE_CGPOINT)?;
        let s: CGSize = self.get("AXSize", AX_VALUE_CGSIZE)?;
        Ok(Rect {
            x: p.x,
            y: p.y,
            w: s.width,
            h: s.height,
        })
    }

    /// Moves and resizes the window. Size, position, then size again: an app may clamp the size
    /// to the screen it is still on, or refuse to move a window that would stick out.
    pub fn set_frame(&self, r: Rect) -> Result<(), String> {
        let size = CGSize {
            width: r.w,
            height: r.h,
        };
        let pos = CGPoint { x: r.x, y: r.y };
        self.set("AXSize", AX_VALUE_CGSIZE, &size)?;
        self.set("AXPosition", AX_VALUE_CGPOINT, &pos)?;
        self.set("AXSize", AX_VALUE_CGSIZE, &size)
    }
}

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// Icon edge in pixels: 64pt at 2x.
const ICON_PX: f64 = 128.0;

/// Prefix of an icon key that names a uniform type instead of a file path.
pub const TYPE_PREFIX: &str = "type:";

/// Icons as PNG data URLs, cached for the lifetime of the process. A key is a file path (the
/// file's icon, e.g. an app's) or `type:<uniform type id>` (that type's icon).
#[derive(Default)]
pub struct IconCache(Mutex<HashMap<String, String>>);

impl IconCache {
    pub fn get(&self, path: &str) -> Result<String, String> {
        if let Some(hit) = self.lock().get(path) {
            return Ok(hit.clone());
        }
        let url = render(path).ok_or_else(|| format!("no icon for {path}"))?;
        self.lock().insert(path.to_owned(), url.clone());
        Ok(url)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        match self.0.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

fn render(key: &str) -> Option<String> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        let image = match key.strip_prefix(TYPE_PREFIX) {
            // Deprecated in favor of `iconForContentType`, which would pull in the
            // UniformTypeIdentifiers bindings for this one call; it still accepts type ids.
            #[allow(deprecated)]
            Some(uti) => workspace.iconForFileType(&NSString::from_str(uti)),
            None => workspace.iconForFile(&NSString::from_str(key)),
        };
        let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(ICON_PX, ICON_PX));
        // SAFETY: `rect` is a valid pointer for the duration of the call; no hints are passed.
        let cg_image =
            unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
        let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg_image);
        // SAFETY: an empty properties dictionary is valid for PNG.
        let png = unsafe {
            rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
        }?;
        let encoded = base64::engine::general_purpose::STANDARD.encode(png.to_vec());
        Some(format!("data:image/png;base64,{encoded}"))
    })
}

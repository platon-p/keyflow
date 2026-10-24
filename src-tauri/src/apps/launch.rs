use std::path::Path;

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSString, NSURL};

/// Opens the app at `path`, or brings it to the front if it is already running.
pub fn launch(path: &str) -> Result<(), String> {
    if !Path::new(path).is_dir() {
        return Err(format!("Could not open app: {path} no longer exists"));
    }
    autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let config = NSWorkspaceOpenConfiguration::configuration();
        config.setActivates(true);
        NSWorkspace::sharedWorkspace()
            .openApplicationAtURL_configuration_completionHandler(&url, &config, None);
    });
    Ok(())
}

/// If the app at `path` is the frontmost app, asks it to hide (like ⌘H) and returns `true`.
pub fn hide_if_frontmost(path: &str) -> bool {
    autoreleasepool(|_| {
        let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
            return false;
        };
        let Some(front_path) = front.bundleURL().and_then(|url| url.path()) else {
            return false;
        };
        // Canonical paths: e.g. Safari runs from a cryptex but is indexed under /Applications.
        let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => a == b,
        };
        if !same(Path::new(&front_path.to_string()), Path::new(path)) {
            return false;
        }
        // Not `hide()`'s result: it can report `false` although the app does hide (the request is
        // asynchronous), and falling back to launching would bring the app right back.
        if !front.hide() {
            log::warn!("hide request for {path} reported failure");
        }
        true
    })
}

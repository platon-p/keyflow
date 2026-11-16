use std::path::Path;

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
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

fn same_path(a: &Path, b: &Path) -> bool {
    // Canonical paths: e.g. Safari runs from a cryptex but is indexed under /Applications.
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn bundle_path(app: &NSRunningApplication) -> Option<String> {
    Some(app.bundleURL()?.path()?.to_string())
}

/// Marks the app commands whose bundle is currently running.
pub fn mark_running(commands: &mut [keyflow_plugin::Command]) {
    autoreleasepool(|_| {
        let paths: Vec<_> = NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter_map(|app| bundle_path(&app))
            .collect();
        for command in commands {
            if let Some(path) = command.file.as_deref() {
                command.running = paths
                    .iter()
                    .any(|running| same_path(Path::new(running), Path::new(path)));
            }
        }
    });
}

/// Hides every running instance of the app at `path` (like ⌘H). Errors if it isn't running.
pub fn hide(path: &str) -> Result<(), String> {
    autoreleasepool(|_| {
        let running: Vec<_> = NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| {
                bundle_path(app).is_some_and(|p| same_path(Path::new(&p), Path::new(path)))
            })
            .collect();
        if running.is_empty() {
            return Err("The app isn't running".to_owned());
        }
        for app in running {
            app.hide();
        }
        Ok(())
    })
}

/// If the app at `path` is the frontmost app, asks it to hide (like ⌘H) and returns `true`.
pub fn hide_if_frontmost(path: &str) -> bool {
    autoreleasepool(|_| {
        let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
            return false;
        };
        let Some(front_path) = bundle_path(&front) else {
            return false;
        };
        if !same_path(Path::new(&front_path), Path::new(path)) {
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

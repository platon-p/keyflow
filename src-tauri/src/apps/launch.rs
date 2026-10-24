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

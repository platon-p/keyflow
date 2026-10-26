use std::collections::HashSet;
use std::path::{Path, PathBuf};

use objc2::rc::autoreleasepool;
use objc2_foundation::{NSFileManager, NSString};

use crate::AppEntry;

pub fn default_roots() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(Path::new(&home).join("Applications"));
    }
    roots
}

/// Finds `.app` bundles directly in each root and one folder level below
/// (`Foo.app`, `Vendor/Foo.app`, `Utilities/Foo.app`). Never descends into bundles.
/// Sorted by name, case-insensitive.
pub fn scan(roots: &[PathBuf]) -> Vec<AppEntry> {
    let mut bundles = Vec::new();
    for root in roots {
        for entry in read_dir(root) {
            if is_app_bundle(&entry) {
                bundles.push(entry);
            } else if entry.is_dir() {
                bundles.extend(read_dir(&entry).into_iter().filter(|p| is_app_bundle(p)));
            }
        }
    }

    let mut seen = HashSet::new();
    let mut apps: Vec<AppEntry> = autoreleasepool(|_| {
        let fm = NSFileManager::defaultManager();
        bundles
            .into_iter()
            .filter_map(|path| {
                let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
                if !seen.insert(canonical) {
                    return None;
                }
                let path = path.to_str()?.to_owned();
                let name = fm.displayNameAtPath(&NSString::from_str(&path)).to_string();
                Some(AppEntry { name, path })
            })
            .collect()
    });
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

fn read_dir(dir: &Path) -> Vec<PathBuf> {
    match std::fs::read_dir(dir) {
        Ok(entries) => entries.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => Vec::new(),
    }
}

fn is_app_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "app") && path.is_dir()
}

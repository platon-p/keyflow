//! Installed applications: discovery, launching and icons. Exposed to search by the Apps plugin.

mod launch;
mod scan;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub use keyflow_macos::icon::{IconCache, TYPE_PREFIX as ICON_TYPE_PREFIX};
pub use launch::{hide, hide_if_frontmost, launch};

use crate::plugins::{Plugins, Usage};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppEntry {
    /// Display name as Finder shows it (localized, without `.app`).
    pub name: String,
    /// Absolute path to the `.app` bundle. Doubles as the entry's id.
    pub path: String,
}

/// The in-memory app index. Rescanned in the background on startup and on every panel show.
/// Each refresh also prunes stale usage entries.
#[derive(Default)]
pub struct AppIndex {
    entries: RwLock<Arc<Vec<AppEntry>>>,
    scanning: AtomicBool,
}

impl AppIndex {
    pub fn snapshot(&self) -> Arc<Vec<AppEntry>> {
        match self.entries.read() {
            Ok(entries) => entries.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Rescans in a background thread and emits `index-updated` if the set of apps changed.
    pub fn refresh(&self, app: &AppHandle) {
        if self.scanning.swap(true, Ordering::AcqRel) {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let fresh = scan::scan(&scan::default_roots());
            let index = tauri::Manager::state::<AppIndex>(&app);
            let changed = {
                let mut entries = match index.entries.write() {
                    Ok(e) => e,
                    Err(poisoned) => poisoned.into_inner(),
                };
                let changed = **entries != fresh;
                if changed {
                    *entries = Arc::new(fresh);
                }
                changed
            };
            index.scanning.store(false, Ordering::Release);
            let plugins = tauri::Manager::state::<Plugins>(&app);
            tauri::Manager::state::<Usage>(&app).prune(|id| plugins.exists(id));
            if changed {
                let _ = app.emit("index-updated", ());
            }
        });
    }
}

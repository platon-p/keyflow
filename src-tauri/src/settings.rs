//! User settings saved in `settings.json` in the app config dir.
//!
//! Read once at startup; every change is written right away (instant apply, no Save button).
//! A missing, unreadable, corrupt or newer-format file just means defaults.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::plugins::command_id;

const FILE_NAME: &str = "settings.json";
/// v1 stored hidden apps by bundle path (`hiddenApps`); v2 hides commands of any plugin.
const VERSION: u32 = 2;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    /// The launcher hotkey as `global-hotkey` parses it (e.g. `alt+Space`); `None` = default.
    #[serde(default)]
    pub hotkey: Option<String>,
    /// Ids of commands excluded from search results.
    #[serde(default)]
    pub hidden_commands: BTreeSet<String>,
    /// Ids of plugins whose commands are all excluded from search results.
    #[serde(default)]
    pub disabled_plugins: BTreeSet<String>,
    /// Global shortcuts: command id → spec (`control+alt+KeyT`).
    #[serde(default)]
    pub command_shortcuts: BTreeMap<String, String>,
    /// Keyboard layout to switch to when root search opens; `None` = leave it alone.
    #[serde(default)]
    pub layout_on_open: Option<Layout>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    En,
    Ru,
}

impl Layout {
    /// The input source language code.
    pub fn language(self) -> &'static str {
        match self {
            Layout::En => "en",
            Layout::Ru => "ru",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    #[serde(flatten)]
    data: Data,
    /// v1 only.
    #[serde(default, skip_serializing)]
    hidden_apps: BTreeSet<String>,
}

pub struct Settings {
    path: Option<PathBuf>,
    data: Mutex<Data>,
}

impl Settings {
    pub fn load(app: &AppHandle) -> Self {
        let path = match app.path().app_config_dir() {
            Ok(dir) => Some(dir.join(FILE_NAME)),
            Err(err) => {
                log::warn!("no config dir, settings won't persist: {err}");
                None
            }
        };
        let data = path.as_deref().and_then(read).unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    /// Runs `f` with a read view of the settings.
    pub fn with<R>(&self, f: impl FnOnce(&Data) -> R) -> R {
        f(&self.lock())
    }

    /// Changes the settings with `f` and saves them if `f` returns `true`.
    pub fn update(&self, f: impl FnOnce(&mut Data) -> bool) {
        let mut data = self.lock();
        if f(&mut data) {
            self.write(&data);
        }
    }

    fn write(&self, data: &Data) {
        let Some(path) = &self.path else {
            return;
        };
        let file = File {
            version: VERSION,
            data: data.clone(),
            hidden_apps: BTreeSet::new(),
        };
        let result = serde_json::to_vec_pretty(&file)
            .map_err(std::io::Error::other)
            .and_then(|json| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, json)?;
                std::fs::rename(&tmp, path)
            });
        if let Err(err) = result {
            log::warn!("could not save settings to {}: {err}", path.display());
        }
    }

    fn lock(&self) -> MutexGuard<'_, Data> {
        match self.data.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

fn read(path: &Path) -> Option<Data> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
        Err(err) => {
            log::warn!("could not read {}: {err}", path.display());
            return None;
        }
    };
    match serde_json::from_slice::<File>(&bytes) {
        Ok(file) if file.version == VERSION => Some(file.data),
        Ok(File {
            version: 1,
            mut data,
            hidden_apps,
        }) => {
            data.hidden_commands = hidden_apps
                .iter()
                .map(|path| command_id(keyflow_apps::ID, path))
                .collect();
            Some(data)
        }
        Ok(file) => {
            log::warn!("ignoring {} with version {}", path.display(), file.version);
            None
        }
        Err(err) => {
            log::warn!("ignoring unreadable {}: {err}", path.display());
            None
        }
    }
}

//! The Apps plugin: one command per installed app (see `crate::apps` for discovery).

use std::path::Path;

use tauri::{AppHandle, Manager};

use super::{Command, Plugin, command_id};
use crate::apps::{self, AppIndex};

pub const ID: &str = "apps";

pub struct AppsPlugin;

impl Plugin for AppsPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Apps"
    }

    fn commands(&self, app: &AppHandle) -> Vec<Command> {
        app.state::<AppIndex>()
            .snapshot()
            .iter()
            .map(|entry| Command {
                id: command_id(ID, &entry.path),
                title: entry.name.clone(),
                subtitle: "Application",
                icon: entry.path.clone(),
                file: Some(entry.path.clone()),
                actions: Vec::new(),
            })
            .collect()
    }

    fn run(&self, _app: &AppHandle, key: &str) -> Result<(), String> {
        apps::launch(key)
    }

    /// The shortcut toggles: an app already in front is hidden (⌘H) instead of opened.
    fn run_from_shortcut(&self, app: &AppHandle, key: &str) -> Result<bool, String> {
        let hid = apps::hide_if_frontmost(key);
        if cfg!(debug_assertions) {
            eprintln!("[keyflow] shortcut for {key}: {}", if hid { "hide" } else { "open" });
        }
        if hid {
            return Ok(false);
        }
        self.run(app, key).map(|()| true)
    }

    fn exists(&self, key: &str) -> bool {
        Path::new(key).exists()
    }

    fn open_title(&self) -> &'static str {
        "Open application"
    }
}

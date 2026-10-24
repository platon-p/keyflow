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

    fn exists(&self, key: &str) -> bool {
        Path::new(key).exists()
    }

    fn open_title(&self) -> &'static str {
        "Open application"
    }
}

//! The Apps plugin: one command per installed app, discovered by [`AppIndex`].

mod index;
mod launch;
mod scan;

use std::path::Path;

use tauri::{AppHandle, Manager};

use keyflow_plugin::{Action, After, Command, Plugin, command_id, default_actions};

pub use index::{AppEntry, AppIndex};
pub use launch::mark_running;

pub const ID: &str = "apps";

/// Hides the running app (⌘H).
const HIDE: &str = "hide";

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
                shortcut: None,
                running: false,
                card: None,
            })
            .collect()
    }

    fn run(&self, _app: &AppHandle, key: &str) -> Result<(), String> {
        launch::launch(key)
    }

    /// The shortcut toggles: an app already in front is hidden (⌘H) instead of opened.
    fn run_from_shortcut(&self, app: &AppHandle, key: &str) -> Result<bool, String> {
        if launch::hide_if_frontmost(key) {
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

    fn actions(&self, _key: &str) -> Vec<Action> {
        let mut actions = default_actions(self.open_title());
        actions.insert(
            1,
            Action {
                id: HIDE,
                title: "Hide application",
                shortcut: Some("super+KeyH"),
                group: 0,
            },
        );
        actions
    }

    fn run_action(&self, _app: &AppHandle, key: &str, action: &str) -> Result<After, String> {
        match action {
            HIDE => launch::hide(key).map(|()| After::HidePanel),
            other => Err(format!("unknown action {other:?}")),
        }
    }
}

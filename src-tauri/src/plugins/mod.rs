//! The plugin platform: plugins contribute commands; search ranks the commands of all enabled
//! plugins together and running one is delegated back to its plugin.
//!
//! Built-in plugins are Rust modules implementing [`Plugin`]. A command id is `<plugin>:<key>`;
//! the key means something only to its plugin (a bundle path, a pane name, …).

pub mod apps;
mod history;
mod rank;
mod system_settings;
mod usage;

use serde::Serialize;
use tauri::AppHandle;

pub use history::History;
pub use rank::rank;
pub use usage::{Usage, now_secs};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    /// `<plugin>:<key>`, unique.
    pub id: String,
    pub title: String,
    /// The kind of command, shown next to the title (e.g. "Application").
    pub subtitle: &'static str,
    /// Icon key for `app_icon`: a bundle path or `type:<uniform type id>`.
    pub icon: String,
    /// A file the row can be dragged out as (apps only).
    pub file: Option<String>,
}

pub trait Plugin: Send + Sync {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    /// The plugin's current commands, sorted by title.
    fn commands(&self, app: &AppHandle) -> Vec<Command>;
    /// Runs the command with this key (the id without the `<plugin>:` prefix).
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String>;
    /// Whether a command with this key may still exist; usage of gone commands is dropped.
    fn exists(&self, key: &str) -> bool;
}

/// Builds the id of `plugin`'s command `key`.
pub fn command_id(plugin: &str, key: &str) -> String {
    format!("{plugin}:{key}")
}

/// Managed state: all plugins, in the order the Settings window lists them.
pub struct Plugins {
    list: Vec<Box<dyn Plugin>>,
}

impl Plugins {
    pub fn builtin() -> Self {
        Self {
            list: vec![
                Box::new(apps::AppsPlugin),
                Box::new(system_settings::SystemSettingsPlugin::new()),
            ],
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn Plugin> {
        self.list.iter().map(Box::as_ref)
    }

    fn find<'a>(&self, id: &'a str) -> Result<(&dyn Plugin, &'a str), String> {
        let (plugin, key) = id
            .split_once(':')
            .ok_or_else(|| format!("invalid command id {id:?}"))?;
        let plugin = self
            .iter()
            .find(|p| p.id() == plugin)
            .ok_or_else(|| format!("no plugin for command {id:?}"))?;
        Ok((plugin, key))
    }

    pub fn run(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let (plugin, key) = self.find(id)?;
        plugin.run(app, key)
    }

    pub fn exists(&self, id: &str) -> bool {
        self.find(id).is_ok_and(|(plugin, key)| plugin.exists(key))
    }

    /// Commands of the plugins for which `include` holds, merged and sorted by title.
    pub fn commands(&self, app: &AppHandle, include: impl Fn(&str) -> bool) -> Vec<Command> {
        let mut all: Vec<Command> = self
            .iter()
            .filter(|p| include(p.id()))
            .flat_map(|p| p.commands(app))
            .collect();
        all.sort_by_cached_key(|c| c.title.to_lowercase());
        all
    }
}

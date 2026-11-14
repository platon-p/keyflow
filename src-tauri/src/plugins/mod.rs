//! The plugin platform: plugins contribute commands; search ranks the commands of all enabled
//! plugins together and running one is delegated back to its plugin.
//!
//! Built-in plugins are crates in `src-tauri/plugins/` implementing [`Plugin`] (`keyflow-plugin`);
//! they reach the app only through its [`keyflow_plugin::Host`] (`crate::host`).

mod history;
mod keyflow;
mod rank;
mod usage;

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

pub use history::{History, Origin};
pub use keyflow_plugin::{
    Action, After, CONFIGURE, Command, DISABLE, Plugin, command_id, now_secs,
};
pub use rank::{rank, rank_associated};
pub use usage::Usage;

/// Added after every command's own actions, below a divider.
const CONFIGURE_ACTION: Action = Action {
    id: CONFIGURE,
    title: "Configure command",
    shortcut: Some("shift+super+Comma"),
    group: 1,
};

/// The `open-view` event: a command asks the panel to show one of its views.
#[derive(Debug, Clone, Serialize)]
pub struct OpenView<'a> {
    pub view: &'a str,
    /// What the view is about (e.g. the quicklink to edit).
    pub id: Option<&'a str>,
}

/// Managed state: all plugins, in the order the Settings window lists them.
pub struct Plugins {
    list: Vec<Box<dyn Plugin>>,
}

impl Plugins {
    pub fn builtin(
        quicklinks: Arc<keyflow_quicklinks::Quicklinks>,
        rates: Arc<keyflow_calculator::Rates>,
    ) -> Self {
        Self {
            list: vec![
                Box::new(keyflow::KeyflowPlugin),
                Box::new(keyflow_calculator::CalculatorPlugin::new(rates)),
                Box::new(keyflow_apps::AppsPlugin),
                Box::new(keyflow_system_settings::SystemSettingsPlugin::default()),
                Box::new(keyflow_clipboard::ClipboardPlugin),
                Box::new(keyflow_emojis::EmojisPlugin),
                Box::new(keyflow_notes::NotesPlugin),
                Box::new(keyflow_quicklinks::QuicklinksPlugin::new(quicklinks)),
                Box::new(keyflow_qr::QrPlugin),
                Box::new(keyflow_image_search::ImageSearchPlugin),
                Box::new(keyflow_window_management::WindowManagementPlugin),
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

    /// Runs command `id`; returns whether it counts as a run (see [`Plugin::run_from_shortcut`],
    /// [`Plugin::records_usage`]).
    pub fn run(&self, app: &AppHandle, id: &str, origin: &Origin) -> Result<bool, String> {
        let (plugin, key) = self.find(id)?;
        let ran = match origin {
            Origin::Panel { .. } => plugin.run(app, key).map(|()| true),
            Origin::Shortcut => plugin.run_from_shortcut(app, key),
        }?;
        Ok(ran && plugin.records_usage())
    }

    /// The query-specific commands of the plugins for which `include` holds (see
    /// [`Plugin::query_commands`]).
    pub fn query_commands(
        &self,
        app: &AppHandle,
        query: &str,
        include: impl Fn(&str) -> bool,
    ) -> Vec<Command> {
        self.iter()
            .filter(|p| include(p.id()))
            .flat_map(|p| {
                p.query_commands(app, query).into_iter().map(move |mut c| {
                    let key = c.id.split_once(':').map_or("", |(_, key)| key);
                    c.actions = p.actions(key);
                    c
                })
            })
            .collect()
    }

    /// Whether command `id` opens a panel view instead of finishing (see [`Plugin::opens_view`]).
    pub fn opens_view(&self, id: &str) -> bool {
        self.find(id)
            .is_ok_and(|(plugin, key)| plugin.opens_view(key))
    }

    /// Runs plugin-specific `action` of command `id`.
    pub fn run_action(&self, app: &AppHandle, id: &str, action: &str) -> Result<After, String> {
        let (plugin, key) = self.find(id)?;
        plugin.run_action(app, key, action)
    }

    pub fn exists(&self, id: &str) -> bool {
        self.find(id).is_ok_and(|(plugin, key)| plugin.exists(key))
    }

    /// Commands of the plugins for which `include` holds, merged and sorted by title.
    pub fn commands(&self, app: &AppHandle, include: impl Fn(&str) -> bool) -> Vec<Command> {
        let mut all: Vec<Command> = self
            .iter()
            .filter(|p| include(p.id()))
            .flat_map(|p| {
                p.commands(app).into_iter().map(move |mut c| {
                    let key = c.id.split_once(':').map_or("", |(_, key)| key);
                    c.actions = p.actions(key);
                    c.actions.push(CONFIGURE_ACTION);
                    c
                })
            })
            .collect();
        all.sort_by_cached_key(|c| c.title.to_lowercase());
        all
    }
}

/// Rescans the installed apps; afterwards prunes usage of gone commands and, if the apps changed,
/// asks the panel to search again.
pub fn refresh_apps(app: &AppHandle) {
    let handle = app.clone();
    app.state::<keyflow_apps::AppIndex>()
        .refresh(app, move |changed| {
            let plugins = handle.state::<Plugins>();
            handle.state::<Usage>().prune(|id| plugins.exists(id));
            if changed {
                let _ = handle.emit("index-updated", ());
            }
        });
}

/// Runs command `id` and records successful panel runs in usage and all runs in the run log.
pub fn run(app: &AppHandle, plugins: &Plugins, id: &str, origin: Origin) -> Result<(), String> {
    // Only successful runs count.
    if plugins.run(app, id, &origin)? {
        if matches!(origin, Origin::Panel { .. }) {
            app.state::<Usage>().record(id);
        }
        app.state::<History>().append(id, &origin);
    }
    Ok(())
}

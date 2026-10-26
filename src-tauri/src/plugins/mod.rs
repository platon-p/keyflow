//! The plugin platform: plugins contribute commands; search ranks the commands of all enabled
//! plugins together and running one is delegated back to its plugin.
//!
//! Built-in plugins are Rust modules implementing [`Plugin`]. A command id is `<plugin>:<key>`;
//! the key means something only to its plugin (a bundle path, a pane name, …).

pub mod apps;
pub mod calculator;
pub mod clipboard;
pub mod emojis;
mod history;
mod qr;
pub mod quicklinks;
mod rank;
mod system_settings;
mod usage;
mod window_management;

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager};

pub use history::{History, Origin};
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
    /// What the actions popup (⌘K) offers; the first one is the default (↵). Filled by [`Plugins`].
    pub actions: Vec<Action>,
    /// Label of the command's global shortcut (e.g. `⌃⌥T`). Filled by search.
    pub shortcut: Option<String>,
    /// Shown as a full-width card instead of a row (a calculation's answer).
    pub card: Option<Card>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    /// Left half, e.g. the expression.
    pub question: String,
    /// Right half, e.g. the answer.
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Action {
    /// [`OPEN`], [`DISABLE`] or a plugin-specific id.
    pub id: &'static str,
    pub title: &'static str,
    /// Key combo in global-hotkey format (`Enter`, `control+KeyX`).
    pub shortcut: Option<&'static str>,
    /// Actions are listed by group; the popup draws a divider where the group changes.
    pub group: u8,
}

/// Runs the command (the default action).
pub const OPEN: &str = "open";
/// Hides the command from search results.
pub const DISABLE: &str = "disable";
/// Opens Settings → Extensions on the command.
pub const CONFIGURE: &str = "configure";

/// Added after every command's own actions, below a divider.
const CONFIGURE_ACTION: Action = Action {
    id: CONFIGURE,
    title: "Configure command",
    shortcut: Some("shift+super+Comma"),
    group: 1,
};

pub trait Plugin: Send + Sync {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    /// The plugin's current commands, sorted by title.
    fn commands(&self, app: &AppHandle) -> Vec<Command>;
    /// Runs the command with this key (the id without the `<plugin>:` prefix).
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String>;
    /// Whether a command with this key may still exist; usage of gone commands is dropped.
    fn exists(&self, key: &str) -> bool;

    /// Commands for this query only, shown above the ranked results (e.g. a calculation's answer).
    fn query_commands(&self, _app: &AppHandle, _query: &str) -> Vec<Command> {
        Vec::new()
    }

    /// Whether running this plugin's commands counts in usage and the run log.
    fn records_usage(&self) -> bool {
        true
    }

    /// Whether running the command opens a panel view (the panel then stays open).
    fn opens_view(&self, _key: &str) -> bool {
        false
    }

    /// Runs the command from its global shortcut. Returns `false` if it did something else instead
    /// (e.g. hid an app that was already in front), which then isn't counted as a run.
    fn run_from_shortcut(&self, app: &AppHandle, key: &str) -> Result<bool, String> {
        self.run(app, key).map(|()| true)
    }

    /// Title of the default action of this plugin's commands.
    fn open_title(&self) -> &'static str {
        "Open command"
    }

    /// Runs a plugin-specific action (one of [`Plugin::actions`] other than [`OPEN`] / [`DISABLE`]).
    fn run_action(&self, _app: &AppHandle, _key: &str, action: &str) -> Result<After, String> {
        Err(format!("unknown action {action:?}"))
    }

    /// Actions offered for the command with this key, default first.
    fn actions(&self, _key: &str) -> Vec<Action> {
        default_actions(self.open_title())
    }
}

/// What the panel does after a plugin-specific action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    HidePanel,
    /// The action changed the commands or opened a view; the panel stays.
    KeepPanel,
}

/// The `open-view` event: a command asks the panel to show one of its views.
#[derive(Debug, Clone, Serialize)]
pub struct OpenView<'a> {
    pub view: &'static str,
    /// What the view is about (e.g. the quicklink to edit).
    pub id: Option<&'a str>,
}

/// The actions every command has: open (default, titled `open_title`) and disable.
pub fn default_actions(open_title: &'static str) -> Vec<Action> {
    vec![
        Action {
            id: OPEN,
            title: open_title,
            shortcut: Some("Enter"),
            group: 0,
        },
        Action {
            id: DISABLE,
            title: "Disable",
            shortcut: Some("control+KeyX"),
            group: 0,
        },
    ]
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
    pub fn builtin(quicklinks: Arc<quicklinks::Quicklinks>, rates: Arc<calculator::Rates>) -> Self {
        Self {
            list: vec![
                Box::new(calculator::CalculatorPlugin::new(rates)),
                Box::new(apps::AppsPlugin),
                Box::new(system_settings::SystemSettingsPlugin::new()),
                Box::new(clipboard::ClipboardPlugin),
                Box::new(emojis::EmojisPlugin),
                Box::new(quicklinks::QuicklinksPlugin::new(quicklinks)),
                Box::new(qr::QrPlugin),
                Box::new(window_management::WindowManagementPlugin),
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

/// Runs command `id` and, if it ran, records it in usage and the run log.
pub fn run(app: &AppHandle, plugins: &Plugins, id: &str, origin: Origin) -> Result<(), String> {
    // Only successful runs count.
    if plugins.run(app, id, &origin)? {
        app.state::<Usage>().record(id);
        app.state::<History>().append(id, &origin);
    }
    Ok(())
}

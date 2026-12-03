//! The plugin API: what a keyflow plugin implements ([`Plugin`]) and what it may ask of the app
//! ([`Host`]). Plugins depend only on this crate and `keyflow-macos`, never on the app or on each
//! other.
//!
//! A command id is `<plugin>:<key>`; the key means something only to its plugin (a bundle path, a
//! pane name, …).

use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager};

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
    /// Whether this application is currently running.
    pub running: bool,
    /// Shown as a full-width card instead of a row (a calculation's answer).
    pub card: Option<Card>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// Left half, e.g. the expression.
    pub question: String,
    /// Right half, e.g. the answer.
    pub answer: String,
    /// Unit or ISO currency code of a simple input amount, when recognizable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question_unit: Option<String>,
    /// Unit or ISO currency code of the result, when recognizable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer_unit: Option<String>,
    /// Provider's update time for the exchange rates used, in Unix seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_updated: Option<u64>,
    /// Fetch time for legacy cached rates without a provider update time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_fetched: Option<u64>,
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

/// Seconds since the Unix epoch (0 if the clock is before it).
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToastKind {
    Success,
    Failure,
}

/// What the app does for plugins. Any thread.
pub trait Host: Send + Sync {
    /// Shows the panel if it is hidden and opens the panel view `view` (about `id`, e.g. the
    /// quicklink to edit).
    fn open_view(&self, view: &str, id: Option<&str>) -> Result<(), String>;
    fn hide_panel(&self);
    /// The plugin's commands changed (e.g. exchange rates arrived): the panel searches again.
    fn commands_changed(&self);
    /// A short message near the bottom of the screen, shown over every app.
    fn toast(&self, kind: ToastKind, title: &str, message: Option<String>);
    /// Whether plugin `id` is enabled in Settings → Extensions.
    fn plugin_enabled(&self, id: &str) -> bool;
}

/// Managed state: the app's [`Host`], registered at startup.
pub struct HostState(pub Box<dyn Host>);

/// The app's [`Host`].
pub fn host(app: &AppHandle) -> &dyn Host {
    app.state::<HostState>().inner().0.as_ref()
}

//! The Quicklinks plugin: user-made links (name + URL or path), each one a command that opens its
//! link with the default handler. "Create Quicklink" and the Edit action open a form in the panel,
//! "Search Quicklinks" a list of just the quicklinks.
//!
//! Storage: `quicklinks.json` in the app data dir.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use keyflow_macos as macos;
use keyflow_plugin::{Action, After, Command, OPEN, Plugin, command_id, default_actions, host};

pub const ID: &str = "quicklinks";
const CREATE: &str = "create";
const SEARCH: &str = "search";
/// The panel view with the create / edit form.
const VIEW: &str = "quicklink";
/// The panel view listing the quicklinks (Search Quicklinks).
const LIST_VIEW: &str = "quicklinks";
const EDIT: &str = "edit";
const DELETE: &str = "delete";
/// Icon of Create Quicklink and of links without a favicon (drawn by the UI, `useIcon`).
const ICON: &str = "builtin:link";
/// Icon key prefix the UI resolves to the site's favicon.
const FAVICON_PREFIX: &str = "favicon:";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quicklink {
    pub id: String,
    pub name: String,
    /// As normalized by [`normalize_link`].
    pub link: String,
    #[serde(default)]
    pub application: Option<String>,
}

/// Managed state (shared with the plugin): the saved quicklinks.
pub struct Quicklinks {
    /// `None` without a data dir: quicklinks then live only for the session.
    file: Option<PathBuf>,
    list: Mutex<Vec<Quicklink>>,
}

impl Quicklinks {
    /// Loads `quicklinks.json` from `dir` (empty if missing or unreadable, logged).
    pub fn load(dir: Option<&Path>) -> Self {
        let file = dir.map(|d| d.join("quicklinks.json"));
        let list = file
            .as_deref()
            .and_then(|f| match std::fs::read(f) {
                Ok(bytes) => serde_json::from_slice(&bytes)
                    .inspect_err(|e| log::warn!("could not parse {}: {e}", f.display()))
                    .ok(),
                Err(_) => None,
            })
            .unwrap_or_default();
        Self {
            file,
            list: Mutex::new(list),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Quicklink>> {
        match self.list.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn persist(&self, list: &[Quicklink]) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let json = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, json)
            .and_then(|()| std::fs::rename(&tmp, file))
            .map_err(|e| format!("could not save quicklinks: {e}"))
    }

    pub fn get(&self, id: &str) -> Option<Quicklink> {
        self.lock().iter().find(|q| q.id == id).cloned()
    }

    /// Imports a stable source id once, without changing an existing quicklink.
    pub fn import(&self, id: &str, name: &str, link: &str) -> Result<bool, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Name is required".to_owned());
        }
        let link = normalize_link(link)?;
        let mut list = self.lock();
        if list.iter().any(|q| q.id == id) {
            return Ok(false);
        }
        let mut next = list.clone();
        next.push(Quicklink {
            id: id.to_owned(),
            name: name.to_owned(),
            link,
            application: None,
        });
        self.persist(&next)?;
        *list = next;
        Ok(true)
    }

    /// Creates (`id` = `None`) or updates a quicklink; returns whether it was created.
    pub fn save(
        &self,
        id: Option<&str>,
        name: &str,
        link: &str,
        application: Option<String>,
    ) -> Result<bool, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Name is required".to_owned());
        }
        let link = normalize_link(link)?;
        let mut list = self.lock();
        let mut next = list.clone();
        let created = match id {
            Some(id) => {
                let existing = next
                    .iter_mut()
                    .find(|q| q.id == id)
                    .ok_or("This quicklink no longer exists")?;
                existing.name = name.to_owned();
                existing.link = link;
                existing.application = application;
                false
            }
            None => {
                next.push(Quicklink {
                    id: new_id(&next),
                    name: name.to_owned(),
                    link,
                    application,
                });
                true
            }
        };
        self.persist(&next)?;
        *list = next;
        Ok(created)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let mut list = self.lock();
        let next: Vec<Quicklink> = list.iter().filter(|q| q.id != id).cloned().collect();
        self.persist(&next)?;
        *list = next;
        Ok(())
    }
}

/// A short id unique among `list`, from the current time.
fn new_id(list: &[Quicklink]) -> String {
    let mut n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    loop {
        let id = format!("{n:x}");
        if list.iter().all(|q| q.id != id) {
            return id;
        }
        n += 1;
    }
}

/// The link as stored: paths (`/…`, `~/…`) and URLs with a scheme as typed (trimmed), anything
/// else (`example.com/x`, `localhost:3000`) gets `https://`.
pub fn normalize_link(link: &str) -> Result<String, String> {
    let link = link.trim();
    if link.is_empty() {
        return Err("Link is required".to_owned());
    }
    if link.starts_with('/') || link.starts_with('~') || has_scheme(link) {
        return Ok(link.to_owned());
    }
    Ok(format!("https://{link}"))
}

/// `scheme:` per RFC 3986, but not `host:port`.
fn has_scheme(link: &str) -> bool {
    let Some((scheme, rest)) = link.split_once(':') else {
        return false;
    };
    let valid = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let port = rest
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    valid && !port
}

/// Looks up the current system handler without fixing it in the saved quicklink.
pub fn default_application(link: &str) -> Option<String> {
    let link = normalize_link(link).ok()?;
    let target = if let Some(rest) = link.strip_prefix('~') {
        format!("{}{rest}", std::env::var("HOME").ok()?)
    } else {
        link
    };
    macos::default_application(&target, target.starts_with('/'))
}

fn open(link: &str, application: Option<&str>) -> Result<(), String> {
    if let Some(application) = application {
        let target = if let Some(rest) = link.strip_prefix('~') {
            format!(
                "{}{rest}",
                std::env::var("HOME").map_err(|e| e.to_string())?
            )
        } else {
            link.to_owned()
        };
        let status = std::process::Command::new("/usr/bin/open")
            .args(["-a", application, "--", &target])
            .status()
            .map_err(|e| e.to_string())?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!("could not open {link} with {application}"))
        };
    }
    if let Some(rest) = link.strip_prefix('~') {
        let home = std::env::var("HOME").map_err(|e| e.to_string())?;
        return macos::open_path(&format!("{home}{rest}"));
    }
    if link.starts_with('/') {
        return macos::open_path(link);
    }
    macos::open_url(link)
}

/// Whether command `id` is a saved quicklink (not Create / Search Quicklinks).
pub fn is_link(id: &str) -> bool {
    id.strip_prefix(ID)
        .and_then(|rest| rest.strip_prefix(':'))
        .is_some_and(|key| key != CREATE && key != SEARCH)
}

fn icon(link: &str) -> String {
    if link.starts_with("https://") || link.starts_with("http://") {
        format!("{FAVICON_PREFIX}{link}")
    } else {
        ICON.to_owned()
    }
}

pub struct QuicklinksPlugin {
    quicklinks: Arc<Quicklinks>,
}

impl QuicklinksPlugin {
    pub fn new(quicklinks: Arc<Quicklinks>) -> Self {
        Self { quicklinks }
    }

    fn open_view(
        &self,
        app: &AppHandle,
        view: &'static str,
        id: Option<&str>,
    ) -> Result<(), String> {
        host(app).open_view(view, id)
    }
}

impl Plugin for QuicklinksPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Quicklinks"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        let create = Command {
            id: command_id(ID, CREATE),
            title: "Create Quicklink".to_owned(),
            subtitle: "Quicklinks",
            icon: ICON.to_owned(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            running: false,
            card: None,
        };
        let search = Command {
            id: command_id(ID, SEARCH),
            title: "Search Quicklinks".to_owned(),
            ..create.clone()
        };
        let links = self.quicklinks.lock().clone();
        [create, search]
            .into_iter()
            .chain(links.into_iter().map(|q| Command {
                id: command_id(ID, &q.id),
                icon: icon(&q.link),
                title: q.name,
                subtitle: "Quicklink",
                file: None,
                actions: Vec::new(),
                shortcut: None,
                running: false,
                card: None,
            }))
            .collect()
    }

    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        match key {
            CREATE => return self.open_view(app, VIEW, None),
            SEARCH => return self.open_view(app, LIST_VIEW, None),
            _ => {}
        }
        let quicklink = self
            .quicklinks
            .get(key)
            .ok_or_else(|| format!("unknown quicklink {key:?}"))?;
        open(&quicklink.link, quicklink.application.as_deref())
    }

    fn exists(&self, key: &str) -> bool {
        key == CREATE || key == SEARCH || self.quicklinks.get(key).is_some()
    }

    fn opens_view(&self, key: &str) -> bool {
        key == CREATE || key == SEARCH
    }

    fn actions(&self, key: &str) -> Vec<Action> {
        if key == CREATE || key == SEARCH {
            return default_actions("Open command");
        }
        vec![
            Action {
                id: OPEN,
                title: "Open Quicklink",
                shortcut: Some("Enter"),
                group: 0,
            },
            Action {
                id: EDIT,
                title: "Edit Quicklink",
                shortcut: Some("super+KeyE"),
                group: 0,
            },
            Action {
                id: DELETE,
                title: "Delete Quicklink",
                shortcut: Some("control+KeyX"),
                group: 0,
            },
        ]
    }

    fn run_action(&self, app: &AppHandle, key: &str, action: &str) -> Result<After, String> {
        match action {
            EDIT => self
                .open_view(app, VIEW, Some(key))
                .map(|()| After::KeepPanel),
            DELETE => {
                self.quicklinks.delete(key)?;
                host(app).commands_changed();
                Ok(After::KeepPanel)
            }
            other => Err(format!("unknown action {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_link;

    #[test]
    fn normalizes_links() {
        let n = |s: &str| normalize_link(s).unwrap();
        assert_eq!(n(" https://a.com/x "), "https://a.com/x");
        assert_eq!(n("a.com/x?q=1"), "https://a.com/x?q=1");
        assert_eq!(n("localhost:3000/x"), "https://localhost:3000/x");
        assert_eq!(n("mailto:me@a.com"), "mailto:me@a.com");
        assert_eq!(n("obsidian://open?vault=v"), "obsidian://open?vault=v");
        assert_eq!(n("~/Documents"), "~/Documents");
        assert_eq!(n("/Applications"), "/Applications");
        assert!(normalize_link("  ").is_err());
    }
}

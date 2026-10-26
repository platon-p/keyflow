//! The Emojis plugin: "Search Emojis" opens a grid of emojis in the panel; one is pasted into the
//! app in front or copied. The emoji stays on the clipboard, so Clipboard History records it.
//!
//! Data: the `emojis` crate (CLDR names and groups, GitHub shortcodes) and emojilib's keywords
//! (`resources/emoji-keywords.json`, MIT, v4.0.3: "like" → 👍). Storage: `emoji-recent.json`
//! (recently used) in the app data dir.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use emojis::{Emoji, EmojiVersion, Group};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::{Command, OpenView, Plugin, command_id};
use crate::panel;
use keyflow_macos as macos;
use keyflow_macos::pasteboard::{self, Contents};

pub const ID: &str = "emojis";
const SEARCH: &str = "search";
/// The panel view the Search command opens.
const VIEW: &str = "emojis";
/// Icon drawn by the UI (`useIcon`).
const ICON: &str = "builtin:emoji";
/// How many recently used emojis are kept.
const RECENT_LIMIT: usize = 16;

/// Managed state: recently used emojis, newest first.
pub struct Emojis {
    /// `None` without a data dir: the list then lives only for the session.
    file: Option<PathBuf>,
    recent: Mutex<Vec<String>>,
    /// The newest emoji version this macOS draws.
    max_version: EmojiVersion,
}

impl Emojis {
    /// Loads `emoji-recent.json` from `dir` (empty if missing or unreadable, logged).
    pub fn load(dir: Option<&Path>) -> Self {
        let file = dir.map(|d| d.join("emoji-recent.json"));
        let recent = file
            .as_deref()
            .and_then(|f| match std::fs::read(f) {
                Ok(bytes) => serde_json::from_slice(&bytes)
                    .inspect_err(|e| log::warn!("could not parse {}: {e}", f.display()))
                    .ok(),
                Err(_) => None,
            })
            .unwrap_or_default();
        let (major, minor) = macos::os_version();
        Self {
            file,
            recent: Mutex::new(recent),
            max_version: supported_version(major, minor),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<String>> {
        match self.recent.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn remember(&self, emoji: &str) {
        let mut recent = self.lock();
        push_recent(&mut recent, emoji, RECENT_LIMIT);
        let Some(file) = &self.file else {
            return;
        };
        let saved = serde_json::to_vec(&*recent)
            .map_err(|e| e.to_string())
            .and_then(|json| {
                let tmp = file.with_extension("json.tmp");
                std::fs::write(&tmp, json)
                    .and_then(|()| std::fs::rename(&tmp, file))
                    .map_err(|e| e.to_string())
            });
        if let Err(err) = saved {
            log::warn!("could not save recent emojis: {err}");
        }
    }
}

/// The newest emoji version macOS `major.minor` ships glyphs for (from Apple's release notes).
fn supported_version(major: isize, minor: isize) -> EmojiVersion {
    let version = match (major, minor) {
        (..14, _) | (14, ..4) => (15, 0),
        (14, _) | (15, ..4) => (15, 1),
        (15..26, _) | (26, ..4) => (16, 0),
        _ => (17, 0),
    };
    EmojiVersion::new(version.0, version.1)
}

/// Moves `emoji` to the front of `recent`, keeping at most `limit`.
fn push_recent(recent: &mut Vec<String>, emoji: &str, limit: usize) {
    recent.retain(|e| e != emoji);
    recent.insert(0, emoji.to_owned());
    recent.truncate(limit);
}

/// Search keywords per emoji, keyed by the `emojis` crate's form of the emoji.
type Keywords = HashMap<&'static str, Vec<String>>;

/// emojilib's keywords, parsed on first use (empty if the bundled file is broken, logged).
fn keywords() -> &'static Keywords {
    static KEYWORDS: OnceLock<Keywords> = OnceLock::new();
    KEYWORDS.get_or_init(|| {
        let raw: HashMap<String, Vec<String>> =
            serde_json::from_str(include_str!("../../resources/emoji-keywords.json"))
                .inspect_err(|e| log::warn!("could not parse emoji keywords: {e}"))
                .unwrap_or_default();
        raw.into_iter()
            // The same emoji may be written with or without variation selectors.
            .filter_map(|(emoji, words)| Some((emojis::get(&emoji)?.as_str(), words)))
            .collect()
    })
}

/// Emojis matching `query` (lowercase, trimmed, non-empty): name prefix first, then a word of the
/// name, a shortcode or a keyword starting with it, then a substring; Unicode order within each.
fn search<'a>(
    all: impl Iterator<Item = &'a Emoji>,
    query: &str,
    keywords: &Keywords,
) -> Vec<&'a Emoji> {
    let rank = |e: &Emoji| {
        let name = e.name();
        let words = || {
            e.shortcodes().chain(
                keywords
                    .get(e.as_str())
                    .into_iter()
                    .flatten()
                    .map(String::as_str),
            )
        };
        if name.starts_with(query) {
            Some(0)
        } else if name
            .split(|c: char| !c.is_alphanumeric())
            .chain(words())
            .any(|w| w.starts_with(query))
        {
            Some(1)
        } else if name.contains(query) || words().any(|w| w.contains(query)) {
            Some(2)
        } else {
            None
        }
    };
    let mut found: Vec<(u8, &Emoji)> = all.filter_map(|e| Some((rank(e)?, e))).collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, e)| e).collect()
}

#[derive(Debug, Serialize)]
pub struct Section {
    /// Empty for search results.
    title: &'static str,
    emojis: Vec<Item>,
}

#[derive(Debug, Serialize)]
pub struct Item {
    emoji: &'static str,
    name: &'static str,
}

impl From<&'static Emoji> for Item {
    fn from(e: &'static Emoji) -> Self {
        Self {
            emoji: e.as_str(),
            name: e.name(),
        }
    }
}

fn group_title(group: Group) -> &'static str {
    match group {
        Group::SmileysAndEmotion => "Smileys & Emotion",
        Group::PeopleAndBody => "People & Body",
        Group::AnimalsAndNature => "Animals & Nature",
        Group::FoodAndDrink => "Food & Drink",
        Group::TravelAndPlaces => "Travel & Places",
        Group::Activities => "Activities",
        Group::Objects => "Objects",
        Group::Symbols => "Symbols",
        Group::Flags => "Flags",
    }
}

/// The grid for `query`: recently used and the groups when empty, else one section of matches.
pub fn grid(app: &AppHandle, query: &str) -> Vec<Section> {
    let state = app.state::<Emojis>();
    let max = state.max_version;
    let supported = move |e: &&'static Emoji| e.emoji_version() <= max;
    let query = query.trim().to_lowercase();
    if !query.is_empty() {
        let emojis = search(emojis::iter().filter(supported), &query, keywords());
        return vec![Section {
            title: "",
            emojis: emojis.into_iter().map(Item::from).collect(),
        }];
    }
    let recent: Vec<Item> = state
        .lock()
        .iter()
        .filter_map(|e| emojis::get(e))
        .map(Item::from)
        .collect();
    let mut sections = Vec::new();
    if !recent.is_empty() {
        sections.push(Section {
            title: "Recently Used",
            emojis: recent,
        });
    }
    sections.extend(Group::iter().map(|group| Section {
        title: group_title(group),
        emojis: group.emojis().filter(supported).map(Item::from).collect(),
    }));
    sections
}

/// Puts `emoji` on the clipboard as an ordinary copy (the clipboard monitor records it) and
/// remembers it as recently used.
fn put_on_pasteboard(app: &AppHandle, emoji: &str) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let contents = Contents::Text(emoji.to_owned());
    app.run_on_main_thread(move || {
        let _ = tx.send(pasteboard::write(&contents));
    })
    .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?;
    app.state::<Emojis>().remember(emoji);
    Ok(())
}

/// Copies `emoji` and hides the panel.
pub fn copy(app: &AppHandle, emoji: &str) -> Result<(), String> {
    put_on_pasteboard(app, emoji)?;
    panel::hide(app);
    Ok(())
}

/// Copies `emoji`, hides the panel and pastes it into the app in front with ⌘V. Without
/// Accessibility permission it only copies, asks macOS for the permission and returns `false` (the
/// panel stays open so the view can say so).
pub fn paste(app: &AppHandle, emoji: &str) -> Result<bool, String> {
    put_on_pasteboard(app, emoji)?;
    if !macos::accessibility_trusted(true) {
        return Ok(false);
    }
    panel::hide(app);
    std::thread::spawn(|| {
        // Let the panel go and the previous app take the keyboard back.
        std::thread::sleep(Duration::from_millis(120));
        macos::post_paste(None, false);
    });
    Ok(true)
}

pub struct EmojisPlugin;

impl Plugin for EmojisPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Emojis"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        vec![Command {
            id: command_id(ID, SEARCH),
            title: "Search Emojis".to_owned(),
            subtitle: "Emojis",
            icon: ICON.to_owned(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            card: None,
        }]
    }

    /// Opens the grid in the panel (showing the panel first when it's hidden, e.g. from the
    /// command's global shortcut).
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        if key != SEARCH {
            return Err(format!("unknown Emojis command {key:?}"));
        }
        if !panel::is_visible(app) {
            panel::show(app);
        }
        let view = OpenView {
            view: VIEW,
            id: None,
        };
        app.emit("open-view", view).map_err(|e| e.to_string())
    }

    fn opens_view(&self, _key: &str) -> bool {
        true
    }

    fn exists(&self, key: &str) -> bool {
        key == SEARCH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(query: &str) -> Vec<&'static str> {
        search(emojis::iter(), query, keywords())
            .into_iter()
            .map(Emoji::as_str)
            .collect()
    }

    #[test]
    fn name_prefix_ranks_above_word_and_substring_matches() {
        let hearts = found("heart");
        let position = |e: &str| hearts.iter().position(|h| *h == e);
        // "heart suit" (name prefix) before "red heart" (a word).
        let suit = position("♥️").unwrap();
        let red = position("❤️").unwrap();
        assert!(suit < red);
        assert!(found("thumbsup").contains(&"👍"), "shortcodes match");
        assert!(found("like").contains(&"👍"), "emojilib keywords match");
        assert!(found("zzzqqq").is_empty());
    }

    #[test]
    fn recent_moves_a_reused_emoji_to_the_front_and_keeps_the_limit() {
        let mut recent = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        push_recent(&mut recent, "c", 3);
        assert_eq!(recent, ["c", "a", "b"]);
        push_recent(&mut recent, "d", 3);
        assert_eq!(recent, ["d", "c", "a"]);
    }
}

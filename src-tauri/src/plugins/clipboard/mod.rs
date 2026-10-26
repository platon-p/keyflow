//! The Clipboard plugin: records what is copied (text, images, files) and shows the history in a
//! panel view, from which an item is pasted into the app in front or copied again.
//!
//! Storage: `clipboard.sqlite` and `clipboard-images/*.png` in the app data dir. Nothing leaves the
//! machine.

mod favicon;
mod store;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::{Command, Plugin, command_id, now_secs};
use crate::panel;
use crate::settings::Settings;
use keyflow_macos as macos;
use keyflow_macos::drag_out::Payload;
use keyflow_macos::pasteboard::{self, Contents};
use store::{Item, Kind, NewItem, Store};

pub const ID: &str = "clipboard";
const HISTORY: &str = "history";
/// The panel view the History command opens.
pub const VIEW: &str = "clipboard";
/// Icon drawn by the UI (`useIcon`).
const ICON: &str = "builtin:clipboard";

const POLL_INTERVAL: Duration = Duration::from_millis(500);
/// Most items a list returns.
const LIST_LIMIT: usize = 300;
/// Emitted when the history changed (new copy, pin, delete).
const UPDATED_EVENT: &str = "clipboard-updated";

/// Managed state.
pub struct Clipboard {
    store: Option<Mutex<Store>>,
    images: PathBuf,
    favicons: favicon::Favicons,
    /// Pasteboard change count last seen by the monitor.
    seen: AtomicIsize,
}

impl Clipboard {
    /// Opens the history in `dir`. If the database can't be opened, nothing is recorded (logged).
    pub fn open(dir: &std::path::Path) -> Self {
        let images = dir.join("clipboard-images");
        let store = std::fs::create_dir_all(&images)
            .map_err(|e| e.to_string())
            .and_then(|()| Store::open(&dir.join("clipboard.sqlite")).map_err(|e| e.to_string()));
        let store = match store {
            Ok(store) => Some(Mutex::new(store)),
            Err(err) => {
                log::warn!("clipboard history disabled: {err}");
                None
            }
        };
        Self {
            store,
            images,
            favicons: favicon::Favicons::new(dir.join("clipboard-favicons")),
            seen: AtomicIsize::new(-1),
        }
    }

    /// A Clipboard that records nothing (no data dir).
    pub fn disabled() -> Self {
        Self {
            store: None,
            images: PathBuf::new(),
            favicons: favicon::Favicons::new(std::env::temp_dir().join("keyflow-favicons")),
            seen: AtomicIsize::new(-1),
        }
    }

    fn store(&self) -> Result<MutexGuard<'_, Store>, String> {
        let store = self
            .store
            .as_ref()
            .ok_or("Clipboard history is unavailable")?;
        Ok(match store.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        })
    }

    fn remove_image(&self, name: Option<String>) {
        if let Some(name) = name
            && let Err(err) = std::fs::remove_file(self.images.join(&name))
        {
            log::warn!("could not remove clipboard image {name}: {err}");
        }
    }
}

fn hash_of(kind: Kind, bytes: &[u8]) -> i64 {
    let mut hasher = DefaultHasher::new();
    (kind as u8).hash(&mut hasher);
    bytes.hash(&mut hasher);
    hasher.finish() as i64
}

/// Starts watching the pasteboard: every [`POLL_INTERVAL`] the change count is checked on the main
/// thread and new contents are stored. Also prunes old items at start.
pub fn start_monitor(app: &AppHandle) {
    let clipboard = app.state::<Clipboard>();
    if clipboard.store.is_none() {
        return;
    }
    if let Ok(store) = clipboard.store() {
        match store.prune(now_secs()) {
            Ok(images) => images
                .into_iter()
                .for_each(|i| clipboard.remove_image(Some(i))),
            Err(err) => log::warn!("could not prune clipboard history: {err}"),
        }
    }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(POLL_INTERVAL);
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || check(&handle));
        }
    });
}

/// Main thread: records the pasteboard contents if they changed since the last check.
fn check(app: &AppHandle) {
    let clipboard = app.state::<Clipboard>();
    let count = pasteboard::change_count();
    let previous = clipboard.seen.swap(count, Ordering::AcqRel);
    // The first check only takes the current state as the baseline.
    if previous == count || previous == -1 {
        return;
    }
    // Disabling the plugin in Settings → Extensions also stops recording.
    if app
        .state::<Settings>()
        .with(|s| s.disabled_plugins.contains(ID))
    {
        return;
    }
    let Some(contents) = pasteboard::read() else {
        return;
    };
    let (source_name, source_path) = pasteboard::source_app();
    // Hashing, image files and the database off the main thread.
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(err) = record(&app, contents, source_name, source_path) {
            log::warn!("could not record clipboard item: {err}");
        }
    });
}

fn record(
    app: &AppHandle,
    contents: Contents,
    source_name: Option<String>,
    source_path: Option<String>,
) -> Result<(), String> {
    let clipboard = app.state::<Clipboard>();
    let mut item = NewItem {
        kind: Kind::Text,
        text: None,
        image: None,
        width: None,
        height: None,
        bytes: None,
        hash: 0,
        source_name,
        source_path,
    };
    let mut png = None;
    match contents {
        Contents::Text(text) => {
            item.hash = hash_of(Kind::Text, text.as_bytes());
            item.text = Some(text);
        }
        Contents::Files(files) => {
            let joined = files.join("\n");
            item.kind = Kind::Files;
            item.hash = hash_of(Kind::Files, joined.as_bytes());
            item.text = Some(joined);
        }
        Contents::Image {
            png: bytes,
            width,
            height,
        } => {
            item.kind = Kind::Image;
            item.hash = hash_of(Kind::Image, &bytes);
            item.width = Some(width);
            item.height = Some(height);
            item.bytes = Some(bytes.len() as i64);
            item.image = Some(format!("{:016x}.png", item.hash as u64));
            png = Some(bytes);
        }
    }
    let store = clipboard.store()?;
    let is_new = store.find(item.hash).map_err(|e| e.to_string())?.is_none();
    if let (true, Some(png), Some(name)) = (is_new, png, &item.image) {
        std::fs::write(clipboard.images.join(name), png).map_err(|e| e.to_string())?;
    }
    store.add(&item, now_secs()).map_err(|e| e.to_string())?;
    drop(store);
    let _ = app.emit(UPDATED_EVENT, ());
    Ok(())
}

// --- For the view (Tauri commands) ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    id: i64,
    /// "text" | "image" | "files"
    kind: &'static str,
    /// One line: first line of text, file name(s), "Image 1280×720".
    title: String,
    source_name: Option<String>,
    /// Bundle path of the source app, for its icon.
    source_path: Option<String>,
    /// Unix seconds.
    copied: u64,
    pinned: bool,
    /// Set when the item is a single web link (the UI shows the site's favicon).
    url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    id: i64,
    kind: &'static str,
    text: Option<String>,
    files: Vec<String>,
    /// PNG data URL.
    image: Option<String>,
    width: Option<i64>,
    height: Option<i64>,
    bytes: Option<i64>,
    source_name: Option<String>,
    source_path: Option<String>,
    created: u64,
    copied: u64,
    pinned: bool,
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "text",
        Kind::Image => "image",
        Kind::Files => "files",
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The text if it is exactly one http(s) link.
fn link(item: &Item) -> Option<String> {
    if item.kind != Kind::Text {
        return None;
    }
    let text = item.text.as_deref()?.trim();
    let is_link = (text.starts_with("https://") || text.starts_with("http://"))
        && !text.contains(char::is_whitespace);
    is_link.then(|| text.to_owned())
}

fn title(item: &Item) -> String {
    let text = item.text.as_deref().unwrap_or("");
    match item.kind {
        Kind::Text => {
            let line = text
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("");
            line.chars().take(200).collect()
        }
        Kind::Files => {
            let files: Vec<&str> = text.lines().collect();
            match files.as_slice() {
                [one] => file_name(one).to_owned(),
                [first, rest @ ..] => format!("{} and {} more", file_name(first), rest.len()),
                [] => String::new(),
            }
        }
        Kind::Image => format!(
            "Image {}×{}",
            item.width.unwrap_or(0),
            item.height.unwrap_or(0)
        ),
    }
}

pub fn list(app: &AppHandle, query: &str) -> Result<Vec<Summary>, String> {
    let clipboard = app.state::<Clipboard>();
    let items = clipboard
        .store()?
        .list(query.trim(), LIST_LIMIT)
        .map_err(|e| e.to_string())?;
    Ok(items
        .into_iter()
        .map(|item| Summary {
            url: link(&item),
            id: item.id,
            kind: kind_name(item.kind),
            title: title(&item),
            source_name: item.source_name,
            source_path: item.source_path,
            copied: item.copied,
            pinned: item.pinned,
        })
        .collect())
}

fn get(clipboard: &Clipboard, id: i64) -> Result<Item, String> {
    clipboard
        .store()?
        .get(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "This item is no longer in the history".to_owned())
}

pub fn detail(app: &AppHandle, id: i64) -> Result<Detail, String> {
    let clipboard = app.state::<Clipboard>();
    let item = get(&clipboard, id)?;
    let image = match &item.image {
        Some(name) => {
            let png = std::fs::read(clipboard.images.join(name)).map_err(|e| e.to_string())?;
            let encoded = base64::engine::general_purpose::STANDARD.encode(png);
            Some(format!("data:image/png;base64,{encoded}"))
        }
        None => None,
    };
    let files = match item.kind {
        Kind::Files => item
            .text
            .as_deref()
            .unwrap_or("")
            .lines()
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    };
    Ok(Detail {
        id: item.id,
        kind: kind_name(item.kind),
        text: (item.kind == Kind::Text)
            .then(|| item.text.clone())
            .flatten(),
        files,
        image,
        width: item.width,
        height: item.height,
        bytes: item.bytes,
        source_name: item.source_name,
        source_path: item.source_path,
        created: item.created,
        copied: item.copied,
        pinned: item.pinned,
    })
}

fn contents(clipboard: &Clipboard, item: &Item) -> Result<Contents, String> {
    let text = item.text.clone().unwrap_or_default();
    Ok(match item.kind {
        Kind::Text => Contents::Text(text),
        Kind::Files => Contents::Files(text.lines().map(str::to_owned).collect()),
        Kind::Image => {
            let name = item.image.as_deref().ok_or("The image is missing")?;
            let png = std::fs::read(clipboard.images.join(name)).map_err(|e| e.to_string())?;
            Contents::Image {
                png,
                width: item.width.unwrap_or(0),
                height: item.height.unwrap_or(0),
            }
        }
    })
}

/// Puts item `id` on the pasteboard (on the main thread) and, if `move_to_top`, marks it as just
/// copied. Returns the item's kind.
fn put_on_pasteboard(app: &AppHandle, id: i64, move_to_top: bool) -> Result<Kind, String> {
    let clipboard = app.state::<Clipboard>();
    let item = get(&clipboard, id)?;
    let contents = contents(&clipboard, &item)?;
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(pasteboard::write(&contents));
    })
    .map_err(|e| e.to_string())?;
    let count = rx.recv().map_err(|e| e.to_string())?;
    // Our own write isn't a new copy.
    clipboard.seen.store(count, Ordering::Release);
    if move_to_top {
        clipboard
            .store()?
            .touch(id, now_secs())
            .map_err(|e| e.to_string())?;
        let _ = app.emit(UPDATED_EVENT, ());
    }
    Ok(item.kind)
}

/// Copies item `id` and hides the panel.
pub fn copy(app: &AppHandle, id: i64) -> Result<(), String> {
    put_on_pasteboard(app, id, true)?;
    panel::hide(app);
    Ok(())
}

/// Copies item `id` and pastes it into the app in front with ⌘V, hiding the panel first unless
/// `keep_open` (then ⌘V is sent to that app's process directly, and the panel keeps the keyboard).
/// `separate`: a text item is preceded by a typed space (successive keep-open pastes).
/// A keep-open paste leaves the history order alone, so the next item to paste stays where it was.
/// Without Accessibility permission it only copies, asks macOS for the permission and returns
/// `false` (the panel stays open so the view can say so).
pub fn paste(app: &AppHandle, id: i64, keep_open: bool, separate: bool) -> Result<bool, String> {
    let kind = put_on_pasteboard(app, id, !keep_open)?;
    if !macos::accessibility_trusted(true) {
        return Ok(false);
    }
    let space_first = separate && kind == Kind::Text;
    if keep_open {
        let pid = pasteboard::frontmost_pid().ok_or("No app to paste into")?;
        macos::post_paste(Some(pid), space_first);
        return Ok(true);
    }
    panel::hide(app);
    std::thread::spawn(move || {
        // Let the panel go and the previous app take the keyboard back.
        std::thread::sleep(Duration::from_millis(120));
        macos::post_paste(None, space_first);
    });
    Ok(true)
}

/// Data URL of the site icon for a link item's `url`. Blocking (network).
pub fn favicon(app: &AppHandle, url: &str) -> Result<String, String> {
    app.state::<Clipboard>().favicons.get(url)
}

/// What dragging item `id` out of the panel carries: its text, its files, or its image file.
pub fn drag_payload(app: &AppHandle, id: i64) -> Result<Payload, String> {
    let clipboard = app.state::<Clipboard>();
    let item = get(&clipboard, id)?;
    let text = item.text.unwrap_or_default();
    Ok(match item.kind {
        Kind::Text => Payload::Text(text),
        Kind::Files => Payload::Files(text.lines().map(str::to_owned).collect()),
        Kind::Image => {
            let name = item.image.ok_or("The image is missing")?;
            let path = clipboard.images.join(name);
            Payload::Files(vec![path.to_string_lossy().into_owned()])
        }
    })
}

pub fn set_pinned(app: &AppHandle, id: i64, pinned: bool) -> Result<(), String> {
    app.state::<Clipboard>()
        .store()?
        .set_pinned(id, pinned)
        .map_err(|e| e.to_string())?;
    let _ = app.emit(UPDATED_EVENT, ());
    Ok(())
}

pub fn delete(app: &AppHandle, id: i64) -> Result<(), String> {
    let clipboard = app.state::<Clipboard>();
    let image = clipboard.store()?.delete(id).map_err(|e| e.to_string())?;
    clipboard.remove_image(image);
    let _ = app.emit(UPDATED_EVENT, ());
    Ok(())
}

// --- Plugin ---

pub struct ClipboardPlugin;

impl Plugin for ClipboardPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Clipboard"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        vec![Command {
            id: command_id(ID, HISTORY),
            title: "Clipboard History".to_owned(),
            subtitle: "Clipboard",
            icon: ICON.to_owned(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            card: None,
        }]
    }

    /// Opens the history view in the panel (showing the panel first when it's hidden, e.g. from the
    /// command's global shortcut).
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        if key != HISTORY {
            return Err(format!("unknown clipboard command {key:?}"));
        }
        if !panel::is_visible(app) {
            panel::show(app);
        }
        let view = super::OpenView {
            view: VIEW,
            id: None,
        };
        app.emit("open-view", view).map_err(|e| e.to_string())
    }

    fn opens_view(&self, _key: &str) -> bool {
        true
    }

    fn exists(&self, key: &str) -> bool {
        key == HISTORY
    }
}

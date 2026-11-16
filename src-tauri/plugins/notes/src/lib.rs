//! The Notes plugin: markdown notes edited in their own floating window. "Create Note" opens the
//! window on a new note, "Manage Notes" lists the notes in the panel.
//!
//! The Notes window (label `notes`, declared by the app: `tauri.conf.json`, capability, HTML entry)
//! is a regular window created hidden at startup; this plugin shows/hides it and keeps its
//! always-on-top setting and frame in `notes-window.json`. Notes are `.md` files in `notes/` in
//! the app data dir (see [`store`]).

pub mod store;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow, Window, WindowEvent,
};

use keyflow_plugin::{Command, Plugin, command_id, host};
use store::Store;
pub use store::{Note, Summary};

pub const ID: &str = "notes";
const CREATE: &str = "create";
const MANAGE: &str = "manage";
/// The panel view Manage Notes opens.
const VIEW: &str = "notes";
/// Icon drawn by the UI (`useIcon`).
const ICON: &str = "builtin:note";
/// Label of the Notes window.
pub const WINDOW: &str = "notes";
/// Sent to the window with [`Open`] when it should show a note.
const OPEN_EVENT: &str = "notes-open";
/// Sent to the window after it was hidden, so it saves the note.
const HIDDEN_EVENT: &str = "notes-hidden";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WindowState {
    always_on_top: bool,
    /// Logical points; `None` until the window is first moved or resized.
    frame: Option<Frame>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            always_on_top: true,
            frame: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Frame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Managed state: the notes and the window's saved state.
pub struct Notes {
    store: Store,
    /// `notes-window.json`; `None` without a data dir (the state then lives for the session).
    window_file: Option<PathBuf>,
    window: Mutex<WindowState>,
}

impl Notes {
    /// Uses `<dir>/notes/` and loads `<dir>/notes-window.json` (defaults if missing or unreadable,
    /// logged).
    pub fn load(dir: Option<&Path>) -> Self {
        let window_file = dir.map(|d| d.join("notes-window.json"));
        let window = window_file
            .as_deref()
            .and_then(|f| match std::fs::read(f) {
                Ok(bytes) => serde_json::from_slice(&bytes)
                    .inspect_err(|e| log::warn!("could not parse {}: {e}", f.display()))
                    .ok(),
                Err(_) => None,
            })
            .unwrap_or_default();
        Self {
            store: Store::new(dir.map(|d| d.join("notes"))),
            window_file,
            window: Mutex::new(window),
        }
    }

    fn lock(&self) -> MutexGuard<'_, WindowState> {
        match self.window.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Changes the window state and writes it if it changed.
    fn update_window(&self, change: impl FnOnce(&mut WindowState)) {
        let mut state = self.lock();
        let before = *state;
        change(&mut state);
        if *state == before {
            return;
        }
        let Some(file) = &self.window_file else {
            return;
        };
        let saved = serde_json::to_vec(&*state)
            .map_err(|e| e.to_string())
            .and_then(|json| {
                let tmp = file.with_extension("json.tmp");
                std::fs::write(&tmp, json)
                    .and_then(|()| std::fs::rename(&tmp, file))
                    .map_err(|e| e.to_string())
            });
        if let Err(err) = saved {
            log::warn!("could not save the notes window state: {err}");
        }
    }
}

fn notes(app: &AppHandle) -> tauri::State<'_, Notes> {
    app.state::<Notes>()
}

fn window(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window(WINDOW)
        .ok_or_else(|| "the Notes window is missing".to_owned())
}

/// Applies the saved always-on-top setting and frame to the (hidden) window. Startup.
pub fn init(app: &AppHandle) -> Result<(), String> {
    let window = window(app)?;
    let state = *notes(app).lock();
    window
        .set_always_on_top(state.always_on_top)
        .map_err(|e| e.to_string())?;
    if let Some(frame) = state.frame.filter(|f| on_a_screen(&window, f)) {
        window
            .set_size(LogicalSize::new(frame.width, frame.height))
            .and_then(|()| window.set_position(LogicalPosition::new(frame.x, frame.y)))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Whether the frame's top-left corner is on a connected screen (a display may be gone).
fn on_a_screen(window: &WebviewWindow, frame: &Frame) -> bool {
    window.available_monitors().is_ok_and(|monitors| {
        monitors.iter().any(|m| {
            let scale = m.scale_factor();
            let pos = m.position().to_logical::<f64>(scale);
            let size = m.size().to_logical::<f64>(scale);
            (pos.x..pos.x + size.width).contains(&frame.x)
                && (pos.y..pos.y + size.height).contains(&frame.y)
        })
    })
}

/// The Notes window's events (the app forwards them): closing only hides it; moving and resizing
/// are remembered.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if let Err(err) = hide(window.app_handle()) {
                log::warn!("could not hide the Notes window: {err}");
            }
        }
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => remember_frame(window),
        _ => {}
    }
}

fn remember_frame(window: &Window) {
    let frame = window.scale_factor().and_then(|scale| {
        let pos = window.outer_position()?.to_logical::<f64>(scale);
        let size = window.inner_size()?.to_logical::<f64>(scale);
        Ok(Frame {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
        })
    });
    match frame {
        Ok(frame) => notes(window.app_handle()).update_window(|s| s.frame = Some(frame)),
        Err(err) => log::warn!("could not read the Notes window frame: {err}"),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Open<'a> {
    id: &'a str,
    /// A new note: there is no file to read yet.
    is_new: bool,
}

/// Shows and focuses the Notes window on note `id`.
fn show(app: &AppHandle, id: &str, is_new: bool) -> Result<(), String> {
    let window = window(app)?;
    window
        .show()
        .and_then(|()| window.set_focus())
        .and_then(|()| window.emit_to(WINDOW, OPEN_EVENT, Open { id, is_new }))
        .map_err(|e| e.to_string())
}

/// Hides the panel and shows note `id` in the Notes window (Manage Notes → Open).
pub fn open(app: &AppHandle, id: &str) -> Result<(), String> {
    host(app).hide_panel();
    show(app, id, false)
}

/// Hides the Notes window; the window then saves its note.
pub fn hide(app: &AppHandle) -> Result<(), String> {
    let window = window(app)?;
    window
        .hide()
        .and_then(|()| window.emit_to(WINDOW, HIDDEN_EVENT, ()))
        .map_err(|e| e.to_string())
}

pub fn always_on_top(app: &AppHandle) -> bool {
    notes(app).lock().always_on_top
}

/// Keeps the Notes window above other apps' windows (or not), remembered.
pub fn set_always_on_top(app: &AppHandle, on: bool) -> Result<(), String> {
    window(app)?
        .set_always_on_top(on)
        .map_err(|e| e.to_string())?;
    notes(app).update_window(|s| s.always_on_top = on);
    Ok(())
}

pub fn list(app: &AppHandle, query: &str) -> Result<Vec<Summary>, String> {
    notes(app).store.list(query)
}

pub fn read(app: &AppHandle, id: &str) -> Result<Note, String> {
    notes(app).store.read(id)
}

/// Saves note `id`; blank content deletes it.
pub fn save(app: &AppHandle, id: &str, content: &str) -> Result<(), String> {
    notes(app).store.save(id, content)
}

pub fn delete(app: &AppHandle, id: &str) -> Result<(), String> {
    notes(app).store.delete(id)
}

pub struct NotesPlugin;

impl Plugin for NotesPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Notes"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        let create = Command {
            id: command_id(ID, CREATE),
            title: "Create Note".to_owned(),
            subtitle: "Notes",
            icon: ICON.to_owned(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            running: false,
            card: None,
        };
        let manage = Command {
            id: command_id(ID, MANAGE),
            title: "Manage Notes".to_owned(),
            ..create.clone()
        };
        vec![create, manage]
    }

    /// Create Note shows the window on a new note (the panel is hidden after the run); Manage
    /// Notes opens the list in the panel.
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        match key {
            CREATE => show(app, &notes(app).store.new_id(), true),
            MANAGE => host(app).open_view(VIEW, None),
            _ => Err(format!("unknown Notes command {key:?}")),
        }
    }

    fn opens_view(&self, key: &str) -> bool {
        key == MANAGE
    }

    fn exists(&self, key: &str) -> bool {
        key == CREATE || key == MANAGE
    }
}

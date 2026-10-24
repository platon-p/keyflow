//! Tauri commands. Keep them thin: delegate to the modules that own the behavior.
//! Typed wrappers live in `src/lib/ipc.ts`.

use std::borrow::Cow;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::apps::{self, AppEntry, AppIndex, IconCache, Usage};
use crate::hotkey::{self, Hotkey, HotkeyInfo};
use crate::macos::with_ns_window;
use crate::settings::Settings;
use crate::{drag, drag_out, panel, settings_window};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    request_id: u32,
    results: Vec<AppEntry>,
}

#[tauri::command]
pub async fn search(
    index: State<'_, AppIndex>,
    usage: State<'_, Usage>,
    settings: State<'_, Settings>,
    query: String,
    request_id: u32,
) -> Result<SearchResponse, String> {
    let all = index.snapshot();
    // Hidden apps go before ranking, so the result cap counts visible apps only.
    let entries = settings.with(|s| {
        if s.hidden_apps.is_empty() {
            Cow::Borrowed(all.as_slice())
        } else {
            Cow::Owned(
                all.iter()
                    .filter(|e| !s.hidden_apps.contains(&e.path))
                    .cloned()
                    .collect(),
            )
        }
    });
    let now = apps::now_secs();
    let results = usage.with(|u| {
        apps::rank(&entries, &query, |path| u.frecency(path, now))
            .into_iter()
            .cloned()
            .collect()
    });
    Ok(SearchResponse {
        request_id,
        results,
    })
}

#[tauri::command]
pub async fn launch(app: AppHandle, usage: State<'_, Usage>, path: String) -> Result<(), String> {
    apps::launch(&path)?;
    // Only successful launches count.
    usage.record(&path);
    panel::hide(&app);
    Ok(())
}

#[tauri::command]
pub async fn app_icon(icons: State<'_, IconCache>, path: String) -> Result<String, String> {
    icons.get(&path)
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    panel::hide(&app);
}

/// Runs `f` on the main thread (inline when already there, as sync commands are) and logs errors.
fn on_main(
    app: &AppHandle,
    what: &'static str,
    f: impl FnOnce(&AppHandle) -> Result<(), String> + Send + 'static,
) {
    let handle = app.clone();
    let result = app.run_on_main_thread(move || {
        if let Err(err) = f(&handle) {
            log::warn!("{what} failed: {err}");
        }
    });
    if let Err(err) = result {
        log::warn!("{what} failed: {err}");
    }
}

#[tauri::command]
pub fn drag_start(app: AppHandle) {
    on_main(&app, "drag_start", |app| {
        drag::start(app).map_err(|e| e.to_string())
    });
}

#[tauri::command]
pub fn drag_move(app: AppHandle) {
    on_main(&app, "drag_move", |app| {
        drag::update(app).map_err(|e| e.to_string())
    });
}

#[tauri::command]
pub fn drag_end(app: AppHandle) {
    on_main(&app, "drag_end", |app| {
        drag::end(app).map_err(|e| e.to_string())
    });
}

#[tauri::command]
pub fn reset_position(app: AppHandle) {
    on_main(&app, "reset_position", |app| {
        drag::reset(app).map_err(|e| e.to_string())
    });
}

#[tauri::command]
pub fn drag_app_out(app: AppHandle, path: String) {
    on_main(&app, "drag_app_out", move |app| {
        let window = panel::window(app).map_err(|e| e.to_string())?;
        with_ns_window(&window, |ns_window| drag_out::begin(ns_window, &path))
            .map_err(|e| e.to_string())?
    });
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    settings_window::open(&app);
}

#[tauri::command]
pub fn close_settings(app: AppHandle) {
    settings_window::close(&app);
}

#[tauri::command]
pub fn hotkey_info(hotkey: State<'_, Hotkey>) -> HotkeyInfo {
    hotkey.info()
}

// The hotkey commands are async so they run off the main thread: registering blocks on it.

#[tauri::command]
pub async fn set_hotkey(app: AppHandle, spec: String) -> Result<HotkeyInfo, String> {
    hotkey::set(&app, &spec)
}

#[tauri::command]
pub async fn pause_hotkey(app: AppHandle) {
    hotkey::pause(&app);
}

#[tauri::command]
pub async fn resume_hotkey(app: AppHandle) {
    hotkey::resume(&app);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsApp {
    name: String,
    path: String,
    hidden: bool,
}

/// All installed apps A–Z with their visibility in results.
#[tauri::command]
pub async fn settings_apps(
    index: State<'_, AppIndex>,
    settings: State<'_, Settings>,
) -> Result<Vec<SettingsApp>, String> {
    let entries = index.snapshot();
    Ok(settings.with(|s| {
        entries
            .iter()
            .map(|e| SettingsApp {
                name: e.name.clone(),
                path: e.path.clone(),
                hidden: s.hidden_apps.contains(&e.path),
            })
            .collect()
    }))
}

#[tauri::command]
pub async fn set_app_hidden(
    app: AppHandle,
    settings: State<'_, Settings>,
    path: String,
    hidden: bool,
) -> Result<(), String> {
    settings.update(|s| {
        if hidden {
            s.hidden_apps.insert(path)
        } else {
            s.hidden_apps.remove(&path)
        }
    });
    // The panel re-runs its query, so the app disappears (or comes back) right away.
    let _ = app.emit("index-updated", ());
    Ok(())
}

//! Tauri commands. Keep them thin: delegate to the modules that own the behavior.
//! Typed wrappers live in `src/lib/ipc.ts`.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::hotkey::{self, Hotkey, HotkeyInfo};
use crate::plugins::{self, Command, History, Origin, Plugins, Usage};
use crate::settings::{Layout, Settings};
use crate::{drag, panel, settings_window, toast};
use keyflow_macos::drag_out;
use keyflow_macos::icon::IconCache;
use keyflow_macos::with_ns_window;
use keyflow_quicklinks::{Quicklink, Quicklinks};

#[tauri::command]
pub fn process_id() -> u32 {
    std::process::id()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    request_id: u32,
    results: Vec<Command>,
}

#[tauri::command]
pub async fn search(
    app: AppHandle,
    plugins: State<'_, Plugins>,
    usage: State<'_, Usage>,
    settings: State<'_, Settings>,
    hotkey: State<'_, Hotkey>,
    query: String,
    request_id: u32,
) -> Result<SearchResponse, String> {
    // Disabled plugins and hidden commands go before ranking, so the result cap counts visible
    // commands only.
    let (disabled, commands) = settings.with(|s| {
        let mut commands = plugins.commands(&app, |p| !s.disabled_plugins.contains(p));
        commands.retain(|c| !s.hidden_commands.contains(&c.id));
        (s.disabled_plugins.clone(), commands)
    });
    // Query-specific commands (a calculation's answer) come first.
    let mut results = plugins.query_commands(&app, &query, |p| !disabled.contains(p));
    results.extend(ranked(
        &commands,
        &query,
        &usage,
        &hotkey,
        app.state::<History>().associated(&query).as_deref(),
    ));
    keyflow_apps::mark_running(&mut results);
    Ok(SearchResponse {
        request_id,
        results,
    })
}

/// `commands` matching `query`, best first, with their global shortcut labels.
fn ranked(
    commands: &[Command],
    query: &str,
    usage: &Usage,
    hotkey: &Hotkey,
    associated: Option<&str>,
) -> Vec<Command> {
    let now = plugins::now_secs();
    let mut results: Vec<Command> = usage.with(|u| {
        plugins::rank_associated(commands, query, |id| u.frecency(id, now), associated)
            .into_iter()
            .cloned()
            .collect()
    });
    let mut shortcuts = hotkey.command_labels();
    for command in &mut results {
        command.shortcut = shortcuts.remove(&command.id);
    }
    results
}

/// The saved quicklinks matching `query`, for the Search Quicklinks view (ranked like search).
#[tauri::command]
pub async fn search_quicklinks(
    app: AppHandle,
    plugins: State<'_, Plugins>,
    usage: State<'_, Usage>,
    hotkey: State<'_, Hotkey>,
    query: String,
    request_id: u32,
) -> Result<SearchResponse, String> {
    let mut commands = plugins.commands(&app, |p| p == keyflow_quicklinks::ID);
    commands.retain(|c| keyflow_quicklinks::is_link(&c.id));
    Ok(SearchResponse {
        request_id,
        results: ranked(&commands, &query, &usage, &hotkey, None),
    })
}

#[tauri::command]
pub async fn run_command(
    app: AppHandle,
    plugins: State<'_, Plugins>,
    id: String,
    query: String,
    position: u32,
) -> Result<(), String> {
    let origin = Origin::Panel {
        query: &query,
        position,
    };
    plugins::run(&app, &plugins, &id, origin)?;
    if !plugins.opens_view(&id) {
        panel::hide(&app);
    }
    Ok(())
}

/// Runs a non-default action of command `id` (the default one goes through [`run_command`]).
#[tauri::command]
pub async fn run_action(
    app: AppHandle,
    plugins: State<'_, Plugins>,
    settings: State<'_, Settings>,
    id: String,
    action: String,
) -> Result<(), String> {
    if action == plugins::CONFIGURE {
        // Opening Settings hides the panel.
        settings_window::open(&app);
        let _ = app.emit_to(settings_window::LABEL, "configure-command", id);
        return Ok(());
    }
    if action == plugins::DISABLE {
        settings.update(|s| s.hidden_commands.insert(id));
        // The panel stays open and re-runs its query without the command.
        let _ = app.emit("index-updated", ());
        return Ok(());
    }
    if plugins.run_action(&app, &id, &action)? == plugins::After::HidePanel {
        panel::hide(&app);
    }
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

#[tauri::command]
pub fn panel_preparation(app: AppHandle) -> Option<panel::Preparation> {
    panel::pending(&app)
}

#[tauri::command]
pub fn panel_ready(app: AppHandle, id: u32) {
    panel::ready(&app, id);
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
        let payload = drag_out::Payload::Files(vec![path]);
        with_ns_window(&window, |ns_window| drag_out::begin(ns_window, &payload))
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

/// Sets (`spec`) or removes (`null`) the global shortcut of command `id`; returns its new label.
#[tauri::command]
pub async fn set_command_shortcut(
    app: AppHandle,
    id: String,
    spec: Option<String>,
) -> Result<Option<String>, String> {
    hotkey::set_command(&app, &id, spec.as_deref())
}

#[tauri::command]
pub async fn pause_hotkey(app: AppHandle) {
    hotkey::pause(&app);
}

#[tauri::command]
pub async fn resume_hotkey(app: AppHandle) {
    hotkey::resume(&app);
}

#[tauri::command]
pub fn layout_on_open(settings: State<'_, Settings>) -> Option<Layout> {
    settings.with(|s| s.layout_on_open)
}

#[tauri::command]
pub fn set_layout_on_open(settings: State<'_, Settings>, layout: Option<Layout>) {
    settings.update(|s| std::mem::replace(&mut s.layout_on_open, layout) != layout);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionCommand {
    id: String,
    title: String,
    icon: String,
    hidden: bool,
    /// Global shortcut label, e.g. `⌃⌥T`.
    shortcut: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extension {
    id: &'static str,
    title: &'static str,
    enabled: bool,
    /// A–Z.
    commands: Vec<ExtensionCommand>,
}

/// Every plugin with its commands and their visibility in results, for the Settings window.
#[tauri::command]
pub async fn extensions(
    app: AppHandle,
    plugins: State<'_, Plugins>,
    settings: State<'_, Settings>,
    hotkey: State<'_, Hotkey>,
) -> Result<Vec<Extension>, String> {
    let mut shortcuts = hotkey.command_labels();
    Ok(settings.with(|s| {
        plugins
            .iter()
            .map(|p| Extension {
                id: p.id(),
                title: p.title(),
                enabled: !s.disabled_plugins.contains(p.id()),
                commands: p
                    .commands(&app)
                    .into_iter()
                    .map(|c| ExtensionCommand {
                        hidden: s.hidden_commands.contains(&c.id),
                        shortcut: shortcuts.remove(&c.id),
                        id: c.id,
                        title: c.title,
                        icon: c.icon,
                    })
                    .collect(),
            })
            .collect()
    }))
}

#[tauri::command]
pub async fn set_plugin_enabled(
    app: AppHandle,
    settings: State<'_, Settings>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    settings.update(|s| {
        if enabled {
            s.disabled_plugins.remove(&id)
        } else {
            s.disabled_plugins.insert(id)
        }
    });
    // The panel re-runs its query, so the change shows right away.
    let _ = app.emit("index-updated", ());
    Ok(())
}

#[tauri::command]
pub async fn set_command_hidden(
    app: AppHandle,
    settings: State<'_, Settings>,
    id: String,
    hidden: bool,
) -> Result<(), String> {
    settings.update(|s| {
        if hidden {
            s.hidden_commands.insert(id)
        } else {
            s.hidden_commands.remove(&id)
        }
    });
    let _ = app.emit("index-updated", ());
    Ok(())
}

// Clipboard history view.

#[tauri::command]
pub async fn clipboard_items(
    app: AppHandle,
    query: String,
) -> Result<Vec<keyflow_clipboard::Summary>, String> {
    keyflow_clipboard::list(&app, &query)
}

#[tauri::command]
pub async fn clipboard_item(app: AppHandle, id: i64) -> Result<keyflow_clipboard::Detail, String> {
    keyflow_clipboard::detail(&app, id)
}

/// Returns `false` when it only copied because Accessibility isn't granted yet.
#[tauri::command]
pub async fn clipboard_paste(
    app: AppHandle,
    id: i64,
    keep_open: bool,
    separate: bool,
) -> Result<bool, String> {
    keyflow_clipboard::paste(&app, id, keep_open, separate)
}

#[tauri::command]
pub async fn clipboard_copy(app: AppHandle, id: i64) -> Result<(), String> {
    keyflow_clipboard::copy(&app, id)
}

#[tauri::command]
pub async fn clipboard_pin(app: AppHandle, id: i64, pinned: bool) -> Result<(), String> {
    keyflow_clipboard::set_pinned(&app, id, pinned)
}

#[tauri::command]
pub async fn clipboard_delete(app: AppHandle, id: i64) -> Result<(), String> {
    keyflow_clipboard::delete(&app, id)
}

/// Starts a system drag of clipboard item `id` (text, its image file, or its files). Call while the
/// mouse button is down.
#[tauri::command]
pub fn clipboard_drag_out(app: AppHandle, id: i64) {
    on_main(&app, "clipboard_drag_out", move |app| {
        let payload = keyflow_clipboard::drag_payload(app, id)?;
        let window = panel::window(app).map_err(|e| e.to_string())?;
        with_ns_window(&window, |ns_window| drag_out::begin(ns_window, &payload))
            .map_err(|e| e.to_string())?
    });
}

/// Opens file-backed clipboard items in the system Quick Look preview.
#[tauri::command]
pub fn clipboard_quick_preview(app: AppHandle, id: i64) -> Result<(), String> {
    let keyflow_macos::drag_out::Payload::Files(paths) = keyflow_clipboard::drag_payload(&app, id)?
    else {
        return Err("Quick Preview is only available for files and images".to_owned());
    };
    if paths.is_empty() {
        return Err("No files to preview".to_owned());
    }
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Err(err) = panel::quick_preview(&handle, paths) {
            log::warn!("could not open Quick Preview: {err}");
        }
    })
    .map_err(|err| err.to_string())
}

/// Data URL of a link's site icon (fetched from the site, cached).
#[tauri::command]
pub async fn clipboard_favicon(app: AppHandle, url: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || keyflow_clipboard::favicon(&app, &url))
        .await
        .map_err(|e| e.to_string())?
}

// Emojis view.

#[tauri::command]
pub async fn emoji_grid(app: AppHandle, query: String) -> Vec<keyflow_emojis::Section> {
    keyflow_emojis::grid(&app, &query)
}

/// Returns `false` when it only copied because Accessibility isn't granted yet.
#[tauri::command]
pub async fn emoji_paste(app: AppHandle, emoji: String) -> Result<bool, String> {
    keyflow_emojis::paste(&app, &emoji)
}

#[tauri::command]
pub async fn emoji_copy(app: AppHandle, emoji: String) -> Result<(), String> {
    keyflow_emojis::copy(&app, &emoji)
}

#[tauri::command]
pub async fn quicklink(
    quicklinks: State<'_, Arc<Quicklinks>>,
    id: String,
) -> Result<Quicklink, String> {
    quicklinks
        .get(&id)
        .ok_or_else(|| "This quicklink no longer exists".to_owned())
}

#[tauri::command]
pub async fn quicklink_default_application(link: String) -> Option<String> {
    keyflow_quicklinks::default_application(&link)
}

#[tauri::command]
pub async fn search_quicklink_apps(
    index: State<'_, keyflow_apps::AppIndex>,
    query: String,
    default_name: String,
) -> Result<Vec<String>, String> {
    let mut entries: Vec<Command> = index
        .snapshot()
        .iter()
        .map(|app| Command {
            id: app.path.clone(),
            title: app.name.clone(),
            subtitle: "Application",
            icon: String::new(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            running: false,
            card: None,
        })
        .collect();
    entries.push(Command {
        id: String::new(),
        title: default_name,
        subtitle: "Application",
        icon: String::new(),
        file: None,
        actions: Vec::new(),
        shortcut: None,
        running: false,
        card: None,
    });
    Ok(plugins::rank(&entries, &query, |_| 0.0)
        .into_iter()
        .map(|entry| entry.id.clone())
        .collect())
}

#[tauri::command]
pub async fn quicklink_choose_file(app: AppHandle) -> Result<Option<String>, String> {
    panel::choose_file(app).await
}

#[tauri::command]
pub async fn import_raycast(
    app: AppHandle,
    path: String,
    password: String,
) -> Result<crate::raycast_import::Report, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::raycast_import::import(&app, &path, &password)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn quicklink_apps(index: State<'_, keyflow_apps::AppIndex>) -> Vec<keyflow_apps::AppEntry> {
    index.snapshot().as_ref().clone()
}

/// Creates (`id` = `None`) or updates a quicklink, then hides the panel and confirms with a toast.
#[tauri::command]
pub async fn save_quicklink(
    app: AppHandle,
    quicklinks: State<'_, Arc<Quicklinks>>,
    id: Option<String>,
    name: String,
    link: String,
    application: Option<String>,
) -> Result<(), String> {
    let created = quicklinks.save(id.as_deref(), &name, &link, application)?;
    panel::hide(&app);
    let title = if created {
        "Quicklink created"
    } else {
        "Quicklink saved"
    };
    toast::show(
        &app,
        toast::Kind::Success,
        title,
        Some(name.trim().to_owned()),
    );
    Ok(())
}

// Notes (Manage Notes view and the Notes window).

#[tauri::command]
pub async fn notes_list(
    app: AppHandle,
    query: String,
) -> Result<Vec<keyflow_notes::Summary>, String> {
    keyflow_notes::list(&app, &query)
}

#[tauri::command]
pub async fn note(app: AppHandle, id: String) -> Result<keyflow_notes::Note, String> {
    keyflow_notes::read(&app, &id)
}

/// Saves the note; blank content deletes it.
#[tauri::command]
pub async fn note_save(app: AppHandle, id: String, content: String) -> Result<(), String> {
    keyflow_notes::save(&app, &id, &content)
}

#[tauri::command]
pub async fn note_delete(app: AppHandle, id: String) -> Result<(), String> {
    keyflow_notes::delete(&app, &id)
}

/// Hides the panel and shows the note in the Notes window.
#[tauri::command]
pub async fn note_open(app: AppHandle, id: String) -> Result<(), String> {
    keyflow_notes::open(&app, &id)
}

#[tauri::command]
pub async fn notes_window_hide(app: AppHandle) -> Result<(), String> {
    keyflow_notes::hide(&app)
}

#[tauri::command]
pub async fn notes_set_always_on_top(app: AppHandle, on: bool) -> Result<(), String> {
    keyflow_notes::set_always_on_top(&app, on)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesWindowState {
    always_on_top: bool,
}

#[tauri::command]
pub fn notes_window_state(app: AppHandle) -> NotesWindowState {
    NotesWindowState {
        always_on_top: keyflow_notes::always_on_top(&app),
    }
}

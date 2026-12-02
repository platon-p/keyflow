mod commands;
mod drag;
mod guides;
mod host;
mod hotkey;
mod input_source;
mod notes_window;
mod panel;
mod plugins;
mod positions;
mod raycast_import;
mod settings;
mod settings_window;
mod toast;
mod tray;

use std::sync::Arc;

use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
use tauri::{ActivationPolicy, AppHandle, Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be the first plugin: a second launch just shows the running instance's panel.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            panel::show_root(app)
        }))
        .plugin(hotkey::plugin())
        .manage(keyflow_apps::AppIndex::default())
        .manage(keyflow_macos::icon::IconCache::default())
        .manage(drag::Drag::default())
        .manage(panel::Presentation::default())
        .manage(panel::ChoosingFile::default())
        // No Quit item (Cmd+Q must not kill the launcher), but keep Edit shortcuts working in
        // the search field.
        .menu(edit_only_menu)
        .setup(|app| {
            app.set_activation_policy(ActivationPolicy::Accessory);
            let handle = app.handle();
            app.manage(keyflow_plugin::HostState(Box::new(host::AppHost(
                handle.clone(),
            ))));
            app.manage(positions::Positions::load(handle));
            let settings = settings::Settings::load(handle);
            app.manage(hotkey::Hotkey::load(&settings));
            app.manage(settings);
            let data_dir = app.path().app_data_dir();
            let quicklinks = Arc::new(keyflow_quicklinks::Quicklinks::load(
                data_dir.as_deref().ok(),
            ));
            let rates = keyflow_calculator::Rates::load(handle.clone(), data_dir.as_deref().ok());
            app.manage(plugins::Plugins::builtin(quicklinks.clone(), rates));
            app.manage(quicklinks);
            app.manage(keyflow_emojis::Emojis::load(data_dir.as_deref().ok()));
            app.manage(keyflow_notes::Notes::load(data_dir.as_deref().ok()));
            // Usage must be managed before the first index refresh (which prunes it).
            let (usage, history, clipboard) = match data_dir {
                Ok(dir) => {
                    let plugins = app.state::<plugins::Plugins>();
                    (
                        plugins::Usage::load(&dir, |id| plugins.exists(id)),
                        plugins::History::new(&dir),
                        keyflow_clipboard::Clipboard::open(&dir),
                    )
                }
                Err(err) => {
                    log::warn!("no app data dir, usage and history will not persist: {err}");
                    (
                        plugins::Usage::default(),
                        plugins::History::default(),
                        keyflow_clipboard::Clipboard::disabled(),
                    )
                }
            };
            app.manage(usage);
            app.manage(history);
            app.manage(clipboard);
            keyflow_clipboard::start_monitor(handle);
            panel::init(handle)?;
            guides::init(handle)?;
            toast::init(handle)?;
            notes_window::init(handle)?;
            if let Err(err) = keyflow_notes::init(handle) {
                log::warn!("could not restore the Notes window: {err}");
            }
            hotkey::register(handle);
            tray::init(handle)?;
            plugins::refresh_apps(handle);
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            (panel::LABEL, WindowEvent::Focused(false)) => {
                if !panel::choosing_file(window.app_handle()) && !panel::quick_look_active() {
                    panel::hide(window.app_handle());
                }
            }
            // The Settings window lives for the whole session: closing only hides it.
            (settings_window::LABEL, WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                settings_window::close(window.app_handle());
            }
            (keyflow_notes::WINDOW, event) => {
                if matches!(event, WindowEvent::Focused(true)) {
                    notes_window::refresh(window.app_handle());
                }
                keyflow_notes::on_window_event(window, event);
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::process_id,
            commands::search,
            commands::run_command,
            commands::run_action,
            commands::app_icon,
            commands::hide_panel,
            commands::panel_preparation,
            commands::panel_ready,
            commands::drag_start,
            commands::drag_move,
            commands::drag_end,
            commands::reset_position,
            commands::drag_app_out,
            commands::open_settings,
            commands::close_settings,
            commands::hotkey_info,
            commands::set_hotkey,
            commands::pause_hotkey,
            commands::resume_hotkey,
            commands::layout_on_open,
            commands::set_layout_on_open,
            commands::extensions,
            commands::set_plugin_enabled,
            commands::set_command_hidden,
            commands::set_command_shortcut,
            commands::clipboard_items,
            commands::clipboard_item,
            commands::clipboard_paste,
            commands::clipboard_copy,
            commands::clipboard_pin,
            commands::clipboard_delete,
            commands::clipboard_drag_out,
            commands::clipboard_quick_preview,
            commands::clipboard_favicon,
            commands::emoji_grid,
            commands::emoji_paste,
            commands::emoji_copy,
            commands::quicklink,
            commands::search_quicklinks,
            commands::save_quicklink,
            commands::quicklink_apps,
            commands::quicklink_choose_file,
            commands::import_raycast,
            commands::search_quicklink_apps,
            commands::quicklink_default_application,
            commands::notes_list,
            commands::note,
            commands::note_save,
            commands::note_delete,
            commands::note_open,
            commands::notes_window_hide,
            commands::notes_set_always_on_top,
            commands::notes_window_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn edit_only_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&edit])
}

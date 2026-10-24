mod apps;
mod commands;
mod hotkey;
mod panel;
mod tray;

use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
use tauri::{ActivationPolicy, AppHandle, Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be the first plugin: a second launch just shows the running instance's panel.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            panel::show(app)
        }))
        .plugin(hotkey::plugin())
        .manage(apps::AppIndex::default())
        .manage(apps::IconCache::default())
        // No Quit item (Cmd+Q must not kill the launcher), but keep Edit shortcuts working in
        // the search field.
        .menu(edit_only_menu)
        .setup(|app| {
            app.set_activation_policy(ActivationPolicy::Accessory);
            let handle = app.handle();
            // Usage must be managed before the first index refresh (which prunes it).
            let usage = match app.path().app_data_dir() {
                Ok(dir) => apps::Usage::load(&dir),
                Err(err) => {
                    log::warn!("no app data dir, usage will not persist: {err}");
                    apps::Usage::default()
                }
            };
            app.manage(usage);
            panel::init(handle)?;
            let hotkey_registered = hotkey::register(handle);
            tray::init(handle, hotkey_registered)?;
            app.state::<apps::AppIndex>().refresh(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == panel::LABEL && matches!(event, WindowEvent::Focused(false)) {
                panel::hide(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::launch,
            commands::app_icon,
            commands::hide_panel,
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

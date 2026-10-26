//! The menu bar item: the only way to quit keyflow.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::hotkey::Hotkey;
use crate::{panel, settings_window};

const ID: &str = "keyflow";
const SHOW: &str = "show";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let hotkey = app.state::<Hotkey>();
    let label = hotkey.label();
    let show = MenuItem::with_id(
        app,
        SHOW,
        format!("Show keyflow\t{label}"),
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(app, SETTINGS, "Settings…", true, Some("Cmd+,"))?;
    let quit = MenuItem::with_id(app, QUIT, "Quit keyflow", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;

    if hotkey.unavailable() {
        let unavailable = MenuItem::new(
            app,
            format!("Hotkey {label} unavailable"),
            false,
            None::<&str>,
        )?;
        Menu::with_items(app, &[&show, &unavailable, &settings, &separator, &quit])
    } else {
        Menu::with_items(app, &[&show, &settings, &separator, &quit])
    }
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("keyflow")
        .menu(&menu(app)?)
        .on_menu_event(|app, event| match event.id().as_ref() {
            SHOW => panel::show_root(app),
            SETTINGS => settings_window::open(app),
            QUIT => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Rebuilds the menu after the hotkey or its availability changed.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(ID) else {
        return;
    };
    if let Err(err) = menu(app).and_then(|menu| tray.set_menu(Some(menu))) {
        log::warn!("could not update the menu bar item: {err}");
    }
}

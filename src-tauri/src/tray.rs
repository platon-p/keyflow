//! The menu bar item: the only way to quit keyflow.

use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;

use crate::{hotkey, panel};

const SHOW: &str = "show";
const QUIT: &str = "quit";

pub fn init(app: &AppHandle, hotkey_registered: bool) -> tauri::Result<()> {
    let show = MenuItem::with_id(
        app,
        SHOW,
        format!("Show keyflow\t{}", hotkey::label()),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT, "Quit keyflow", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;

    let menu = if hotkey_registered {
        Menu::with_items(app, &[&show, &separator, &quit])?
    } else {
        let unavailable = MenuItem::new(
            app,
            format!("Hotkey {} unavailable", hotkey::label()),
            false,
            None::<&str>,
        )?;
        Menu::with_items(app, &[&show, &unavailable, &separator, &quit])?
    };

    let mut tray = TrayIconBuilder::with_id("keyflow")
        .tooltip("keyflow")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            SHOW => panel::show(app),
            QUIT => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

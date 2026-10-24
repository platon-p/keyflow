//! The global hotkey that toggles the launcher panel.
//!
//! Option+Space by default. `KEYFLOW_HOTKEY` (e.g. `ctrl+alt+space`) overrides it, so a dev build
//! can run next to another launcher or another worktree's instance. No settings UI yet.

use std::sync::OnceLock;

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::panel;

fn hotkey() -> Shortcut {
    static HOTKEY: OnceLock<Shortcut> = OnceLock::new();
    *HOTKEY.get_or_init(|| {
        let default = Shortcut::new(Some(Modifiers::ALT), Code::Space);
        match std::env::var("KEYFLOW_HOTKEY") {
            Ok(spec) => spec.parse().unwrap_or_else(|err| {
                log::warn!("ignoring KEYFLOW_HOTKEY={spec:?}: {err}");
                default
            }),
            Err(_) => default,
        }
    })
}

/// The hotkey as shown in menus, e.g. `⌥Space`.
pub fn label() -> String {
    let shortcut = hotkey();
    let mut label = String::new();
    for (modifier, symbol) in [
        (Modifiers::CONTROL, "⌃"),
        (Modifiers::ALT, "⌥"),
        (Modifiers::SHIFT, "⇧"),
        (Modifiers::SUPER, "⌘"),
    ] {
        if shortcut.mods.contains(modifier) {
            label.push_str(symbol);
        }
    }
    let key = format!("{:?}", shortcut.key);
    label.push_str(
        key.strip_prefix("Key")
            .or_else(|| key.strip_prefix("Digit"))
            .unwrap_or(&key),
    );
    label
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state == ShortcutState::Pressed && shortcut.id() == hotkey().id() {
                panel::toggle(app);
            }
        })
        .build()
}

/// Registers the hotkey. Returns `false` if it could not be registered.
pub fn register(app: &AppHandle) -> bool {
    match app.global_shortcut().register(hotkey()) {
        Ok(()) => true,
        Err(err) => {
            log::warn!("hotkey {} unavailable: {err}", label());
            false
        }
    }
}

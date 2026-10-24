//! The global hotkey that toggles the launcher panel.
//!
//! Option+Space by default; changed in Settings and saved in `settings.json`. `KEYFLOW_HOTKEY`
//! (e.g. `ctrl+alt+space`) overrides both and locks the setting, so a dev build can run next to
//! another launcher or another worktree's instance.
//!
//! Registering goes through the global-shortcut plugin, which blocks on the main thread: never call
//! [`set`], [`pause`] or [`resume`] from the main thread while another thread may be in one of them.

use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::settings::Settings;
use crate::{panel, tray};

const ENV: &str = "KEYFLOW_HOTKEY";

fn default_hotkey() -> Shortcut {
    Shortcut::new(Some(Modifiers::ALT), Code::Space)
}

/// Managed state: the current hotkey and whether it is registered right now.
pub struct Hotkey {
    state: Mutex<State>,
    /// Set from `KEYFLOW_HOTKEY`; the hotkey can't be changed in Settings then.
    overridden: bool,
}

struct State {
    current: Shortcut,
    registered: bool,
    /// Unregistered on purpose while the Settings recorder listens for a new combo.
    paused: bool,
}

/// What the Settings window shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyInfo {
    label: String,
    /// True when the hotkey could not be registered (e.g. taken by another app).
    unavailable: bool,
    overridden: bool,
}

impl Hotkey {
    /// `KEYFLOW_HOTKEY`, else the saved hotkey, else ⌥Space.
    pub fn load(settings: &Settings) -> Self {
        let parse = |what: &str, spec: &str| match spec.parse::<Shortcut>() {
            Ok(shortcut) => Some(shortcut),
            Err(err) => {
                log::warn!("ignoring {what} hotkey {spec:?}: {err}");
                None
            }
        };
        let env = std::env::var(ENV).ok().and_then(|spec| parse(ENV, &spec));
        let saved = settings.with(|s| s.hotkey.clone());
        let current = env
            .or_else(|| saved.and_then(|spec| parse("saved", &spec)))
            .unwrap_or_else(default_hotkey);
        Self {
            state: Mutex::new(State {
                current,
                registered: false,
                paused: false,
            }),
            overridden: env.is_some(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// The hotkey as shown in menus, e.g. `⌥Space`.
    pub fn label(&self) -> String {
        label(self.lock().current)
    }

    /// True when the hotkey should work but couldn't be registered.
    pub fn unavailable(&self) -> bool {
        let state = self.lock();
        !state.registered && !state.paused
    }

    pub fn info(&self) -> HotkeyInfo {
        let state = self.lock();
        HotkeyInfo {
            label: label(state.current),
            unavailable: !state.registered && !state.paused,
            overridden: self.overridden,
        }
    }
}

/// The shortcut as shown to the user, e.g. `⌃⌥Space`.
fn label(shortcut: Shortcut) -> String {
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
    let key = match shortcut.key {
        Code::ArrowUp => "↑".to_owned(),
        Code::ArrowDown => "↓".to_owned(),
        Code::ArrowLeft => "←".to_owned(),
        Code::ArrowRight => "→".to_owned(),
        Code::Enter => "↩".to_owned(),
        Code::Backspace => "⌫".to_owned(),
        Code::Delete => "⌦".to_owned(),
        Code::Tab => "⇥".to_owned(),
        Code::Comma => ",".to_owned(),
        Code::Period => ".".to_owned(),
        Code::Slash => "/".to_owned(),
        Code::Semicolon => ";".to_owned(),
        Code::Quote => "'".to_owned(),
        Code::BracketLeft => "[".to_owned(),
        Code::BracketRight => "]".to_owned(),
        Code::Backslash => "\\".to_owned(),
        Code::Backquote => "`".to_owned(),
        Code::Minus => "-".to_owned(),
        Code::Equal => "=".to_owned(),
        key => {
            let key = format!("{key:?}");
            key.strip_prefix("Key")
                .or_else(|| key.strip_prefix("Digit"))
                .unwrap_or(&key)
                .to_owned()
        }
    };
    label.push_str(&key);
    label
}

fn is_function_key(code: Code) -> bool {
    matches!(
        code,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
            | Code::F13
            | Code::F14
            | Code::F15
            | Code::F16
            | Code::F17
            | Code::F18
            | Code::F19
            | Code::F20
    )
}

/// A hotkey needs ⌘, ⌥ or ⌃ (Shift alone would swallow typing), or is an F-key on its own.
fn validate(shortcut: Shortcut) -> Result<(), String> {
    let strong = Modifiers::SUPER | Modifiers::ALT | Modifiers::CONTROL;
    if shortcut.mods.intersects(strong)
        || (shortcut.mods.is_empty() && is_function_key(shortcut.key))
    {
        Ok(())
    } else {
        Err("Add ⌘, ⌥ or ⌃ to the shortcut".to_owned())
    }
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        // Only our hotkey is ever registered (two of them for a moment while it is changed).
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                panel::toggle(app);
            }
        })
        .build()
}

/// Registers the current hotkey at startup; failure shows up as "unavailable" in the menu.
pub fn register(app: &AppHandle) {
    let hotkey = app.state::<Hotkey>();
    let mut state = hotkey.lock();
    match app.global_shortcut().register(state.current) {
        Ok(()) => state.registered = true,
        Err(err) => log::warn!("hotkey {} unavailable: {err}", label(state.current)),
    }
}

/// Changes the hotkey to `spec` (e.g. `alt+Space`) and saves it. The new one is registered before
/// the old one is released, so on failure the old hotkey keeps working.
pub fn set(app: &AppHandle, spec: &str) -> Result<HotkeyInfo, String> {
    let hotkey = app.state::<Hotkey>();
    if hotkey.overridden {
        return Err(format!("The hotkey is set by {ENV}"));
    }
    let new: Shortcut = spec.parse().map_err(|err| format!("{err}"))?;
    validate(new)?;
    {
        let mut state = hotkey.lock();
        if new.id() != state.current.id() {
            if let Err(err) = app.global_shortcut().register(new) {
                drop(state);
                resume(app);
                tray::refresh(app);
                return Err(format!("{} is not available: {err}", label(new)));
            }
            if state.registered
                && let Err(err) = app.global_shortcut().unregister(state.current)
            {
                log::warn!("could not release hotkey {}: {err}", label(state.current));
            }
            state.current = new;
            state.registered = true;
            state.paused = false;
        }
    }
    resume(app);
    let saved = (new.id() != default_hotkey().id()).then(|| new.to_string());
    app.state::<Settings>().update(|s| {
        let changed = s.hotkey != saved;
        s.hotkey = saved;
        changed
    });
    tray::refresh(app);
    Ok(hotkey.info())
}

/// Releases the hotkey while the Settings recorder listens, so pressing it reaches the recorder.
pub fn pause(app: &AppHandle) {
    let hotkey = app.state::<Hotkey>();
    let mut state = hotkey.lock();
    if !state.registered {
        return;
    }
    match app.global_shortcut().unregister(state.current) {
        Ok(()) => {
            state.registered = false;
            state.paused = true;
        }
        Err(err) => log::warn!("could not pause hotkey: {err}"),
    }
}

/// Re-registers the hotkey after [`pause`]. No-op when it isn't paused.
pub fn resume(app: &AppHandle) {
    let hotkey = app.state::<Hotkey>();
    let mut state = hotkey.lock();
    if !state.paused {
        return;
    }
    state.paused = false;
    match app.global_shortcut().register(state.current) {
        Ok(()) => state.registered = true,
        Err(err) => log::warn!("hotkey {} unavailable: {err}", label(state.current)),
    }
}

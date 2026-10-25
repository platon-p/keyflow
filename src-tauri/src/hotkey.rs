//! Global shortcuts: the launcher hotkey that toggles the panel, and per-command shortcuts that run a
//! command from anywhere (Settings → Extensions).
//!
//! The launcher hotkey is Option+Space by default; changed in Settings and saved in `settings.json`.
//! `KEYFLOW_HOTKEY` (e.g. `ctrl+alt+space`) overrides it and locks the setting, so a dev build can
//! run next to another launcher or another worktree's instance.
//!
//! Every change goes through [`sync`], which re-registers all shortcuts. Registering goes through the
//! global-shortcut plugin, which blocks on the main thread: never call [`set`], [`set_command`],
//! [`pause`] or [`resume`] from the main thread while another thread may be in one of them. The
//! plugin handler (main thread) only reads [`Hotkey::targets`], which is never held while
//! registering.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, RwLock};

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::plugins::{self, Origin, Plugins};
use crate::settings::Settings;
use crate::{panel, tray};

const ENV: &str = "KEYFLOW_HOTKEY";

fn default_hotkey() -> Shortcut {
    Shortcut::new(Some(Modifiers::ALT), Code::Space)
}

/// What a registered shortcut does.
#[derive(Clone)]
enum Target {
    TogglePanel,
    Run(String),
}

/// Managed state: all shortcuts and what is registered right now.
pub struct Hotkey {
    state: Mutex<State>,
    /// Shortcut id → target, for the plugin handler. Rebuilt by [`sync`].
    targets: RwLock<HashMap<u32, Target>>,
    /// Set from `KEYFLOW_HOTKEY`; the launcher hotkey can't be changed in Settings then.
    overridden: bool,
}

struct State {
    launcher: Shortcut,
    launcher_registered: bool,
    /// Command id → shortcut.
    commands: HashMap<String, Shortcut>,
    /// Everything unregistered on purpose while a Settings recorder listens for a new combo.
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

fn parse(what: &str, spec: &str) -> Option<Shortcut> {
    match spec.parse::<Shortcut>() {
        Ok(shortcut) => Some(shortcut),
        Err(err) => {
            log::warn!("ignoring {what} shortcut {spec:?}: {err}");
            None
        }
    }
}

impl Hotkey {
    /// Launcher: `KEYFLOW_HOTKEY`, else the saved hotkey, else ⌥Space. Plus saved command shortcuts.
    pub fn load(settings: &Settings) -> Self {
        let env = std::env::var(ENV).ok().and_then(|spec| parse(ENV, &spec));
        let (saved, commands) = settings.with(|s| {
            let commands = s
                .command_shortcuts
                .iter()
                .filter_map(|(id, spec)| Some((id.clone(), parse(id, spec)?)))
                .collect();
            (s.hotkey.clone(), commands)
        });
        let launcher = env
            .or_else(|| saved.and_then(|spec| parse("saved", &spec)))
            .unwrap_or_else(default_hotkey);
        Self {
            state: Mutex::new(State {
                launcher,
                launcher_registered: false,
                commands,
                paused: false,
            }),
            targets: RwLock::new(HashMap::new()),
            overridden: env.is_some(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn target(&self, shortcut: &Shortcut) -> Option<Target> {
        let targets = match self.targets.read() {
            Ok(t) => t,
            Err(poisoned) => poisoned.into_inner(),
        };
        targets.get(&shortcut.id()).cloned()
    }

    /// The launcher hotkey as shown in menus, e.g. `⌥Space`.
    pub fn label(&self) -> String {
        label(self.lock().launcher)
    }

    /// True when the launcher hotkey should work but couldn't be registered.
    pub fn unavailable(&self) -> bool {
        let state = self.lock();
        !state.launcher_registered && !state.paused
    }

    pub fn info(&self) -> HotkeyInfo {
        let state = self.lock();
        HotkeyInfo {
            label: label(state.launcher),
            unavailable: !state.launcher_registered && !state.paused,
            overridden: self.overridden,
        }
    }

    /// The shortcut label of each command that has one.
    pub fn command_labels(&self) -> HashMap<String, String> {
        self.lock()
            .commands
            .iter()
            .map(|(id, shortcut)| (id.clone(), label(*shortcut)))
            .collect()
    }
}

/// The shortcut as shown to the user, e.g. `⌃⌥Space`.
pub fn label(shortcut: Shortcut) -> String {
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
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let Some(target) = app.try_state::<Hotkey>().and_then(|h| h.target(shortcut)) else {
                return;
            };
            match target {
                Target::TogglePanel => panel::toggle(app),
                Target::Run(id) => {
                    // Off the main thread: launching and logging shouldn't block it.
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let plugins = app.state::<Plugins>();
                        match plugins::run(&app, &plugins, &id, Origin::Shortcut) {
                            Ok(()) if !plugins.opens_view(&id) => panel::hide(&app),
                            Ok(()) => {}
                            Err(err) => log::warn!("shortcut for {id} failed: {err}"),
                        }
                    });
                }
            }
        })
        .build()
}

/// Unregisters everything, then (unless paused) registers the launcher hotkey and every command
/// shortcut and rebuilds the handler's target map. Returns the commands whose shortcut failed.
fn sync(app: &AppHandle, hotkey: &Hotkey, state: &mut State) -> Vec<String> {
    let shortcuts = app.global_shortcut();
    if let Err(err) = shortcuts.unregister_all() {
        log::warn!("could not release shortcuts: {err}");
    }
    let mut targets = HashMap::new();
    let mut failed = Vec::new();
    state.launcher_registered = false;
    if !state.paused {
        match shortcuts.register(state.launcher) {
            Ok(()) => {
                state.launcher_registered = true;
                targets.insert(state.launcher.id(), Target::TogglePanel);
            }
            Err(err) => log::warn!("hotkey {} unavailable: {err}", label(state.launcher)),
        }
        for (id, shortcut) in &state.commands {
            match shortcuts.register(*shortcut) {
                Ok(()) => {
                    targets.insert(shortcut.id(), Target::Run(id.clone()));
                }
                Err(err) => {
                    log::warn!("shortcut {} for {id} unavailable: {err}", label(*shortcut));
                    failed.push(id.clone());
                }
            }
        }
    }
    match hotkey.targets.write() {
        Ok(mut t) => *t = targets,
        Err(poisoned) => *poisoned.into_inner() = targets,
    }
    failed
}

/// Registers all shortcuts at startup; a launcher failure shows up as "unavailable" in the menu.
pub fn register(app: &AppHandle) {
    let hotkey = app.state::<Hotkey>();
    let mut state = hotkey.lock();
    sync(app, &hotkey, &mut state);
}

/// Parses and validates a recorded `spec` and checks it isn't bound already (`except` = the command
/// being changed, or `None` for the launcher).
fn check(
    app: &AppHandle,
    state: &State,
    spec: &str,
    except: Option<&str>,
) -> Result<Shortcut, String> {
    let new: Shortcut = spec.parse().map_err(|err| format!("{err}"))?;
    validate(new)?;
    if except.is_some() && new.id() == state.launcher.id() {
        return Err(format!("{} is the keyflow hotkey", label(new)));
    }
    let owner = state
        .commands
        .iter()
        .find(|(id, s)| s.id() == new.id() && Some(id.as_str()) != except);
    if let Some((id, _)) = owner {
        let title = app
            .state::<Plugins>()
            .commands(app, |_| true)
            .into_iter()
            .find(|c| &c.id == id)
            .map_or_else(|| id.clone(), |c| c.title);
        return Err(format!("{} is already used by {title}", label(new)));
    }
    Ok(new)
}

/// Changes the launcher hotkey to `spec` (e.g. `alt+Space`) and saves it. If the system refuses the
/// new one, the old one is restored.
pub fn set(app: &AppHandle, spec: &str) -> Result<HotkeyInfo, String> {
    let hotkey = app.state::<Hotkey>();
    if hotkey.overridden {
        return Err(format!("The hotkey is set by {ENV}"));
    }
    let result = {
        let mut state = hotkey.lock();
        match check(app, &state, spec, None) {
            Err(err) => {
                state.paused = false;
                sync(app, &hotkey, &mut state);
                Err(err)
            }
            Ok(new) => {
                let old = std::mem::replace(&mut state.launcher, new);
                state.paused = false;
                sync(app, &hotkey, &mut state);
                if state.launcher_registered {
                    Ok(new)
                } else {
                    state.launcher = old;
                    sync(app, &hotkey, &mut state);
                    Err(format!("{} is not available", label(new)))
                }
            }
        }
    };
    tray::refresh(app);
    let new = result?;
    let saved = (new.id() != default_hotkey().id()).then(|| new.to_string());
    app.state::<Settings>().update(|s| {
        let changed = s.hotkey != saved;
        s.hotkey = saved;
        changed
    });
    Ok(hotkey.info())
}

/// Sets (`Some(spec)`) or removes (`None`) the global shortcut of command `id` and saves it. If the
/// system refuses the new one, the old one is restored. Returns the new label.
pub fn set_command(
    app: &AppHandle,
    id: &str,
    spec: Option<&str>,
) -> Result<Option<String>, String> {
    let hotkey = app.state::<Hotkey>();
    let result = {
        let mut state = hotkey.lock();
        let new = match spec
            .map(|spec| check(app, &state, spec, Some(id)))
            .transpose()
        {
            Ok(new) => new,
            Err(err) => {
                state.paused = false;
                sync(app, &hotkey, &mut state);
                return Err(err);
            }
        };
        let old = match new {
            Some(new) => state.commands.insert(id.to_owned(), new),
            None => state.commands.remove(id),
        };
        state.paused = false;
        let failed = sync(app, &hotkey, &mut state);
        if failed.iter().any(|f| f == id) {
            match old {
                Some(old) => state.commands.insert(id.to_owned(), old),
                None => state.commands.remove(id),
            };
            sync(app, &hotkey, &mut state);
            Err(format!(
                "{} is not available",
                new.map(label).unwrap_or_default()
            ))
        } else {
            Ok(new)
        }
    };
    tray::refresh(app);
    let new = result?;
    app.state::<Settings>().update(|s| match new {
        Some(shortcut) => s
            .command_shortcuts
            .insert(id.to_owned(), shortcut.to_string())
            .is_none_or(|old| old != shortcut.to_string()),
        None => s.command_shortcuts.remove(id).is_some(),
    });
    Ok(new.map(label))
}

/// Releases every shortcut while a Settings recorder listens, so pressing one reaches the recorder.
pub fn pause(app: &AppHandle) {
    let hotkey = app.state::<Hotkey>();
    let mut state = hotkey.lock();
    if state.paused {
        return;
    }
    state.paused = true;
    sync(app, &hotkey, &mut state);
}

/// Re-registers everything after [`pause`]. No-op when not paused.
pub fn resume(app: &AppHandle) {
    let hotkey = app.state::<Hotkey>();
    let mut state = hotkey.lock();
    if !state.paused {
        return;
    }
    state.paused = false;
    sync(app, &hotkey, &mut state);
}

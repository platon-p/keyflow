//! Commands for controlling keyflow itself.

use keyflow_plugin::{Command, Plugin, command_id};
use tauri::AppHandle;

pub struct KeyflowPlugin;

impl Plugin for KeyflowPlugin {
    fn id(&self) -> &'static str {
        "keyflow"
    }

    fn title(&self) -> &'static str {
        "keyflow"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        vec![Command {
            id: command_id("keyflow", "quit"),
            title: "Quit keyflow".to_owned(),
            subtitle: "keyflow",
            icon: "builtin:quit".to_owned(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            card: None,
        }]
    }

    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        if key != "quit" {
            return Err(format!("unknown keyflow command {key:?}"));
        }
        app.exit(0);
        Ok(())
    }

    fn exists(&self, key: &str) -> bool {
        key == "quit"
    }
}

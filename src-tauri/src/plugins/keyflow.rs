//! Commands for controlling keyflow itself.

use keyflow_plugin::{Command, Plugin, command_id, host};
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
        vec![
            Command {
                id: command_id("keyflow", "quit"),
                title: "Quit keyflow".to_owned(),
                subtitle: "keyflow",
                icon: "builtin:quit".to_owned(),
                file: None,
                actions: Vec::new(),
                shortcut: None,
                running: false,
                card: None,
            },
            Command {
                id: command_id("keyflow", "import-raycast"),
                title: "Import from Raycast".to_owned(),
                subtitle: "keyflow",
                icon: "builtin:link".to_owned(),
                file: None,
                actions: Vec::new(),
                shortcut: None,
                running: false,
                card: None,
            },
        ]
    }

    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        match key {
            "quit" => {
                app.exit(0);
                Ok(())
            }
            "import-raycast" => host(app).open_view("raycast-import", None),
            _ => Err(format!("unknown keyflow command {key:?}")),
        }
    }

    fn exists(&self, key: &str) -> bool {
        matches!(key, "quit" | "import-raycast")
    }

    fn opens_view(&self, key: &str) -> bool {
        key == "import-raycast"
    }
}

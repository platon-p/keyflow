//! The app's side of the plugin API: [`keyflow_plugin::Host`] on top of the panel, toasts and
//! settings.

use keyflow_plugin::{Host, ToastKind};
use tauri::{AppHandle, Emitter, Manager};

use crate::plugins::OpenView;
use crate::settings::Settings;
use crate::{panel, toast};

pub struct AppHost(pub AppHandle);

impl Host for AppHost {
    fn open_view(&self, view: &str, id: Option<&str>) -> Result<(), String> {
        if !panel::is_visible(&self.0) {
            panel::show(&self.0);
        }
        self.0
            .emit("open-view", OpenView { view, id })
            .map_err(|e| e.to_string())
    }

    fn hide_panel(&self) {
        panel::hide(&self.0);
    }

    fn commands_changed(&self) {
        let _ = self.0.emit("index-updated", ());
    }

    fn toast(&self, kind: ToastKind, title: &str, message: Option<String>) {
        toast::show(&self.0, kind, title, message);
    }

    fn plugin_enabled(&self, id: &str) -> bool {
        !self
            .0
            .state::<Settings>()
            .with(|s| s.disabled_plugins.contains(id))
    }
}

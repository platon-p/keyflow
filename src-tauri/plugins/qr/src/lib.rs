//! The QR Code plugin: "Scan QR Code" starts the system screenshot selection (`screencapture -i`),
//! finds QR codes in the selected area (Vision) and copies their text. The result is a toast.

use std::path::Path;
use std::process::Command as Process;

use tauri::AppHandle;

use keyflow_macos::pasteboard::{self, Contents};
use keyflow_macos::{self as macos, vision};
use keyflow_plugin::{Command, Plugin, ToastKind, command_id, host};

pub const ID: &str = "qr";
const SCAN: &str = "scan";
/// Icon drawn by the UI (`useIcon`).
const ICON: &str = "builtin:qrcode";
const SCREENCAPTURE: &str = "/usr/sbin/screencapture";

pub struct QrPlugin;

impl Plugin for QrPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "QR Code"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        vec![Command {
            id: command_id(ID, SCAN),
            title: "Scan QR Code".to_owned(),
            subtitle: "QR Code",
            icon: ICON.to_owned(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            running: false,
            card: None,
        }]
    }

    /// Returns right away; the selection and scan run on their own thread (the panel hides).
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        if key != SCAN {
            return Err(format!("unknown QR Code command {key:?}"));
        }
        if !macos::screen_capture_allowed() {
            host(app).toast(
                ToastKind::Failure,
                "Screen Recording is not allowed",
                Some("Allow keyflow in System Settings → Privacy & Security".to_owned()),
            );
            return Ok(());
        }
        let app = app.clone();
        std::thread::spawn(move || scan(&app));
        Ok(())
    }

    fn exists(&self, key: &str) -> bool {
        key == SCAN
    }
}

fn scan(app: &AppHandle) {
    let image = std::env::temp_dir().join(format!("keyflow-qr-{}.png", std::process::id()));
    let result = capture(&image).and_then(|captured| match captured {
        true => vision::qr_codes(&image).map(Some),
        false => Ok(None),
    });
    let _ = std::fs::remove_file(&image);
    match result {
        // Selection cancelled (Esc): nothing to report.
        Ok(None) => {}
        Ok(Some(codes)) if codes.is_empty() => {
            host(app).toast(ToastKind::Failure, "No QR code found", None);
        }
        Ok(Some(codes)) => copy(app, codes.join("\n")),
        Err(err) => {
            log::warn!("QR scan failed: {err}");
            host(app).toast(ToastKind::Failure, "Could not scan QR code", Some(err));
        }
    }
}

/// Lets the user select a screen area into `image`; `false` if the selection was cancelled.
fn capture(image: &Path) -> Result<bool, String> {
    let _ = std::fs::remove_file(image);
    // -i: interactive selection (Space switches to window mode). Keeps the shutter sound.
    let status = Process::new(SCREENCAPTURE)
        .arg("-i")
        .arg(image)
        .status()
        .map_err(|e| format!("could not start screencapture: {e}"))?;
    if !status.success() {
        return Err(format!("screencapture failed ({status})"));
    }
    Ok(image.exists())
}

fn copy(app: &AppHandle, text: String) {
    let handle = app.clone();
    let preview = preview(&text);
    let copied = app.run_on_main_thread(move || {
        pasteboard::write(&Contents::Text(text));
        host(&handle).toast(ToastKind::Success, "Copied to clipboard", Some(preview));
    });
    if let Err(err) = copied {
        host(app).toast(ToastKind::Failure, "Could not copy", Some(err.to_string()));
    }
}

/// The first line of `text`, as the toast's message.
fn preview(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().to_owned()
}

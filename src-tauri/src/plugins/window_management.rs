//! The Window Management plugin: commands that move / resize the focused window of the app in
//! front (Center, Maximize, Almost Maximize) within the usable part of its screen (no menu bar,
//! no Dock). Uses the Accessibility API, so it needs Accessibility permission.

use tauri::AppHandle;

use super::clipboard::pasteboard;
use super::{Command, Plugin, command_id};
use crate::geometry::{Point, Rect};
use crate::toast::{self, Kind};
use crate::{ax, macos, screens};

pub const ID: &str = "window-management";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Center,
    Maximize,
    AlmostMaximize,
}

struct Entry {
    key: &'static str,
    title: &'static str,
    layout: Layout,
}

const ENTRIES: &[Entry] = &[
    Entry {
        key: "center",
        title: "Center",
        layout: Layout::Center,
    },
    Entry {
        key: "maximize",
        title: "Maximize",
        layout: Layout::Maximize,
    },
    Entry {
        key: "almost-maximize",
        title: "Almost Maximize",
        layout: Layout::AlmostMaximize,
    },
];

/// Almost Maximize: this share of the usable screen width and height, centered.
const ALMOST: f64 = 0.9;

/// Where the window goes: `window` is its current frame, `work` the usable part of its screen.
fn target(layout: Layout, window: Rect, work: Rect) -> Rect {
    let (w, h) = match layout {
        Layout::Center => (window.w.min(work.w), window.h.min(work.h)),
        Layout::Maximize => (work.w, work.h),
        Layout::AlmostMaximize => (work.w * ALMOST, work.h * ALMOST),
    };
    let (w, h) = (w.round(), h.round());
    Rect {
        x: (work.x + (work.w - w) / 2.0).round(),
        y: (work.y + (work.h - h) / 2.0).round(),
        w,
        h,
    }
}

/// The work area of the screen the window is on: the one containing its center, else the one it
/// overlaps most, else the first.
fn work_area(window: Rect, screens: &[(Rect, Rect)]) -> Option<Rect> {
    let center = Point {
        x: window.x + window.w / 2.0,
        y: window.y + window.h / 2.0,
    };
    let overlap = |r: &Rect| {
        let w = (window.x + window.w).min(r.x + r.w) - window.x.max(r.x);
        let h = (window.y + window.h).min(r.y + r.h) - window.y.max(r.y);
        w.max(0.0) * h.max(0.0)
    };
    screens
        .iter()
        .find(|(rect, _)| rect.contains(center))
        .or_else(|| {
            screens
                .iter()
                .max_by(|a, b| overlap(&a.0).total_cmp(&overlap(&b.0)))
        })
        .map(|(_, work)| *work)
}

/// Applies `layout` to the focused window of the app in front. Main thread (monitor lookup).
fn apply(app: &AppHandle, layout: Layout) -> Result<(), String> {
    let pid = pasteboard::frontmost_pid().ok_or("No app in front")?;
    let window = ax::Window::focused(pid)?;
    let frame = window.frame()?;
    let screens: Vec<(Rect, Rect)> = screens::all(app)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|s| (s.rect, s.work))
        .collect();
    let work = work_area(frame, &screens).ok_or("No screen")?;
    window.set_frame(target(layout, frame, work))
}

pub struct WindowManagementPlugin;

impl WindowManagementPlugin {
    fn entry(key: &str) -> Option<&'static Entry> {
        ENTRIES.iter().find(|e| e.key == key)
    }
}

impl Plugin for WindowManagementPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Window Management"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        let mut commands: Vec<Command> = ENTRIES
            .iter()
            .map(|e| Command {
                id: command_id(ID, e.key),
                title: e.title.to_owned(),
                subtitle: "Window Management",
                icon: format!("builtin:window-{}", e.key),
                file: None,
                actions: Vec::new(),
                shortcut: None,
                card: None,
            })
            .collect();
        commands.sort_by(|a, b| a.title.cmp(&b.title));
        commands
    }

    /// Moves the window on the main thread; failures show as a toast. Without Accessibility
    /// permission macOS is asked for it.
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        let layout = Self::entry(key)
            .ok_or_else(|| format!("unknown window command {key:?}"))?
            .layout;
        if !macos::accessibility_trusted(true) {
            toast::show(
                app,
                Kind::Failure,
                "Accessibility is not allowed",
                Some("Allow keyflow in System Settings → Privacy & Security".to_owned()),
            );
            return Ok(());
        }
        let handle = app.clone();
        app.run_on_main_thread(move || {
            if let Err(err) = apply(&handle, layout) {
                toast::show(
                    &handle,
                    Kind::Failure,
                    "Could not move the window",
                    Some(err),
                );
            }
        })
        .map_err(|e| e.to_string())
    }

    fn exists(&self, key: &str) -> bool {
        Self::entry(key).is_some()
    }

    fn open_title(&self) -> &'static str {
        "Apply"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect {
        x: 0.0,
        y: 25.0,
        w: 1000.0,
        h: 700.0,
    };

    #[test]
    fn layouts() {
        let window = Rect {
            x: 10.0,
            y: 40.0,
            w: 400.0,
            h: 300.0,
        };
        let c = target(Layout::Center, window, WORK);
        assert_eq!((c.x, c.y, c.w, c.h), (300.0, 225.0, 400.0, 300.0));
        let m = target(Layout::Maximize, window, WORK);
        assert_eq!((m.x, m.y, m.w, m.h), (0.0, 25.0, 1000.0, 700.0));
        let a = target(Layout::AlmostMaximize, window, WORK);
        assert_eq!((a.x, a.y, a.w, a.h), (50.0, 60.0, 900.0, 630.0));
        // A window larger than the screen is shrunk to fit when centered.
        let big = Rect {
            w: 2000.0,
            ..window
        };
        assert_eq!(target(Layout::Center, big, WORK).w, 1000.0);
    }

    #[test]
    fn picks_the_screen_of_the_window() {
        let left = (
            Rect {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h: 800.0,
            },
            WORK,
        );
        let right_work = Rect {
            x: 1000.0,
            y: 0.0,
            w: 1200.0,
            h: 900.0,
        };
        let right = (right_work, right_work);
        let on_right = Rect {
            x: 1500.0,
            y: 100.0,
            w: 300.0,
            h: 200.0,
        };
        assert_eq!(work_area(on_right, &[left, right]), Some(right_work));
        // Center off all screens: the most overlapped one.
        let straddling = Rect {
            x: 900.0,
            y: -150.0,
            w: 400.0,
            h: 200.0,
        };
        assert_eq!(work_area(straddling, &[left, right]), Some(right_work));
    }
}

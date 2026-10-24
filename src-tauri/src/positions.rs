//! Panel positions saved per monitor in `positions.json` in the app config dir.
//!
//! Offsets are logical points relative to the monitor's top-left corner. The file is read once at
//! startup; a missing, unreadable or corrupt file just means "no saved positions".

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::geometry::{self, Point, Size};
use crate::screens::Screen;

const FILE_NAME: &str = "positions.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Offset {
    x: f64,
    y: f64,
}

type Saved = HashMap<String, Offset>;

pub struct Positions {
    path: Option<PathBuf>,
    saved: Mutex<Saved>,
}

impl Positions {
    pub fn load(app: &AppHandle) -> Self {
        let path = match app.path().app_config_dir() {
            Ok(dir) => Some(dir.join(FILE_NAME)),
            Err(err) => {
                log::warn!("no config dir, panel positions won't persist: {err}");
                None
            }
        };
        let saved = path.as_deref().map(read).unwrap_or_default();
        Self {
            path,
            saved: Mutex::new(saved),
        }
    }

    /// Where a panel of `size` goes on `screen`: the saved position (clamped fully on screen) or
    /// the default.
    pub fn origin_for(&self, screen: &Screen, size: Size) -> Point {
        match self.lock().get(&screen.key) {
            Some(offset) => geometry::clamp(
                Point {
                    x: screen.rect.x + offset.x,
                    y: screen.rect.y + offset.y,
                },
                size,
                screen.rect,
            ),
            None => geometry::default_origin(size, screen.rect),
        }
    }

    pub fn save(&self, screen: &Screen, origin: Point) {
        let offset = Offset {
            x: origin.x - screen.rect.x,
            y: origin.y - screen.rect.y,
        };
        let mut saved = self.lock();
        saved.insert(screen.key.clone(), offset);
        self.write(&saved);
    }

    pub fn forget(&self, screen: &Screen) {
        let mut saved = self.lock();
        if saved.remove(&screen.key).is_some() {
            self.write(&saved);
        }
    }

    fn write(&self, saved: &Saved) {
        let Some(path) = &self.path else {
            return;
        };
        let result = serde_json::to_vec_pretty(saved)
            .map_err(std::io::Error::other)
            .and_then(|json| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(path, json)
            });
        if let Err(err) = result {
            log::warn!(
                "could not save panel positions to {}: {err}",
                path.display()
            );
        }
    }

    fn lock(&self) -> MutexGuard<'_, Saved> {
        match self.saved.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

fn read(path: &Path) -> Saved {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Saved::new(),
        Err(err) => {
            log::warn!("could not read {}: {err}", path.display());
            return Saved::new();
        }
    };
    match serde_json::from_slice(&bytes) {
        Ok(saved) => saved,
        Err(err) => {
            log::warn!("ignoring corrupt {}: {err}", path.display());
            Saved::new()
        }
    }
}

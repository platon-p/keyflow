//! The panel position saved in `positions.json` in the app config dir.
//!
//! One screen-independent [`Placement`] is stored and applied to whichever screen the panel opens
//! on, so it lands in the same visual spot on screens of any size. The file is read once at startup;
//! a missing, unreadable, corrupt or old-format file just means "no saved position".

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use keyflow_macos::geometry::{self, Placement, Point, Size, SnapState};
use keyflow_macos::screens::Screen;

const FILE_NAME: &str = "positions.json";
const VERSION: u32 = 2;

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    placement: Option<Placement>,
}

pub struct Positions {
    path: Option<PathBuf>,
    saved: Mutex<Option<Placement>>,
}

impl Positions {
    pub fn load(app: &AppHandle) -> Self {
        let path = match app.path().app_config_dir() {
            Ok(dir) => Some(dir.join(FILE_NAME)),
            Err(err) => {
                log::warn!("no config dir, panel position won't persist: {err}");
                None
            }
        };
        let saved = path.as_deref().and_then(read);
        Self {
            path,
            saved: Mutex::new(saved),
        }
    }

    /// Where a panel of `size` goes on `screen`: the saved placement or the default.
    pub fn origin_for(&self, screen: &Screen, size: Size) -> Point {
        match *self.lock() {
            Some(placement) => geometry::place(placement, size, screen.rect),
            None => geometry::default_origin(size, screen.rect),
        }
    }

    pub fn save(&self, screen: &Screen, origin: Point, size: Size, snap: SnapState) {
        let mut saved = self.lock();
        *saved = Some(geometry::placement(origin, size, screen.rect, snap));
        self.write(*saved);
    }

    pub fn forget(&self) {
        let mut saved = self.lock();
        if saved.take().is_some() {
            self.write(None);
        }
    }

    fn write(&self, placement: Option<Placement>) {
        let Some(path) = &self.path else {
            return;
        };
        let file = File {
            version: VERSION,
            placement,
        };
        let result = serde_json::to_vec_pretty(&file)
            .map_err(std::io::Error::other)
            .and_then(|json| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(path, json)
            });
        if let Err(err) = result {
            log::warn!("could not save panel position to {}: {err}", path.display());
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Placement>> {
        match self.saved.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

fn read(path: &Path) -> Option<Placement> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
        Err(err) => {
            log::warn!("could not read {}: {err}", path.display());
            return None;
        }
    };
    match serde_json::from_slice::<File>(&bytes) {
        Ok(file) if file.version == VERSION => file.placement,
        Ok(file) => {
            log::warn!("ignoring {} with version {}", path.display(), file.version);
            None
        }
        Err(err) => {
            log::warn!("ignoring unreadable {}: {err}", path.display());
            None
        }
    }
}

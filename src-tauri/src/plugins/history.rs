//! The run log: every successful command run appended to `history.jsonl` in the app data dir, one
//! JSON object per line. Never pruned or rewritten; raw data for future windowed scores.
//! Nothing leaves the machine.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;

use super::now_secs;

const FILE_NAME: &str = "history.jsonl";

/// Where a run was started from.
pub enum Origin<'a> {
    /// The panel's results: the query they were computed for (as typed) and the command's 0-based
    /// index in them.
    Panel { query: &'a str, position: u32 },
    /// The command's global shortcut.
    Shortcut,
}

#[derive(Serialize)]
struct Run<'a> {
    /// Unix seconds.
    ts: u64,
    id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    query: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<u32>,
    /// `"shortcut"` for runs from a global shortcut; absent for panel runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    via: Option<&'static str>,
}

/// Managed state. Without a data dir (`Default`) nothing is written.
#[derive(Default)]
pub struct History {
    file: Option<PathBuf>,
    /// Keeps lines whole and in order when runs are logged concurrently.
    lock: Mutex<()>,
}

impl History {
    pub fn new(dir: &Path) -> Self {
        Self {
            file: Some(dir.join(FILE_NAME)),
            lock: Mutex::new(()),
        }
    }

    /// Appends one run. Failures are logged; they never fail the run itself.
    pub fn append(&self, id: &str, origin: &Origin) {
        let Some(file) = &self.file else {
            return;
        };
        let (query, position, via) = match *origin {
            Origin::Panel { query, position } => (Some(query), Some(position), None),
            Origin::Shortcut => (None, None, Some("shortcut")),
        };
        let run = Run {
            ts: now_secs(),
            id,
            query,
            position,
            via,
        };
        if let Err(err) = self.write(file, &run) {
            log::warn!("could not log run to {}: {err}", file.display());
        }
    }

    fn write(&self, file: &Path, run: &Run) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(run).map_err(std::io::Error::other)?;
        line.push(b'\n');
        let _guard = match self.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // One write of the whole line in append mode.
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)?
            .write_all(&line)
    }
}

//! The run log: every successful command run appended to `history.jsonl` in the app data dir, one
//! JSON object per line. Never pruned or rewritten; raw data for future windowed scores.
//! Nothing leaves the machine.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use serde::{Deserialize, Serialize};

use super::now_secs;

const FILE_NAME: &str = "history.jsonl";

fn normalized(query: &str) -> String {
    query.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_latest_panel_selection_ignoring_shortcuts_and_bad_lines() {
        let log = "{\"id\":\"one\",\"query\":\" Term \"}\ninvalid\n{\"id\":\"shortcut\",\"query\":\"term\",\"via\":\"shortcut\"}\n{\"id\":\"two\",\"query\":\"TERM\"}\n{\"id\":\"empty\",\"query\":\"  \"}\n";
        let loaded = read_associations(log.as_bytes());
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded.get("term").map(String::as_str), Some("two"));
    }

    #[test]
    fn remembers_panel_selections_without_a_data_directory() {
        let history = History::default();
        history.append(
            "first",
            &Origin::Panel {
                query: "TeRm",
                position: 0,
            },
        );
        history.append("second", &Origin::Shortcut);
        assert_eq!(history.associated("term").as_deref(), Some("first"));
    }
}

#[derive(Deserialize)]
struct LoggedRun {
    id: String,
    query: Option<String>,
    via: Option<String>,
}

fn read_associations(reader: impl BufRead) -> HashMap<String, String> {
    let mut associations = HashMap::new();
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let Ok(run) = serde_json::from_str::<LoggedRun>(&line) else {
            continue;
        };
        if run.via.is_some() {
            continue;
        }
        if let Some(query) = run.query {
            let query = normalized(&query);
            if !query.is_empty() {
                associations.insert(query, run.id);
            }
        }
    }
    associations
}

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
    associations: Arc<RwLock<HashMap<String, String>>>,
}

impl History {
    pub fn new(dir: &Path) -> Self {
        let history = Self {
            file: Some(dir.join(FILE_NAME)),
            lock: Mutex::new(()),
            associations: Arc::default(),
        };
        let file = dir.join(FILE_NAME);
        let associations = Arc::clone(&history.associations);
        std::thread::spawn(move || {
            if let Ok(file) = File::open(file) {
                let mut loaded = read_associations(BufReader::new(file));
                let mut current = associations.write().unwrap_or_else(|e| e.into_inner());
                loaded.extend(current.drain());
                *current = loaded;
            }
        });
        history
    }

    pub fn associated(&self, query: &str) -> Option<String> {
        self.associations
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&normalized(query))
            .cloned()
    }

    /// Appends one run. Failures are logged; they never fail the run itself.
    pub fn append(&self, id: &str, origin: &Origin) {
        if let Origin::Panel { query, .. } = origin {
            let query = normalized(query);
            if !query.is_empty() {
                self.associations
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(query, id.to_owned());
            }
        }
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

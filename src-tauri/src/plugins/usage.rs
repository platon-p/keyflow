//! Per-command run usage (zoxide-style frecency), persisted to `usage.json` in the app data dir.
//! Keyed by command id (`apps:/Applications/Safari.app`). Nothing leaves the machine.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// When the sum of all counts exceeds this, every count is decayed by [`DECAY_FACTOR`].
const MAX_TOTAL_COUNT: f64 = 1_000.0;
const DECAY_FACTOR: f64 = 0.9;
/// Entries whose count falls below this after a decay are dropped.
const MIN_COUNT: f64 = 0.5;
/// Entries not used for this long are dropped on load / index refresh.
const MAX_AGE_SECS: u64 = 90 * DAY;

const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;
const MONTH: u64 = 30 * DAY;

const FILE_NAME: &str = "usage.json";
const FILE_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub count: f64,
    /// Unix seconds.
    pub last_used: u64,
}

/// Pure usage data: all logic that decides counts, decay and frecency lives here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsageData {
    /// By command id. (Named `apps` because that is the key in `usage.json`.)
    apps: HashMap<String, Entry>,
}

impl UsageData {
    /// Records one launch of `path` at `now`, decaying all counts if their sum grows too large.
    pub fn record(&mut self, path: &str, now: u64) {
        let entry = self.apps.entry(path.to_owned()).or_insert(Entry {
            count: 0.0,
            last_used: now,
        });
        entry.count += 1.0;
        entry.last_used = now;

        let total: f64 = self.apps.values().map(|e| e.count).sum();
        if total > MAX_TOTAL_COUNT {
            for e in self.apps.values_mut() {
                e.count *= DECAY_FACTOR;
            }
            self.apps.retain(|_, e| e.count >= MIN_COUNT);
        }
    }

    /// Frecency of `path` at `now`; 0 when it has no history.
    pub fn frecency(&self, path: &str, now: u64) -> f64 {
        self.apps
            .get(path)
            .map_or(0.0, |e| e.count * recency(now.saturating_sub(e.last_used)))
    }

    /// Drops entries whose command no longer exists or that were not used for 90 days.
    /// Returns whether anything was removed.
    pub fn prune(&mut self, now: u64, exists: impl Fn(&str) -> bool) -> bool {
        let before = self.apps.len();
        self.apps
            .retain(|path, e| now.saturating_sub(e.last_used) <= MAX_AGE_SECS && exists(path));
        self.apps.len() != before
    }
}

fn recency(age_secs: u64) -> f64 {
    match age_secs {
        a if a < HOUR => 4.0,
        a if a < DAY => 2.0,
        a if a < WEEK => 1.0,
        a if a < MONTH => 0.5,
        _ => 0.25,
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Before plugins, usage was keyed by bundle path; those are now Apps plugin command ids.
fn migrate(apps: HashMap<String, Entry>) -> HashMap<String, Entry> {
    apps.into_iter()
        .map(|(key, entry)| {
            if key.starts_with('/') {
                (format!("{}:{key}", super::apps::ID), entry)
            } else {
                (key, entry)
            }
        })
        .collect()
}

#[derive(Serialize, Deserialize)]
struct UsageFile {
    version: u32,
    apps: HashMap<String, Entry>,
}

/// Managed state: usage in memory plus its backing file. Cheap to clone.
#[derive(Default, Clone)]
pub struct Usage {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    data: RwLock<UsageData>,
    file: Option<PathBuf>,
    /// Serializes background writes so the newest state always lands last.
    write_lock: Mutex<()>,
}

impl Usage {
    /// Loads `usage.json` from `dir`, dropping entries for which `exists(id)` is false.
    /// A missing, unreadable or corrupt file yields empty usage.
    pub fn load(dir: &Path, exists: impl Fn(&str) -> bool) -> Self {
        let file = dir.join(FILE_NAME);
        let mut data = UsageData::default();
        match std::fs::read(&file) {
            Ok(bytes) => match serde_json::from_slice::<UsageFile>(&bytes) {
                Ok(parsed) if parsed.version == FILE_VERSION => data.apps = migrate(parsed.apps),
                Ok(parsed) => log::warn!(
                    "ignoring {}: unsupported version {}",
                    file.display(),
                    parsed.version
                ),
                Err(err) => log::warn!("ignoring corrupt {}: {err}", file.display()),
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => log::warn!("could not read {}: {err}", file.display()),
        }
        data.prune(now_secs(), exists);
        Self {
            inner: Arc::new(Inner {
                data: RwLock::new(data),
                file: Some(file),
                write_lock: Mutex::new(()),
            }),
        }
    }

    /// Runs `f` with a read view of the usage data.
    pub fn with<R>(&self, f: impl FnOnce(&UsageData) -> R) -> R {
        match self.inner.data.read() {
            Ok(d) => f(&d),
            Err(poisoned) => f(&poisoned.into_inner()),
        }
    }

    fn update(&self, f: impl FnOnce(&mut UsageData) -> bool) -> bool {
        match self.inner.data.write() {
            Ok(mut d) => f(&mut d),
            Err(poisoned) => f(&mut poisoned.into_inner()),
        }
    }

    /// Records a successful run of command `id` and persists it in the background.
    pub fn record(&self, id: &str) {
        self.update(|d| {
            d.record(id, now_secs());
            true
        });
        self.save_in_background();
    }

    /// Drops stale entries and those for which `exists(id)` is false; persists if anything changed.
    pub fn prune(&self, exists: impl Fn(&str) -> bool) {
        if self.update(|d| d.prune(now_secs(), exists)) {
            self.save_in_background();
        }
    }

    fn save_in_background(&self) {
        let this = self.clone();
        std::thread::spawn(move || {
            if let Err(err) = this.save() {
                log::warn!("could not save usage: {err}");
            }
        });
    }

    fn save(&self) -> Result<(), String> {
        let Some(file) = &self.inner.file else {
            return Ok(());
        };
        let _guard = match self.inner.write_lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let json = self.with(|d| {
            serde_json::to_vec_pretty(&UsageFile {
                version: FILE_VERSION,
                apps: d.apps.clone(),
            })
        });
        let json = json.map_err(|e| e.to_string())?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, file).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    #[test]
    fn record_counts_and_updates_last_used() {
        let mut u = UsageData::default();
        u.record("/A.app", NOW - DAY);
        u.record("/A.app", NOW);
        assert_eq!(
            u.apps["/A.app"],
            Entry {
                count: 2.0,
                last_used: NOW
            }
        );
        assert_eq!(u.frecency("/A.app", NOW), 8.0);
        assert_eq!(u.frecency("/B.app", NOW), 0.0);
    }

    #[test]
    fn decays_when_total_exceeds_limit_and_drops_small_entries() {
        let mut u = UsageData::default();
        u.apps.insert(
            "/Old.app".into(),
            Entry {
                count: 0.55,
                last_used: NOW,
            },
        );
        u.apps.insert(
            "/Big.app".into(),
            Entry {
                count: 999.0,
                last_used: NOW,
            },
        );
        // 0.55 + 999 + 1 > 1000 → ×0.9; Old drops to 0.495 < 0.5.
        u.record("/Big.app", NOW);
        assert!(!u.apps.contains_key("/Old.app"));
        assert!((u.apps["/Big.app"].count - 900.0).abs() < 1e-9);
    }

    #[test]
    fn recent_use_outweighs_old_use() {
        let mut u = UsageData::default();
        for _ in 0..20 {
            u.record("/A.app", NOW - 60 * DAY);
        }
        for _ in 0..5 {
            u.record("/B.app", NOW - 2 * HOUR);
        }
        assert!(u.frecency("/B.app", NOW) > u.frecency("/A.app", NOW));
    }

    #[test]
    fn prune_drops_missing_and_stale_entries() {
        let mut u = UsageData::default();
        u.record("/Fresh.app", NOW - DAY);
        u.record("/Stale.app", NOW - 91 * DAY);
        u.record("/Gone.app", NOW);
        assert!(u.prune(NOW, |p| p != "/Gone.app"));
        let mut kept: Vec<_> = u.apps.keys().map(String::as_str).collect();
        kept.sort_unstable();
        assert_eq!(kept, ["/Fresh.app"]);
        assert!(!u.prune(NOW, |_| true));
    }

    #[test]
    fn migrates_bundle_paths_to_app_command_ids() {
        let entry = Entry {
            count: 1.0,
            last_used: NOW,
        };
        let old = HashMap::from([
            ("/Applications/Safari.app".to_owned(), entry),
            ("system-settings:wifi".to_owned(), entry),
        ]);
        let mut keys: Vec<_> = migrate(old).into_keys().collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["apps:/Applications/Safari.app", "system-settings:wifi"]
        );
    }
}

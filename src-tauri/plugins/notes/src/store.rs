//! Notes on disk: one markdown file per note, `<id>.md` in the notes dir. The files are the only
//! source of truth: a note's title is its first line, its order the file's modification time.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

const EXTENSION: &str = "md";
const UNTITLED: &str = "Untitled";

/// A note in the Manage Notes list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub title: String,
    /// Unix seconds.
    pub modified: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    /// Markdown.
    pub content: String,
    /// Unix seconds.
    pub modified: u64,
}

pub struct Store {
    /// `None` without an app data dir: there are no notes then.
    dir: Option<PathBuf>,
}

impl Store {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self { dir }
    }

    fn path(&self, id: &str) -> Result<PathBuf, String> {
        let dir = self
            .dir
            .as_deref()
            .ok_or("Notes are unavailable: no app data dir")?;
        if !valid_id(id) {
            return Err(format!("invalid note id {id:?}"));
        }
        Ok(dir.join(format!("{id}.{EXTENSION}")))
    }

    /// Notes whose title or content contains `query` (case-insensitive), newest modified first.
    pub fn list(&self, query: &str) -> Result<Vec<Summary>, String> {
        let Some(dir) = &self.dir else {
            return Ok(Vec::new());
        };
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(format!("could not read notes: {err}")),
        };
        let notes = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != EXTENSION) {
                    return None;
                }
                let id = path.file_stem()?.to_str()?.to_owned();
                read_note(&path, id)
                    .inspect_err(|e| log::warn!("skipping note {}: {e}", path.display()))
                    .ok()
            })
            .collect();
        Ok(matching(notes, query))
    }

    pub fn read(&self, id: &str) -> Result<Note, String> {
        let path = self.path(id)?;
        read_note(&path, id.to_owned()).map_err(|e| match e.kind() {
            ErrorKind::NotFound => "This note no longer exists".to_owned(),
            _ => format!("could not read the note: {e}"),
        })
    }

    /// Writes the note; blank `content` removes its file instead (an empty note isn't kept).
    pub fn save(&self, id: &str, content: &str) -> Result<(), String> {
        let path = self.path(id)?;
        if content.trim().is_empty() {
            return remove(&path);
        }
        let write = || {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension("md.tmp");
            std::fs::write(&tmp, content)?;
            std::fs::rename(&tmp, &path)
        };
        write().map_err(|e| format!("could not save the note: {e}"))
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        remove(&self.path(id)?)
    }

    /// A time-based id (milliseconds since the epoch) no note has yet.
    pub fn new_id(&self) -> String {
        let mut n = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        loop {
            let id = n.to_string();
            if !self.path(&id).is_ok_and(|p| p.exists()) {
                return id;
            }
            n += 1;
        }
    }
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(err) if err.kind() != ErrorKind::NotFound => {
            Err(format!("could not delete the note: {err}"))
        }
        _ => Ok(()),
    }
}

/// A file name without the extension; never a path or a hidden file.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\', '\0'])
}

fn read_note(path: &Path, id: String) -> std::io::Result<Note> {
    let content = std::fs::read_to_string(path)?;
    let modified = std::fs::metadata(path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(Note {
        id,
        content,
        modified,
    })
}

/// The list order and filter: notes matching `query` in title or content (case-insensitive),
/// newest modified first (then by id, newest first).
fn matching(notes: Vec<Note>, query: &str) -> Vec<Summary> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<Summary> = notes
        .into_iter()
        .filter_map(|note| {
            let title = title(&note.content);
            let hit = query.is_empty()
                || title.to_lowercase().contains(&query)
                || note.content.to_lowercase().contains(&query);
            hit.then_some(Summary {
                id: note.id,
                title,
                modified: note.modified,
            })
        })
        .collect();
    found.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| b.id.cmp(&a.id)));
    found
}

/// The note's title: its first non-blank line with markdown markers stripped, or "Untitled".
pub fn title(markdown: &str) -> String {
    markdown
        .lines()
        .map(plain_line)
        .find(|line| !line.is_empty())
        .unwrap_or_else(|| UNTITLED.to_owned())
}

/// A markdown line as plain text: no block markers (headings, quotes, list items, task boxes),
/// emphasis, code ticks, link targets or escapes. Rules and fences become empty.
fn plain_line(line: &str) -> String {
    let line = strip_block_markers(line).trim();
    if line == "&nbsp;" || (line.len() >= 3 && line.chars().all(|c| matches!(c, '-' | '*' | '_'))) {
        return String::new();
    }
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek().is_some_and(char::is_ascii_punctuation) => {
                out.extend(chars.next());
            }
            '*' | '`' => {}
            '~' if chars.peek() == Some(&'~') => {
                chars.next();
            }
            '_' if chars.peek() == Some(&'_') => {
                chars.next();
            }
            // A link's target: `[text](url)` keeps only the text.
            '(' if out.ends_with(']') => {
                out.pop();
                for c in chars.by_ref() {
                    if c == ')' {
                        break;
                    }
                }
            }
            '[' => {}
            _ => out.push(c),
        }
    }
    out.trim().to_owned()
}

fn strip_block_markers(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        let rest = if let Some(rest) = s.strip_prefix('>') {
            rest
        } else if s.starts_with('#') {
            s.trim_start_matches('#')
        } else if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|m| s.strip_prefix(m)) {
            rest
        } else if let Some(rest) = ["[ ]", "[x]", "[X]"].iter().find_map(|m| s.strip_prefix(m)) {
            rest
        } else if let Some(rest) = ordered_marker(s) {
            rest
        } else {
            return s;
        };
        s = rest;
    }
}

/// `1. ` / `1) `: the rest of the line.
fn ordered_marker(s: &str) -> Option<&str> {
    let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    let rest = &s[digits..];
    rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_is_the_first_line_without_markdown() {
        assert_eq!(title("# Shopping *list*\n- milk"), "Shopping list");
        assert_eq!(title("\n\n- [ ] Call **Bob** at `5`"), "Call Bob at 5");
        assert_eq!(
            title("> 1. See [the docs](https://x.y/z) ~~now~~"),
            "See the docs now"
        );
        assert_eq!(
            title("snake_case and 2\\* stars"),
            "snake_case and 2* stars"
        );
        assert_eq!(title("---\n```\ncode"), "code");
        assert_eq!(title(""), "Untitled");
        assert_eq!(title("#\n&nbsp;\n"), "Untitled");
    }

    fn note(id: &str, content: &str, modified: u64) -> Note {
        Note {
            id: id.to_owned(),
            content: content.to_owned(),
            modified,
        }
    }

    fn ids(found: Vec<Summary>) -> Vec<String> {
        found.into_iter().map(|s| s.id).collect()
    }

    #[test]
    fn list_is_newest_modified_first_and_filters_title_and_content() {
        let notes = || {
            vec![
                note("1", "# Groceries\nmilk, eggs", 300),
                note("2", "# Ideas\nA launcher for MILK delivery", 100),
                note("3", "# Trip", 200),
            ]
        };
        assert_eq!(ids(matching(notes(), "")), ["1", "3", "2"]);
        assert_eq!(ids(matching(notes(), " Milk ")), ["1", "2"]);
        assert_eq!(ids(matching(notes(), "trip")), ["3"]);
        assert!(matching(notes(), "nothing").is_empty());
    }
}

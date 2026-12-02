//! Clipboard items in SQLite. Pure storage: no AppKit, so the dedupe/order/retention rules are
//! unit-tested against an in-memory database.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

/// How long an unpinned item is kept after it was last copied.
pub const MAX_AGE_SECS: u64 = 90 * 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Image,
    Files,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Image => "image",
            Kind::Files => "files",
        }
    }

    fn parse(s: &str) -> Kind {
        match s {
            "image" => Kind::Image,
            "files" => Kind::Files,
            _ => Kind::Text,
        }
    }
}

/// A new clipboard entry, before it gets an id.
#[derive(Debug, Clone)]
pub struct NewItem {
    pub kind: Kind,
    /// Text, or the file paths joined by newlines.
    pub text: Option<String>,
    /// Image file name in the images dir.
    pub image: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    /// Image file size.
    pub bytes: Option<i64>,
    /// Content hash, unique: copying the same content again moves the item to the top.
    pub hash: i64,
    pub source_name: Option<String>,
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: i64,
    pub kind: Kind,
    pub text: Option<String>,
    pub image: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub bytes: Option<i64>,
    pub source_name: Option<String>,
    pub source_path: Option<String>,
    pub created: u64,
    pub copied: u64,
    pub pinned: bool,
}

pub struct Store {
    db: Connection,
}

/// Characters of an item's text the list reads (titles never need more).
const LIST_TEXT_CHARS: i64 = 400;

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(db: Connection) -> rusqlite::Result<Self> {
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS items (
                 id INTEGER PRIMARY KEY,
                 kind TEXT NOT NULL,
                 text TEXT,
                 image TEXT,
                 width INTEGER,
                 height INTEGER,
                 bytes INTEGER,
                 hash INTEGER NOT NULL UNIQUE,
                 source_name TEXT,
                 source_path TEXT,
                 created INTEGER NOT NULL,
                 copied INTEGER NOT NULL,
                 pinned INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS items_order ON items (pinned DESC, copied DESC);",
        )?;
        Ok(Self { db })
    }

    /// The id of the item with this content hash, if any.
    pub fn find(&self, hash: i64) -> rusqlite::Result<Option<i64>> {
        self.db
            .query_row("SELECT id FROM items WHERE hash = ?1", [hash], |r| r.get(0))
            .optional()
    }

    /// Adds `item` copied at `now`; if its content is already stored, that item moves to the top
    /// instead (and takes the new source). Returns the id and whether it was new.
    pub fn add(&self, item: &NewItem, now: u64) -> rusqlite::Result<(i64, bool)> {
        if let Some(id) = self.find(item.hash)? {
            self.db.execute(
                "UPDATE items SET copied = ?2, source_name = ?3, source_path = ?4 WHERE id = ?1",
                params![id, now as i64, item.source_name, item.source_path],
            )?;
            return Ok((id, false));
        }
        self.db.execute(
            "INSERT INTO items (kind, text, image, width, height, bytes, hash, source_name,
                                source_path, created, copied)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
            params![
                item.kind.as_str(),
                item.text,
                item.image,
                item.width,
                item.height,
                item.bytes,
                item.hash,
                item.source_name,
                item.source_path,
                now as i64
            ],
        )?;
        Ok((self.db.last_insert_rowid(), true))
    }

    /// Marks the item as copied now (pasting or copying from the history moves it to the top).
    pub fn touch(&self, id: i64, now: u64) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE items SET copied = ?2 WHERE id = ?1",
            params![id, now as i64],
        )?;
        Ok(())
    }

    /// Searches text and file paths, with image matching supplied by the caller. Pinned items come
    /// first, then the most recently copied. Texts are cut to the first few hundred characters.
    pub fn list(
        &self,
        query: &str,
        limit: usize,
        mut image_matches: impl FnMut(&Item) -> bool,
    ) -> rusqlite::Result<Vec<Item>> {
        let pattern = format!(
            "%{}%",
            query
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let mut stmt = self.db.prepare(
            "SELECT id, kind, substr(text, 1, ?3), image, width, height, bytes, source_name,
                    source_path, created, copied, pinned
             FROM items
             WHERE ?1 = '' OR text LIKE ?2 ESCAPE '\\' OR kind = 'image'
             ORDER BY pinned DESC, copied DESC",
        )?;
        let rows = stmt.query_map(params![query, pattern, LIST_TEXT_CHARS], row_to_item)?;
        rows.filter(|row| match row {
            Ok(item) if !query.is_empty() && item.kind == Kind::Image => image_matches(item),
            _ => true,
        })
        .take(limit)
        .collect()
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Item>> {
        self.db
            .query_row(
                "SELECT id, kind, text, image, width, height, bytes, source_name, source_path,
                        created, copied, pinned
                 FROM items WHERE id = ?1",
                [id],
                row_to_item,
            )
            .optional()
    }

    pub fn set_pinned(&self, id: i64, pinned: bool) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE items SET pinned = ?2 WHERE id = ?1",
            params![id, pinned],
        )?;
        Ok(())
    }

    /// Deletes the item; returns its image file name, for the caller to remove.
    pub fn delete(&self, id: i64) -> rusqlite::Result<Option<String>> {
        let image = self
            .db
            .query_row("SELECT image FROM items WHERE id = ?1", [id], |r| {
                r.get::<_, Option<String>>(0)
            })
            .optional()?
            .flatten();
        self.db.execute("DELETE FROM items WHERE id = ?1", [id])?;
        Ok(image)
    }

    /// Deletes unpinned items last copied more than [`MAX_AGE_SECS`] before `now`; returns their
    /// image file names.
    pub fn prune(&self, now: u64) -> rusqlite::Result<Vec<String>> {
        let cutoff = now.saturating_sub(MAX_AGE_SECS) as i64;
        let images = {
            let mut stmt = self.db.prepare(
                "SELECT image FROM items WHERE pinned = 0 AND copied < ?1 AND image IS NOT NULL",
            )?;
            stmt.query_map([cutoff], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?
        };
        self.db.execute(
            "DELETE FROM items WHERE pinned = 0 AND copied < ?1",
            [cutoff],
        )?;
        Ok(images)
    }
}

fn row_to_item(r: &rusqlite::Row) -> rusqlite::Result<Item> {
    Ok(Item {
        id: r.get(0)?,
        kind: Kind::parse(&r.get::<_, String>(1)?),
        text: r.get(2)?,
        image: r.get(3)?,
        width: r.get(4)?,
        height: r.get(5)?,
        bytes: r.get(6)?,
        source_name: r.get(7)?,
        source_path: r.get(8)?,
        created: r.get::<_, i64>(9)? as u64,
        copied: r.get::<_, i64>(10)? as u64,
        pinned: r.get(11)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn text(s: &str, hash: i64) -> NewItem {
        NewItem {
            kind: Kind::Text,
            text: Some(s.to_owned()),
            image: None,
            width: None,
            height: None,
            bytes: None,
            hash,
            source_name: None,
            source_path: None,
        }
    }

    fn texts(store: &Store, query: &str) -> Vec<String> {
        store
            .list(query, 100, |item| {
                crate::title(item)
                    .to_ascii_lowercase()
                    .contains(&query.to_ascii_lowercase())
            })
            .unwrap()
            .into_iter()
            .filter_map(|i| i.text)
            .collect()
    }

    #[test]
    fn copying_again_moves_to_top_without_duplicating() {
        let s = Store::in_memory().unwrap();
        let (a, new_a) = s.add(&text("a", 1), NOW).unwrap();
        s.add(&text("b", 2), NOW + 1).unwrap();
        let (again, new_again) = s.add(&text("a", 1), NOW + 2).unwrap();
        assert!(new_a && !new_again);
        assert_eq!(a, again);
        assert_eq!(texts(&s, ""), ["a", "b"]);
    }

    #[test]
    fn pinned_first_and_search_filters() {
        let s = Store::in_memory().unwrap();
        let (old, _) = s.add(&text("hello world", 1), NOW).unwrap();
        s.add(&text("other 100%", 2), NOW + 1).unwrap();
        s.set_pinned(old, true).unwrap();
        assert_eq!(texts(&s, ""), ["hello world", "other 100%"]);
        assert_eq!(texts(&s, "WORLD"), ["hello world"]);
        // `%` is matched literally.
        assert_eq!(texts(&s, "0%"), ["other 100%"]);
    }

    #[test]
    fn searches_image_titles_before_limiting_results() {
        let s = Store::in_memory().unwrap();
        let image = |hash, width, height| NewItem {
            kind: Kind::Image,
            text: None,
            image: Some(format!("{hash}.png")),
            width,
            height,
            bytes: None,
            hash,
            source_name: None,
            source_path: None,
        };
        let (older, _) = s.add(&image(1, Some(1280), Some(720)), NOW).unwrap();
        let (newer, _) = s.add(&image(2, Some(1920), Some(1080)), NOW + 1).unwrap();
        s.set_pinned(older, true).unwrap();
        s.add(&text("image in text", 3), NOW + 2).unwrap();
        let search = |query: &str, limit| {
            s.list(query, limit, |item| {
                crate::title(item)
                    .to_ascii_lowercase()
                    .contains(&query.to_ascii_lowercase())
            })
            .unwrap()
            .into_iter()
            .map(|item| item.id)
            .collect::<Vec<_>>()
        };
        assert_eq!(search("IMA", 2), [older, 3]);
        assert_eq!(search("1280×720", 1), [older]);
        assert_eq!(search("1920×1080", 1), [newer]);
        assert!(search("1280x720", 10).is_empty());
    }

    #[test]
    fn prune_keeps_recent_and_pinned() {
        let s = Store::in_memory().unwrap();
        let (pinned, _) = s.add(&text("pinned", 1), NOW - MAX_AGE_SECS - 10).unwrap();
        s.set_pinned(pinned, true).unwrap();
        s.add(&text("stale", 2), NOW - MAX_AGE_SECS - 10).unwrap();
        s.add(&text("fresh", 3), NOW - 10).unwrap();
        s.prune(NOW).unwrap();
        assert_eq!(texts(&s, ""), ["pinned", "fresh"]);
    }
}

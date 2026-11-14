//! Imports the supported user-created data from a Raycast export.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use flate2::read::GzDecoder;
use keyflow_quicklinks::Quicklinks;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

static IMPORT_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    quicklinks_imported: usize,
    notes_imported: usize,
    duplicates_skipped: usize,
    unsupported_skipped: usize,
    warnings: Vec<String>,
}

/// OpenSSL's export format uses a 16-byte prefix before gzip. Keep decrypted data in memory only.
fn read_export(path: &str, password: &str) -> Result<Value, String> {
    let raw = std::fs::read(path).map_err(|e| format!("Could not read the export: {e}"))?;
    let data = if raw.starts_with(b"{") || raw.starts_with(&[0x1f, 0x8b]) {
        raw
    } else {
        if password.contains(['\n', '\r']) {
            return Err("The password must not contain a line break".to_owned());
        }
        let mut child = Command::new("/usr/bin/openssl")
            .args([
                "enc",
                "-d",
                "-aes-256-cbc",
                "-nosalt",
                "-in",
                path,
                "-pass",
                "stdin",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Could not open the export: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            writeln!(stdin, "{password}").map_err(|e| format!("Could not read the export: {e}"))?;
        }
        let result = child
            .wait_with_output()
            .map_err(|e| format!("Could not read the export: {e}"))?;
        if !result.status.success() || result.stdout.len() < 16 {
            return Err("Could not read the export. Check the file and password.".to_owned());
        }
        result.stdout[16..].to_vec()
    };
    let mut json = Vec::new();
    if data.starts_with(&[0x1f, 0x8b]) {
        GzDecoder::new(data.as_slice())
            .read_to_end(&mut json)
            .map_err(|_| "Could not read the export. Check the file and password.".to_owned())?;
    } else {
        json = data;
    }
    let value: Value = serde_json::from_slice(&json)
        .map_err(|_| "Could not read the export. Check the file and password.".to_owned())?;
    if !value.is_object()
        || (value.get("builtin_package_quicklinks").is_none()
            && value.get("builtin_package_raycastNotes").is_none())
    {
        return Err("This file does not contain a supported Raycast export.".to_owned());
    }
    Ok(value)
}

/// Stable local IDs make an interrupted or repeated import safe without a separate state file.
fn source_id(value: &Value, field: &str) -> Option<String> {
    let id = value.get(field)?.as_str()?;
    if id.is_empty() || id.len() > 100 {
        return None;
    }
    let mut out = String::from("raycast-");
    for byte in id.bytes() {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    Some(out)
}

fn plain_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(
            ch,
            '\\' | '`'
                | '*'
                | '_'
                | '{'
                | '}'
                | '['
                | ']'
                | '<'
                | '>'
                | '#'
                | '+'
                | '-'
                | '.'
                | '!'
                | '|'
                | '~'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn import(app: &AppHandle, path: &str, password: &str) -> Result<Report, String> {
    let _guard = IMPORT_LOCK
        .lock()
        .map_err(|_| "Import is unavailable".to_owned())?;
    let export = read_export(path, password)?;
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not access app data: {e}"))?;
    let store = keyflow_notes::store::Store::new(Some(dir.join("notes")));
    let mut note_ids: std::collections::HashSet<String> =
        store.list("")?.into_iter().map(|n| n.id).collect();
    let quicklinks = app.state::<Arc<Quicklinks>>();
    let mut report = Report::default();
    let mut argument_count = 0;
    let mut app_count = 0;
    let mut invalid_count = 0;
    let mut disabled_count = 0;
    if let Some(links) = export
        .pointer("/builtin_package_quicklinks/quicklinks")
        .and_then(Value::as_array)
    {
        for link in links {
            let (Some(id), Some(name), Some(url)) = (
                source_id(link, "uuid"),
                link.get("name").and_then(Value::as_str),
                link.get("url").and_then(Value::as_str),
            ) else {
                invalid_count += 1;
                continue;
            };
            if quicklinks.get(&id).is_some() {
                report.duplicates_skipped += 1;
            } else if link.get("isEnabled").and_then(Value::as_bool) == Some(false) {
                disabled_count += 1;
            } else if url.contains('{') && url.contains('}') {
                argument_count += 1;
            } else if link
                .get("applicationID")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty())
            {
                app_count += 1;
            } else if name.trim().is_empty() || url.trim().is_empty() {
                invalid_count += 1;
            } else {
                if quicklinks
                    .import(&id, name, url)
                    .map_err(|e| format!("Import stopped; earlier items were kept: {e}"))?
                {
                    report.quicklinks_imported += 1;
                    let _ = app.emit("index-updated", ());
                } else {
                    report.duplicates_skipped += 1;
                }
            }
        }
    }
    if let Some(notes) = export
        .pointer("/builtin_package_raycastNotes/notes")
        .and_then(Value::as_array)
    {
        for note in notes {
            let (Some(id), Some(content)) = (
                source_id(note, "id"),
                note.get("text").and_then(Value::as_str),
            ) else {
                invalid_count += 1;
                continue;
            };
            if note_ids.contains(&id) {
                report.duplicates_skipped += 1;
            } else if content.trim().is_empty() {
                invalid_count += 1;
            } else {
                store
                    .save(&id, &plain_markdown(content))
                    .map_err(|e| format!("Import stopped; earlier items were kept: {e}"))?;
                note_ids.insert(id);
                report.notes_imported += 1;
            }
        }
    }
    report.unsupported_skipped = argument_count + app_count + disabled_count + invalid_count;
    if argument_count > 0 {
        report.warnings.push(format!(
            "{argument_count} quicklinks with arguments were skipped."
        ));
    }
    if app_count > 0 {
        report.warnings.push(format!("{app_count} quicklinks with an application were skipped because their application could not be preserved."));
    }
    if disabled_count > 0 {
        report.warnings.push(format!(
            "{disabled_count} disabled quicklinks were skipped."
        ));
    }
    if invalid_count > 0 {
        report.warnings.push(format!(
            "{invalid_count} empty or unsupported items were skipped."
        ));
    }
    if report.notes_imported > 0 {
        report
            .warnings
            .push("Notes were imported as plain text; their formatting may be lost.".to_owned());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};

    #[test]
    fn reads_encrypted_export_and_rejects_wrong_password() {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
        gzip.write_all(br#"{"builtin_package_quicklinks":{"quicklinks":[]}}"#)
            .unwrap();
        let mut payload = vec![0; 16];
        payload.extend(gzip.finish().unwrap());
        let mut encrypt = Command::new("/usr/bin/openssl")
            .args([
                "enc",
                "-aes-256-cbc",
                "-nosalt",
                "-pass",
                "pass:test-password",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        encrypt.stdin.take().unwrap().write_all(&payload).unwrap();
        let encrypted = encrypt.wait_with_output().unwrap();
        assert!(encrypted.status.success());
        let path =
            std::env::temp_dir().join(format!("keyflow-raycast-import-{}", std::process::id()));
        std::fs::write(&path, encrypted.stdout).unwrap();
        let path_string = path.to_str().unwrap();
        assert!(read_export(path_string, "test-password").is_ok());
        assert!(read_export(path_string, "incorrect").is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn source_identifiers_are_stable_and_plain_text_is_escaped() {
        let value = serde_json::json!({"uuid": "some/id"});
        assert_eq!(source_id(&value, "uuid"), source_id(&value, "uuid"));
        assert!(!source_id(&value, "uuid").unwrap().contains('/'));
        assert_eq!(
            plain_markdown("# heading\n**bold**"),
            "\\# heading\n\\*\\*bold\\*\\*"
        );
    }
}

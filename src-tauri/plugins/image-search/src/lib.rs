//! The Image Search plugin: "Search Clipboard Image with Yandex" uploads the image on the pasteboard
//! to Yandex Images and opens the results page in the browser. Errors are toasts.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;
use tauri::AppHandle;

use keyflow_macos::pasteboard::{self, Image};
use keyflow_macos::{self as macos, http};
use keyflow_plugin::{Command, Plugin, ToastKind, command_id, host};

pub const ID: &str = "image-search";
const YANDEX: &str = "yandex";
/// Icon drawn by the UI (`useIcon`).
const ICON: &str = "builtin:imagesearch";
/// The upload the Yandex Images page makes (`format=json`, `request` = the block to answer with).
/// Not a public API; it may change.
const UPLOAD_URL: &str = "https://yandex.ru/images/search?rpt=imageview&format=json&request=%7B%22blocks%22%3A%5B%7B%22block%22%3A%22b-page_type_search-by-image__link%22%7D%5D%7D";
const RESULTS_URL: &str = "https://yandex.ru/images/search";
const BOUNDARY: &str = "keyflow-image-search-boundary";
const MAX_IMAGE_BYTES: usize = 20 << 20;
const MAX_RESPONSE_BYTES: usize = 1 << 20;
const TIMEOUT: Duration = Duration::from_secs(30);

pub struct ImageSearchPlugin;

impl Plugin for ImageSearchPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "Image Search"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        vec![Command {
            id: command_id(ID, YANDEX),
            title: "Search Clipboard Image with Yandex".to_owned(),
            subtitle: "Image Search",
            icon: ICON.to_owned(),
            file: None,
            actions: Vec::new(),
            shortcut: None,
            running: false,
            card: None,
        }]
    }

    /// Returns right away; reading the clipboard, the upload and the browser run on their own thread
    /// (the panel hides).
    fn run(&self, app: &AppHandle, key: &str) -> Result<(), String> {
        if key != YANDEX {
            return Err(format!("unknown Image Search command {key:?}"));
        }
        let app = app.clone();
        std::thread::spawn(move || search(&app));
        Ok(())
    }

    fn exists(&self, key: &str) -> bool {
        key == YANDEX
    }
}

/// An image ready for upload: bytes and MIME type.
struct Upload {
    bytes: Vec<u8>,
    mime: &'static str,
}

fn search(app: &AppHandle) {
    let image = match clipboard_image(app) {
        Ok(Some(image)) => image,
        Ok(None) => {
            host(app).toast(ToastKind::Failure, "No image in clipboard", None);
            return;
        }
        Err(err) => return fail(app, err),
    };
    let opened = upload(&image)
        .and_then(|response| results_url(&response))
        .and_then(|url| macos::open_url(&url));
    if let Err(err) = opened {
        fail(app, err);
    }
}

fn fail(app: &AppHandle, err: String) {
    log::warn!("image search failed: {err}");
    host(app).toast(ToastKind::Failure, "Image search failed", Some(err));
}

/// The image on the pasteboard, if any. The pasteboard is read on the main thread (AppKit); copied
/// image files are read here.
fn clipboard_image(app: &AppHandle) -> Result<Option<Upload>, String> {
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(pasteboard::image());
    })
    .map_err(|e| e.to_string())?;
    let image = rx
        .recv()
        .map_err(|_| "could not read the clipboard".to_owned())?;
    match image {
        None => Ok(None),
        Some(Image::Png(bytes)) => Ok(Some(Upload {
            bytes,
            mime: "image/png",
        })),
        Some(Image::Files(paths)) => {
            let found = paths.iter().find_map(|path| Some((path, mime_of(path)?)));
            match found {
                None => Ok(None),
                Some((path, mime)) => {
                    let bytes =
                        std::fs::read(path).map_err(|e| format!("could not read {path}: {e}"))?;
                    Ok(Some(Upload { bytes, mime }))
                }
            }
        }
    }
}

/// MIME type of a copied file Yandex takes, by its extension.
fn mime_of(path: &str) -> Option<&'static str> {
    let extension = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// Uploads the image; returns Yandex's JSON response.
fn upload(image: &Upload) -> Result<Vec<u8>, String> {
    if image.bytes.len() > MAX_IMAGE_BYTES {
        return Err("the image is larger than 20 MB".to_owned());
    }
    let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
    let body = multipart(&image.bytes, image.mime);
    http::post(
        UPLOAD_URL,
        &content_type,
        &body,
        MAX_RESPONSE_BYTES,
        TIMEOUT,
    )
}

/// A `multipart/form-data` body with one file field, `upfile`.
fn multipart(bytes: &[u8], mime: &str) -> Vec<u8> {
    let name = format!("image.{}", mime.trim_start_matches("image/"));
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"upfile\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// The results page for Yandex's upload response. The image's id is in `blocks[0].params.cbirId`
/// (the page takes it as `cbir_id`); a `url` query string in the same place is used as-is when
/// present. Yandex answers 200 even for files it cannot use, so a response with neither is an error.
fn results_url(response: &[u8]) -> Result<String, String> {
    let json: Value = serde_json::from_slice(response)
        .map_err(|e| format!("unexpected response from Yandex: {e}"))?;
    let params = json.pointer("/blocks/0/params");
    if let Some(id) = params.and_then(|p| p.get("cbirId")).and_then(Value::as_str) {
        return Ok(format!(
            "{RESULTS_URL}?rpt=imageview&cbir_id={}",
            encode(id)
        ));
    }
    if let Some(query) = params.and_then(|p| p.get("url")).and_then(Value::as_str) {
        return Ok(format!("{RESULTS_URL}?{query}"));
    }
    Err("Yandex did not return a results link".to_owned())
}

/// Percent-encodes everything but unreserved characters (the image id contains `/`).
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::results_url;

    #[test]
    fn results_url_comes_from_the_image_id() {
        let response = br#"{"blocks":[{"params":{"cbirId":"1534468/dqG_wBtf"}}]}"#;
        assert_eq!(
            results_url(response).as_deref(),
            Ok("https://yandex.ru/images/search?rpt=imageview&cbir_id=1534468%2FdqG_wBtf")
        );
        assert!(results_url(br#"{"blocks":[{"params":{}}]}"#).is_err());
    }
}

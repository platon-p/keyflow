//! Site icons for links in the clipboard history.
//!
//! Fetched here rather than by the web view: many sites send `Cross-Origin-Resource-Policy:
//! same-origin`, which blocks their icons in keyflow's page. The site's home page is read for its
//! declared icons (largest first), falling back to `/favicon.ico`. Results — including "no icon" —
//! are cached in memory for the session and on disk (`clipboard-favicons/`). Only the link's own
//! site is contacted.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Duration;

use base64::Engine;
use block2::RcBlock;
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSString, NSURL, NSURLResponse,
    NSURLSession,
};

const TIMEOUT: Duration = Duration::from_secs(6);
/// Page bytes scanned for `<link rel=icon>` (they live in `<head>`).
const MAX_HTML: usize = 512 * 1024;
const MAX_ICON: usize = 1024 * 1024;
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
                          (KHTML, like Gecko) Version/18.0 Safari/605.1.15";

pub struct Favicons {
    dir: PathBuf,
    /// Origin → data URL, or `None` when the site has no usable icon.
    cache: Mutex<HashMap<String, Option<String>>>,
}

impl Favicons {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Data URL of the icon of `url`'s site. Blocking (network); call off the main thread.
    pub fn get(&self, url: &str) -> Result<String, String> {
        let origin = origin(url).ok_or("not a web link")?;
        if let Some(hit) = self.lock().get(&origin) {
            return hit.clone().ok_or_else(|| "no icon".to_owned());
        }
        let file = self.dir.join(cache_name(&origin));
        let icon = match std::fs::read_to_string(&file) {
            Ok(cached) => (!cached.is_empty()).then_some(cached),
            Err(_) => {
                let icon = fetch_icon(&origin);
                // An empty file remembers "no icon" so the site isn't asked again.
                let _ = std::fs::create_dir_all(&self.dir);
                if let Err(err) = std::fs::write(&file, icon.as_deref().unwrap_or("")) {
                    log::warn!("could not cache favicon of {origin}: {err}");
                }
                icon
            }
        };
        self.lock().insert(origin, icon.clone());
        icon.ok_or_else(|| "no icon".to_owned())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Option<String>>> {
        match self.cache.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

/// `https://host[:port]` of an http(s) URL.
fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?; // drop userinfo
    (!host.is_empty()).then(|| format!("{scheme}://{}", host.to_ascii_lowercase()))
}

fn cache_name(origin: &str) -> String {
    origin
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn fetch_icon(origin: &str) -> Option<String> {
    let mut candidates = Vec::new();
    if let Some((html, _)) = fetch(&format!("{origin}/"), MAX_HTML) {
        candidates = icon_links(&String::from_utf8_lossy(&html), origin);
    }
    candidates.push(format!("{origin}/favicon.ico"));
    candidates.into_iter().find_map(|url| {
        let (bytes, mime) = fetch(&url, MAX_ICON)?;
        let mime = mime.filter(|m| m.starts_with("image/"))?;
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        Some(format!("data:{mime};base64,{encoded}"))
    })
}

/// GETs `url` (following redirects); returns the body and its MIME type for a 2xx response.
fn fetch(url: &str, max: usize) -> Option<(Vec<u8>, Option<String>)> {
    let ns_url = NSURL::URLWithString(&NSString::from_str(url))?;
    let request = NSMutableURLRequest::requestWithURL(&ns_url);
    request.setTimeoutInterval(TIMEOUT.as_secs_f64());
    request.setValue_forHTTPHeaderField(
        Some(&NSString::from_str(USER_AGENT)),
        &NSString::from_str("User-Agent"),
    );
    let (tx, rx) = mpsc::channel();
    let handler = RcBlock::new(
        move |data: *mut NSData, response: *mut NSURLResponse, _error: *mut NSError| {
            // SAFETY: NSURLSession passes valid (or nil) objects for the duration of the call.
            let (data, response) = unsafe { (data.as_ref(), response.as_ref()) };
            let result = data.zip(response).and_then(|(data, response)| {
                let status = response
                    .downcast_ref::<NSHTTPURLResponse>()
                    .map_or(200, |http| http.statusCode());
                let body = data.to_vec();
                ((200..300).contains(&status) && body.len() <= max)
                    .then(|| (body, response.MIMEType().map(|m| m.to_string())))
            });
            let _ = tx.send(result);
        },
    );
    // SAFETY: the handler matches the documented completion block signature.
    let task = unsafe {
        NSURLSession::sharedSession().dataTaskWithRequest_completionHandler(&request, &handler)
    };
    task.resume();
    rx.recv_timeout(TIMEOUT + Duration::from_secs(1))
        .ok()
        .flatten()
}

/// Icon URLs declared by `<link rel="…icon…" href>` in `html`, largest `sizes` first (Apple touch
/// icons count as large), resolved against `origin`.
fn icon_links(html: &str, origin: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<(u32, String)> = Vec::new();
    let mut rest = 0;
    while let Some(start) = lower[rest..].find("<link") {
        let start = rest + start;
        let Some(len) = lower[start..].find('>') else {
            break;
        };
        let tag = &html[start..start + len];
        rest = start + len;
        let rel = attr(tag, "rel").unwrap_or_default().to_ascii_lowercase();
        if !rel
            .split_whitespace()
            .any(|r| r == "icon" || r == "apple-touch-icon")
        {
            continue;
        }
        let Some(href) = attr(tag, "href") else {
            continue;
        };
        let size = attr(tag, "sizes")
            .and_then(|s| s.split(['x', 'X']).next()?.trim().parse().ok())
            .unwrap_or(if rel.contains("apple-touch-icon") {
                180
            } else {
                16
            });
        found.push((size, resolve(&href.replace("&amp;", "&"), origin)));
    }
    found.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    found.into_iter().map(|(_, url)| url).collect()
}

/// The value of attribute `name` in an HTML tag (quoted or bare).
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find(name) {
        let pos = from + pos;
        from = pos + name.len();
        // Must be a whole attribute name followed by `=`.
        let before_ok = pos == 0 || lower.as_bytes()[pos - 1].is_ascii_whitespace();
        let after = lower[from..].trim_start();
        if !before_ok || !after.starts_with('=') {
            continue;
        }
        let value = tag[tag.len() - after.len() + 1..].trim_start();
        return Some(match value.chars().next()? {
            q @ ('"' | '\'') => value[1..].split(q).next()?.to_owned(),
            // Bare: up to whitespace; a trailing `/` is the self-closing tag's.
            _ => value
                .split_whitespace()
                .next()?
                .trim_end_matches('/')
                .to_owned(),
        });
    }
    None
}

fn resolve(href: &str, origin: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_owned()
    } else if let Some(rest) = href.strip_prefix("//") {
        let scheme = origin.split("://").next().unwrap_or("https");
        format!("{scheme}://{rest}")
    } else if href.starts_with('/') {
        format!("{origin}{href}")
    } else {
        format!("{origin}/{href}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_of_links() {
        assert_eq!(
            origin("https://www.Instagram.com/p/Derl4HiMujN/").as_deref(),
            Some("https://www.instagram.com")
        );
        assert_eq!(
            origin("http://a.b:8080?x=1").as_deref(),
            Some("http://a.b:8080")
        );
        assert_eq!(origin("ftp://x"), None);
    }

    #[test]
    fn icon_links_largest_first_and_resolved() {
        let html = r#"<head>
            <link rel="stylesheet" href="/a.css">
            <link data-x="1" rel="icon" sizes="32x32" href="/small.png" />
            <LINK REL="apple-touch-icon" href='//cdn.example.com/touch.png'>
            <link rel="shortcut icon" href="fav.ico">
            <link rel=icon sizes=192x192 href=https://static.example.com/big.webp>
        </head>"#;
        assert_eq!(
            icon_links(html, "https://example.com"),
            [
                "https://static.example.com/big.webp",
                "https://cdn.example.com/touch.png",
                "https://example.com/small.png",
                "https://example.com/fav.ico",
            ]
        );
    }
}

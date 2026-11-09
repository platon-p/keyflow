//! Plain HTTP requests through `NSURLSession` (system proxy settings, ATS, no extra TLS stack).

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSString, NSURL, NSURLResponse,
    NSURLSession,
};

const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
                          (KHTML, like Gecko) Version/18.0 Safari/605.1.15";

/// A finished request: status, body (at most the caller's limit) and MIME type.
struct Response {
    status: isize,
    body: Vec<u8>,
    mime: Option<String>,
}

/// Body and MIME type of a 2xx response no larger than `max` bytes. Blocking; call off the main
/// thread.
pub fn get(url: &str, max: usize, timeout: Duration) -> Option<(Vec<u8>, Option<String>)> {
    let ns_url = NSURL::URLWithString(&NSString::from_str(url))?;
    let request = NSMutableURLRequest::requestWithURL(&ns_url);
    let response = send(&request, max, timeout).ok()?;
    ((200..300).contains(&response.status)).then_some((response.body, response.mime))
}

/// Body of a 2xx response to a `POST` with `body` (sent as `content_type`), at most `max` bytes.
/// Blocking; call off the main thread. Errors say what went wrong (transport, status).
pub fn post(
    url: &str,
    content_type: &str,
    body: &[u8],
    max: usize,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let ns_url = NSURL::URLWithString(&NSString::from_str(url))
        .ok_or_else(|| format!("invalid URL {url:?}"))?;
    let request = NSMutableURLRequest::requestWithURL(&ns_url);
    request.setHTTPMethod(&NSString::from_str("POST"));
    request.setValue_forHTTPHeaderField(
        Some(&NSString::from_str(content_type)),
        &NSString::from_str("Content-Type"),
    );
    request.setHTTPBody(Some(&NSData::with_bytes(body)));
    let response = send(&request, max, timeout)?;
    match response.status {
        200..300 => Ok(response.body),
        status => Err(format!("HTTP {status}")),
    }
}

/// Runs `request` and waits for it; `Err` with the system's description when it fails.
fn send(request: &NSMutableURLRequest, max: usize, timeout: Duration) -> Result<Response, String> {
    request.setTimeoutInterval(timeout.as_secs_f64());
    request.setValue_forHTTPHeaderField(
        Some(&NSString::from_str(USER_AGENT)),
        &NSString::from_str("User-Agent"),
    );
    let (tx, rx) = mpsc::channel();
    let handler = RcBlock::new(
        move |data: *mut NSData, response: *mut NSURLResponse, error: *mut NSError| {
            // SAFETY: NSURLSession passes valid (or nil) objects for the duration of the call.
            let (data, response, error) =
                unsafe { (data.as_ref(), response.as_ref(), error.as_ref()) };
            let result = match (data, response) {
                (Some(data), Some(response)) => {
                    let status = response
                        .downcast_ref::<NSHTTPURLResponse>()
                        .map_or(200, |http| http.statusCode());
                    let body = data.to_vec();
                    if body.len() <= max {
                        Ok(Response {
                            status,
                            body,
                            mime: response.MIMEType().map(|m| m.to_string()),
                        })
                    } else {
                        Err("response is too large".to_owned())
                    }
                }
                _ => Err(error.map_or_else(
                    || "no response".to_owned(),
                    |error| error.localizedDescription().to_string(),
                )),
            };
            let _ = tx.send(result);
        },
    );
    // SAFETY: the handler matches the documented completion block signature.
    let task = unsafe {
        NSURLSession::sharedSession().dataTaskWithRequest_completionHandler(request, &handler)
    };
    task.resume();
    rx.recv_timeout(timeout + Duration::from_secs(1))
        .map_err(|_| "timed out".to_owned())?
}

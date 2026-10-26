//! Plain HTTP GETs through `NSURLSession` (system proxy settings, ATS, no extra TLS stack).

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSString, NSURL, NSURLResponse,
    NSURLSession,
};

const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
                          (KHTML, like Gecko) Version/18.0 Safari/605.1.15";

/// Body and MIME type of a 2xx response no larger than `max` bytes. Blocking; call off the main
/// thread.
pub fn get(url: &str, max: usize, timeout: Duration) -> Option<(Vec<u8>, Option<String>)> {
    let ns_url = NSURL::URLWithString(&NSString::from_str(url))?;
    let request = NSMutableURLRequest::requestWithURL(&ns_url);
    request.setTimeoutInterval(timeout.as_secs_f64());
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
    rx.recv_timeout(timeout + Duration::from_secs(1))
        .ok()
        .flatten()
}

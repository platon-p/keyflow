//! The `unsafe` boundary to the Vision framework: barcode detection in image files.
//! Safe to call from any thread.

use std::path::Path;

use objc2::AllocAnyThread;
use objc2::rc::autoreleasepool;
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};
use objc2_vision::{
    VNBarcodeSymbologyQR, VNDetectBarcodesRequest, VNImageRequestHandler, VNRequest,
};

/// The texts of the QR codes in the image at `path`, without duplicates, in the order Vision
/// reports them. Codes without a text payload are skipped.
pub fn qr_codes(path: &Path) -> Result<Vec<String>, String> {
    let path = path
        .to_str()
        .ok_or_else(|| format!("invalid image path {path:?}"))?;
    autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        // SAFETY: Vision requests and handlers are plain objects usable on any thread; the
        // options dictionary is empty and `VNBarcodeSymbologyQR` is a framework constant.
        let observations = unsafe {
            let request = VNDetectBarcodesRequest::new();
            if let Some(qr) = VNBarcodeSymbologyQR {
                request.setSymbologies(&NSArray::from_slice(&[qr]));
            }
            let handler = VNImageRequestHandler::initWithURL_options(
                VNImageRequestHandler::alloc(),
                &url,
                &NSDictionary::new(),
            );
            let base: &VNRequest = &request;
            handler
                .performRequests_error(&NSArray::from_slice(&[base]))
                .map_err(|e| e.localizedDescription().to_string())?;
            request.results().unwrap_or_default()
        };
        let mut texts: Vec<String> = Vec::new();
        for observation in observations.iter() {
            // SAFETY: a property getter on a result object.
            if let Some(text) = unsafe { observation.payloadStringValue() } {
                let text = text.to_string();
                if !text.is_empty() && !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
        Ok(texts)
    })
}


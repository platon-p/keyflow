//! Currency information supplied by the user's current macOS locale.

use std::collections::HashSet;
use std::sync::OnceLock;

use objc2::rc::autoreleasepool;
use objc2_foundation::NSLocale;

/// The currency of the user's region, if macOS specifies one.
pub fn currency_code() -> Option<String> {
    autoreleasepool(|_| {
        NSLocale::currentLocale()
            .currencyCode()
            .map(|code| code.to_string())
    })
}

/// Whether macOS recognizes `code` as an ISO currency code.
pub fn is_currency_code(code: &str) -> bool {
    static CODES: OnceLock<HashSet<String>> = OnceLock::new();
    CODES
        .get_or_init(|| {
            autoreleasepool(|_| {
                NSLocale::ISOCurrencyCodes()
                    .iter()
                    .map(|code| code.to_string())
                    .collect()
            })
        })
        .contains(code)
}

#![no_main]

use libfuzzer_sys::fuzz_target;

// The cURL parser (shell-style quoting, flags, data and form fields) must never panic.
fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = insomnia_rs::http::from_curl(text);
    }
});

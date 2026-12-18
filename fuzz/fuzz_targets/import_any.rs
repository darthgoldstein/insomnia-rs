#![no_main]

use libfuzzer_sys::fuzz_target;

// Every importer (Insomnia, Postman, HAR, OpenAPI/Swagger, cURL) must refuse or accept any input without panicking.
fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = insomnia_rs::io::import_any(text);
    }
});

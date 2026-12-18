#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::json;

// Template interpolation over arbitrary text and environments must never panic, and text with no
// template markers must come back unchanged.
fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let env = json!({ "a": "b", "n": { "x": 1 } });
        let out = insomnia_rs::model::interpolate(text, &env);
        if !text.contains("{{") && !text.contains("{%") {
            assert_eq!(out, text);
        }
    }
});

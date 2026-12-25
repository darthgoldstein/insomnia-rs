//! User-facing text, kept in one place so the app can be translated.
//!
//! The English text is in `assets/strings/en.json`, keyed by short dotted names such as `menu.file`. A translation
//! is another file with the same keys; until one exists, English is used. Views call [`t`] with a key instead of
//! writing the text inline, and a test checks that every key in the code is in the file.
use std::collections::HashMap;
use std::sync::OnceLock;

const EN: &str = include_str!("../assets/strings/en.json");

fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(EN).unwrap_or_default())
}

/// The text for `key`. A key that is not in the table is shown as the key itself, so a missing entry is visible
/// rather than blank; a test checks that the code uses no such key.
pub fn t(key: &'static str) -> &'static str {
    table().get(key).map_or(key, String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_english_table_parses_and_has_text_for_every_key() {
        let parsed: HashMap<String, String> = serde_json::from_str(EN).expect("en.json is a flat object of strings");
        assert!(!parsed.is_empty());
        assert!(parsed.values().all(|v| !v.trim().is_empty()), "no entry is blank");
        assert_eq!(t("menu.file"), "File");
    }

    /// Every `t("…")` in the source names a key that the table has.
    #[test]
    fn every_key_used_in_the_code_is_in_the_table() {
        let mut missing = vec![];
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                // This file's own tests name a missing key on purpose.
                if path.file_name().is_some_and(|n| n == "strings.rs") {
                    continue;
                }
                let Ok(src) = std::fs::read_to_string(&path) else {
                    continue;
                };
                // A call of `t` itself, not of a function whose name ends in `t` (such as `split`).
                let calls = src.match_indices("t(\"").filter(|(i, _)| {
                    src[..*i]
                        .chars()
                        .next_back()
                        .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
                });
                for (i, _) in calls {
                    let Some(key) = src[i + 3..].split('"').next() else {
                        continue;
                    };
                    // Keys are dotted lowercase names; a local helper that happens to be called `t` passes other text.
                    let is_key = key.contains('.')
                        && key
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_');
                    if is_key && !table().contains_key(key) {
                        missing.push(format!("{}: {key}", path.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "keys missing from en.json: {missing:?}");
    }

    #[test]
    fn a_missing_key_shows_as_itself() {
        assert_eq!(t("no.such.key"), "no.such.key");
    }
}

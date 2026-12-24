//! The Insomnia release this app was last compared against, read from `upstream.lock` at build time.

const LOCK: &str = include_str!("../upstream.lock");

/// The `tag` from `upstream.lock`, such as `core@13.5.0`, or an empty string if the file has none.
pub fn tag() -> &'static str {
    field(LOCK, "tag")
}

fn field<'a>(lock: &'a str, key: &str) -> &'a str {
    lock.lines()
        .filter_map(|line| line.split_once(" = "))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().trim_matches('"'))
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_names_a_core_release() {
        assert!(tag().starts_with("core@"), "{}", tag());
    }

    #[test]
    fn comments_and_missing_keys_are_skipped() {
        let lock = "# tag = \"no\"\nrepository = \"r\"\ntag = \"core@1.2.3\"\n";
        assert_eq!(field(lock, "tag"), "core@1.2.3");
        assert_eq!(field(lock, "commit"), "");
    }
}

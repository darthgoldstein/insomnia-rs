//! Helpers shared by the tests.

use std::path::Path;

/// Delete a temporary tree a test made. Errors are ignored: the tree may not exist yet, and a leftover
/// temporary directory never fails a test.
#[allow(
    clippy::disallowed_methods,
    reason = "tests clean up the temporary trees they create, always under the system temp directory"
)]
pub fn remove_tree(path: impl AsRef<Path>) {
    let _ = std::fs::remove_dir_all(path);
}

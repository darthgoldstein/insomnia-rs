//! Imports Insomnia's own importer fixtures, so a change in an upstream format shows up as a failing check.
//!
//! The fixtures are not copied into this repository. The weekly upstream workflow checks out the Insomnia release
//! named in `upstream.lock` and runs this test with `UPSTREAM_FIXTURES` pointing at its importer fixtures folder:
//!
//! ```text
//! UPSTREAM_FIXTURES=/path/to/insomnia/packages/insomnia/src/main/importers/importers/fixtures \
//!     cargo test --lib upstream_fixtures -- --ignored
//! ```
//!
//! Every fixture listed in `upstream_fixtures.txt` must still import. Fixtures that import but are not listed are
//! reported, so the list can be extended when upstream adds one.

use super::*;
use std::path::Path;

const EXPECTED: &str = include_str!("upstream_fixtures.txt");

/// Every `<set>/<name>-input.<ext>` fixture under `root`, as (`set/name-input.ext`, path), sorted.
fn fixtures(root: &Path) -> Vec<(String, std::path::PathBuf)> {
    let mut found = vec![];
    for set in std::fs::read_dir(root).into_iter().flatten().flatten() {
        for file in std::fs::read_dir(set.path()).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            if name.contains("-input.") {
                found.push((format!("{}/{name}", set.file_name().to_string_lossy()), file.path()));
            }
        }
    }
    found.sort();
    found
}

/// The fixtures that import into at least one workspace. A workspace can be empty: some fixtures are exports of an
/// empty workspace, and the importer tests check what lands inside the others.
fn importable(root: &Path) -> Vec<String> {
    fixtures(root)
        .into_iter()
        .filter(|(_, path)| {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|text| import_any(&text).ok())
                .is_some_and(|ws| !ws.is_empty())
        })
        .map(|(name, _)| name)
        .collect()
}

#[test]
#[ignore = "needs an Insomnia checkout; run by .github/workflows/upstream-sync.yml"]
fn upstream_fixtures_still_import() {
    let root =
        std::env::var("UPSTREAM_FIXTURES").expect("set UPSTREAM_FIXTURES to Insomnia's importer fixtures folder");
    let ok = importable(Path::new(&root));
    let expected: Vec<&str> = EXPECTED
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    let broken: Vec<&&str> = expected.iter().filter(|e| !ok.iter().any(|o| o == **e)).collect();
    let new: Vec<&String> = ok.iter().filter(|o| !expected.contains(&o.as_str())).collect();
    println!(
        "{} of {} expected fixtures import; {} more import and are not listed:",
        expected.len() - broken.len(),
        expected.len(),
        new.len()
    );
    for n in &new {
        println!("  new: {n}");
    }
    assert!(
        broken.is_empty(),
        "these upstream fixtures no longer import: {broken:?}"
    );
}

#[test]
fn a_missing_fixture_folder_lists_nothing() {
    assert!(fixtures(Path::new("/nonexistent/insomnia/fixtures")).is_empty());
    assert!(importable(Path::new("/nonexistent/insomnia/fixtures")).is_empty());
}

#[test]
fn the_expected_list_is_sorted_and_names_input_fixtures() {
    let lines: Vec<&str> = EXPECTED
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    assert!(lines.iter().all(|l| l.contains('/') && l.contains("-input.")));
    let mut sorted = lines.clone();
    sorted.sort_unstable();
    assert_eq!(lines, sorted);
}

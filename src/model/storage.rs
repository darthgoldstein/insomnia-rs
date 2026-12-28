//! Persistence: load/save with backups, migrations and atomic writes.

use super::*;
use serde::Serialize;
use std::path::PathBuf;

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The app's own directory (data file, crash logs). Created on first use.
pub fn app_dir() -> PathBuf {
    let p = if cfg!(test) {
        moved_dir(&TEST_APP_DIR.with(Clone::clone))
    } else {
        portable_dir().unwrap_or_else(|| moved_dir(&config_base(dirs::config_dir)))
    };
    let _ = std::fs::create_dir_all(&p);
    p
}

/// A file of this name beside the executable makes that copy portable (the Windows portable download has one).
pub const PORTABLE_MARKER: &str = "portable";

/// Where a portable copy keeps its data: `data` beside the executable. `None` for an installed copy.
pub(crate) fn portable_dir() -> Option<PathBuf> {
    portable_in(std::env::current_exe().ok()?.parent()?)
}

fn portable_in(exe_dir: &std::path::Path) -> Option<PathBuf> {
    exe_dir.join(PORTABLE_MARKER).is_file().then(|| exe_dir.join("data"))
}

/// The app's folder under `base`. Builds before the rename used `rustomnia`; the first start after it moves that
/// folder, with its data, backups and plugins, to `rustomnia`. If the move fails the old folder is used as it is.
pub(crate) fn moved_dir(base: &std::path::Path) -> PathBuf {
    let new = base.join("rustomnia");
    let old = base.join("insomnia-rs");
    if !new.exists() && old.is_dir() && std::fs::rename(&old, &new).is_err() {
        return old;
    }
    new
}

/// The configuration folder, or the working folder when the system has none.
fn config_base(config: fn() -> Option<PathBuf>) -> PathBuf {
    config().unwrap_or_else(|| PathBuf::from("."))
}

// Each test runs on its own thread, so each gets its own configuration directory and never
// reads or overwrites another test's `data.json`.
thread_local! {
    static TEST_APP_DIR: PathBuf = {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::env::temp_dir().join(format!("rustomnia-test-{}-{n}", std::process::id()))
    };
}

/// Where "Save Response" writes files. Tests get a scratch directory of their own, which does
/// not exist until a test creates it, so a save into it fails unless the test asks for it.
pub fn downloads_dir() -> PathBuf {
    if cfg!(test) {
        TEST_DOWNLOADS_DIR.with(Clone::clone)
    } else {
        downloads_base(dirs::download_dir, dirs::home_dir)
    }
}

/// The downloads folder, else the home folder, else nothing.
fn downloads_base(download: fn() -> Option<PathBuf>, home: fn() -> Option<PathBuf>) -> PathBuf {
    download().or_else(home).unwrap_or_default()
}

thread_local! {
    static TEST_DOWNLOADS_DIR: PathBuf = {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::env::temp_dir().join(format!("rustomnia-dl-{}-{n}", std::process::id()))
    };
}

pub(crate) fn data_path() -> PathBuf {
    app_dir().join("data.json")
}

/// Outcome of reading `data.json`.
#[derive(Debug)]
pub enum LoadResult {
    /// No data file yet: start empty.
    Missing,
    Loaded(Box<Data>),
    /// The file exists but cannot be used. It was moved to `backup` (when the move worked) so nothing is lost,
    /// and the app starts empty.
    Corrupt {
        backup: Option<PathBuf>,
        error: String,
    },
}

/// Version of the on-disk layout. Bump it with a migration step in `migrate` whenever the shape changes.
/// Files without a `format_version` field are version 0 (everything written before versioning).
pub const FORMAT_VERSION: u32 = 2;

/// How many rotated backups of `data.json` are kept (`data.json.bak1` is the newest).
pub const BACKUPS_KEPT: u32 = 3;

/// A backup is refreshed at most this often, so frequent saves do not copy the file on every keystroke.
pub const BACKUP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// On-disk wrapper: the data's fields with a `format_version` next to them.
#[derive(Serialize)]
pub(crate) struct Envelope<'a> {
    pub(crate) format_version: u32,
    #[serde(flatten)]
    pub(crate) data: &'a Data,
}

/// Bring a parsed file up to [`FORMAT_VERSION`]. Each future layout change adds a step here, keyed on `from`.
/// Version 0 -> 1 only introduced the field; the layout did not change.
pub(crate) fn migrate(mut v: serde_json::Value, from: u32) -> serde_json::Value {
    if let Some(obj) = v.as_object_mut() {
        // Format 2: one cookie jar per collection instead of one for the app. Each collection starts with a copy of
        // the old jar, so every request still sends the cookies it sent before.
        if from < 2
            && let Some(jar) = obj
                .remove("cookies")
                .filter(|j| j.as_array().is_some_and(|a| !a.is_empty()))
        {
            for w in obj
                .get_mut("workspaces")
                .and_then(|w| w.as_array_mut())
                .into_iter()
                .flatten()
            {
                if let Some(w) = w.as_object_mut() {
                    w.entry("cookies").or_insert_with(|| jar.clone());
                }
            }
        }
        obj.insert("format_version".into(), FORMAT_VERSION.into());
    }
    v
}

/// Parse and migrate the text of a data file.
pub(crate) fn decode(text: &str) -> Result<Data, String> {
    // A file in the current format is read straight into `Data`; building a JSON tree first, as a migration
    // needs, would hold the whole file twice over.
    #[derive(serde::Deserialize)]
    struct Version {
        format_version: Option<u64>,
    }
    let version = serde_json::from_str::<Version>(text)
        .map_err(|e| e.to_string())?
        .format_version;
    if version == Some(u64::from(FORMAT_VERSION)) {
        return serde_json::from_str(text).map_err(|e| e.to_string());
    }
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let version = v.get("format_version").and_then(serde_json::Value::as_u64).unwrap_or(0);
    if version > u64::from(FORMAT_VERSION) {
        return Err(format!(
            "written by a newer version (format {version}; this build reads up to {FORMAT_VERSION})"
        ));
    }
    let v = migrate(v, u32::try_from(version).unwrap_or(FORMAT_VERSION));
    serde_json::from_value(v).map_err(|e| e.to_string())
}

/// Read a data file. A file that cannot be parsed, or that a newer build wrote, is renamed aside
/// (`data.json.corrupt-<unix time>`) rather than being overwritten by the next save.
pub fn load_from(path: &std::path::Path) -> LoadResult {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return LoadResult::Missing,
        Err(e) => {
            return LoadResult::Corrupt {
                backup: None,
                error: format!("cannot read: {e}"),
            };
        }
    };
    match decode(&text) {
        Ok(d) => LoadResult::Loaded(Box::new(d)),
        Err(error) => {
            let name = format!("data.json.corrupt-{}", now_secs());
            let backup = path.with_file_name(name);
            let backup = std::fs::rename(path, &backup).ok().map(|()| backup);
            LoadResult::Corrupt { backup, error }
        }
    }
}

/// Shift the rotated backups along (`bak1` -> `bak2` -> `bak3`) and copy the current file to `bak1`.
/// Does nothing when `bak1` is newer than `interval`, or when there is no current file.
pub fn rotate_backups(path: &std::path::Path, interval: std::time::Duration) {
    if !path.exists() {
        return;
    }
    let bak = |n: u32| path.with_file_name(format!("data.json.bak{n}"));
    let newest_age = std::fs::metadata(bak(1))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if newest_age.is_some_and(|age| age < interval) {
        return;
    }
    for n in (1..BACKUPS_KEPT).rev() {
        let _ = std::fs::rename(bak(n), bak(n + 1));
    }
    let _ = std::fs::copy(path, bak(1));
}

/// Take the secrets out of rotated backups written before the secrets moved to the secret store. Their secrets
/// are dropped, not moved: the store holds the current ones.
pub fn scrub_backups(path: &std::path::Path) {
    for n in 1..=BACKUPS_KEPT {
        let bak = path.with_file_name(format!("data.json.bak{n}"));
        let Ok(text) = std::fs::read_to_string(&bak) else {
            continue;
        };
        let Ok(old) = decode(&text) else { continue };
        if old.secrets_in_store || !secrets::any(&old) {
            continue;
        }
        let (scrubbed, _) = secrets::split(&old);
        let out = Data {
            secrets_in_store: true,
            ..scrubbed
        };
        if let Ok(s) = serde_json::to_string_pretty(&Envelope {
            format_version: FORMAT_VERSION,
            data: &out,
        }) {
            let _ = write_atomic(&bak, s.as_bytes());
        }
    }
}

/// Write `bytes` to `path` atomically: write a temporary file, flush it to disk, then rename it over the target.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

pub fn iso8601(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil from days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mth <= 2 { y + 1 } else { y };
    format!("{y:04}-{mth:02}-{d:02}T{h:02}:{m:02}:{s:02}.000Z")
}

#[cfg(test)]
mod os_dir_tests {
    use super::*;

    #[test]
    fn the_config_folder_falls_back_to_the_working_folder() {
        assert_eq!(config_base(|| None), PathBuf::from("."));
        assert_eq!(config_base(|| Some(PathBuf::from("/cfg"))), PathBuf::from("/cfg"));
    }

    #[test]
    fn a_marker_beside_the_executable_makes_a_copy_portable() {
        let dir = std::env::temp_dir().join(format!("rustomnia-portable-{}", new_id("t")));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(portable_in(&dir), None);
        std::fs::write(dir.join(PORTABLE_MARKER), "").unwrap();
        assert_eq!(portable_in(&dir), Some(dir.join("data")));
        assert_eq!(portable_dir(), None, "the test executable is not portable");
        crate::test_util::remove_tree(&dir);
    }

    #[test]
    fn the_downloads_folder_falls_back_to_home_then_to_nothing() {
        assert_eq!(
            downloads_base(|| Some(PathBuf::from("/dl")), || None),
            PathBuf::from("/dl")
        );
        assert_eq!(
            downloads_base(|| None, || Some(PathBuf::from("/h"))),
            PathBuf::from("/h")
        );
        assert_eq!(downloads_base(|| None, || None), PathBuf::new());
    }

    #[test]
    fn a_saved_file_that_is_not_an_object_is_left_as_it_is() {
        assert_eq!(migrate(serde_json::json!(3), 0), serde_json::json!(3));
    }

    #[test]
    fn the_folder_of_builds_before_the_rename_is_moved_once() {
        let base = std::env::temp_dir().join(format!("rustomnia-move-{}", new_id("t")));
        std::fs::create_dir_all(base.join("insomnia-rs")).unwrap();
        std::fs::write(base.join("insomnia-rs/data.json"), "{}").unwrap();
        assert_eq!(moved_dir(&base), base.join("rustomnia"));
        assert!(base.join("rustomnia/data.json").exists(), "the data moved with it");
        assert!(!base.join("insomnia-rs").exists());
        // Once moved, or when both exist, the new folder is used and the old one is left alone.
        std::fs::create_dir_all(base.join("insomnia-rs")).unwrap();
        assert_eq!(moved_dir(&base), base.join("rustomnia"));
        assert!(base.join("insomnia-rs").exists());
        crate::test_util::remove_tree(&base);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_moved_is_used_where_it_is() {
        let base = std::env::temp_dir().join(format!("rustomnia-stuck-{}", new_id("t")));
        std::fs::create_dir_all(base.join("insomnia-rs")).unwrap();
        // A broken link in the new folder's place: it does not exist, and a folder cannot be renamed over it.
        std::os::unix::fs::symlink(base.join("nowhere"), base.join("rustomnia")).unwrap();
        assert_eq!(moved_dir(&base), base.join("insomnia-rs"));
        crate::test_util::remove_tree(&base);
    }

    #[test]
    fn the_app_and_download_folders_are_the_test_ones_under_tests() {
        assert!(app_dir().ends_with("rustomnia"));
        assert!(app_dir().starts_with(std::env::temp_dir()));
        assert!(downloads_dir().starts_with(std::env::temp_dir()));
    }
}

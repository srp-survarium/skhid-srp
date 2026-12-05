//! A release's built files by their bytes (`docs/notes/bot_map_cache.md` §5): the release PC stores every `mapdata/built/` file
//! its `release/bot-data.tsv` lists as `release/<sha256>.bin`, and whoever deploys fetches them by the list's sha256s into a
//! folder laid out as the data volume. The committed list names the bytes, so the deploy trusts the list, not the cache: a
//! file is taken only when its sha256 and size are the list's. Every file is there, tactics too (which `built/` leaves out).
//!
//! The list itself is stored too (`release/lists/<stamp>-<16 hex of its sha256>.tsv`): eviction ([`crate::gc`]) keeps the
//! files of the newest lists, with no list of its own to be given.

use std::path::{Path, PathBuf};

use crate::{Backend, Fetched, MapCache, Stored};

/// Where a release's lists are kept, newest last by name.
pub const LISTS: &str = "release/lists/";

/// One `mapdata/built/` row of a release's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseFile {
    /// The path under the data volume (`mapdata/built/<name>`).
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

impl ReleaseFile {
    /// Where the cache keeps it: by its bytes.
    pub fn cache_path(&self) -> String {
        format!("release/{}.bin", self.sha256)
    }

    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

/// The `mapdata/built/` rows of a `bot-data.tsv` (`<path> TAB <sha256> TAB <size> [TAB <name>]`, `#` comments).
pub fn release_files(list: &str) -> Result<Vec<ReleaseFile>, String> {
    let mut files = Vec::new();
    for line in list.lines().filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty()) {
        let columns: Vec<&str> = line.split('\t').collect();
        let [path, sha256, size, ..] = columns.as_slice() else { return Err(format!("a row with no sha256 or size: {line}")) };
        if !path.starts_with("mapdata/built/") {
            continue;
        }
        let sha256 = sha256.trim().to_ascii_lowercase();
        if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("a row whose sha256 is not 64 hex digits: {line}"));
        }
        let size = size.trim().parse().map_err(|_| format!("a row whose size is no number: {line}"))?;
        crate::check_path(path)?;
        files.push(ReleaseFile { path: (*path).to_owned(), sha256, size });
    }
    Ok(files)
}

/// Whether `file` holds the row's bytes.
fn holds(file: &Path, row: &ReleaseFile) -> bool {
    crate::sha256_file(file).is_ok_and(|(sha256, size)| sha256 == row.sha256 && size == row.size)
}

/// What a release fetch or store did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReleaseReport {
    /// Rows fetched or stored, and their bytes.
    pub moved: usize,
    pub bytes: u64,
    /// Rows already there (the folder's file, or the tiers' object).
    pub had: usize,
    /// Rows not moved, with why.
    pub missing: Vec<String>,
}

impl MapCache {
    /// Stores every row's file of `folder` (`<folder>/<path>`, which must hold the row's bytes) as `release/<sha256>.bin` in the
    /// tiers this machine writes.
    pub fn put_release(&self, rows: &[ReleaseFile], folder: &Path) -> ReleaseReport {
        let mut report = ReleaseReport::default();
        for row in rows {
            let file: PathBuf = folder.join(&row.path);
            if !holds(&file, row) {
                report.missing.push(format!("{} (not the list's bytes in {})", row.name(), folder.display()));
                continue;
            }
            match self.store(&row.cache_path(), &file, &[("name", row.name())]) {
                Ok(outcomes) if outcomes.is_empty() => report.missing.push(format!("{} (no tier this machine writes)", row.name())),
                Ok(outcomes) if outcomes.iter().all(|o| *o == Stored::Had) => report.had += 1,
                Ok(outcomes) if outcomes.iter().all(|o| matches!(o, Stored::New | Stored::Had)) => {
                    report.moved += 1;
                    report.bytes += row.size;
                }
                Ok(outcomes) => report.missing.push(format!("{} ({outcomes:?})", row.name())),
                Err(why) => report.missing.push(format!("{} ({why})", row.name())),
            }
        }
        report
    }

    /// Stores the release's list `text` as `release/lists/<now>-<16 hex of its sha256>.tsv` in the tiers this machine writes
    /// that do not hold it yet (under any time). Each tier's outcome.
    pub fn put_release_list(&self, text: &str) -> Result<Vec<Stored>, String> {
        if release_files(text)?.is_empty() {
            return Err("a release list with no mapdata/built/ rows".into());
        }
        let file = crate::own_name(&std::env::temp_dir(), "list", "bot-data.tsv");
        let result = (|| {
            std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
            let sha16 = crate::sha256_file(&file)?.0[..16].to_owned();
            let path = format!("{LISTS}{}-{sha16}.tsv", crate::stamp_of(crate::now_s()));
            crate::Kind::of(&path)?.check(&file)?;
            let claim = self.claim(&file, &[])?;
            let mut outcomes = Vec::new();
            for tier in self.tiers().iter().filter(|t| self.writes(t)) {
                outcomes.push(match tier.backend.list(LISTS) {
                    Ok(listed) if listed.iter().any(|l| l.path.ends_with(&format!("-{sha16}.tsv"))) => Stored::Had,
                    Ok(_) => self.store_in(tier, &path, &file, &claim),
                    Err(why) => Stored::Failed(why),
                });
            }
            Ok(outcomes)
        })();
        let _ = std::fs::remove_file(&file);
        result
    }

    /// Every row's file into `<folder>/<path>` from the tiers (`release/<sha256>.bin`), taken only with the row's sha256 and
    /// size; a file already there with them is kept.
    pub fn fetch_release(&self, rows: &[ReleaseFile], folder: &Path) -> ReleaseReport {
        let mut report = ReleaseReport::default();
        for row in rows {
            let dest = folder.join(&row.path);
            if dest.is_file() && holds(&dest, row) {
                report.had += 1;
                continue;
            }
            match self.fetch(&row.cache_path(), &dest) {
                Ok(Fetched::Hit { .. }) if holds(&dest, row) => {
                    report.moved += 1;
                    report.bytes += row.size;
                }
                Ok(Fetched::Hit { tier }) => {
                    let _ = std::fs::remove_file(&dest);
                    report.missing.push(format!("{} (tier {tier} has other bytes than the list's)", row.name()));
                }
                Ok(Fetched::Miss) => report.missing.push(format!("{} (in no tier)", row.name())),
                Err(why) => report.missing.push(format!("{} ({why})", row.name())),
            }
        }
        report
    }
}

/// The `count` newest release lists of a tier (their paths and texts), newest first.
pub fn newest_lists(backend: &dyn Backend, count: usize) -> Result<Vec<(String, String)>, String> {
    let mut listed: Vec<String> = backend
        .list(LISTS)?
        .into_iter()
        .map(|l| l.path)
        .filter(|p| matches!(crate::Kind::of(p), Ok(crate::Kind::ReleaseList { .. })))
        .collect();
    listed.sort_by(|a, b| b.cmp(a));
    let scratch = crate::own_name(&std::env::temp_dir(), "list", "newest.tsv");
    let mut out = Vec::new();
    for path in listed.into_iter().take(count) {
        if !backend.get(&path, &scratch)? {
            continue;
        }
        let text = std::fs::read_to_string(&scratch).map_err(|e| format!("{path}: {e}"));
        let _ = std::fs::remove_file(&scratch);
        out.push((path, text?));
    }
    Ok(out)
}

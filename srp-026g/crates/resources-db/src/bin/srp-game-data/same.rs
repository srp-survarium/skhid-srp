// SPDX-License-Identifier: GPL-3.0-or-later
//! `srp-game-data same <layers> [--leave-out <file>] --as <archive>`:
//! whether one archive is what the game sees of `<layers>`, file by file.
//!
//! The check of a compacted `resources.db` (`release/build-base`): the
//! archive is written by the players' updater's own code
//! (`client/updater/logic/src/compact.rs`), and read here by this crate's
//! reader, which shares none of it. Every path the layers show must be in
//! the archive with the same bytes, the archive must have no other path
//! and the same empty folders, and every byte after its table must belong
//! to a file (nothing dead is carried along). `--leave-out`: a file of
//! rules, a line each (`release/content.tsv`'s drop rows: a path, or a
//! folder with its `/` and everything under it), whose paths the archive
//! must not have; each must cover a path of the layers.

use std::collections::BTreeSet;
use std::fs::File;
use std::path::Path;

use resources_db::Archive;

use super::{USAGE, layers};

/// The rules of `--leave-out`, as this reader takes them.
struct LeaveOut {
    rules: Vec<String>,
}

impl LeaveOut {
    fn read(file: Option<&String>) -> Result<Self, String> {
        let Some(file) = file else {
            return Ok(Self { rules: Vec::new() });
        };
        let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        let rules: Vec<String> = text.lines().map(str::to_owned).collect();
        for rule in &rules {
            let path = rule.strip_suffix('/').unwrap_or(rule);
            if path.is_empty() || path.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
                return Err(format!("{file}: {rule:?} is not a path or folder/"));
            }
        }
        Ok(Self { rules })
    }

    fn rule_covers(rule: &str, path: &str) -> bool {
        match rule.strip_suffix('/') {
            Some(folder) => path == folder || path.starts_with(rule),
            None => path == rule,
        }
    }

    fn covers(&self, path: &str) -> bool {
        self.rules.iter().any(|rule| Self::rule_covers(rule, path))
    }
}

pub(super) fn same(options: &[String]) -> Result<(), String> {
    let (mut overlay, _, rest) = layers(options, &["--as", "--leave-out"])?;
    if !rest.paths.is_empty() {
        return Err(format!("same takes no paths\n{USAGE}"));
    }
    let one = rest
        .named
        .get("--as")
        .map(Path::new)
        .ok_or_else(|| format!("same needs --as <archive>\n{USAGE}"))?;
    let leave = LeaveOut::read(rest.named.get("--leave-out"))?;
    let at = |cause: &dyn std::fmt::Display| format!("{}: {cause}", one.display());
    let file = File::open(one).map_err(|cause| at(&cause))?;
    let len = file.metadata().map_err(|cause| at(&cause))?.len();
    let mut archive = Archive::new(file).map_err(|cause| at(&cause))?;

    let mut problems = Vec::new();
    let every: Vec<String> = overlay.files_under("").map(|(path, _, _)| path.to_owned()).collect();
    let folders: Vec<String> = overlay.empty_folders().map(str::to_owned).collect();
    for rule in &leave.rules {
        if !every.iter().chain(&folders).any(|path| LeaveOut::rule_covers(rule, path)) {
            problems.push(format!("the leave-out rule {rule} covers no path"));
        }
    }
    let (paths, left): (Vec<String>, Vec<String>) = every.into_iter().partition(|path| !leave.covers(path));
    let (mut bytes, mut places) = (0_u64, BTreeSet::new());
    for path in &paths {
        let live = overlay.read(path).map_err(|e| format!("{path}: {e}"))?.unwrap_or_default();
        match archive.read(path).map_err(|e| at(&format!("{path}: {e}")))? {
            None => problems.push(format!("missing {path}")),
            Some(got) if got != live => problems.push(format!("differs {path}")),
            Some(_) => {}
        }
        if let (Some(entry), Some((_, seen))) = (archive.entry(path), overlay.entry(path)) {
            if (entry.size, entry.hash) != (seen.size, seen.hash) {
                problems.push(format!("another size or checksum in the table: {path}"));
            }
            if entry.size != 0 {
                places.insert((entry.offset, u64::from(entry.size)));
            }
        }
        bytes += live.len() as u64;
    }
    for (path, _) in archive.files_under("") {
        if overlay.entry(path).is_none() {
            problems.push(format!("extra {path}"));
        } else if leave.covers(path) {
            problems.push(format!("left in although left out {path}"));
        }
    }
    let empty = |folders: BTreeSet<&[u8]>| folders.into_iter().map(<[u8]>::to_vec).collect::<BTreeSet<_>>();
    let kept_empty = folders.iter().filter(|path| !leave.covers(path)).map(|path| path.as_bytes()).collect();
    if empty(archive.empty_folders().collect()) != empty(kept_empty) {
        problems.push("other empty folders".into());
    }
    // The stored files follow one another to the archive's end.
    let stored: u64 = places.iter().map(|(_, size)| size).sum();
    let mut next = places.first().map_or(len, |(offset, _)| *offset);
    for (offset, size) in &places {
        if *offset != next {
            problems.push(format!("bytes of no file, or of two, at {}", next.min(*offset)));
            break;
        }
        next = offset + size;
    }
    if next != len && problems.is_empty() {
        problems.push(format!("bytes of no file at {next}"));
    }
    if !problems.is_empty() {
        let shown = problems.iter().take(40).cloned().collect::<Vec<_>>().join("\n");
        return Err(format!(
            "{} is not what the game sees of these archives ({} problems):\n{shown}",
            one.display(),
            problems.len()
        ));
    }
    println!(
        "same: {} files, {bytes} bytes, in {} places of {stored} bytes; {} empty folders; {len} bytes in all; \
         {} files left out by {} rule(s)",
        paths.len(),
        places.len(),
        folders.len(),
        left.len(),
        leave.rules.len()
    );
    Ok(())
}

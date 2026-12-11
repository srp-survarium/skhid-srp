// SPDX-License-Identifier: GPL-3.0-or-later
//! `srp-game-data same <layers> --as <archive>`: whether one archive is
//! what the game sees of `<layers>`, file by file.
//!
//! The check of a compacted `resources.db` (`release/build-base`): the
//! archive is written by the players' updater's own code
//! (`client/updater/logic/src/compact.rs`), and read here by this crate's
//! reader, which shares none of it. Every path the layers show must be in
//! the archive with the same bytes, the archive must have no other path
//! and the same empty folders, and every byte after its table must belong
//! to a file (nothing dead is carried along).

use std::collections::BTreeSet;
use std::fs::File;
use std::path::Path;

use resources_db::Archive;

use super::{USAGE, layers};

pub(super) fn same(options: &[String]) -> Result<(), String> {
    let (mut overlay, _, rest) = layers(options, &["--as"])?;
    if !rest.paths.is_empty() {
        return Err(format!("same takes no paths\n{USAGE}"));
    }
    let one = rest
        .named
        .get("--as")
        .map(Path::new)
        .ok_or_else(|| format!("same needs --as <archive>\n{USAGE}"))?;
    let at = |cause: &dyn std::fmt::Display| format!("{}: {cause}", one.display());
    let file = File::open(one).map_err(|cause| at(&cause))?;
    let len = file.metadata().map_err(|cause| at(&cause))?.len();
    let mut archive = Archive::new(file).map_err(|cause| at(&cause))?;

    let mut problems = Vec::new();
    let paths: Vec<String> = overlay.files_under("").map(|(path, _, _)| path.to_owned()).collect();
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
        }
    }
    let empty = |folders: BTreeSet<&[u8]>| folders.into_iter().map(<[u8]>::to_vec).collect::<BTreeSet<_>>();
    if empty(archive.empty_folders().collect()) != empty(overlay.empty_folders().map(str::as_bytes).collect()) {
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
        "same: {} files, {bytes} bytes, in {} places of {stored} bytes; {} empty folders; {len} bytes in all",
        paths.len(),
        places.len(),
        overlay.empty_folders().count()
    );
    Ok(())
}

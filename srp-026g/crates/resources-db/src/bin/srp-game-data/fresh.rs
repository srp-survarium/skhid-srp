// SPDX-License-Identifier: GPL-3.0-or-later
//! `srp-game-data fresh <layers> --as <patch>`: whether a patch carries only
//! what players lack. Every file of the patch must be new at its path or
//! other bytes than `<layers>` (players' files) give there (an overwrite,
//! as a new lobby movie is), and no bytes may be stored twice in it (the
//! same content at several paths is one copy, as `write::write` makes it).
//! `release/build-content` runs it on every patch it makes.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use resources_db::Archive;

use super::{USAGE, layers};

pub(super) fn fresh(options: &[String]) -> Result<(), String> {
    let (mut overlay, _, rest) = layers(options, &["--as"])?;
    if !rest.paths.is_empty() {
        return Err(format!("fresh takes no paths\n{USAGE}"));
    }
    let one = rest
        .named
        .get("--as")
        .map(Path::new)
        .ok_or_else(|| format!("fresh needs --as <patch>\n{USAGE}"))?;
    let at = |cause: &dyn std::fmt::Display| format!("{}: {cause}", one.display());
    let mut patch = Archive::new(File::open(one).map_err(|cause| at(&cause))?).map_err(|cause| at(&cause))?;
    let paths: Vec<String> = patch.files_under("").map(|(path, _)| path.to_owned()).collect();
    let mut problems = Vec::new();
    // By size and checksum, then by bytes: each content's first place.
    type SeenPlace = (Vec<u8>, u64, String);
    let mut places: BTreeMap<(u32, u32), Vec<SeenPlace>> = BTreeMap::new();
    let (mut overwrites, mut new) = (0, 0);
    for path in &paths {
        let entry = *patch.entry(path).expect("a path it listed");
        let bytes = patch.read(path).map_err(|e| at(&format!("{path}: {e}")))?.unwrap_or_default();
        match overlay.entry(path).map(|(_, seen)| (seen.size, seen.hash)) {
            Some(seen) if seen == (entry.size, entry.hash) => {
                let theirs = overlay.read(path).map_err(|e| format!("{path}: {e}"))?.unwrap_or_default();
                if theirs == bytes {
                    problems.push(format!("players have it already: {path}"));
                } else {
                    overwrites += 1;
                }
            }
            Some(_) => overwrites += 1,
            None => new += 1,
        }
        if entry.size == 0 {
            continue;
        }
        let same = places.entry((entry.size, entry.hash)).or_default();
        match same.iter().find(|(content, _, _)| *content == bytes) {
            Some((_, offset, first)) if *offset != entry.offset => {
                problems.push(format!("stored twice: {path} and {first}"));
            }
            Some(_) => {}
            None => same.push((bytes, entry.offset, path.clone())),
        }
    }
    if !problems.is_empty() {
        let shown = problems.iter().take(40).cloned().collect::<Vec<_>>().join("\n");
        return Err(format!(
            "{} carries what players have, or bytes twice ({} problems):\n{shown}",
            one.display(),
            problems.len()
        ));
    }
    println!(
        "fresh: {} files ({new} new, {overwrites} overwrites), {} contents stored once each",
        paths.len(),
        places.values().map(Vec::len).sum::<usize>()
    );
    Ok(())
}

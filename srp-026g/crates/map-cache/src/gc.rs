//! Eviction of one tier by last use (`docs/notes/bot_map_cache.md` §4): keep the files of the newest releases first, then
//! what was used most recently while the budget holds (and within an age limit, when one is given); drop the rest, oldest
//! first. An entry is a file with its claim; its last use is the newest of its objects' times (a read on the host touches
//! them) and of the use lists that name it.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Backend, Listed};

/// The default budget of a shared tier: the host's folder is capped near it ([`crate::ssh::CAP_GB`]).
pub const BUDGET_GB: u64 = 10;
/// The releases whose files are kept first.
pub const KEEP_RELEASES: usize = 2;

/// One thing kept or dropped as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    /// `built/<name>`, `release/<sha256>.bin`, a release list's or a use list's path.
    pub name: String,
    pub paths: Vec<String>,
    pub bytes: u64,
    /// Unix seconds.
    pub last_use: u64,
    /// Listed by a kept release: never dropped.
    pub protected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub keep: Vec<Unit>,
    pub drop: Vec<Unit>,
}

impl Plan {
    pub fn bytes(units: &[Unit]) -> u64 {
        units.iter().map(|u| u.bytes).sum()
    }
}

/// The unit an object belongs to.
fn unit_of(path: &str) -> String {
    path.strip_suffix(".sha256").unwrap_or(path).to_owned()
}

/// The plan for a tier's objects `listed`. `uses`: each use list's time (Unix seconds) and lines (paths); `protected`: units
/// never dropped (the kept releases' files and lists); `max_age`: seconds since the last use past which a unit goes;
/// `budget`: bytes the kept units may hold, the protected first.
pub fn plan(listed: &[Listed], uses: &[(u64, Vec<String>)], protected: &BTreeSet<String>, now: u64, max_age: u64, budget: u64) -> Plan {
    let mut units: BTreeMap<String, Unit> = BTreeMap::new();
    for object in listed {
        let name = unit_of(&object.path);
        let unit = units.entry(name.clone()).or_insert_with(|| Unit {
            protected: protected.contains(&name),
            name,
            paths: Vec::new(),
            bytes: 0,
            last_use: 0,
        });
        unit.paths.push(object.path.clone());
        unit.bytes += object.size;
        unit.last_use = unit.last_use.max(object.modified);
    }
    for (time, lines) in uses {
        for line in lines {
            if let Some(unit) = units.get_mut(&unit_of(line.trim())) {
                unit.last_use = unit.last_use.max(*time);
            }
        }
    }
    let (mut keep, mut rest): (Vec<Unit>, Vec<Unit>) = units.into_values().partition(|u| u.protected);
    rest.sort_by(|a, b| b.last_use.cmp(&a.last_use).then_with(|| a.name.cmp(&b.name)));
    // Newest use first; the first unit too old or over the budget goes, and every older one with it (dropped oldest first: no
    // older unit outlives a newer one).
    let mut held = Plan::bytes(&keep);
    let mut drop = Vec::new();
    let mut full = false;
    for unit in rest {
        full = full || now.saturating_sub(unit.last_use) > max_age || held + unit.bytes > budget;
        if full {
            drop.push(unit);
        } else {
            held += unit.bytes;
            keep.push(unit);
        }
    }
    Plan { keep, drop }
}

/// The units a release's `bot-data.tsv` lists: each `mapdata/built/<name>` row's `built/<name>` and its bytes'
/// `release/<sha256>.bin` ([`crate::release`]).
pub fn release_units(bot_data: &str) -> Result<BTreeSet<String>, String> {
    let mut units = BTreeSet::new();
    for file in crate::release::release_files(bot_data)? {
        units.insert(format!("built/{}", file.name()));
        units.insert(file.cache_path());
    }
    Ok(units)
}

/// The units the `count` newest release lists of a tier keep: their files ([`release_units`]) and the lists themselves.
pub fn newest_release_units(backend: &dyn Backend, count: usize) -> Result<BTreeSet<String>, String> {
    let mut units = BTreeSet::new();
    for (path, text) in crate::release::newest_lists(backend, count)? {
        units.extend(release_units(&text).map_err(|why| format!("{path}: {why}"))?);
        units.insert(path);
    }
    Ok(units)
}

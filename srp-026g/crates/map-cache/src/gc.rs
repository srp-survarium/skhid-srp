//! Eviction of one tier by last use (`docs/notes/bot_map_cache.md` §4): keep what the given releases list and what was used
//! within the age limit while the budget holds, newest use first; drop the rest. An entry is a file with its claim, or a whole
//! memo world (its segments are one memo); its last use is the newest of its objects' times and of the use lists that name it.

use std::collections::{BTreeMap, BTreeSet};

use crate::Listed;

/// One thing kept or dropped as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    /// `built/<name>`, `bench/<name>`, `memo/<world>/` or a use list's path.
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
    if let Some(rest) = path.strip_prefix("memo/")
        && let Some((world, _)) = rest.split_once('/')
    {
        return format!("memo/{world}/");
    }
    path.strip_suffix(".sha256").unwrap_or(path).to_owned()
}

/// The plan for a tier's objects `listed`. `uses`: each use list's time (Unix seconds) and lines (paths, or `memo/<world>/`);
/// `protected`: units never dropped (`built/<name>` of the kept releases); `max_age`: seconds since the last use past which a
/// unit goes; `budget`: bytes the kept units may hold, the protected first.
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
    let mut held = Plan::bytes(&keep);
    let mut drop = Vec::new();
    for unit in rest {
        if now.saturating_sub(unit.last_use) <= max_age && held + unit.bytes <= budget {
            held += unit.bytes;
            keep.push(unit);
        } else {
            drop.push(unit);
        }
    }
    Plan { keep, drop }
}

/// The `built/<name>` units a release's `bot-data.tsv` lists (`mapdata/built/<name>` rows).
pub fn release_units(bot_data: &str) -> BTreeSet<String> {
    bot_data
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.split('\t').next())
        .filter_map(|path| path.strip_prefix("mapdata/built/"))
        .map(|name| format!("built/{name}"))
        .collect()
}

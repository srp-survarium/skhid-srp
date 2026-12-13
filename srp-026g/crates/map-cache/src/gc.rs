//! Eviction of one tier by last use (`docs/notes/bot_map_cache.md` §4): keep the files of the newest releases first, then
//! what was used most recently while the budget holds (and within an age limit, when one is given); drop the rest, oldest
//! first. An entry is a file with its claim; its last use is the newest of its objects' times (when it was stored; a local
//! folder's fetch touches them too) and of the use lists that name it. Only the cache's own objects ([`crate::Kind`], and
//! their claims) are entries, with the sight trees an older cache stored without their builder's source
//! (`built/sight-<key>.bin`, [`old_format`]: never read, never kept by a release, so they go by age); anything else in the
//! folder is never dropped.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Backend, Claim, Kind, Listed};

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

/// A sight tree as the cache stored it before its path held its builder's source (`built/sight-<16 hex key>.bin`): no
/// longer fetched or stored ([`Kind::of`] refuses it), but the cache's own, so eviction drops it.
pub fn old_format(name: &str) -> bool {
    name.strip_prefix("built/sight-")
        .and_then(|n| n.strip_suffix(".bin"))
        .is_some_and(|key| key.len() == 16 && key.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// Whether eviction may drop the unit `name`: the cache's own objects, now or of an older format.
fn evictable(name: &str) -> bool {
    Kind::of(name).is_ok() || old_format(name)
}

/// The plan for a tier's objects `listed`. `uses`: each use list's time (Unix seconds) and lines (paths); `protected`: units
/// never dropped (the kept releases' files and lists); `max_age`: seconds since the last use past which a unit goes;
/// `budget`: bytes the kept units may hold, the protected first.
pub fn plan(listed: &[Listed], uses: &[(u64, Vec<String>)], protected: &BTreeSet<String>, now: u64, max_age: u64, budget: u64) -> Plan {
    let mut units: BTreeMap<String, Unit> = BTreeMap::new();
    for object in listed {
        let name = unit_of(&object.path);
        if !evictable(&name) {
            continue;
        }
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

/// What a tier holds of releases' files, to name the units a release keeps: its built files (`built/`, from one listing) and
/// the sha256 of each sight tree's claim (read once, when a release names its key).
pub struct Releases<'a> {
    backend: &'a dyn Backend,
    built: BTreeSet<String>,
    claims: BTreeMap<String, Option<String>>,
}

impl<'a> Releases<'a> {
    pub fn of(backend: &'a dyn Backend) -> Result<Self, String> {
        let built = backend.list("built/")?.into_iter().map(|o| o.path).filter(|p| !p.ends_with(".sha256")).collect();
        Ok(Self { backend, built, claims: BTreeMap::new() })
    }

    /// The sha256 the claim of the object `path` gives, or none when it has no claim (a store under way, or a claim deleted
    /// first). A claim that cannot be read (the tier failed, or its text is no claim) is an error: gc cannot tell whether a
    /// kept release needs the object, so it must stop rather than drop it.
    fn claimed_sha256(&mut self, path: &str) -> Result<Option<String>, String> {
        if let Some(known) = self.claims.get(path) {
            return Ok(known.clone());
        }
        let claim_path = format!("{path}.sha256");
        let file = crate::own_name(&std::env::temp_dir(), "claim", path);
        let read = (|| -> Result<Option<String>, String> {
            if !self.backend.get(&claim_path, &file)? {
                return Ok(None);
            }
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            Ok(Some(Claim::parse(&text)?.sha256))
        })();
        let _ = std::fs::remove_file(&file);
        let sha256 = read.map_err(|why| format!("{claim_path}: cannot be read ({why}): gc stops, nothing is dropped"))?;
        self.claims.insert(path.to_owned(), sha256.clone());
        Ok(sha256)
    }

    /// The units a release's `bot-data.tsv` keeps: each `mapdata/built/<name>` row's bytes (`release/<sha256>.bin`,
    /// [`crate::release`]); a grid row's `built/<name>`; and of a sight row's `built/sight-<key>-<sight_src>.bin` (one per
    /// sight builder that stored the key), those whose claim names the row's bytes.
    pub fn units(&mut self, bot_data: &str) -> Result<BTreeSet<String>, String> {
        let mut units = BTreeSet::new();
        for file in crate::release::release_files(bot_data)? {
            units.insert(file.cache_path());
            let name = file.name();
            if let Some(key) = name.strip_prefix("sight-").and_then(|n| n.strip_suffix(".bin")) {
                let prefix = format!("built/sight-{key}-");
                let builds: Vec<String> = self.built.iter().filter(|p| p.starts_with(&prefix)).cloned().collect();
                for path in builds {
                    if self.claimed_sha256(&path)?.is_some_and(|sha256| sha256 == file.sha256) {
                        units.insert(path);
                    }
                }
            } else {
                units.insert(format!("built/{name}"));
            }
        }
        Ok(units)
    }
}

/// The units the `count` newest release lists of a tier keep: their files ([`Releases::units`]) and the lists themselves.
pub fn newest_release_units(backend: &dyn Backend, count: usize) -> Result<BTreeSet<String>, String> {
    let mut releases = Releases::of(backend)?;
    let mut units = BTreeSet::new();
    for (path, text) in crate::release::newest_lists(backend, count)? {
        units.extend(releases.units(&text).map_err(|why| format!("{path}: {why}"))?);
        units.insert(path);
    }
    Ok(units)
}

//! The shared cache of built bot maps from the command line (`docs/notes/bot_map_cache.md`). The tiers are `SRP_MAP_CACHE`'s
//! (`dir:<folder>`, `share:<folder>`, `s3:<endpoint>/<bucket>`, comma separated, read in order).
//!
//! ```text
//! srp-map-cache fetch-release <bot-data.tsv> <folder>    every mapdata/built/ file the list names, into <folder>/mapdata/built/,
//!                                                         each checked against the list's sha256 and size
//! srp-map-cache get <path> <file>                         one claimed file (built/<name>, bench/<name>), checked
//! srp-map-cache put <path> <file> [<key>=<value> ...]     one file, with notes in its claim (SRP_MAP_CACHE_PUSH=on for shared tiers)
//! srp-map-cache ls [<prefix>] [--tier <n>]                a tier's objects (default the last)
//! srp-map-cache check [<prefix>] [--tier <n>]             fetches and checks every entry of a tier (claims, headers, segments)
//! srp-map-cache gc [--tier <n>] [--keep-release <bot-data.tsv>]... [--max-age-days 30] [--budget-gb 40] [--delete]
//!                                                         the eviction plan by last use; --delete carries it out
//! ```

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use map_cache::{Fetched, Kind, MapCache, Stored, gc};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = MapCache::from_env().and_then(|cache| {
        let cache = cache.ok_or_else(|| format!("{} is not set", map_cache::CACHE_ENV))?;
        eprintln!("{}", cache.describe());
        run(&cache, &args)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("srp-map-cache: {why}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> String {
    "usage: srp-map-cache fetch-release <bot-data.tsv> <folder> | get <path> <file> | put <path> <file> [<key>=<value> ...] | \
     ls [<prefix>] [--tier <n>] | check [<prefix>] [--tier <n>] | gc [--tier <n>] [--keep-release <bot-data.tsv>]... \
     [--max-age-days <d>] [--budget-gb <g>] [--delete]"
        .to_owned()
}

/// `--tier <n>` among `args` (default: the last tier), and the other arguments.
fn tier_arg(cache: &MapCache, args: &[String]) -> Result<(usize, Vec<String>), String> {
    let mut tier = cache.tiers().len().checked_sub(1).ok_or("no tiers")?;
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--tier" {
            tier = it.next().and_then(|n| n.parse().ok()).filter(|&n| n < cache.tiers().len()).ok_or("--tier <index of a tier>")?;
        } else {
            rest.push(arg.clone());
        }
    }
    Ok((tier, rest))
}

fn run(cache: &MapCache, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("fetch-release") => match &args[1..] {
            [list, folder] => fetch_release(cache, Path::new(list), Path::new(folder)),
            _ => Err(usage()),
        },
        Some("get") => match &args[1..] {
            [path, file] => match cache.fetch(path, Path::new(file))? {
                Fetched::Hit { tier } => {
                    println!("{path}\tfetched from tier {tier}");
                    Ok(())
                }
                Fetched::Miss => Err(format!("{path}: in no tier")),
            },
            _ => Err(usage()),
        },
        Some("put") => match &args[1..] {
            [path, file, notes @ ..] => {
                let notes: Vec<(&str, &str)> = notes.iter().filter_map(|n| n.split_once('=')).collect();
                let outcomes = cache.store(path, Path::new(file), &notes)?;
                println!("{path}\t{outcomes:?}");
                cache.record_uses()?;
                if outcomes.iter().any(|o| matches!(o, Stored::Conflict(_) | Stored::Failed(_))) {
                    return Err(format!("{path}: not stored in every tier"));
                }
                Ok(())
            }
            _ => Err(usage()),
        },
        Some("ls") => {
            let (tier, rest) = tier_arg(cache, &args[1..])?;
            let prefix = rest.first().map_or("", String::as_str);
            let listed = cache.tiers()[tier].backend.list(prefix)?;
            for object in &listed {
                println!("{}\t{}\t{}", object.path, object.size, map_cache::date_of(object.modified));
            }
            println!("{} objects, {} MB", listed.len(), listed.iter().map(|o| o.size).sum::<u64>() >> 20);
            Ok(())
        }
        Some("check") => {
            let (tier, rest) = tier_arg(cache, &args[1..])?;
            check(cache, tier, rest.first().map_or("", String::as_str))
        }
        Some("gc") => gc_command(cache, &args[1..]),
        _ => Err(usage()),
    }
}

/// Every `mapdata/built/` row of a release's list into `<folder>/<its path>`, from the cache, each checked against the
/// list's sha256 and size; a file already there with them is kept. Fails naming every file it could not get.
fn fetch_release(cache: &MapCache, list: &Path, folder: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    let mut missing = Vec::new();
    let (mut fetched, mut kept, mut bytes) = (0, 0, 0u64);
    for line in text.lines().filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty()) {
        let columns: Vec<&str> = line.split('\t').collect();
        let [path, sha256, size, ..] = columns.as_slice() else { return Err(format!("{}: a row with no sha256 or size: {line}", list.display())) };
        let Some(name) = path.strip_prefix("mapdata/built/") else { continue };
        let size: u64 = size.parse().map_err(|_| format!("{}: a row whose size is no number: {line}", list.display()))?;
        let dest: PathBuf = folder.join(path);
        if dest.is_file() && map_cache::sha256_file(&dest).is_ok_and(|(s, n)| s == *sha256 && n == size) {
            kept += 1;
            continue;
        }
        match cache.fetch(&format!("built/{name}"), &dest)? {
            Fetched::Miss => missing.push(format!("{name} (in no tier)")),
            Fetched::Hit { tier } => {
                let (found, n) = map_cache::sha256_file(&dest)?;
                if found != *sha256 || n != size {
                    let _ = std::fs::remove_file(&dest);
                    missing.push(format!("{name} (tier {tier} has {found} ({n} bytes), the list {sha256} ({size}))"));
                } else {
                    fetched += 1;
                    bytes += n;
                }
            }
        }
    }
    println!("{fetched} files fetched ({} MB), {kept} already there, into {}", bytes >> 20, folder.join("mapdata/built").display());
    if missing.is_empty() { Ok(()) } else { Err(format!("{} files missing: {}", missing.len(), missing.join(", "))) }
}

/// Fetches every claimed file and memo segment of tier `tier` under `prefix` into a scratch folder and checks it.
fn check(cache: &MapCache, tier: usize, prefix: &str) -> Result<(), String> {
    let backend = &cache.tiers()[tier].backend;
    let listed = backend.list(prefix)?;
    let scratch = std::env::temp_dir().join(format!("srp-map-cache-check-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let paths: BTreeSet<&str> = listed.iter().map(|o| o.path.as_str()).collect();
    let (mut good, mut bad) = (0, 0);
    for object in &listed {
        let path = object.path.as_str();
        let result = if let Some(file) = path.strip_suffix(".sha256") {
            if paths.contains(file) { continue } else { Err("a claim with no file".to_owned()) }
        } else {
            let kind = Kind::of(path);
            let file = scratch.join("object");
            let checked = kind.and_then(|kind| {
                if !backend.get(path, &file)? {
                    return Err("listed, but not there".into());
                }
                if matches!(kind, Kind::Built { .. }) {
                    let claim_file = scratch.join("claim");
                    if !backend.get(&format!("{path}.sha256"), &claim_file)? {
                        return Err("no claim".into());
                    }
                    let claim = map_cache::Claim::parse(&std::fs::read_to_string(&claim_file).map_err(|e| e.to_string())?)?;
                    let (sha256, size) = map_cache::sha256_file(&file)?;
                    if sha256 != claim.sha256 || size != claim.size {
                        return Err(format!("bytes {sha256} ({size}), claimed {} ({})", claim.sha256, claim.size));
                    }
                }
                kind.check(&file)
            });
            let _ = std::fs::remove_file(&file);
            checked
        };
        match result {
            Ok(()) => good += 1,
            Err(why) => {
                bad += 1;
                println!("BAD\t{path}\t{why}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    println!("{good} good, {bad} bad in {}", backend.describe());
    if bad == 0 { Ok(()) } else { Err(format!("{bad} bad entries")) }
}

fn gc_command(cache: &MapCache, args: &[String]) -> Result<(), String> {
    let (tier, rest) = tier_arg(cache, args)?;
    let (mut protected, mut max_age_days, mut budget_gb, mut delete) = (BTreeSet::new(), 30u64, 40u64, false);
    let mut it = rest.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--keep-release" => {
                let file = it.next().ok_or("--keep-release <bot-data.tsv>")?;
                protected.extend(gc::release_units(&std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?));
            }
            "--max-age-days" => max_age_days = it.next().and_then(|d| d.parse().ok()).ok_or("--max-age-days <days>")?,
            "--budget-gb" => budget_gb = it.next().and_then(|g| g.parse().ok()).ok_or("--budget-gb <GB>")?,
            "--delete" => delete = true,
            _ => return Err(usage()),
        }
    }
    let backend = &cache.tiers()[tier].backend;
    let listed = backend.list("")?;
    let scratch = std::env::temp_dir().join(format!("srp-map-cache-gc-{}", std::process::id()));
    let mut uses = Vec::new();
    for object in listed.iter().filter(|o| o.path.starts_with("uses/")) {
        if backend.get(&object.path, &scratch)? {
            let text = std::fs::read_to_string(&scratch).map_err(|e| e.to_string())?;
            uses.push((object.modified, text.lines().map(str::to_owned).collect()));
        }
    }
    let _ = std::fs::remove_file(&scratch);
    let plan = gc::plan(&listed, &uses, &protected, map_cache::now_s(), max_age_days * 86_400, budget_gb << 30);
    for unit in &plan.drop {
        println!("drop\t{}\t{}\t{}", unit.name, unit.bytes, map_cache::date_of(unit.last_use));
    }
    println!(
        "{}: keep {} ({} MB, {} protected), drop {} ({} MB){}",
        backend.describe(),
        plan.keep.len(),
        gc::Plan::bytes(&plan.keep) >> 20,
        plan.keep.iter().filter(|u| u.protected).count(),
        plan.drop.len(),
        gc::Plan::bytes(&plan.drop) >> 20,
        if delete { "" } else { " (a plan: --delete carries it out)" }
    );
    if delete {
        for unit in &plan.drop {
            // The file before its claim: a reader in between finds a claim with no file, which is a miss.
            let mut paths = unit.paths.clone();
            paths.sort_by_key(|p| p.ends_with(".sha256"));
            for path in &paths {
                backend.delete(path)?;
            }
        }
    }
    Ok(())
}

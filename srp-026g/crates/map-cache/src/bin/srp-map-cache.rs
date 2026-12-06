//! The shared cache of built bot maps from the command line (`docs/notes/bot_map_cache.md`). The tiers are `SRP_MAP_CACHE`'s
//! (`on`, or `dir:<folder>`, `ssh[:<host>:<folder>]`, `share:<folder>`, `s3:<endpoint>/<bucket>`, comma separated, read in
//! order).
//!
//! ```text
//! srp-map-cache put-release <bot-data.tsv> <folder>      the release PC: every mapdata/built/ file the list names, from
//!                                                         <folder>/mapdata/built/, stored by its bytes (release/<sha256>.bin),
//!                                                         and the list (release/lists/)
//! srp-map-cache fetch-release <bot-data.tsv> <folder>    whoever deploys: every mapdata/built/ file the list names, into
//!                                                         <folder>/mapdata/built/, each taken only with the list's sha256 and size
//! srp-map-cache get <path> <file>                         one claimed file (built/grid-<key>.bin,
//!                                                         built/sight-<key>-<sight_src>.bin, release/<sha256>.bin), checked
//! srp-map-cache put <path> <file> [<key>=<value> ...]     one file, with notes in its claim (SRP_MAP_CACHE_PUSH=on for shared tiers)
//! srp-map-cache ls [<prefix>] [--tier <n>]                a tier's objects (default the last)
//! srp-map-cache check [<prefix>] [--tier <n>]             fetches and checks every entry of a tier (claims, headers, bytes)
//! srp-map-cache gc [--tier <n>] [--keep-releases 2] [--keep-release <bot-data.tsv>]... [--budget-gb 10]
//!                  [--max-age-days <d>] [--delete]       the eviction plan: the newest releases' files, then by last use
//!                                                         within the budget; --delete carries it out
//! srp-map-cache probe [--tier <n>]                        a new tier's first check (from a writer): stores a probe object,
//!                                                         stores it again (must be refused: taken), reads it back, deletes it
//! ```

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use map_cache::{Fetched, Kind, MapCache, Stored, gc, release};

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
    "usage: srp-map-cache fetch-release|put-release <bot-data.tsv> <folder> | get <path> <file> | put <path> <file> [<key>=<value> ...] | \
     ls [<prefix>] [--tier <n>] | check [<prefix>] [--tier <n>] | gc [--tier <n>] [--keep-releases <n>] \
     [--keep-release <bot-data.tsv>]... [--budget-gb <g>] [--max-age-days <d>] [--delete] | probe [--tier <n>]"
        .to_owned()
}

/// A tier's first check: its keys sign, a name is stored once and refused the second time, what is stored reads back the
/// same, and a delete removes it. The probe object is `probe/<pid>-<nanos>.txt`.
fn probe(backend: &dyn map_cache::Backend) -> Result<(), String> {
    use map_cache::Put;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let path = format!("probe/{}-{nanos:x}.txt", std::process::id());
    let dir = std::env::temp_dir().join(format!("srp-map-cache-probe-{}-{nanos:x}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (first, second, back) = (dir.join("first"), dir.join("second"), dir.join("back"));
    std::fs::write(&first, format!("probe {nanos}\n")).map_err(|e| e.to_string())?;
    std::fs::write(&second, "another probe\n").map_err(|e| e.to_string())?;
    let result = (|| {
        let stored = backend.put_new(&path, &first)?;
        println!("store {path}: {stored:?}");
        if stored != Put::Stored {
            return Err("a new name was not stored".to_owned());
        }
        let again = backend.put_new(&path, &second)?;
        println!("store it again with other bytes: {again:?}");
        if !backend.get(&path, &back)? {
            return Err("stored, but not there".into());
        }
        let same = std::fs::read(&back).map_err(|e| e.to_string())? == std::fs::read(&first).map_err(|e| e.to_string())?;
        println!("read back: {}", if same { "the first bytes" } else { "OTHER bytes" });
        backend.delete(&path)?;
        let gone = !backend.get(&path, &back)?;
        println!("deleted: {}", if gone { "yes" } else { "NO" });
        match (again, same, gone) {
            (Put::Taken, true, true) => Ok(()),
            (Put::Stored, _, _) | (_, false, _) => Err("the tier overwrote a taken name: it does not keep If-None-Match".into()),
            _ => Err("the probe object was not deleted".into()),
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    if result.is_ok() {
        println!("{}: signs, stores a name once, reads back, deletes", backend.describe());
    }
    result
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
        Some(command @ ("fetch-release" | "put-release")) => match &args[1..] {
            [list, folder] => release_command(cache, Path::new(list), Path::new(folder), command == "put-release"),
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
        Some("probe") => {
            let (tier, _) = tier_arg(cache, &args[1..])?;
            probe(cache.tiers()[tier].backend.as_ref())
        }
        _ => Err(usage()),
    }
}

/// `fetch-release` / `put-release`: every `mapdata/built/` row of a release's list, by its bytes (`map_cache::release`). Fails
/// naming every file it could not move.
fn release_command(cache: &MapCache, list: &Path, folder: &Path, put: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    let rows = release::release_files(&text).map_err(|why| format!("{}: {why}", list.display()))?;
    let report = if put { cache.put_release(&rows, folder) } else { cache.fetch_release(&rows, folder) };
    if put && report.missing.is_empty() {
        let outcomes = cache.put_release_list(&text)?;
        println!("the list: {outcomes:?}");
        if outcomes.iter().any(|o| !matches!(o, Stored::New | Stored::Had)) {
            return Err(format!("{}: the list is not stored in every tier", list.display()));
        }
    }
    println!(
        "{} of {} files {} ({} MB), {} already there; {}",
        report.moved,
        rows.len(),
        if put { "stored" } else { "fetched" },
        report.bytes >> 20,
        report.had,
        folder.join("mapdata/built").display()
    );
    cache.record_uses()?;
    if report.missing.is_empty() {
        Ok(())
    } else {
        Err(format!("{} files missing: {}", report.missing.len(), report.missing.join(", ")))
    }
}

/// Fetches every claimed file of tier `tier` under `prefix` into a scratch folder and checks it.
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
                if kind != Kind::Uses {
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
    let backend = &cache.tiers()[tier].backend;
    let mut releases = gc::Releases::of(backend.as_ref())?;
    let (mut protected, mut keep_releases, mut max_age_days, mut budget_gb, mut delete) =
        (BTreeSet::new(), gc::KEEP_RELEASES, None, gc::BUDGET_GB, false);
    let mut it = rest.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--keep-release" => {
                let file = it.next().ok_or("--keep-release <bot-data.tsv>")?;
                let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
                protected.extend(releases.units(&text).map_err(|why| format!("{file}: {why}"))?);
            }
            "--keep-releases" => keep_releases = it.next().and_then(|n| n.parse().ok()).ok_or("--keep-releases <count>")?,
            "--max-age-days" => max_age_days = Some(it.next().and_then(|d| d.parse::<u64>().ok()).ok_or("--max-age-days <days>")?),
            "--budget-gb" => budget_gb = it.next().and_then(|g| g.parse().ok()).ok_or("--budget-gb <GB>")?,
            "--delete" => delete = true,
            _ => return Err(usage()),
        }
    }
    let newest = gc::newest_release_units(backend.as_ref(), keep_releases)?;
    println!("the {keep_releases} newest releases keep {} files and lists", newest.len());
    protected.extend(newest);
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
    let max_age = max_age_days.map_or(u64::MAX, |d| d * 86_400);
    let plan = gc::plan(&listed, &uses, &protected, map_cache::now_s(), max_age, budget_gb << 30);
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
        // Files before their claims: a reader in between finds a claim with no file, which is a miss. One call on a host.
        let mut paths: Vec<String> = plan.drop.iter().flat_map(|u| u.paths.iter().cloned()).collect();
        paths.sort_by_key(|p| p.ends_with(".sha256"));
        backend.delete_all(&paths)?;
        println!("deleted {} objects", paths.len());
    }
    Ok(())
}

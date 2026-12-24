//! `srp-shot-reach`: how far each weapon's shot is heard, from the game's sound files
//! (`survarium::v026g::shot_reach`), for the bots' table (`shot_reach.tsv`).
//!
//! ```text
//! srp-shot-reach <archives> [--check <shot_reach.tsv> | --explain <wpn_name>]
//!
//! <archives>: --dir <game folder>
//!           | --db <resources.db> [--patch <resources.db.patch_<n>>]...
//! ```
//!
//! Without `--check` it prints the table, a row a line sorted by name (`shot_reach::row`). With it,
//! it compares the archives' weapons with the file and says, one a line, `missing <row>` (a weapon
//! the file lacks), `differs <the file's row> | <the archives'>`, `extra <name>` (a row of a weapon
//! the archives do not have), `silent <name>` (a weapon whose sound chain gives no reach) and
//! `partial <name> <whole>/<layers>` (layers whose chain stops at a file the archives lack: the
//! reach is a lower bound); exit status 1 if any weapon is missing or differs. `--explain` prints
//! the layers of one weapon's shots and where each chain stops. The patches are laid over
//! `resources.db` in ascending n, as the game mounts them.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use resources_db::Archive;
use resources_db::overlay::Overlay;
use resources_db::server::{archives_in, patch_number};
use survarium::v026g::shot_reach::{self, ByMuzzle, config_path};
use survarium::v026g::sounds::Muzzle;

const USAGE: &str = "usage: srp-shot-reach (--dir <game folder> | --db <resources.db> [--patch <file>]...) [--check <shot_reach.tsv> | --explain <wpn_name>]";

fn main() -> ExitCode {
    match run() {
        Ok(ok) => {
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let mut args = std::env::args().skip(1);
    let (mut dir, mut db, mut patches, mut check, mut explain) = (None, None, Vec::new(), None, None);
    while let Some(arg) = args.next() {
        let mut value = |what: &str| args.next().ok_or_else(|| format!("{what} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--dir" => dir = Some(PathBuf::from(value("--dir")?)),
            "--db" => db = Some(PathBuf::from(value("--db")?)),
            "--patch" => patches.push(PathBuf::from(value("--patch")?)),
            "--check" => check = Some(PathBuf::from(value("--check")?)),
            "--explain" => explain = Some(value("--explain")?),
            _ => return Err(format!("{arg}?\n{USAGE}")),
        }
    }
    let (db, mut patches) = match (dir, db) {
        (Some(dir), None) if patches.is_empty() => archives_in(&dir).map_err(|e| e.to_string())?,
        (None, Some(db)) => (db, patches),
        _ => return Err(USAGE.to_owned()),
    };
    patches.sort_by_key(|p| p.file_name().and_then(|n| n.to_str()).and_then(patch_number));
    let mut archives = Vec::new();
    let mut names = Vec::new();
    for path in std::iter::once(&db).chain(&patches) {
        let at = |cause: &dyn std::fmt::Display| format!("{}: {cause}", path.display());
        let file = std::fs::File::open(path).map_err(|e| at(&e))?;
        archives.push(Archive::new(file).map_err(|e| at(&e))?);
        names.push(path.display().to_string());
    }
    let mut overlay = Overlay::new(archives, &names).map_err(|e| e.to_string())?;
    let stems: Vec<String> = overlay
        .files_under("gameplay/items/weapons/")
        .filter_map(|(path, _, _)| {
            let stem = path.strip_prefix("gameplay/items/weapons/")?.strip_suffix(".options")?;
            (stem.starts_with("wpn_") && !stem.contains('/')).then(|| stem.to_owned())
        })
        .collect();
    let mut weapons: BTreeMap<String, Option<ByMuzzle>> = BTreeMap::new();
    let mut partial: Vec<(String, usize, usize)> = Vec::new();
    for stem in stems {
        if explain.as_ref().is_some_and(|e| *e != stem) {
            continue;
        }
        let bytes = overlay
            .read(&config_path(&stem))
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("{stem}: listed and not read"))?;
        let mut read = |path: &str| overlay.read(path).map_err(|e| format!("{path}: {e}"));
        let mut shots = [Muzzle::Own, Muzzle::Device].map(|muzzle| (muzzle, Vec::new()));
        for (muzzle, layers) in &mut shots {
            *layers = shot_reach::layers(&bytes, *muzzle, &mut read).map_err(|e| format!("{stem}: {e}"))?;
            if explain.is_some() {
                println!("{muzzle:?}");
                for layer in layers.iter() {
                    println!("{} max {} m: {:?} -> {:?}", layer.collection, layer.max_m, layer.cull, layer.heard_m());
                }
            }
        }
        let layers = || shots.iter().flat_map(|(_, layers)| layers);
        let whole = layers().filter(|l| l.heard_m().is_some()).count();
        if whole < layers().count() {
            partial.push((stem.clone(), whole, layers().count()));
        }
        let [own, device] = shots.map(|(_, layers)| shot_reach::farthest(&layers));
        weapons.insert(stem, own.zip(device).map(|(own, device)| ByMuzzle { own, device }));
    }
    if explain.is_some() {
        println!("{weapons:?}");
        return Ok(true);
    }
    let rows = weapons.iter().filter_map(|(name, reaches)| Some((name.as_str(), shot_reach::row(name, (*reaches)?))));
    let Some(check) = check else {
        rows.for_each(|(_, row)| println!("{row}"));
        return Ok(true);
    };
    let text = std::fs::read_to_string(&check).map_err(|e| format!("{}: {e}", check.display()))?;
    let have: BTreeMap<&str, &str> = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|row| (row.split('\t').next().unwrap_or(row), row))
        .collect();
    for (name, whole, all) in &partial {
        println!("partial {name} {whole}/{all}");
    }
    for (name, _) in weapons.iter().filter(|(_, reaches)| reaches.is_none()) {
        println!("silent {name}");
    }
    let mut ok = true;
    for (name, row) in rows {
        match have.get(name) {
            None => println!("missing {row}"),
            Some(&had) if had != row => println!("differs {had} | {row}"),
            Some(_) => continue,
        }
        ok = false;
    }
    for name in have.keys().filter(|name| !weapons.contains_key(**name)) {
        println!("extra {name}");
    }
    Ok(ok)
}

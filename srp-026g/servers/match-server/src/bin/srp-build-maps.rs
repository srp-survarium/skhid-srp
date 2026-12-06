//! Builds the bots' maps ahead of a release (A197): the walk grids, sight trees and tactics the server would otherwise
//! build in the first match on each map, on the host's one core while players play.
//!
//! ```text
//! srp-build-maps <mapdata dir> <built dir> [<project> ...]
//! srp-build-maps --files <mapdata dir> [<project> ...]
//! ```
//!
//! The projects are every `<dir>/*.mapdata` when none is named (`level_01/day_4` names `level_01_day_4.mapdata`). The
//! tuning is the server's: `SRP_BOT_TUNING` as the server reads it (unset: the code's defaults, as the compose file
//! ships). The store is the server's own (`match_server::v026g::bot_maps`): the files get the keys the server looks
//! for. The game data is the server's too: `SRP_GAME_DATA`, read first as `srp` reads it at start
//! (`survarium::v026g::game_data::init`), since a grid's key holds the fastest bot's walk cap, which the game data's bot
//! profiles set. Unset, the tables are the test archive's and the run says so in a WARNING: those keys are ones no live
//! server computes, so a release always passes the data it ships (`release/build-bot-maps`, `release/lib.sh`).
//! Both forms log to stderr at start the game data, the fastest bot's movement level and the walk cap the grids fly.
//! Each map is built and written, then a second store (a restart) must read every part back with the same digests;
//! anything a restart would build again fails the run (exit 1), as does a map whose build takes longer than
//! `SRP_BUILD_MAPS_LIMIT_S` (default 3 h). The built dir must be empty or absent, so every file in it is this build's.
//!
//! [shared map cache] With `SRP_MAP_CACHE` set (`docs/notes/bot_map_cache.md`; `on`: this PC's folder, then the shared
//! folder on the 0.26g host over ssh), every grid and sight tree the maps need is fetched from the
//! cache's tiers first, checked (its claim's sha256, its header's kind and key), and only the files no tier has are built; the
//! restart's read-back then checks them all as before. The files built here are stored in this machine's tiers, and in the
//! shared ones with `SRP_MAP_CACHE_PUSH=on`; their claims say how they were made (`made=full`, or the grid memo's mode).
//! Grids built with the memo taking results unchecked (`SRP_GRID_MEMO=use`, or `verify=` below 1) stay in this machine's
//! tiers unless `SRP_MAP_CACHE_PUSH_MEMO=on` too (`maps_cache::GridBuild`).
//! One line a file: `cache TAB <file> TAB fetched from tier <n> | stored | stored here only | NOT stored`.
//!
//! The grids' job memo (incremental grids, `mapdata::grid::memo`): with `SRP_GRID_MEMO` (`use`, `verify=<share 0..1>`,
//! `write-only`; unset or `off`: none) and `SRP_GRID_MEMO_DIR` (the memo's folder, kept from build to build), each grid's
//! build takes from the memo the jobs whose keys an earlier build stored and runs only the rest (`write-only` runs them all
//! and stores them: a new memo's first build). The files are the full build's, byte for byte; `verify=` runs that share of
//! the hits again and fails the map at the first that differs. Each map's line is followed by the memo's counts (jobs taken,
//! run, run again) and its table, a line a site. The server never builds with a memo.
//!
//! `--files` builds nothing: for each project it prints `<project> TAB <grid file> TAB <sight file> TAB <tactics file>`,
//! the names the server's store reads the map from in its built folder (`Maps::built_file_names`, the same keys, the
//! same tuning). `release/release.sh` refuses a release whose offered maps lack one of them (owner-14 report row 1: a map
//! with no built file is built in the first match on it, longer than the countdown, while its bots stand).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use match_server::v026g::bots::maps::{self, GridMemo, Made, Source};
use match_server::v026g::bots::maps_cache;
use match_server::v026g::{bot_maps, bot_maps_with_memo};
use match_server::v026g::bots::tuning::{LoadedTuning, Tuning};
use survarium::v026g::game_data::{self, GAME_DATA_ENV};

/// A map's build may take this long before the run fails, s: `SRP_BUILD_MAPS_LIMIT_S`, else [`LIMIT_S`].
const LIMIT_ENV: &str = "SRP_BUILD_MAPS_LIMIT_S";

/// The default limit, s: 3 h, 2.6 times the longest build measured at b93e83c75 on format 8 maps (Mamayev Kurgan 4,099 s,
/// Rudnya 2,844 s, Chemical Plant 1,625 s, on 8 cores). It catches a build that never ends, not a slow one: the old 900 s
/// failed every pre-build of today's grid rules.
const LIMIT_S: u64 = 10_800;

/// The limit from [`LIMIT_ENV`] (whole seconds over 0), else [`LIMIT_S`].
fn limit() -> Result<Duration, String> {
    match std::env::var(LIMIT_ENV) {
        Err(std::env::VarError::NotPresent) => Ok(Duration::from_secs(LIMIT_S)),
        Ok(text) => match text.trim().parse::<u64>() {
            Ok(s) if s > 0 => Ok(Duration::from_secs(s)),
            _ => Err(format!("{LIMIT_ENV}={text}: whole seconds over 0")),
        },
        Err(e) => Err(format!("{LIMIT_ENV}: {e}")),
    }
}

/// Reads the server's game data as `srp` does at start, before anything reads a table (a table read first makes the
/// test archive the process's for good): with [`GAME_DATA_ENV`] unset, says in a WARNING that the keys will be the test
/// archive's. Returns the line the start log names it by.
fn read_game_data() -> Result<String, String> {
    if std::env::var_os(GAME_DATA_ENV).is_none_or(|value| value.is_empty()) {
        eprintln!(
            "srp-build-maps: WARNING: {GAME_DATA_ENV} is unset: the bots' tables are the test archive's, so the grid and \
             tactics keys are ones no live server computes (its walk cap is the game data's fastest bot's); a release \
             passes the server-game-data.db it ships"
        );
        return Ok(format!("game data: the test archive ({GAME_DATA_ENV} unset)"));
    }
    let data = game_data::init().map_err(|why| why.to_string())?;
    Ok(format!("game data: {} (made of {})", data.origin, data.made_of()))
}

/// The start log's second line: what in the game data the grid keys hold.
fn walk_cap_line(tuning: &Tuning) -> String {
    let level = survarium::v026g::bot_skills::fastest_bot_movement_level();
    let stepped = match_server::v026g::bots::tuning::grid_fastest_level();
    format!(
        "fastest bot movement level {level:.4} (the grids take it up to {stepped:.2}, steps of {}); walk cap the grids fly {:.4} m/s (rim jumps {})",
        match_server::v026g::bots::tuning::FASTEST_LEVEL_STEP,
        tuning.grid.body().fastest_walk_cap,
        if tuning.grid.rim_jumps { "on" } else { "off: the body's cap" }
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [flag, dir, projects @ ..] if flag == "--files" => files(Path::new(dir), projects),
        [dir, built, projects @ ..] if !dir.starts_with("--") => run(Path::new(dir), Path::new(built), projects),
        _ => {
            eprintln!("usage: srp-build-maps <mapdata dir> <built dir> [<project> ...]");
            eprintln!("       srp-build-maps --files <mapdata dir> [<project> ...]");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("srp-build-maps: {why}");
            ExitCode::FAILURE
        }
    }
}

fn projects_in(dir: &Path) -> Result<Vec<String>, String> {
    let mut projects: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".mapdata")?;
            // `level_01_day_4` -> `level_01/day_4`: the level is the first two parts.
            let cut = stem.match_indices('_').nth(1)?.0;
            Some(format!("{}/{}", &stem[..cut], &stem[cut + 1..]))
        })
        .collect();
    projects.sort();
    Ok(projects)
}

/// `--files`: the built files' names of each project, nothing built.
fn files(dir: &Path, named: &[String]) -> Result<(), String> {
    // stdout is the names alone (scripts read it); the log goes to stderr.
    let data = read_game_data()?;
    let loaded = LoadedTuning::from_env()?;
    let tuning = loaded.tuning().clone();
    eprintln!("srp-build-maps --files: {data}; {}; {}", loaded.data_line(), walk_cap_line(&tuning));
    let projects = if named.is_empty() { projects_in(dir)? } else { named.to_vec() };
    if projects.is_empty() {
        return Err(format!("no .mapdata in {}", dir.display()));
    }
    let store = bot_maps(dir.into(), maps::KEEP, maps::AT_ONCE, None, &tuning, maps::AtLoad::Refuse);
    for project in &projects {
        let [grid, sight, tactics] = store.built_file_names(project).map_err(|why| format!("{project}: {why}"))?;
        println!("{project}\t{grid}\t{sight}\t{tactics}");
    }
    Ok(())
}

fn word(source: Source) -> &'static str {
    match source {
        Source::Shared => "shared",
        Source::Read => "read",
        Source::Built => "built",
    }
}

fn run(dir: &Path, built: &Path, named: &[String]) -> Result<(), String> {
    if std::fs::read_dir(built).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(format!("{} is not empty: every file there must be this build's", built.display()));
    }
    let data = read_game_data()?;
    let loaded = LoadedTuning::from_env()?;
    let tuning = loaded.tuning().clone();
    eprintln!("srp-build-maps: {data}; {}", walk_cap_line(&tuning));
    let projects = if named.is_empty() { projects_in(dir)? } else { named.to_vec() };
    if projects.is_empty() {
        return Err(format!("no .mapdata in {}", dir.display()));
    }
    let limit = limit()?;
    let grid_memo = GridMemo::from_env()?;
    match &grid_memo {
        None => eprintln!("srp-build-maps: grid job memo off ({} unset or off): every job of every grid runs", GridMemo::MODE_ENV),
        Some(memo) => eprintln!("srp-build-maps: grid job memo {:?} in {}", memo.mode(), memo.dir().display()),
    }
    let cache = map_cache::MapCache::from_env()?;
    if let Some(cache) = &cache {
        eprintln!("srp-build-maps: {}", cache.describe());
    }
    // How this build makes its grids: for the claims, and whether they may leave this machine.
    let grids = maps_cache::GridBuild::of(grid_memo.as_ref().map(|memo| memo.mode()));
    println!(
        "{} maps from {} into {}; {} (hash {:08x}); each map's build may take {} s ({LIMIT_ENV})",
        projects.len(),
        dir.display(),
        built.display(),
        loaded.data_line(),
        tuning.hash(),
        limit.as_secs()
    );
    let (dir, built_dir): (PathBuf, PathBuf) = (dir.into(), built.into());
    // The pre-build builds what is not there; the restart's read-back (`prebuild`) then finds every file.
    let store = || {
        bot_maps_with_memo(dir.clone(), maps::KEEP, maps::AT_ONCE, Some(built_dir.clone()), &tuning, maps::AtLoad::Build, grid_memo.clone())
    };
    // Each map's keys before its build, as the files will be named: what a server with this game data reads.
    let names = store();
    for project in &projects {
        let [grid, sight, tactics] = names.built_file_names(project).map_err(|why| format!("{project}: {why}"))?;
        eprintln!("srp-build-maps: {project}: keys {grid} {sight} {tactics}");
    }
    drop(names);
    let (done, report) = maps_cache::prebuild_through_cache(store, &projects, limit, cache.as_ref(), &built_dir, grids)?;
    for map in &done {
        let Made { grid, sight, tactics } = map.made;
        println!(
            "{}\t{:.1} s\tgrid {}, sight tree {}, tactics {}\tdigests {:016x} {:016x} {:016x}; read back the same",
            map.project,
            map.seconds,
            word(grid),
            word(sight),
            word(tactics),
            map.digests[0],
            map.digests[1],
            map.digests[2]
        );
        if let Some(memo) = &map.memo {
            println!(
                "{}\tmemo: {} of {} jobs taken, {} run, {} run again and equal, {} errors ({})",
                map.project,
                memo.hits,
                memo.items,
                memo.misses,
                memo.verified,
                memo.errors,
                memo.folder.display()
            );
            for line in memo.table.lines() {
                println!("{}\t  {line}", map.project);
            }
        }
    }
    for (name, tier) in &report.fetched {
        println!("cache\t{name}\tfetched from tier {tier}");
    }
    for name in &report.stored {
        println!("cache\t{name}\tstored");
    }
    for name in &report.not_stored {
        println!("cache\t{name}\tNOT stored (see the map cache lines above)");
    }
    for name in &report.unwritten {
        println!("cache\t{name}\tnot stored: no tier this machine writes (SRP_MAP_CACHE_PUSH)");
    }
    for name in &report.kept_here {
        println!("cache\t{name}\tstored here only: built with unchecked grid memo results (SRP_MAP_CACHE_PUSH_MEMO=on shares them)");
    }
    let mut files: Vec<(String, u64)> = std::fs::read_dir(built)
        .map_err(|e| format!("{}: {e}", built.display()))?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            Some((entry.file_name().into_string().ok()?, entry.metadata().ok()?.len()))
        })
        .collect();
    files.sort();
    for (name, size) in &files {
        println!("file\t{name}\t{size}");
    }
    println!("{} files, {} MB", files.len(), files.iter().map(|(_, size)| size).sum::<u64>() >> 20);
    Ok(())
}

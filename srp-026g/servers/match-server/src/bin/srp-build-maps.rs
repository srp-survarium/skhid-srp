//! Builds the bots' maps ahead of a release (A197): the walk grids, sight trees and tactics the server would otherwise
//! build in the first match on each map, on the host's one core while players play.
//!
//! ```text
//! srp-build-maps <mapdata dir> <built dir> [<project> ...]
//! srp-build-maps --files <mapdata dir> [<project> ...]
//! srp-build-maps --relabel <old SRC_GRID> <old names> <old built dir> <mapdata dir> <built dir> [<project> ...]
//! ```
//!
//! The projects are every `<dir>/*.mapdata` when none is named (`level_01/day_4` names `level_01_day_4.mapdata`). The
//! tuning is the server's: `SRP_BOT_TUNING` as the server reads it (unset: the code's defaults, as the compose file
//! ships). The store is the server's own (`match_server::v026g::bot_maps`): the files get the keys the server looks
//! for. No key reads the game data: the grids fly a fixed fastest bot (`bots::tuning::GRID_FASTEST_LEVEL`). The game
//! data (`SRP_GAME_DATA`, read first as `srp` reads it at start, `survarium::v026g::game_data::init`; unset: the test
//! archive's) gives only the check of its fastest bot against that level's band: outside it the start line says
//! `WARNING: ... OUTSIDE the band`, and `release/release.sh` repeats it (`release/build-bot-maps` and `release/lib.sh`
//! pass the data the release ships). Both forms log to stderr at start the game data, that check and the walk cap the
//! grids fly.
//!
//! `SRP_BUILD_MAPS_REUSE=<dir>` (`release/build-bot-maps`: the previous build's `mapdata/built`; unset or empty: none)
//! first puts in the built dir each grid file of that dir whose name a map of this build asks for (a hard link, else a copy;
//! `bots::maps::reuse_built`): its key (the builders' `*_ALGO` numbers, the body, what the grid reads of the map) did not
//! move, so it is this build's file. The pre-build reads it as the server does (index by index, its digest) and builds the grids
//! that are missing, and one that does not read back (damaged: refused, a WARNING) again, never writing over the previous dir's.
//! Sight trees and tactics are built every time (seconds a map; their keys hold no digest of their code). The log says how
//! many were taken, read back, built and refused. A name no map asks for is left out.
//! Each map is built and written, then a second store (a restart) must read every part back with the same digests;
//! anything a restart would build again fails the run (exit 1), as does a map whose build takes longer than
//! `SRP_BUILD_MAPS_LIMIT_S` (default 3 h). The built dir must be empty or absent, so every file in it is this build's.
//! A Research map (a project the game data has in mode 5) is then checked with its units (`bots::unit_spots::check_built`:
//! the stands and watch spots a match's load makes): every unit needs a stand both sides' spawns reach, else the run fails
//! naming the unit; each config's line is printed (`<project>\tunit spots (map <id>): ...`).
//! An Artifact Hunt map (mode 13) is checked with its config in the same way (`bots::hunt_spots::check_built`: a stand at every place of the
//! artefact for both sides and at each base for its own, and a way home without sprint), and its report is printed, a line a fact
//! (`<project>\thunt spots (map <id>): ...`): read it before the map is offered.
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
//! [maps in parallel] With `SRP_BUILD_MAPS_JOBS=<n>` over 1, `n` maps are built at a time, the largest map files first, each
//! by a store of its own, their builds' job threads sharing `SRP_BUILD_MAPS_THREADS` places (unset: the threads this process
//! may run on): a build alone at the end runs on all of them. The files are the ones a build of one map after another writes,
//! byte for byte (`maps::prebuild_at_once`); a map's seconds are longer, as it shares the machine, and its limit
//! (`SRP_BUILD_MAPS_LIMIT_S`) is still one map's: raise it where many maps share few threads. Unset or 1: one map after
//! another on up to 16 threads, as before.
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
//! with no built file is built in the first match on it, longer than the countdown, while its bots stand). With `SRP_GAME_DATA`
//! set it also fails where a map played on one of the files has its containers, batteries or stations elsewhere than the file
//! (`v026g::file_objectives`), naming each: its bots would carry the batteries to the wrong place.
//!
//! `--relabel` builds nothing either: it puts an earlier build's grids and sight trees in the built dir under this binary's
//! names, for a change that renamed them without changing what a build makes (the keys' own makeup: `MAP_GRID_KEY_ALGO` 3
//! took the builder's source digest out). **A relabel is valid only when the grid builder's source did not change** since
//! the earlier build: `<old SRC_GRID>`, the earlier build's `mapdata::source::SRC_GRID` (32 hex digits:
//! `mapdata-srchash <its tree>/srp-026g`, the program of that tree), must be this binary's, or nothing is relabelled. A
//! builder change with no `*_ALGO` bump moves no name, and a file's header key and digest show only that it is whole, not
//! which code built it: a relabel across such a change would serve the old code's grids under this code's names, and the
//! next build would take them again (`SRP_BUILD_MAPS_REUSE`). 026g-rev86's build does not pass (its source is
//! not this one's): build its maps instead. `<old names>` is the earlier binary's `--files` listing of the same maps and
//! tuning, `<old built dir>` the folder holding those files. Before a file is read, each map's old grid and sight names
//! must be the ones this binary's inputs (map files, tuning, data, every `*_ALGO` number) give at `MAP_GRID_KEY_ALGO` 2
//! (026g-rev86's formula) with that digest (`bots::maps::relabel_plan`); another map's row, another tuning, a bumped
//! `*_ALGO` or a switched body rule is refused, naming the map. Each file whose name moved is written with the new key in
//! its header, every other byte as it was (`bots::maps::relabel_built`); one whose name did not is linked. The tactics are
//! not relabelled: the build that takes the grids builds them (seconds a map). All of it goes to
//! `<built dir>.relabel-staging` first, where each grid and sight tree is read back by its key and its own digest
//! (`Maps::read_built_grid_sight`); only then does the staging folder become the built dir, in one rename
//! (`bots::maps::relabel_checked`). A damaged file (its bytes do not give its stored digest) or one whose header key is not
//! its old name's stops the run with the built dir as it was. The built dir must be empty or absent.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use match_server::v026g::bots::maps::{self, GridMemo, Made, Source};
use match_server::v026g::bots::maps_cache;
use match_server::v026g::{bot_maps, bot_maps_with_memo, file_objectives};
use match_server::v026g::bots::tuning::{LoadedTuning, Tuning};
use survarium::v026g::game_data::{self, GAME_DATA_ENV};

/// A map's build may take this long before the run fails, s: `SRP_BUILD_MAPS_LIMIT_S`, else [`LIMIT_S`].
const LIMIT_ENV: &str = "SRP_BUILD_MAPS_LIMIT_S";

/// The default limit, s: 3 h, 2.6 times the longest build measured at b93e83c75 on format 8 maps (Mamayev Kurgan 4,099 s,
/// Rudnya 2,844 s, Chemical Plant 1,625 s, on 8 cores). It catches a build that never ends, not a slow one: the old 900 s
/// failed every pre-build of today's grid rules.
const LIMIT_S: u64 = 10_800;

/// [maps in parallel] How many maps are built at a time: `SRP_BUILD_MAPS_JOBS` (a whole number over 0; unset: 1, one map
/// after another as before). Each map's build may still take [`LIMIT_ENV`] seconds, beside the others'.
const JOBS_ENV: &str = "SRP_BUILD_MAPS_JOBS";
/// [maps in parallel] The job threads the maps' builds share with [`JOBS_ENV`] over 1 ([`mapdata::grid::budget`]):
/// `SRP_BUILD_MAPS_THREADS` (a whole number over 0; unset: the threads this process may run on).
const THREADS_ENV: &str = "SRP_BUILD_MAPS_THREADS";

/// A whole number over 0 from the setting `name`, else `unset`.
fn count(name: &str, unset: usize) -> Result<usize, String> {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => Ok(unset),
        Ok(text) => match text.trim().parse::<usize>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err(format!("{name}={text}: a whole number over 0")),
        },
        Err(e) => Err(format!("{name}: {e}")),
    }
}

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

/// Whether [`GAME_DATA_ENV`] names the game data.
fn has_game_data() -> bool {
    std::env::var_os(GAME_DATA_ENV).is_some_and(|value| !value.is_empty())
}

/// Reads the server's game data as `srp` does at start, before anything reads a table (a table read first makes the
/// test archive the process's for good). No key reads it: only the fastest bot's band check ([`walk_cap_line`]) does, so
/// with [`GAME_DATA_ENV`] unset that check is the test archive's. Returns the line the start log names it by.
fn read_game_data() -> Result<String, String> {
    if !has_game_data() {
        return Ok(format!("game data: the test archive ({GAME_DATA_ENV} unset; no key reads it, only the fastest bot's band check)"));
    }
    let data = game_data::init().map_err(|why| why.to_string())?;
    Ok(format!("game data: {} (made of {})", data.origin, data.made_of()))
}

/// The start log's fastest bot part: the game data's fastest bot against the grids' fixed level, a WARNING outside its band
/// (`bots::tuning::fastest_level_warning`; `release/release.sh` repeats it), and the walk cap the grids fly (in the keys).
fn walk_cap_line(tuning: &Tuning) -> String {
    let level = survarium::v026g::bot_skills::fastest_bot_movement_level();
    let band = match_server::v026g::bots::tuning::fastest_level_warning(level).unwrap_or_else(|warning| warning);
    format!(
        "{band}; walk cap the grids fly {:.4} m/s (rim jumps on)",
        tuning.grid.body().fastest_walk_cap,
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [flag, dir, projects @ ..] if flag == "--files" => files(Path::new(dir), projects),
        [flag, src_grid, names, old, dir, built, projects @ ..] if flag == "--relabel" => {
            relabel(src_grid, Path::new(names), Path::new(old), Path::new(dir), Path::new(built), projects)
        }
        [dir, built, projects @ ..] if !dir.starts_with("--") => run(Path::new(dir), Path::new(built), projects),
        _ => {
            eprintln!("usage: srp-build-maps <mapdata dir> <built dir> [<project> ...]");
            eprintln!("       srp-build-maps --files <mapdata dir> [<project> ...]");
            eprintln!(
                "       srp-build-maps --relabel <old SRC_GRID> <old names> <old built dir> <mapdata dir> <built dir> [<project> ...]"
            );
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

fn project_from_file(name: &str) -> Option<String> {
    // The folder may itself contain underscores and a weather suffix.
    let stem = name.strip_suffix(".mapdata")?;
    let (prefix, mode) = stem.rsplit_once('_')?;
    let (level, weather) = prefix.rsplit_once('_')?;
    Some(format!("{level}/{weather}_{mode}"))
}

#[test]
fn discover_versioned_and_stock_projects() {
    for project in ["level_03/day_2", "v011w_level_03_evn/evening_4", "v011w_level_03_rain/rain_2"] {
        let file = mapdata::format::file_name(project);
        assert_eq!(project_from_file(&file).as_deref(), Some(project));
    }
    assert_eq!(project_from_file("bot-routes.json"), None);
}

fn projects_in(dir: &Path) -> Result<Vec<String>, String> {
    let mut projects: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            project_from_file(&name)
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
    // The test archive is stock data, not what the files were made of.
    if has_game_data() { objectives(dir, &projects) } else { Ok(()) }
}

/// The objectives of every map played on the files, by the game data, against the files' own ([`file_objectives::check`]).
fn objectives(dir: &Path, projects: &[String]) -> Result<(), String> {
    let (mut checked, mut wrong) = (0, Vec::new());
    for project in projects {
        let file = mapdata::MapData::read(&dir.join(mapdata::format::file_name(project))).map_err(|why| why.to_string())?;
        match file_objectives::check(project, &file) {
            Ok(played) => checked += played.len(),
            Err(why) => wrong.push(why),
        }
    }
    if !wrong.is_empty() {
        return Err(format!("the bots' files have other objectives than the matches played on them: {}", wrong.join("; ")));
    }
    eprintln!("srp-build-maps --files: {checked} project(s) with batteries have their objectives where their bots' files do");
    Ok(())
}

/// `--relabel`: an earlier build's grids and sight trees (`old`, named in `names` by its `--files` listing, built by a
/// binary whose `SRC_GRID` was `src_grid`, which must be this binary's) put in `built` under this binary's names, nothing
/// built, each read back by its key and digest; the old names checked against this binary's inputs first
/// (`bots::maps::relabel_plan`).
fn relabel(src_grid: &str, names: &Path, old: &Path, dir: &Path, built: &Path, named: &[String]) -> Result<(), String> {
    let src_grid = Some(src_grid)
        .filter(|hex| hex.len() == 32)
        .and_then(|hex| u128::from_str_radix(hex, 16).ok())
        .ok_or_else(|| format!("<old SRC_GRID> `{src_grid}`: not 32 hex digits"))?;
    if maps::FolderAt::of_own(built)? == maps::FolderAt::NotEmpty {
        return Err(format!("{} is not empty: every file there must be this run's", built.display()));
    }
    let data = read_game_data()?;
    let loaded = LoadedTuning::from_env()?;
    let tuning = loaded.tuning().clone();
    eprintln!("srp-build-maps --relabel: {data}; {}; {}", loaded.data_line(), walk_cap_line(&tuning));
    let listing = std::fs::read_to_string(names).map_err(|e| format!("{}: {e}", names.display()))?;
    let mut olds = std::collections::BTreeMap::new();
    for line in listing.lines().filter(|line| !line.trim().is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [project, grid, sight, tactics] = fields[..] else {
            return Err(format!("{}: `{line}`: not `<project> TAB <grid> TAB <sight> TAB <tactics>`", names.display()));
        };
        olds.insert(project.to_owned(), [grid.to_owned(), sight.to_owned(), tactics.to_owned()]);
    }
    let projects = if named.is_empty() { projects_in(dir)? } else { named.to_vec() };
    if projects.is_empty() {
        return Err(format!("no .mapdata in {}", dir.display()));
    }
    let store = bot_maps(dir.into(), maps::KEEP, maps::AT_ONCE, None, &tuning, maps::AtLoad::Refuse);
    let plan = maps::relabel_plan(&store, &olds, &projects, src_grid)?;
    eprintln!(
        "srp-build-maps --relabel: {} map(s): the old build's SRC_GRID is this binary's ({src_grid:032x}), and its grid and \
         sight names are this binary's inputs' at MAP_GRID_KEY_ALGO 2",
        plan.len()
    );
    let done = maps::relabel_checked(&plan, old, built, &store)?;
    let (mut relabelled, mut same) = (0, 0);
    for (map, maps::Relabelled { files, digests: [grid, sight] }) in plan.iter().zip(&done) {
        for ((from, to), outcome) in map.old.iter().zip(&map.new).zip(files) {
            println!("{}\t{from} -> {to}\t{outcome:?}", map.project);
            match outcome {
                maps::Relabel::Relabelled => relabelled += 1,
                maps::Relabel::Same => same += 1,
                maps::Relabel::Done => {}
            }
        }
        println!("{}\tread back\tdigests {grid:016x} {sight:016x}", map.project);
    }
    println!(
        "relabel: {relabelled} file(s) relabelled, {same} under the same name, {} map(s)' grid and sight tree read back by \
         their keys; no tactics (built by the build that takes the grids)",
        projects.len()
    );
    Ok(())
}

fn word(source: Source) -> &'static str {
    match source {
        Source::Shared => "shared",
        Source::Read => "read",
        Source::Built => "built",
    }
}

/// The previous build's folder to take unmoved files from: [`REUSE_ENV`], unset or empty: none.
const REUSE_ENV: &str = "SRP_BUILD_MAPS_REUSE";

/// [`REUSE_ENV`]'s folder, which must be one when named.
fn reuse_dir() -> Result<Option<PathBuf>, String> {
    match std::env::var_os(REUSE_ENV) {
        None => Ok(None),
        Some(dir) if dir.is_empty() => Ok(None),
        Some(dir) => {
            let dir = PathBuf::from(dir);
            if dir.is_dir() { Ok(Some(dir)) } else { Err(format!("{REUSE_ENV}={}: not a folder", dir.display())) }
        }
    }
}

fn run(dir: &Path, built: &Path, named: &[String]) -> Result<(), String> {
    if maps::FolderAt::of(built)? == maps::FolderAt::NotEmpty {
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
    // [maps in parallel] Several maps at a time share one budget of job threads; one at a time runs as before, with none.
    let jobs = count(JOBS_ENV, 1)?.min(projects.len());
    if jobs > 1 {
        let threads = count(THREADS_ENV, std::thread::available_parallelism().map_or(4, |n| n.get()))?;
        if !mapdata::grid::budget::set(threads) {
            return Err("the job threads' budget was set already".to_string());
        }
        eprintln!("srp-build-maps: {jobs} maps at a time ({JOBS_ENV}), their jobs on {threads} threads in all ({THREADS_ENV})");
    } else if std::env::var_os(THREADS_ENV).is_some() {
        eprintln!("srp-build-maps: {THREADS_ENV} does nothing with one map at a time ({JOBS_ENV} unset or 1)");
    }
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
    // The previous build's files whose names this build asks for (`SRP_BUILD_MAPS_REUSE`): read and checked by the pre-build
    // like any file.
    let reuse = reuse_dir()?;
    let keys = {
        let names = store();
        let mut keys = std::collections::HashMap::new();
        for project in &projects {
            keys.insert(project.clone(), names.built_file_names(project).map_err(|why| format!("{project}: {why}"))?);
        }
        keys
    };
    let reused = match reuse.as_deref() {
        None => maps::Reused::default(),
        Some(from) => {
            std::fs::create_dir_all(built).map_err(|e| format!("{}: {e}", built.display()))?;
            let wanted: Vec<String> = projects.iter().flat_map(|p| keys[p].clone()).collect();
            let reused = maps::reuse_built(from, built, &wanted)?;
            println!(
                "reuse: {} of {} grid file(s) taken from {} ({REUSE_ENV}: their keys did not move), {} to build: {}; sight trees and tactics built every time",
                reused.taken.len(),
                reused.taken.len() + reused.missing.len(),
                from.display(),
                reused.missing.len(),
                if reused.missing.is_empty() { "none".to_owned() } else { reused.missing.join(" ") }
            );
            reused
        }
    };
    let (done, report) = maps_cache::prebuild_through_cache(store, &projects, limit, cache.as_ref(), &built_dir, grids, jobs)?;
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
    // Research's maps: every unit has stands both sides reach (`bots::unit_spots`, as the match's load makes them), or the
    // build fails naming the unit: a map the bots cannot capture on is no map for them.
    let checks = store();
    for project in &projects {
        for map in survarium::v026g::maps::all().iter().filter(|map| map.project == project.as_str()) {
            let Some(units) = map.research else {
                continue;
            };
            let line = match_server::v026g::bots::unit_spots::check_built(&checks, project, units)
                .map_err(|why| format!("{project} (map {}): its Research units: {why}", map.id))?;
            println!("{project}\tunit spots (map {}): {line}", map.id);
        }
    }
    // Artifact Hunt's maps: the artefact can be taken at every place by both sides and brought home from there.
    for project in &projects {
        for map in survarium::v026g::maps::all().iter().filter(|map| map.project == project.as_str()) {
            let Some(params) = map.artefact_hunt else {
                continue;
            };
            let report = match_server::v026g::bots::hunt_spots::check_built(&checks, project, params)
                .map_err(|why| format!("{project} (map {}): its Artifact Hunt: {why}", map.id))?;
            for line in report {
                println!("{project}\thunt spots (map {}): {line}", map.id);
            }
        }
    }
    drop(checks);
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
    if let Some(from) = reuse.as_deref() {
        let count = maps::ReuseCount::of(&done, &keys, &reused);
        println!(
            "reuse: {} grid file(s) taken and read back, {} built (grids missing from {}, every sight tree and tactics), {} refused and built again",
            count.read,
            count.built,
            from.display(),
            count.refused.len()
        );
        for name in &count.refused {
            println!("reuse: WARNING: {name} from {} did not read back (damaged: its bytes do not give its stored digest): built again", from.display());
        }
    }
    Ok(())
}

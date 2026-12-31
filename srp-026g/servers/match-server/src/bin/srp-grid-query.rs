//! A read-only query of a map's walk grid, the grid the server's bots path on (a reader; the server never runs it): the way
//! between two points for a body's reach, and the links and floors at a point, with what the grid stores of each.
//!
//! ```text
//! SRP_GAME_DATA=<server game data db> srp-grid-query <map.mapdata> (--built <dir> | --cache <dir>) [<command>]
//!
//!   path <from> <to> [carrier | walk | all]
//!   carrier <battery> <home> [<side>]
//!   approach <spot> <side>
//!   links <point> [<radius m>]
//!   floors <point> [<radius m>]
//!   spots
//!
//! SRP_GAME_DATA=<server game data db> srp-grid-query <map.mapdata> --built <dir> \
//!     seed-cache <bench grid cache dir> <the folder's SRC_GRID> <the folder's SRC_SIGHT> [--full-build] [--cross-source]
//! ```
//!
//! A point is `x,y,z` (the map's frame, at the feet), `#<floor id>` (the floor ids the bots' nav lines print) or a spot of the
//! map file by its name (`spots`): `spawn:<i>`, `spawner:<i>` (the battery a battery spawner puts out), `container:<id>`
//! (where a carrier stands to hand a battery in: `Container::use_point`). With no command on the line, the commands are read
//! from stdin, one a line (a line whose first word starts with `#`: a comment), so one grid read answers many queries.
//!
//! - `path`: each end is the nearest floor to its point (`WalkGrid::locate`: from 1 m above it to 2.5 m below), within the
//!   server's radii: the start within 1.5 m across, the goal within `LOCATE_M` 3 m (`Tactics::carrier_key`, the stand and the
//!   home; the way searches of `tactics/route_search.rs` locate their ends so), then the way by the reach:
//!   - `carrier` (the default): `WalkGrid::path_where_reaching` with the carrier's reach, no sprint and no jump above the
//!     standing jump (`Tactics::carrier_reach`: `RouteFilter::open().without_sprint(Some(STANDING_JUMP_M))`);
//!   - `all`: the same search with the grid's own reach (`Reach::FULL`);
//!   - `walk`: a body that only holds FORWARD, standing: the cell's Walk links a walk climbs (`WalkGait::Any`) and no walk
//!     tick is marked not to walk (`WalkGrid::walk_marked`), its Drop
//!     links (walked off), and every off-mesh link whose press is the standing walk-off (`Takeoff::WalkOff`: a walked bridge
//!     is a `GapJump` link, `controlled::walked_bridge`); no jump, no sprint, no crouch, and no press that lets go of the walk
//!     key (`Takeoff::Release`) (a search of this tool's own, by length).
//!
//!   Prints the floors and the links on the way (a run of plain walks as one line), or `no way` with the floor reached
//!   nearest the goal. No zone, spawn area, dead link or region is kept out: this is the grid's answer, not a bot's route.
//! - `carrier`: the server's own answer for a carrier of map side `side` (both sides when none is given) taking the battery
//!   lying at `<battery>` home to `<home>` (a container's spot): the stand it takes the battery from (`Tactics::stand_to_take`)
//!   and its way over the floors open all match (`Tactics::carrier_static_way`: the carrier's reach, off the other sides'
//!   spawn areas and the zones that never switch off), on the map's tactics as a match has them (`TacticsBase::build` with
//!   `Maps::marking`, the map's anomaly cores attached to its zones as `Bots::tactics_ready` attaches them; it needs the map's
//!   sight tree in the folder). With no way, the grid's carrier way without that rule and the runs of its floors the rule
//!   shuts, with why.
//! - `approach`: the server's own camper-job way in to a place `<spot>` a body of map side `side` holds (`traps::approach_way`):
//!   from the spawn of that side nearest the place (`traps/camper_job.rs`, the job's `nearest_home`), the regions' verdict, then
//!   `Tactics::route_all_match_ask` (the zones that switch counted off, those on all match shut, its search capped at 24,000
//!   floors; the cap's own debug line is shown). With "no route", the grid's plain way between the same floors and the floors
//!   its search expanded, beside the cap. Needs the tactics, as `carrier`.
//! - `links`: every floor within the radius across (default 1 m) and 2.5 m up or down of the point, each with its links out
//!   and in: the kind, the other floor, the rise, and what the grid stores of the link (a Walk's gait, crouched, marked and
//!   riser press; an off-mesh link's press, share, walking press, aim and grid way).
//! - `floors`: the floors there (default radius 1.5 m) with their heights, headroom and flags (lip, pocket, reached ...).
//! - `spots`: the map file's respawn points, battery spawners and battery containers, each with its name, its place and its
//!   floor, located as the server locates it (a spawn and a battery's stand within 1.5 m, a container, a goal, within 3 m).
//!
//! - `seed-cache <dir>` (with `--built`): puts the map's built grid and sight tree in a bench grid cache
//!   (`SRP_BENCH_GRID_CACHE`), so a bench of this binary's builder reads them and builds neither. The bench files a grid by
//!   its own key ([`bench_key`]), not the server's, and a grid file holds its key, so the grid is written under the bench's
//!   name with the bench's key in its header and every other byte as it was (`mapdata::built::relabel`); the sight tree's key
//!   is the same in both, so it is copied. Both builds are the one `World::map_grid_memo` of the same area, cell, body and
//!   links, so the built grid is the grid the bench would build: with this binary's tuning and game data, which must be the
//!   bench's (`SRP_BOT_TUNING`, `SRP_GAME_DATA`). The built files are read first as the server reads them (key and digest), and
//!   the cache's files are read back as the bench reads them; a file already in the cache is left when it holds the same
//!   bytes and is an error otherwise. Nothing is built and nothing in the cache is replaced.
//!
//!   A cache file's name carries its builder's source so that the files of another builder are never read
//!   (`bots::tests::grid_cache`), and a built file does not say which code built it. So the caller states the folder's
//!   builder: `<the folder's SRC_GRID>` and `<the folder's SRC_SIGHT>`, the 32 hex digits of the tree that built it (its
//!   `crates/mapdata/built-keys.tsv`, or `mapdata-srchash <its tree>/srp-026g`). They must be this binary's, or nothing is
//!   seeded (as `srp-build-maps --relabel` refuses): seeded across a builder change, a bench of the new builder would read
//!   the old builder's grids as its own and an A/B of the change would show no effect. `--cross-source` allows it, **for an
//!   A/B's base arm only**: the earlier build's grids put under this binary's source on purpose, so that the bench of this
//!   binary plays on them; both sources are logged, and the cache must not be one that other benches of this builder read.
//!
//!   A grid goes under the name of a memo build (`bench-grid-memo-`, which only a bench in its memo's `use` or `verify`
//!   mode reads) unless the caller states with `--full-build` that the folder's grids are a full build's (every job run:
//!   the memo off or `write-only`) or proven byte-equal to one: a grid that read a memo never lands under a full build's
//!   name before its byte proof (`grid_cache::world`), and `release/build-bot-maps` reads a memo by default.
//!
//! Where the grid comes from (it is read, never built: a build takes up to hours):
//! - `--built <dir>`: the server's built folder (`SRP_MAPDATA_BUILT`, `release/build-bot-maps`), the file
//!   `grid-<key>.bin` of the key the server's map store computes for the map (`World::map_grid_key`);
//! - `--cache <dir>`: the bench's grid cache (`SRP_BENCH_GRID_CACHE`), the file `bench-grid-<source>-<key>.bin`, else the
//!   memo build's `bench-grid-memo-<source>-<key>.bin`, by the bench's key (`bots::tests::grid_cache::world`). A memo build's
//!   grid is one whose byte proof against a full build may not have passed (`grid_cache::world`): reading one, the tool says so
//!   in a WARNING.
//!
//! Either is the grid of this binary's builder source (`mapdata::source::SRC_GRID`) and of the server's tuning
//! (`SRP_BOT_TUNING`, unset: the defaults), whose body holds the game data's fastest bot (`SRP_GAME_DATA`, read first as
//! `srp` reads it; unset, the test archive's, with a WARNING: no live grid has that key). The file is checked by its key
//! and digest as the server checks it (`WalkGrid::read`); the tables the server adds to a read grid are added the same way
//! (`mapdata::GridExtras`, as `bots::maps` does). The log goes to stderr, the answers to stdout.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mapdata::digest::Digest;
use mapdata::grid::WalkGait;
use mapdata::grid::gap::Takeoff;
use std::sync::Arc;

use mapdata::{LinkKind, MapData, NodeId, OffLink, RayTree, Reach, Search, Vec3, WalkGrid, World};
use match_server::v026g::bots::anomalies::Anomalies;
use match_server::v026g::bots::maps::Maps;
use match_server::v026g::bots::route_filter::RouteFilter;
use match_server::v026g::bots::path;
use match_server::v026g::bots::tactics::{Tactics, TacticsBase};
use match_server::v026g::bots::traps::{self, NoWayIn};
use match_server::v026g::bots::tuning::{LoadedTuning, Tuning};
use survarium::v026g::game_data::{self, GAME_DATA_ENV};
use survarium::v026g::maps::{Sides, sides_of_project};

/// How far across a path's start may lie from its point, m: a stand's or a body's (`Tactics::carrier_key`,
/// `Tactics::route_endpoints`, `Tactics::gate_walk`).
const FROM_M: f32 = 1.5;

/// How far across a path's goal may lie from its point, m: the server's `LOCATE_M` (`tactics.rs`), the carrier's home's
/// (`Tactics::carrier_key`) and every way search's goal (`Tactics::route_endpoints`, `Tactics::gate_walk`).
const TO_M: f32 = 3.0;

/// How far up or down of a point `links` and `floors` look, m (`WalkGrid::locate` looks 2.5 m down).
const HEIGHT_M: f32 = 2.5;

/// The floors the `walk` search takes at most: more than the largest map's grid has.
const WALK_BUDGET: usize = 8_000_000;

/// The server's log lines the answers need, to stderr: warnings and errors, and the tactics' debug lines (`route_all_match`'s cap).
struct StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        let target = metadata.target();
        metadata.level() <= log::Level::Warn || target.ends_with("bots::tactics") || target.contains("bots::tactics::")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("srp-grid-query: server log {} {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

static LOG: StderrLog = StderrLog;

fn main() -> ExitCode {
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Debug);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(setup) = Setup::parse(&args) else {
        eprintln!(
            "usage: srp-grid-query <map.mapdata> (--built <dir> | --cache <dir>) [path <from> <to> [carrier|walk|all] | links <point> \
             [radius] | floors <point> [radius] | spots]"
        );
        eprintln!("       a point is x,y,z, #<floor id>, spawn:<i>, spawner:<i> or container:<id>; with no command, one a line from stdin");
        eprintln!(
            "       srp-grid-query <map.mapdata> --built <dir> seed-cache <bench grid cache dir> <the folder's SRC_GRID> <the folder's \
             SRC_SIGHT> [--full-build] [--cross-source]"
        );
        return ExitCode::from(2);
    };
    if let [word, seed @ ..] = setup.command.as_slice()
        && word == "seed-cache"
    {
        return match Seed::parse(seed).and_then(|seed| seed_cache(&setup, &seed)) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("srp-grid-query: {why}");
                ExitCode::FAILURE
            }
        };
    }
    let grid = match load(&setup) {
        Ok(loaded) => loaded,
        Err(why) => {
            eprintln!("srp-grid-query: {why}");
            return ExitCode::FAILURE;
        }
    };
    let mut out = std::io::stdout().lock();
    if !setup.command.is_empty() {
        let answer = answer(&grid, &setup.command);
        return match answer {
            Ok(text) => {
                let _ = out.write_all(text.as_bytes());
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("srp-grid-query: {why}");
                ExitCode::from(2)
            }
        };
    }
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        if words.first().is_none_or(|word| word.starts_with('#')) {
            continue;
        }
        let text = answer(&grid, &words).unwrap_or_else(|why| format!("> {}\nerror: {why}\n", words.join(" ")));
        if out.write_all(text.as_bytes()).and_then(|()| out.write_all(b"\n")).is_err() {
            break;
        }
    }
    ExitCode::SUCCESS
}

/// Where the grid is read from.
#[derive(Clone, Debug, PartialEq)]
enum Folder {
    /// The server's built folder (`--built`).
    Built(PathBuf),
    /// The bench's grid cache (`--cache`).
    Cache(PathBuf),
}

/// The command line: the map, its grid's folder and the command (empty: commands from stdin).
#[derive(Clone, Debug, PartialEq)]
struct Setup {
    map: PathBuf,
    folder: Folder,
    command: Vec<String>,
}

impl Setup {
    fn parse(args: &[String]) -> Option<Self> {
        let [map, flag, dir, command @ ..] = args else { return None };
        let folder = match flag.as_str() {
            "--built" => Folder::Built(dir.into()),
            "--cache" => Folder::Cache(dir.into()),
            _ => return None,
        };
        Some(Self { map: map.into(), folder, command: command.to_vec() })
    }
}

/// Reads the server's game data as `srp` does at start, before anything reads a table (as `srp-build-maps` does): the grid's
/// key holds the fastest bot's walk cap, which the game data's bot profiles set. Returns the line the log names it by.
fn read_game_data() -> Result<String, String> {
    if std::env::var_os(GAME_DATA_ENV).is_none_or(|value| value.is_empty()) {
        eprintln!(
            "srp-grid-query: WARNING: {GAME_DATA_ENV} is unset: the bots' tables are the test archive's, so the grid key is one \
             no live server computes"
        );
        return Ok(format!("game data: the test archive ({GAME_DATA_ENV} unset)"));
    }
    let data = game_data::init().map_err(|why| why.to_string())?;
    Ok(format!("game data: {} (made of {})", data.origin, data.made_of()))
}

/// A map's grid, the spots of its file a point may name, and the server's tactics of the map for `carrier`.
struct Loaded {
    grid: Arc<WalkGrid>,
    /// In the file's order ([`spots`]).
    spots: Vec<Spot>,
    /// The match's tactics as the server builds them on the map ([`TacticsBase::build`] with [`Maps::marking`], as
    /// `bots::maps::build`); `Err`: why there are none (no sight tree of the map in the folder).
    tactics: Result<Tactics, String>,
}

/// A spot of the map file: its name, its place, how far across the server finds its floor, and what the file says of it.
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    name: String,
    at: Vec3,
    within: f32,
    about: String,
}

/// The map file's respawn points (`spawn:<i>`) and its battery spawners' batteries (`spawner:<i>`), each found within [`FROM_M`]
/// (`Tactics::carrier_key`, the carrier's stand), and where a carrier stands to hand a battery in at each container (`container:<id>`,
/// [`mapdata::Container::use_point`]), found within [`TO_M`] (the carrier's home), in the file's order.
fn spots(map: &MapData) -> Vec<Spot> {
    let spot = |name: String, at: Vec3, within: f32, about: String| Spot { name, at, within, about };
    let spawns = map.spawns.iter().enumerate().map(|(i, s)| spot(format!("spawn:{i}"), s.position, FROM_M, format!("side {}", s.team)));
    let spawners =
        map.battery_spawners.iter().enumerate().map(|(i, s)| spot(format!("spawner:{i}"), s.item, FROM_M, format!("layer {}", s.layer)));
    let containers = map.containers.iter().map(|c| spot(format!("container:{}", c.id), c.use_point(), TO_M, format!("team {}", c.team)));
    spawns.chain(spawners).chain(containers).collect()
}

/// The map's grid read from the setup's folder, with the tables the server's map store adds.
fn load(setup: &Setup) -> Result<Loaded, String> {
    let data = read_game_data()?;
    let loaded = LoadedTuning::from_env()?;
    let tuning: &Tuning = loaded.tuning();
    let bytes = std::fs::read(&setup.map).map_err(|e| format!("{}: {e}", setup.map.display()))?;
    // The digest of the file's bytes, as the bench's grid cache takes it ([`bench_key`]).
    let mut map_file = Digest::new();
    map_file.bytes(&bytes);
    let map_file = map_file.finish();
    let map = MapData::from_bytes(&bytes).map_err(|e| format!("{}: {e}", setup.map.display()))?;
    drop(bytes);
    let body = tuning.grid.body();
    let walker = map.walker_triangles();
    let source = mapdata::source::short(mapdata::source::SRC_GRID);
    let (key, names) = match &setup.folder {
        Folder::Built(dir) => {
            // [grid-key-inputs] The server's key reads what the grid reads of the map file (`MapData::grid_inputs_digest`),
            // not the file's digest: only the bench's key below takes that.
            let key = mapdata::World::map_grid_key(&map, &walker, mapdata::CELL, body);
            (key, vec![dir.join(mapdata::built::grid_file_name(key))])
        }
        Folder::Cache(dir) => {
            let key = bench_key(&map, &walker, map_file, body);
            let names = ["bench-grid", "bench-grid-memo"].map(|named| dir.join(format!("{named}-{source}-{key:016x}.bin")));
            (key, names.to_vec())
        }
    };
    eprintln!(
        "srp-grid-query: {}; {data}; {}; grid source {source}, key {key:016x}",
        setup.map.display(),
        loaded.data_line()
    );
    let path = names.iter().find(|path| path.is_file()).ok_or_else(|| {
        format!(
            "no grid file of this map's key: {} (this binary's builder source and tuning; the folder holds another source's or \
             tuning's grids, or none of this map)",
            names.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(" or ")
        )
    })?;
    if path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("bench-grid-memo-")) {
        eprintln!(
            "srp-grid-query: WARNING: {} is a memo build's grid (`SRP_BENCH_GRID_MEMO`), whose byte proof against a full build may \
             not have passed (`bots::tests::grid_cache::world`); no full build's file of this key is there",
            path.display()
        );
    }
    let started = std::time::Instant::now();
    let grid = WalkGrid::read(path, key, body).map_err(|e| format!("{}: {e}", path.display()))?;
    // [A346] The tables the server's map store adds to a grid it read (`bots::maps::build`), by the same step.
    let grid = mapdata::GridExtras {
        wall_clearance: tuning.needs_wall_clearance(),
        open_sides: tuning.needs_open_sides(),
        pull_hold: None,
        pull_walk: true,
        walker_shapes: true,
    }
    .apply(grid, &walker, &map);
    eprintln!(
        "srp-grid-query: read {} in {:.1} s: {} floors, {} off-mesh links",
        path.display(),
        started.elapsed().as_secs_f32(),
        grid.len(),
        grid.off_links().len()
    );
    let spots = spots(&map);
    let grid = Arc::new(grid);
    let tactics = sight(&setup.folder, &map).map(|sight| {
        let started = std::time::Instant::now();
        let world = Arc::new(World::assemble(map, grid.clone(), Arc::new(sight)));
        // The sides of the map's mode; a project that tells none is read as a team map.
        let sides = sides_of_project(&world.map.project).unwrap_or(Sides::Teams);
        let mut tactics = Tactics::of(Arc::new(TacticsBase::build(world, Maps::marking())), sides);
        // As a match puts the map's anomaly cores on its zones (`Bots::tactics_ready`): till then every zone is on all match
        // (`Hazards::zones_of`), after it the zones a timer or an energy core drives switch (`Anomalies::control`, which reads the
        // map's cores alone: the seed only times them, so any seed gives a match's zones that never switch off).
        tactics.hazards.attach(Anomalies::new(&tactics.world.map, 0));
        eprintln!(
            "srp-grid-query: the map's tactics built in {:.1} s; exits by side {:?}",
            started.elapsed().as_secs_f32(),
            tactics.exits_by_side()
        );
        tactics
    });
    if let Err(why) = &tactics {
        eprintln!("srp-grid-query: no tactics, so no `carrier`: {why}");
    }
    Ok(Loaded { grid, spots, tactics })
}

/// The map's sight tree from the folder, by its key (`mapdata::sight_key`: the bullet mesh's): the server's built file
/// (`sight-<key>.bin`) or the bench cache's (`bench-sight-<source>-<key>.bin`, `bots::tests::grid_cache::world`).
fn sight(folder: &Folder, map: &MapData) -> Result<RayTree, String> {
    let key = map.bullet_mesh().key();
    let path = match folder {
        Folder::Built(dir) => dir.join(mapdata::built::sight_file_name(key)),
        Folder::Cache(dir) => dir.join(format!("bench-sight-{}-{key:016x}.bin", mapdata::source::short(mapdata::source::SRC_SIGHT))),
    };
    if !path.is_file() {
        return Err(format!("no sight tree file {}", path.display()));
    }
    RayTree::read(&path, key).map_err(|e| format!("{}: {e}", path.display()))
}

/// The key the bench's grid cache files a map's grid by (`bots::tests::grid_cache::world`): the server's grid key of the walker
/// triangles, the play area, the cell, the body and the seeds, then the spawns, and the map file's digest (every
/// body flies the rim jumps since S10c). A file of another key is not read ([`WalkGrid::read`] checks it), so a key that differs only
/// finds no file.
fn bench_key(map: &MapData, walker: &[mapdata::Triangle], map_file: u64, body: mapdata::Body) -> u64 {
    let mut digest = Digest::new();
    digest.u64(mapdata::grid_key(
        walker,
        map.play_area(mapdata::AREA_MARGIN),
        mapdata::CELL,
        body,
        &map.grid_seeds(),
    ));
    digest.len(map.spawns.len());
    for spawn in &map.spawns {
        [spawn.position.x, spawn.position.y, spawn.position.z].into_iter().for_each(|v| digest.f32(v));
    }
    digest.u64(map_file);
    digest.finish()
}

/// What [`put_in_cache`] did with a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seeded {
    /// Written (to a name of its own, then renamed in).
    Written,
    /// The cache had the file with these bytes.
    There,
}

/// `bytes` as the cache's file `to`: written through a file of this process's own (synced, then renamed in, and removed when
/// either fails), so a reader never sees half of it; a file already there is left when it holds these bytes and is an error
/// when it holds others (nothing in a cache is replaced). The look and the rename are under the bench's lock of the name
/// (`<name>.lock`, `grid_cache::Cache::read_or_build`): a bench building that file holds it until its file is in, so this
/// waits for it and then finds the bench's file.
fn put_in_cache(bytes: &[u8], to: &Path) -> Result<Seeded, String> {
    let named = |e: std::io::Error| format!("{}: {e}", to.display());
    let mut lock_path = to.as_os_str().to_owned();
    lock_path.push(".lock");
    let lock_path = PathBuf::from(lock_path);
    // Another user's lock file opens for reading only (the folder's sticky bit); the lock works on either.
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .or_else(|_| std::fs::File::open(&lock_path))
        .map_err(|e| format!("{}: {e}", lock_path.display()))?;
    if lock.try_lock().is_err() {
        eprintln!("srp-grid-query: {} is held (a bench building that file?): waiting for it", lock_path.display());
        lock.lock().map_err(|e| format!("{}: {e}", lock_path.display()))?;
    }
    if to.exists() {
        let there = std::fs::read(to).map_err(named)?;
        return if there == bytes {
            Ok(Seeded::There)
        } else {
            Err(format!("{} is in the cache with other bytes: left as it is, nothing written", to.display()))
        };
    }
    let own = to.with_extension(format!("seed-{}.tmp", std::process::id()));
    let written = std::fs::File::create(&own)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| std::fs::rename(&own, to));
    if let Err(why) = written {
        let _ = std::fs::remove_file(&own);
        return Err(named(why));
    }
    Ok(Seeded::Written)
}

/// `dir`, made when missing, as the bench makes its cache (`grid_cache::make_shared_dir`): writable by every user, with the
/// sticky bit, so the sessions' benches share it.
fn make_shared_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o1777))?;
    }
    Ok(())
}

/// `seed-cache`'s words after the command: the cache, what the caller states of the built folder, and what it allows.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seed {
    cache: PathBuf,
    /// The source digests of the tree that built the folder's grids and sight trees.
    src_grid: u128,
    src_sight: u128,
    /// `--full-build`: the folder's grids are a full build's, or proven byte-equal to one.
    full_build: bool,
    /// `--cross-source`: the folder may be another builder's (an A/B's base arm).
    cross_source: bool,
}

/// How a seeded grid is named, and whether it crosses builders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SeedAs {
    /// `bench-grid` (a full build's name) or `bench-grid-memo`.
    grid_named: &'static str,
    crosses: bool,
}

impl Seed {
    fn parse(words: &[String]) -> Result<Self, String> {
        let [cache, src_grid, src_sight, flags @ ..] = words else {
            return Err("seed-cache <bench grid cache dir> <the folder's SRC_GRID> <the folder's SRC_SIGHT> [--full-build] [--cross-source]".to_owned());
        };
        let source = |what: &str, hex: &String| {
            Some(hex).filter(|hex| hex.len() == 32).and_then(|hex| u128::from_str_radix(hex, 16).ok()).ok_or_else(|| format!("<the folder's {what}> `{hex}`: not 32 hex digits"))
        };
        let mut seed = Self { cache: cache.into(), src_grid: source("SRC_GRID", src_grid)?, src_sight: source("SRC_SIGHT", src_sight)?, full_build: false, cross_source: false };
        for flag in flags {
            match flag.as_str() {
                "--full-build" => seed.full_build = true,
                "--cross-source" => seed.cross_source = true,
                other => return Err(format!("seed-cache: {other}: not --full-build or --cross-source")),
            }
        }
        Ok(seed)
    }

    /// What this binary (of the sources `own_grid` and `own_sight`) does with the folder: refused when the folder is another
    /// builder's and `--cross-source` was not given; a grid under a full build's name only with `--full-build`.
    fn seed_as(&self, own_grid: u128, own_sight: u128) -> Result<SeedAs, String> {
        let crosses = (self.src_grid, self.src_sight) != (own_grid, own_sight);
        if crosses && !self.cross_source {
            return Err(format!(
                "the folder's sources (SRC_GRID {:032x}, SRC_SIGHT {:032x}) are not this binary's ({own_grid:032x}, {own_sight:032x}): another \
                 builder's files are not seeded as this one's (a bench would read them as its own). Nothing written. Only for an A/B's \
                 base arm: --cross-source",
                self.src_grid, self.src_sight
            ));
        }
        Ok(SeedAs { grid_named: if self.full_build { "bench-grid" } else { "bench-grid-memo" }, crosses })
    }
}

/// `seed-cache`: the map's built grid and sight tree (`--built`) put in the bench's grid cache `cache` under the bench's names,
/// the grid with the bench's key in its header; each read first as the server reads it and read back as the bench reads it.
/// The lines of what was done.
fn seed_cache(setup: &Setup, seed: &Seed) -> Result<String, String> {
    let Folder::Built(built) = &setup.folder else {
        return Err("seed-cache takes the server's built folder: --built <dir>".to_owned());
    };
    let cache = seed.cache.as_path();
    let seed_as = seed.seed_as(mapdata::source::SRC_GRID, mapdata::source::SRC_SIGHT)?;
    if seed_as.crosses {
        eprintln!(
            "srp-grid-query: WARNING: --cross-source: the folder's builder (SRC_GRID {:032x}, SRC_SIGHT {:032x}) is not this binary's \
             ({:032x}, {:032x}); its files go under this binary's sources: an A/B's base arm only, in a cache no other bench of this \
             builder reads",
            seed.src_grid,
            seed.src_sight,
            mapdata::source::SRC_GRID,
            mapdata::source::SRC_SIGHT
        );
    }
    let data = read_game_data()?;
    let loaded = LoadedTuning::from_env()?;
    let tuning: &Tuning = loaded.tuning();
    let bytes = std::fs::read(&setup.map).map_err(|e| format!("{}: {e}", setup.map.display()))?;
    let mut map_file = Digest::new();
    map_file.bytes(&bytes);
    let map_file = map_file.finish();
    let map = MapData::from_bytes(&bytes).map_err(|e| format!("{}: {e}", setup.map.display()))?;
    drop(bytes);
    let body = tuning.grid.body();
    let walker = map.walker_triangles();
    let server_key = World::map_grid_key(&map, &walker, mapdata::CELL, body);
    let bench = bench_key(&map, &walker, map_file, body);
    let sight_key = map.bullet_mesh().key();
    let (grid_source, sight_source) = (mapdata::source::short(mapdata::source::SRC_GRID), mapdata::source::short(mapdata::source::SRC_SIGHT));
    eprintln!(
        "srp-grid-query: {}; {data}; {}; grid source {grid_source}, the server's key {server_key:016x}, the bench's {bench:016x}",
        setup.map.display(),
        loaded.data_line()
    );
    let (from_grid, from_sight) = (built.join(mapdata::built::grid_file_name(server_key)), built.join(mapdata::built::sight_file_name(sight_key)));
    let to_grid = cache.join(format!("{}-{grid_source}-{bench:016x}.bin", seed_as.grid_named));
    let to_sight = cache.join(format!("bench-sight-{sight_source}-{sight_key:016x}.bin"));
    // As the server reads them: a file of another key or one whose bytes do not give its digest is not seeded.
    let floors = WalkGrid::read(&from_grid, server_key, body).map_err(|e| format!("{}: {e}", from_grid.display()))?.len();
    RayTree::read(&from_sight, sight_key).map_err(|e| format!("{}: {e}", from_sight.display()))?;
    make_shared_dir(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let mut grid = std::fs::read(&from_grid).map_err(|e| format!("{}: {e}", from_grid.display()))?;
    mapdata::built::relabel(&mut grid, mapdata::built::GRID_MAGIC, server_key, bench).map_err(|why| format!("{}: {why}", from_grid.display()))?;
    let grid_done = put_in_cache(&grid, &to_grid)?;
    drop(grid);
    let sight = std::fs::read(&from_sight).map_err(|e| format!("{}: {e}", from_sight.display()))?;
    let sight_done = put_in_cache(&sight, &to_sight)?;
    drop(sight);
    // As the bench reads them (`bots::tests::grid_cache::world`).
    let read_back = WalkGrid::read(&to_grid, bench, body).map_err(|e| format!("{}: {e}", to_grid.display()))?.len();
    RayTree::read(&to_sight, sight_key).map_err(|e| format!("{}: {e}", to_sight.display()))?;
    if read_back != floors {
        return Err(format!("{}: {read_back} floors read back, {floors} in the built grid", to_grid.display()));
    }
    Ok(format!(
        "{} -> {} ({grid_done:?}; {floors} floors; read back by the bench's key and its digest)\n{} -> {} ({sight_done:?}; read back by its key and its digest)\n",
        from_grid.display(),
        to_grid.display(),
        from_sight.display(),
        to_sight.display()
    ))
}

/// A query's point: a place in the map, or a floor by its id.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Point {
    At(Vec3),
    Floor(NodeId),
}

/// `x,y,z`, `#<floor id>` or the name of one of `spots`.
fn parse_point(word: &str, spots: &[Spot]) -> Result<Point, String> {
    if let Some(spot) = spots.iter().find(|spot| spot.name == word) {
        return Ok(Point::At(spot.at));
    }
    if let Some(id) = word.strip_prefix('#') {
        return id.parse().map(Point::Floor).map_err(|_| format!("{word}: not a floor id"));
    }
    let values: Vec<f32> = word
        .trim_matches(|c| c == '(' || c == ')')
        .split(',')
        .map(|v| v.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("{word}: not x,y,z, a floor id or a spot's name"))?;
    match values[..] {
        [x, y, z] if [x, y, z].iter().all(|v| v.is_finite()) => Ok(Point::At(Vec3::new(x, y, z))),
        _ => Err(format!("{word}: not x,y,z, a floor id or a spot's name")),
    }
}

/// A body's reach for `path`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Carrier,
    Walk,
    All,
}

impl Mode {
    fn parse(word: Option<&str>) -> Result<Self, String> {
        match word {
            None | Some("carrier") => Ok(Self::Carrier),
            Some("walk") => Ok(Self::Walk),
            Some("all") => Ok(Self::All),
            Some(other) => Err(format!("{other}: not carrier, walk or all")),
        }
    }

    /// The reach of the grid's search; `None` for `walk` (this tool's own search).
    fn reach(self) -> Option<Reach> {
        match self {
            // The carrier's reach, as `Tactics::carrier_reach` makes it.
            Self::Carrier => Some(RouteFilter::open().without_sprint(Some(mapdata::grid::STANDING_JUMP_M)).reach()),
            Self::All => Some(Reach::FULL),
            Self::Walk => None,
        }
    }
}

/// One command's answer, its first line the command.
fn answer(map: &Loaded, words: &[String]) -> Result<String, String> {
    let (grid, point) = (&*map.grid, |word: &str| parse_point(word, &map.spots));
    let mut text = format!("> {}\n", words.join(" "));
    let radius = |word: Option<&String>, default: f32| -> Result<f32, String> {
        word.map_or(Ok(default), |w| w.parse::<f32>().ok().filter(|r| r.is_finite() && *r > 0.0).ok_or(format!("{w}: not a radius")))
    };
    match words {
        [command, from, to, rest @ ..] if command == "path" && rest.len() <= 1 => {
            let mode = Mode::parse(rest.first().map(String::as_str))?;
            let from = end(grid, point(from)?, "from", FROM_M, &mut text)?;
            let to = end(grid, point(to)?, "to", TO_M, &mut text)?;
            path(grid, from, to, mode, &mut text);
        }
        [command, at, rest @ ..] if command == "links" && rest.len() <= 1 => {
            let at = place(grid, point(at)?)?;
            for floor in near(grid, at, radius(rest.first(), 1.0)?) {
                floor_line(grid, floor, &mut text);
                for (other, kind) in grid.links(floor) {
                    text += &format!("    out -> #{other} {} {}\n", xyz(grid.position(other)), link_text(grid, floor, other, kind));
                }
                for (other, kind) in grid.incoming(floor) {
                    text += &format!("    in  <- #{other} {} {}\n", xyz(grid.position(other)), link_text(grid, other, floor, kind));
                }
            }
        }
        [command, at, rest @ ..] if command == "floors" && rest.len() <= 1 => {
            let at = place(grid, point(at)?)?;
            for floor in near(grid, at, radius(rest.first(), 1.5)?) {
                floor_line(grid, floor, &mut text);
            }
        }
        [command, at, home, rest @ ..] if command == "carrier" && rest.len() <= 1 => {
            let tactics = map.tactics.as_ref().map_err(String::clone)?;
            let (at, home) = (place(grid, point(at)?)?, place(grid, point(home)?)?);
            let sides = match rest.first() {
                Some(side) => vec![side.parse::<i32>().map_err(|_| format!("{side}: not a side"))?],
                None => vec![0, 1],
            };
            for side in sides {
                carrier(tactics, at, home, side, &mut text);
            }
        }
        [command, spot, side] if command == "approach" => {
            let tactics = map.tactics.as_ref().map_err(String::clone)?;
            let spot = place(grid, point(spot)?)?;
            let side = side.parse::<i32>().map_err(|_| format!("{side}: not a side"))?;
            approach(tactics, spot, side, &mut text);
        }
        [command] if command == "spots" => {
            for Spot { name, at, within, about } in &map.spots {
                text += &match grid.locate(*at, *within) {
                    Some(floor) => format!("{name} {} ({about}): floor #{floor} {}\n", xyz(*at), xyz(grid.position(floor))),
                    None => format!("{name} {} ({about}): no floor within {within} m\n", xyz(*at)),
                };
            }
        }
        _ => {
            return Err(
                "not path <from> <to> [carrier|walk|all], carrier <battery> <home> [side], approach <spot> <side>, links <point> \
                 [radius], floors <point> [radius] or spots"
                    .into(),
            );
        }
    }
    Ok(text)
}

/// The server's answer for a carrier of map side `side` taking the battery lying at `at` home to `home` (`carrier`): the stand it
/// takes the battery from ([`Tactics::stand_to_take`]), then its way home over the floors open all match
/// ([`Tactics::carrier_static_way`]: off the other sides' spawn areas and the zones that never switch off, the carrier's reach),
/// said in `text`. With no way, the grid's carrier way without those floors' rule (`path ... carrier`) and each run of its floors
/// the rule shuts, with why: what keeps the carrier in.
fn carrier(tactics: &Tactics, at: Vec3, home: Vec3, side: i32, text: &mut String) {
    let grid = &tactics.world.grid;
    let Some(stand) = tactics.stand_to_take(at) else {
        *text += &format!("side {side}: no stand to take the battery at {} from\n", xyz(at));
        return;
    };
    match tactics.carrier_static_way(stand, home, Some(side), true) {
        None => *text += &format!("side {side}: stand {}: no floor at the stand or the home\n", xyz(stand)),
        Some(Some(way)) => {
            let length: f32 = way.windows(2).map(|w| (w[1] - w[0]).length()).sum();
            *text += &format!("side {side}: stand {}: a way home over the floors open all match, {} floors, {length:.1} m\n", xyz(stand), way.len());
        }
        Some(None) => {
            *text += &format!("side {side}: stand {}: no way home over the floors open all match\n", xyz(stand));
            let (Some(from), Some(to)) = (grid.locate(stand, FROM_M), grid.locate(home, TO_M)) else { return };
            let Way::Found(nodes, _) = searched(grid, from, to, Mode::Carrier.reach().expect("the carrier's reach")) else {
                *text += "  nor any carrier way on the grid\n";
                return;
            };
            *text += &format!("  the grid's carrier way without that rule: {} floors; the floors the rule shuts on it:\n", nodes.len());
            // The rule's reasons on a floor: another side's spawn area, and each zone on it that never switches off, by name.
            let why = |n: NodeId| {
                let spawn = (!tactics.spawn_ok(n, Some(side), false)).then(|| "another side's spawn area".to_owned());
                let zones = tactics
                    .hazards
                    .zones_at(n)
                    .filter(|zone| !zone.switches())
                    .map(|zone| format!("the zone {} ({}) that never switches off", zone.name, zone.damage_type));
                let reasons: Vec<String> = spawn.into_iter().chain(zones).collect();
                (!reasons.is_empty()).then(|| reasons.join(" and "))
            };
            let mut i = 0;
            while i < nodes.len() {
                let Some(reason) = why(nodes[i]) else {
                    i += 1;
                    continue;
                };
                let start = i;
                while i < nodes.len() && why(nodes[i]).as_ref() == Some(&reason) {
                    i += 1;
                }
                *text += &format!(
                    "  floors {}-{} of the way, #{} {} to #{} {}: {reason}\n",
                    start + 1,
                    i,
                    nodes[start],
                    xyz(grid.position(nodes[start])),
                    nodes[i - 1],
                    xyz(grid.position(nodes[i - 1]))
                );
            }
        }
    }
}

/// The server's camper-job way in to `spot`, a place a body of map side `side` holds (`approach`), said in `text`: from the spawn
/// of that side nearest the place across (the job's `nearest_home`, `traps/camper_job.rs`), [`traps::approach_way`]; with no route, the
/// grid's plain way between the same floors (the job's `path::goal_floor`s) and how many floors its search expanded.
fn approach(tactics: &Tactics, spot: Vec3, side: i32, text: &mut String) {
    let homes = tactics.world.map.spawns.iter().filter(|s| s.team == side).map(|s| s.position);
    let Some(home) = homes.min_by(|a, b| a.distance_xz(spot).total_cmp(&b.distance_xz(spot))) else {
        *text += &format!("side {side}: no spawn of that side\n");
        return;
    };
    *text += &format!("side {side}: from its spawn nearest the place, {}: ", xyz(home));
    let reason = match traps::approach_way(tactics, home, spot) {
        Ok(route) => {
            *text += &format!("a way in, {:.1} m, {} points\n", route.length(), route.points().len());
            return;
        }
        Err(NoWayIn::NoFloor) => "no floor at the spawn or the place",
        Err(NoWayIn::Never) => "no planned way even with every zone off (the regions)",
        Err(NoWayIn::BehindFixedZone) => "a way only across zones on all match (the regions)",
        Err(NoWayIn::NoRoute) => "no route: the regions give a way, the search with the zones that switch off found none",
        Err(other) => {
            *text += &format!("{other:?}\n");
            return;
        }
    };
    *text += &format!("{reason}\n");
    let grid = &tactics.world.grid;
    if let (Some(from), Some(to)) = (path::goal_floor(grid, home), path::goal_floor(grid, spot)) {
        *text += &match grid.start_search_reaching(from, to, usize::MAX, Reach::FULL) {
            Ok(mut search) => {
                let mut iters = usize::MAX;
                let found = search.step(grid, |_| true, |_| 1.0, &mut iters).expect("an unbounded step ends the search");
                match found {
                    Search::Found(path) => format!(
                        "  the grid's plain way #{from} -> #{to}: {} floors, the search expanded {} floors\n",
                        path.nodes.len(),
                        search.expanded()
                    ),
                    Search::NoWay | Search::TooFar => format!("  the grid's plain way #{from} -> #{to}: none either\n"),
                }
            }
            Err(_) => format!("  the grid's plain way #{from} -> #{to}: none (no link joins their pieces)\n"),
        };
    }
}

/// A point's place: a floor id's floor position.
fn place(grid: &WalkGrid, point: Point) -> Result<Vec3, String> {
    match point {
        Point::At(at) => Ok(at),
        Point::Floor(id) if (id as usize) < grid.len() => Ok(grid.position(id)),
        Point::Floor(id) => Err(format!("#{id}: the grid has {} floors", grid.len())),
    }
}

/// A path's end: the floor of an id, or the floor [`WalkGrid::locate`] finds within `within` across of a point (said in `text`).
fn end(grid: &WalkGrid, point: Point, name: &str, within: f32, text: &mut String) -> Result<NodeId, String> {
    match point {
        Point::Floor(id) => {
            place(grid, point)?;
            *text += &format!("{name} #{id} {}\n", xyz(grid.position(id)));
            Ok(id)
        }
        Point::At(at) => {
            let floor = grid.locate(at, within).ok_or(format!("{name} {}: no floor within {within} m", xyz(at)))?;
            let p = grid.position(floor);
            *text += &format!(
                "{name} {}: floor #{floor} {}, {:.2} m across, {:+.2} m up\n",
                xyz(at),
                xyz(p),
                p.distance_xz(at),
                p.y - at.y
            );
            Ok(floor)
        }
    }
}

/// Every floor within `radius` across and [`HEIGHT_M`] up or down of `at`, the nearest first.
fn near(grid: &WalkGrid, at: Vec3, radius: f32) -> Vec<NodeId> {
    let mut floors: Vec<(f32, NodeId)> = grid
        .floors_in([at.x - radius, at.z - radius, at.x + radius, at.z + radius])
        .map(|n| (grid.position(n), n))
        .filter(|(p, _)| p.distance_xz(at) <= radius && (p.y - at.y).abs() <= HEIGHT_M)
        .map(|(p, n)| ((p - at).length(), n))
        .collect();
    floors.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    floors.into_iter().map(|(_, n)| n).collect()
}

fn xyz(p: Vec3) -> String {
    format!("({:.2}, {:.2}, {:.2})", p.x, p.y, p.z)
}

/// A floor's line: id, place, headroom and flags.
fn floor_line(grid: &WalkGrid, floor: NodeId, text: &mut String) {
    let headroom = grid.headroom(floor);
    let headroom = if headroom == f32::MAX { "open sky".to_owned() } else { format!("headroom {headroom:.2} m") };
    let flags = [
        (!grid.can_stand(floor), "crouch only"),
        (grid.is_lip(floor), "lip"),
        (grid.near_lip(floor), "near lip"),
        (grid.near_fall(floor), "near fall"),
        (grid.in_pocket(floor), "pocket"),
        (grid.in_shut_pocket(floor), "shut pocket"),
        (!grid.reached(floor), "not reached from a spawn"),
        (!grid.returns(floor), "no walk back to the main area"),
    ];
    let flags: Vec<&str> = flags.iter().filter(|(on, _)| *on).map(|&(_, name)| name).collect();
    *text += &format!(
        "floor #{floor} {} {headroom}; links out {}, in {}{}{}\n",
        xyz(grid.position(floor)),
        grid.links(floor).count(),
        grid.incoming(floor).count(),
        if flags.is_empty() { "" } else { "; " },
        flags.join(", ")
    );
}

/// The link `from` -> `to` of `kind`: the kind, the rise, the length across and what the grid stores of it.
fn link_text(grid: &WalkGrid, from: NodeId, to: NodeId, kind: LinkKind) -> String {
    let (a, b) = (grid.position(from), grid.position(to));
    let mut text = format!("{kind:?} rise {:+.2} m over {:.2} m", b.y - a.y, b.distance_xz(a));
    match kind {
        LinkKind::Walk => {
            if let Some(gait) = grid.link_gait(from, to) {
                text += &format!(", gait {gait:?}");
            }
            if grid.walk_marked(from, to) {
                text += ", marked (no walk tick walks it)";
            }
            if let Some(riser) = grid.riser(from, to) {
                text += &format!(", riser {riser:?}");
            }
        }
        LinkKind::Drop => {
            if let Some(landings) = grid.drop_landings(from, to) {
                text += &format!(", landings {landings:?}");
            }
        }
        LinkKind::Jump | LinkKind::GapJump | LinkKind::GapDrop => {}
    }
    if let Some(off) = off_link_of(grid, from, to, kind) {
        text += &format!(", off-mesh press {:?} share {:?} aim {:?}", off.press, off.share, off.aim);
        if let Some((press, share)) = off.walk {
            text += &format!(" walking press {press:?} share {share:?}");
        }
        if let Some(way) = off.way {
            text += &format!(" flown along {way:?}");
        }
    }
    text
}

/// The way from `from` to `to` for `mode`, said in `text`.
fn path(grid: &WalkGrid, from: NodeId, to: NodeId, mode: Mode, text: &mut String) {
    let found = match mode.reach() {
        Some(reach) => searched(grid, from, to, reach),
        None => walked(grid, from, to),
    };
    match found {
        Way::Found(nodes, kinds) => {
            let length: f32 = nodes.windows(2).map(|w| (grid.position(w[1]) - grid.position(w[0])).length()).sum();
            *text += &format!("way ({mode:?}): {} floors, {length:.1} m\n", nodes.len());
            steps(grid, &nodes, &kinds, text);
        }
        Way::NoWay { searched, nearest } => {
            *text += &format!("no way ({mode:?}){}\n", searched.map_or(String::new(), |n| format!(": searched {n} floors")));
            if let Some((nodes, kinds)) = nearest {
                let last = *nodes.last().expect("a way has its start");
                *text += &format!(
                    "  nearest the goal reached: #{last} {}, {:.2} m across and {:+.2} m up to the goal; the way there:\n",
                    xyz(grid.position(last)),
                    grid.position(last).distance_xz(grid.position(to)),
                    grid.position(to).y - grid.position(last).y
                );
                steps(grid, &nodes, &kinds, text);
            }
        }
    }
}

/// A search's answer: the floors and the link into each (the start's a Walk), or no way with the floors searched and the way
/// to the floor reached nearest the goal (none where the two floors are in pieces no link joins: nothing was searched).
#[derive(Debug, PartialEq)]
enum Way {
    Found(Vec<NodeId>, Vec<LinkKind>),
    NoWay { searched: Option<usize>, nearest: Option<(Vec<NodeId>, Vec<LinkKind>)> },
}

/// [`WalkGrid::path_where_reaching`]'s search with every floor allowed, kept to tell the floor it reached nearest the goal.
fn searched(grid: &WalkGrid, from: NodeId, to: NodeId, reach: Reach) -> Way {
    let mut search = match grid.start_search_reaching(from, to, usize::MAX, reach) {
        Ok(search) => search,
        Err(Search::Found(path)) => return Way::Found(path.nodes, path.kinds),
        Err(Search::NoWay | Search::TooFar) => return Way::NoWay { searched: None, nearest: None },
    };
    let mut iters = usize::MAX;
    match search.step(grid, |_| true, |_| 1.0, &mut iters).expect("an unbounded step ends the search") {
        Search::Found(path) => Way::Found(path.nodes, path.kinds),
        Search::NoWay | Search::TooFar => {
            let partial = search.partial(grid);
            Way::NoWay { searched: Some(search.expanded()), nearest: Some((partial.nodes, partial.kinds)) }
        }
    }
}

/// The off-mesh link `a` -> `b` of `kind`, if the grid has one ([`WalkGrid::off_links`] are by take-off, then landing; one pair
/// of floors may have more than one, a plain Jump and a flown GapJump).
fn off_link_of(grid: &WalkGrid, a: NodeId, b: NodeId, kind: LinkKind) -> Option<OffLink> {
    let all = grid.off_links();
    all[all.partition_point(|l| l.from < a)..].iter().take_while(|l| l.from == a).find(|l| l.to == b && l.kind == kind).copied()
}

/// What a link asks of a body's keys, as the grid stores it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Keys {
    /// An off-mesh link, by its stored press.
    Pressed(Takeoff),
    /// A cell's Walk link, by its gait ([`WalkGrid::link_gait`]).
    Walk(Option<WalkGait>),
    /// A cell's Walk link no walk tick of the client walks ([`WalkGrid::walk_marked`]: kept as a floor's only way in or back).
    MarkedWalk,
    /// A cell's Drop link: walked off.
    Drop,
    /// A cell's Jump link: pressed.
    Jump,
}

/// Whether a body holding FORWARD alone, standing, takes a link that asks `keys`. An off-mesh link of any kind is walked when its
/// press is the standing walk-off ([`Takeoff::WalkOff`]: a walked bridge is a GapJump, `controlled::walked_bridge`); every other
/// press is a key the body does not press (a jump, a sprint, a crouch) or lets go of the walk key partway ([`Takeoff::Release`]).
/// A cell link: a Walk a walk climbs ([`WalkGait::Any`]) and is not marked (the exe holds a walking body on a marked one: Fort
/// day 4 #143636 -> #144255, `plan/nv4-queries.md`), and a Drop (walked off); a cell Jump is pressed.
fn forward_takes(keys: Keys) -> bool {
    match keys {
        Keys::Pressed(press) => matches!(press, Takeoff::WalkOff),
        Keys::Walk(gait) => gait == Some(WalkGait::Any),
        Keys::Drop => true,
        Keys::MarkedWalk | Keys::Jump => false,
    }
}

/// What the grid's link `a` -> `b` of `kind` asks of the keys ([`Keys`]); a GapJump or GapDrop with no off-mesh link of its kind
/// (none in a built grid) as a Jump.
fn keys_of(grid: &WalkGrid, a: NodeId, b: NodeId, kind: LinkKind) -> Keys {
    match (off_link_of(grid, a, b, kind), kind) {
        (Some(link), _) => Keys::Pressed(link.press),
        (None, LinkKind::Walk) if grid.walk_marked(a, b) => Keys::MarkedWalk,
        (None, LinkKind::Walk) => Keys::Walk(grid.link_gait(a, b)),
        (None, LinkKind::Drop) => Keys::Drop,
        (None, LinkKind::Jump | LinkKind::GapJump | LinkKind::GapDrop) => Keys::Jump,
    }
}

/// [`forward_takes`] of the grid's link `a` -> `b` of `kind`.
fn walks(grid: &WalkGrid, a: NodeId, b: NodeId, kind: LinkKind) -> bool {
    forward_takes(keys_of(grid, a, b, kind))
}

/// The `walk` search: A* over the links [`walks`] takes, by their length (heuristic: the straight distance), at most
/// [`WALK_BUDGET`] floors.
fn walked(grid: &WalkGrid, from: NodeId, to: NodeId) -> Way {
    let goal = grid.position(to);
    let rest = |n: NodeId| (grid.position(n) - goal).length();
    // Floor -> (cost, the floor before, the link in).
    let mut best: HashMap<NodeId, (f32, NodeId, LinkKind)> = HashMap::from([(from, (0.0, from, LinkKind::Walk))]);
    // Non-negative floats order as their bits.
    let mut open = BinaryHeap::from([Reverse((rest(from).to_bits(), from))]);
    let (mut expanded, mut nearest) = (0usize, (rest(from), from));
    let way = |best: &HashMap<NodeId, (f32, NodeId, LinkKind)>, end: NodeId| {
        let (mut nodes, mut kinds, mut at) = (vec![end], vec![], end);
        while at != from {
            let (_, before, kind) = best[&at];
            kinds.push(kind);
            nodes.push(before);
            at = before;
        }
        kinds.push(LinkKind::Walk);
        nodes.reverse();
        kinds.reverse();
        (nodes, kinds)
    };
    while let Some(Reverse((f, node))) = open.pop() {
        let cost = best[&node].0;
        if f32::from_bits(f) > cost + rest(node) + 1e-3 {
            continue;
        }
        if node == to {
            let (nodes, kinds) = way(&best, to);
            return Way::Found(nodes, kinds);
        }
        expanded += 1;
        if rest(node) < nearest.0 {
            nearest = (rest(node), node);
        }
        if expanded >= WALK_BUDGET {
            break;
        }
        let at = grid.position(node);
        for (next, kind) in grid.links(node) {
            if !walks(grid, node, next, kind) {
                continue;
            }
            let reached = cost + (grid.position(next) - at).length();
            if best.get(&next).is_none_or(|&(c, _, _)| reached < c) {
                best.insert(next, (reached, node, kind));
                open.push(Reverse(((reached + rest(next)).to_bits(), next)));
            }
        }
    }
    Way::NoWay { searched: Some(expanded), nearest: Some(way(&best, nearest.1)) }
}

/// A way's floors, a run of plain walks (a Walk of gait Any, no riser, unmarked) as one line, each other link on its own.
fn steps(grid: &WalkGrid, nodes: &[NodeId], kinds: &[LinkKind], text: &mut String) {
    let plain = |i: usize| {
        let (a, b) = (nodes[i - 1], nodes[i]);
        kinds[i] == LinkKind::Walk
            && grid.link_gait(a, b) == Some(WalkGait::Any)
            && grid.riser(a, b).is_none()
            && !grid.walk_marked(a, b)
            && off_link_of(grid, a, b, LinkKind::Walk).is_none()
    };
    *text += &format!("  #{} {}\n", nodes[0], xyz(grid.position(nodes[0])));
    let mut i = 1;
    while i < nodes.len() {
        if plain(i) {
            let start = i;
            let mut up = 0f32;
            while i < nodes.len() && plain(i) {
                up = up.max(grid.position(nodes[i]).y - grid.position(nodes[i - 1]).y);
                i += 1;
            }
            *text += &format!(
                "  walk x{} (steepest step {up:+.2} m) to #{} {}\n",
                i - start,
                nodes[i - 1],
                xyz(grid.position(nodes[i - 1]))
            );
        } else {
            let (a, b) = (nodes[i - 1], nodes[i]);
            *text += &format!("  -> #{b} {} {}\n", xyz(grid.position(b)), link_text(grid, a, b, kinds[i]));
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapdata::{Triangle, WalkerBehaviour};

    fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> [Triangle; 2] {
        let t = |v: [Vec3; 3]| Triangle { v, walker: WalkerBehaviour::BySlope };
        [
            t([Vec3::new(x0, y, z0), Vec3::new(x0, y, z1), Vec3::new(x1, y, z1)]),
            t([Vec3::new(x0, y, z0), Vec3::new(x1, y, z1), Vec3::new(x1, y, z0)]),
        ]
    }

    /// A floor 10 m by 4 m at 0 m and, beside it across x = 5, a shelf at 1.5 m: no walk gets up the 1.5 m, a walk off it drops.
    fn ledge() -> WalkGrid {
        let mut tris = quad(0.0, 5.0, 0.0, 4.0, 0.0).to_vec();
        tris.extend(quad(5.0, 10.0, 0.0, 4.0, 1.5));
        WalkGrid::build(&tris, [0.0, 0.0, 10.0, 4.0], 0.25, mapdata::Body::default())
    }

    fn floor(grid: &WalkGrid, x: f32, y: f32, z: f32) -> NodeId {
        grid.locate(Vec3::new(x, y, z), FROM_M).expect("a floor there")
    }

    #[test]
    fn points_are_places_floor_ids_or_spots() {
        let spots = [Spot { name: "spawner:6".into(), at: Vec3::new(-14.3, 6.0, -7.8), within: FROM_M, about: String::new() }];
        let point = |word: &str| parse_point(word, &spots);
        assert_eq!(point("1.5,-2,30.25"), Ok(Point::At(Vec3::new(1.5, -2.0, 30.25))));
        assert_eq!(point("(23.1,14.0,111.4)"), Ok(Point::At(Vec3::new(23.1, 14.0, 111.4))));
        assert_eq!(point("#491403"), Ok(Point::Floor(491_403)));
        assert_eq!(point("spawner:6"), Ok(Point::At(Vec3::new(-14.3, 6.0, -7.8))));
        assert!(point("1,2").is_err() && point("#x").is_err() && point("1,nan,2").is_err() && point("spawner:7").is_err());
    }

    #[test]
    fn the_command_line_names_the_map_the_folder_and_the_command() {
        let words = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(
            Setup::parse(&words("m.mapdata --cache /c path 1,2,3 #4 walk")),
            Some(Setup { map: "m.mapdata".into(), folder: Folder::Cache("/c".into()), command: words("path 1,2,3 #4 walk") })
        );
        assert_eq!(Setup::parse(&words("m.mapdata --built /b")).map(|s| (s.folder, s.command)), Some((Folder::Built("/b".into()), vec![])));
        assert_eq!(Setup::parse(&words("m.mapdata --other /b")), None);
        assert_eq!(Mode::parse(None), Ok(Mode::Carrier));
        assert!(Mode::parse(Some("fly")).is_err());
    }

    #[test]
    fn a_walk_crosses_the_floor_and_drops_off_the_shelf_but_never_climbs_it() {
        let grid = ledge();
        let (low_a, low_b) = (floor(&grid, 0.5, 0.0, 2.0), floor(&grid, 4.5, 0.0, 2.0));
        let (high, low_near) = (floor(&grid, 8.0, 1.5, 2.0), floor(&grid, 2.0, 0.0, 2.0));
        let Way::Found(nodes, kinds) = walked(&grid, low_a, low_b) else { panic!("a walk across the floor") };
        assert_eq!((nodes.first(), nodes.last(), nodes.len(), kinds.len()), (Some(&low_a), Some(&low_b), kinds.len(), nodes.len()));
        assert!(kinds.iter().all(|&k| k == LinkKind::Walk));
        // Off the shelf by a link that is walked off: a Drop, or a gap pass's bridge walked off the same edge.
        let Way::Found(nodes, kinds) = walked(&grid, high, low_near) else { panic!("a walk off the shelf") };
        let down = (1..nodes.len()).find(|&i| grid.position(nodes[i - 1]).y - grid.position(nodes[i]).y > 1.4).expect("a link down the shelf");
        let asks = keys_of(&grid, nodes[down - 1], nodes[down], kinds[down]);
        assert!(matches!(asks, Keys::Drop | Keys::Pressed(Takeoff::WalkOff)), "walked off: {asks:?}");
        let Way::NoWay { searched: Some(searched), nearest: Some((nodes, _)) } = walked(&grid, low_near, high) else {
            panic!("no walk up 1.5 m")
        };
        let last = grid.position(*nodes.last().expect("its start at least"));
        assert!(searched > 1 && last.y.abs() < 0.01 && last.x > 4.0, "stops on the floor at the shelf's foot: {last:?}");
    }

    #[test]
    fn a_found_way_is_said_with_its_floors_and_a_missing_one_with_the_floor_nearest_the_goal() {
        let grid = ledge();
        let (low, high) = (floor(&grid, 1.0, 0.0, 2.0), floor(&grid, 9.0, 1.5, 2.0));
        let mut text = String::new();
        path(&grid, high, low, Mode::All, &mut text);
        assert!(text.starts_with("way (All): ") && text.contains("Drop rise -1.50"), "{text}");
        let mut text = String::new();
        path(&grid, low, high, Mode::Walk, &mut text);
        assert!(text.starts_with("no way (Walk): searched ") && text.contains("nearest the goal reached: #"), "{text}");
    }

    #[test]
    fn the_commands_answer_on_the_floors_and_spots_they_name() {
        let spot = |name: &str, at: Vec3, within: f32| Spot { name: name.into(), at, within, about: "team 1".into() };
        let spots = vec![spot("container:1", Vec3::new(9.0, 1.5, 2.0), TO_M), spot("spawn:0", Vec3::new(50.0, 0.0, 2.0), FROM_M)];
        let map = Loaded { grid: Arc::new(ledge()), spots, tactics: Err("no sight tree file".into()) };
        let ask = |line: &str| answer(&map, &line.split(' ').map(str::to_owned).collect::<Vec<_>>());
        let links = ask("links 5.1,1.5,2 0.3").expect("an answer");
        assert!(links.contains("out -> #") && links.contains("Drop rise -1.50") && links.contains("in  <- #"), "{links}");
        let way = ask("path container:1 1,0,2 all").expect("an answer");
        assert!(way.contains("from (9.00, 1.50, 2.00): floor #") && way.contains("way (All): "), "{way}");
        let spots = ask("spots").expect("an answer");
        assert!(spots.contains("container:1 (9.00, 1.50, 2.00) (team 1): floor #") && spots.contains("spawn:0 (50.00, 0.00, 2.00) (team 1): no floor"), "{spots}");
        assert!(ask("floors #999999999").is_err() && ask("path spawn:0 1,0,2").is_err() && ask("fly 1,2,3").is_err());
        assert_eq!(ask("carrier 1,0,2 container:1"), Err("no sight tree file".into()), "no tactics, no carrier answer");
        // A goal is found within 3 m across (the server's `LOCATE_M`), a start within 1.5 m only.
        let goal = ask("path 1,0,2 12.4,1.5,2 all").expect("a goal 2.5 m off the shelf's edge");
        assert!(goal.contains("to (12.40, 1.50, 2.00): floor #") && goal.contains("way (All): "), "{goal}");
        assert!(ask("path 12.4,1.5,2 1,0,2 all").is_err(), "a start 2.5 m off the edge");
    }

    #[test]
    fn a_forward_walk_takes_walks_drops_and_walked_off_links_and_no_press() {
        use mapdata::PressLead;
        let lead = PressLead::from_metres(0.3);
        // Cell links: a Walk by its gait and never a marked one, a Drop, never a Jump.
        assert!(forward_takes(Keys::Walk(Some(WalkGait::Any))));
        assert!(!forward_takes(Keys::Walk(Some(WalkGait::SprintOrJump))));
        assert!(!forward_takes(Keys::Walk(Some(WalkGait::Crouch))));
        assert!(!forward_takes(Keys::Walk(None)));
        assert!(!forward_takes(Keys::MarkedWalk));
        assert!(forward_takes(Keys::Drop));
        assert!(!forward_takes(Keys::Jump));
        // Off-mesh links (of any kind) by their press: a walked bridge (a GapJump walked off) and a walked-off GapDrop are taken; a
        // pressed, sprinted, crouched or let-go one is not.
        assert!(forward_takes(Keys::Pressed(Takeoff::WalkOff)));
        for press in [
            Takeoff::Press(lead),
            Takeoff::Sprint(lead),
            Takeoff::SprintHeld(lead),
            Takeoff::Slow { lead, steps: 2 },
            Takeoff::Climb,
            Takeoff::WalkOffCrouched,
            Takeoff::Release { at: lead, crouched: false },
            Takeoff::Release { at: lead, crouched: true },
        ] {
            assert!(!forward_takes(Keys::Pressed(press)), "{press:?}");
        }
    }

    #[test]
    fn a_carrier_is_routed_over_no_jump_above_its_standing_jump() {
        // A shelf 1.02 m up: under the default body's jump (1.05 m), over the carrier's standing jump (0.998 m). The grid builds
        // a plain Jump up it, which the carrier's `max_rise` refuses; every body goes up by the rim jump's flown press (a
        // GapJump, which `max_rise` does not cap).
        let mut tris = quad(0.0, 5.0, 0.0, 4.0, 0.0).to_vec();
        tris.extend(quad(5.0, 10.0, 0.0, 4.0, 1.02));
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 10.0, 4.0], 0.25, mapdata::Body::default());
        let (low, high) = (floor(&grid, 1.0, 0.0, 2.0), floor(&grid, 9.0, 1.02, 2.0));
        let jumps_up = |n: NodeId| grid.links(n).any(|(to, kind)| kind == LinkKind::Jump && grid.position(to).y > 0.9);
        assert!((0..grid.len() as NodeId).any(|n| grid.position(n).y < 0.1 && jumps_up(n)), "a plain jump up is built");
        let all = searched(&grid, low, high, Mode::All.reach().expect("a reach"));
        assert!(matches!(all, Way::Found(..)), "a way up for all: {all:?}");
        let Way::Found(_, kinds) = searched(&grid, low, high, Mode::Carrier.reach().expect("a reach")) else { panic!("a way up for a carrier") };
        assert!(kinds.contains(&LinkKind::GapJump) && !kinds.contains(&LinkKind::Jump), "{kinds:?}");
        let Way::Found(_, kinds) = searched(&grid, high, low, Mode::Carrier.reach().expect("a reach")) else { panic!("a carrier drops") };
        // Down by a Drop, or by the gap pass's drop off the same edge.
        assert!(kinds.iter().any(|kind| matches!(kind, LinkKind::Drop | LinkKind::GapDrop)), "{kinds:?}");
    }

    #[test]
    fn a_walk_takes_no_pressed_gap_jump_and_the_grid_reach_does() {
        // Two floors with a 2.5 m gap between them, too wide to walk off: the gap pass makes GapJump links across that ask a
        // jump, a sprint or a few steps first (the default body).
        let mut tris = quad(0.0, 4.0, 0.0, 4.0, 0.0).to_vec();
        tris.extend(quad(6.5, 9.0, 0.0, 4.0, 0.0));
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 9.0, 4.0], 0.25, mapdata::Body::default());
        let off = grid.off_links();
        assert!(off.iter().all(|l| l.kind == LinkKind::GapJump && !matches!(l.press, Takeoff::WalkOff)), "{off:?}");
        let pressed = |is: fn(Takeoff) -> bool| off.iter().any(|l| is(l.press));
        assert!(pressed(|p| matches!(p, Takeoff::Press(_))) && pressed(|p| matches!(p, Takeoff::Sprint(_))), "{off:?}");
        for l in off {
            assert_eq!(off_link_of(&grid, l.from, l.to, LinkKind::GapJump), Some(*l));
            assert_eq!(off_link_of(&grid, l.from, l.to, LinkKind::GapDrop), None);
            assert!(!walks(&grid, l.from, l.to, l.kind), "a pressed jump is no walk: {l:?}");
        }
        let (a, b) = (floor(&grid, 1.0, 0.0, 2.0), floor(&grid, 8.0, 0.0, 2.0));
        let Way::Found(_, kinds) = searched(&grid, a, b, Reach::FULL) else { panic!("a way across the gap") };
        assert!(kinds.contains(&LinkKind::GapJump), "{kinds:?}");
        let Way::NoWay { nearest: Some((nodes, _)), .. } = walked(&grid, a, b) else { panic!("no walk across a pressed gap") };
        let last = grid.position(*nodes.last().expect("its start at least"));
        assert!(last.x > 3.0 && last.x < 4.0, "the walk ends at the gap's lip: {last:?}");
    }

    /// A flat floor 30 m long, side 0's spawn at its west end, side 1's at its east end ([`super::super`]'s spawn areas are 20 m
    /// round a side's spawns), and the server's tactics on it.
    fn spawned_tactics() -> Tactics {
        let tris = quad(0.0, 30.0, 0.0, 4.0, 0.0).to_vec();
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 30.0, 4.0], 0.25, mapdata::Body::default());
        let spawn = |x: f32, team: i32| mapdata::Spawn {
            position: Vec3::new(x, 0.0, 2.0),
            rotation: Vec3::ZERO,
            team,
            priority: 0,
            point_id: 0,
            layer: String::new(),
        };
        let map = MapData { spawns: vec![spawn(1.0, 0), spawn(29.0, 1)], ..MapData::default() };
        let sight = map.bullet_mesh().build_tree();
        let world = Arc::new(World::assemble(map, Arc::new(grid), Arc::new(sight)));
        Tactics::of(Arc::new(TacticsBase::build(world, Maps::marking())), Sides::Teams)
    }

    #[test]
    fn the_carrier_command_answers_as_the_server_and_names_the_floors_its_rule_shuts() {
        let tactics = spawned_tactics();
        // Side 0 from its own end to the east end crosses side 1's spawn area: no way, and the rule's floors are named.
        let mut text = String::new();
        carrier(&tactics, Vec3::new(2.0, 0.0, 2.0), Vec3::new(27.0, 0.0, 2.0), 0, &mut text);
        assert!(text.contains("side 0: stand (") && text.contains("no way home over the floors open all match"), "{text}");
        assert!(text.contains("the grid's carrier way without that rule") && text.contains(": another side's spawn area"), "{text}");
        // Side 1 inside its own spawn area has its way.
        let mut text = String::new();
        carrier(&tactics, Vec3::new(24.0, 0.0, 2.0), Vec3::new(27.0, 0.0, 2.0), 1, &mut text);
        assert!(text.contains("side 1: stand (") && text.contains("a way home over the floors open all match, "), "{text}");
        // A battery off the grid has no stand.
        let mut text = String::new();
        carrier(&tactics, Vec3::new(60.0, 0.0, 2.0), Vec3::new(27.0, 0.0, 2.0), 1, &mut text);
        assert!(text.starts_with("side 1: no stand to take the battery at "), "{text}");
    }

    #[test]
    fn the_approach_command_answers_as_the_camper_job_from_the_nearest_spawn_of_the_side() {
        let tactics = spawned_tactics();
        let mut text = String::new();
        approach(&tactics, Vec3::new(20.0, 0.0, 2.0), 1, &mut text);
        assert!(text.starts_with("side 1: from its spawn nearest the place, (29.00, 0.00, 2.00): a way in, "), "{text}");
        let mut text = String::new();
        approach(&tactics, Vec3::new(60.0, 0.0, 2.0), 0, &mut text);
        assert_eq!(text, "side 0: from its spawn nearest the place, (1.00, 0.00, 2.00): no floor at the spawn or the place\n");
        let mut text = String::new();
        approach(&tactics, Vec3::new(20.0, 0.0, 2.0), 7, &mut text);
        assert_eq!(text, "side 7: no spawn of that side\n");
    }

    /// `seed-cache`'s files: a grid relabelled for the bench's key keeps every byte but its key's; a file is written once,
    /// left when the cache has it with the same bytes, and never replaced when the cache has it with others.
    #[test]
    fn a_seeded_file_is_written_once_and_never_replaced() {
        let dir = std::env::temp_dir().join(format!("srp-grid-query-seed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let (server_key, bench) = (0x1111_2222_3333_4444u64, 0xAAAA_BBBB_CCCC_DDDDu64);
        let mut built = mapdata::built::GRID_MAGIC.to_vec();
        built.extend(mapdata::built::VERSION.to_le_bytes());
        built.extend(server_key.to_le_bytes());
        built.extend((0..200u8).map(|b| b.wrapping_mul(7)));
        let mut seeded = built.clone();
        mapdata::built::relabel(&mut seeded, mapdata::built::GRID_MAGIC, server_key, bench).expect("a built grid's header");
        let key_at = mapdata::built::KEY_AT;
        assert_eq!(seeded[key_at..key_at + 8], bench.to_le_bytes());
        assert_eq!((&seeded[..key_at], &seeded[key_at + 8..]), (&built[..key_at], &built[key_at + 8..]));
        assert!(mapdata::built::relabel(&mut seeded.clone(), mapdata::built::GRID_MAGIC, server_key, bench).is_err(), "not the server's key any more");

        let to = dir.join("bench-grid-0123456789abcdef-aaaabbbbccccdddd.bin");
        assert_eq!(put_in_cache(&seeded, &to), Ok(Seeded::Written));
        assert_eq!(std::fs::read(&to).expect("the file"), seeded);
        assert_eq!(put_in_cache(&seeded, &to), Ok(Seeded::There));
        let why = put_in_cache(&built, &to).expect_err("other bytes under the name");
        assert!(why.contains("other bytes"), "{why}");
        assert_eq!(std::fs::read(&to).expect("the file"), seeded, "left as it was");
        let names: Vec<String> = std::fs::read_dir(&dir).expect("the folder").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        let mut names = names;
        names.sort();
        assert_eq!(
            names,
            ["bench-grid-0123456789abcdef-aaaabbbbccccdddd.bin", "bench-grid-0123456789abcdef-aaaabbbbccccdddd.bin.lock"],
            "the file and its lock (as the bench leaves it); no temporary file"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `seed-cache` seeds only what the caller states is this binary's builder's, under a memo build's name unless it is
    /// stated a full build; another builder's folder only with `--cross-source`.
    #[test]
    fn a_seed_is_this_builders_and_a_memo_builds_unless_stated_otherwise() {
        let (grid, sight) = (0x7483_4a18_767c_ce88_7aec_b3f1_df88_a305u128, 0xc473_f60f_3c87_d49f_0000_0000_0000_0001u128);
        let words = |more: &[&str]| -> Vec<String> {
            ["cache", "74834a18767cce887aecb3f1df88a305", "c473f60f3c87d49f0000000000000001"].iter().chain(more).map(|w| (*w).to_owned()).collect()
        };
        let seed = Seed::parse(&words(&[])).expect("the folder's sources");
        assert_eq!(seed, Seed { cache: "cache".into(), src_grid: grid, src_sight: sight, full_build: false, cross_source: false });
        assert_eq!(seed.seed_as(grid, sight), Ok(SeedAs { grid_named: "bench-grid-memo", crosses: false }));
        let full = Seed::parse(&words(&["--full-build"])).expect("a full build");
        assert_eq!(full.seed_as(grid, sight), Ok(SeedAs { grid_named: "bench-grid", crosses: false }));
        // Another builder's folder (either source): refused, and allowed only when said.
        for (own_grid, own_sight) in [(grid + 1, sight), (grid, sight + 1)] {
            let why = full.seed_as(own_grid, own_sight).expect_err("another builder's");
            assert!(why.contains("Nothing written") && why.contains("--cross-source"), "{why}");
            let crossing = Seed::parse(&words(&["--cross-source", "--full-build"])).expect("a base arm");
            assert_eq!(crossing.seed_as(own_grid, own_sight), Ok(SeedAs { grid_named: "bench-grid", crosses: true }));
        }
        // The sources are required, whole, and nothing else is taken for a flag.
        assert!(Seed::parse(&["cache".to_owned()]).is_err());
        assert!(Seed::parse(&["cache".to_owned(), "74834a18767cce88".to_owned(), "c473f60f3c87d49f".to_owned()]).is_err(), "the short forms");
        assert!(Seed::parse(&words(&["--force"])).is_err());
    }
}

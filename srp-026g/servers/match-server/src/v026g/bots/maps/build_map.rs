//! One map made: its file read, its grid, sight tree and tactics read from their built files or built and written, and how each was
//! come by.

use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::Weak;
use std::time::Instant;

use mapdata::MapData;
use mapdata::RayTree;
use mapdata::WalkGrid;
use mapdata::World;

use super::super::tactics::TacticsBase;
use super::super::tuning::GridTuning;
use super::{AtLoad, Cache, GridMemo, GridRules, Maps, MemoRun, Unbuilt, lock, panic_message, stage};

/// Where a grid, tree or tactics came from: for the log, and for the pre-build's check ([`prebuild`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Another project of the same geometry has it.
    Shared,
    /// Read from its built file.
    Read,
    /// Built now (and written, if the directory takes it).
    Built,
}

/// How a map was made, for the log.
pub(super) struct Built {
    pub(super) seconds: f32,
    grid: Source,
    sight: Source,
    tactics: Source,
    /// The tactics' share of `seconds`, the map's walker walls among them (`TacticsBase`): built here once a map, not in a
    /// match tick.
    tactics_s: f32,
    /// The grid's key ([`grid_key`]), the name of its pre-built file.
    grid_key: u64,
    /// What its grid's build took from the job memo, when it built the grid with one.
    pub(super) memo: Option<MemoRun>,
}

/// How a map's grid, sight tree and tactics were made by the build that made it ([`Maps::made`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Made {
    pub grid: Source,
    pub sight: Source,
    pub tactics: Source,
}

impl Made {
    /// Whether nothing of it was built: every part read from its file or shared with another project of the geometry.
    pub(super) fn none_built(self) -> bool {
        [self.grid, self.sight, self.tactics].iter().all(|&source| source != Source::Built)
    }
}

impl Built {
    pub(super) fn made(&self) -> Made {
        Made { grid: self.grid, sight: self.sight, tactics: self.tactics }
    }

    pub(super) fn how(&self) -> String {
        let word = |source: Source| match source {
            Source::Shared => "shared",
            Source::Read => "read",
            Source::Built => "built",
        };
        format!(
            "grid {} (key {:016x}), sight tree {}, tactics {} in {:.2} s with the walker walls",
            word(self.grid),
            self.grid_key,
            word(self.sight),
            word(self.tactics),
            self.tactics_s
        )
    }
}

/// Why a map's build gave no map.
#[derive(Debug)]
pub(super) enum BuildFail {
    /// The map file or the build failed.
    Failed(String),
    /// The build panicked: a fault of ours, not of the file's.
    Panicked(String),
    /// A built file is not there (or refused) and the store builds nothing at load ([`AtLoad::Refuse`]).
    NotPrebuilt(Unbuilt),
}

impl From<String> for BuildFail {
    fn from(reason: String) -> Self {
        Self::Failed(reason)
    }
}

/// What `built` holds of the kind of `file_name` (`grid-`, `sight-`, `tactics-` and a key): the names say only the key,
/// not the map, so the count.
fn others_of_kind(built: &Path, file_name: &str) -> String {
    let kind = file_name.split_once('-').map_or(file_name, |(kind, _)| kind);
    match std::fs::read_dir(built) {
        Ok(entries) => {
            let n = entries.filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().starts_with(&format!("{kind}-"))).count();
            format!("{} holds {n} {kind} file(s), each of another key (the names carry the key only)", built.display())
        }
        Err(e) => format!("{}: {e}", built.display()),
    }
}

/// The structure of `key` from its file in `built` if that reads back, else, with `at_load` [`AtLoad::Build`], made by
/// `build` and written there for the next time; with [`AtLoad::Refuse`], the reason it is not there.
fn read_or_build<T>(
    built: Option<&Path>,
    at_load: AtLoad,
    file_name: String,
    read: impl FnOnce(&Path) -> Result<T, mapdata::Error>,
    build: impl FnOnce() -> T,
    write: impl FnOnce(&T, &Path) -> Result<(), mapdata::Error>,
) -> Result<(T, Source), Unbuilt> {
    let Some(built) = built else {
        if at_load == AtLoad::Refuse {
            return Err(Unbuilt::NoFolder { file: file_name });
        }
        log::warn!("Bot map file {file_name}: no built folder (SRP_MAPDATA_BUILT=off): built here now ({}=on), and at each load", AtLoad::ENV);
        stage::detail("building (no built files)");
        return Ok((build(), Source::Built));
    };
    let path = built.join(&file_name);
    if path.is_file() {
        stage::detail("reading the built file");
        match read(&path) {
            Ok(value) => return Ok((value, Source::Read)),
            Err(why) if at_load == AtLoad::Refuse => return Err(Unbuilt::Refused { path, why: why.to_string() }),
            Err(why) => log::warn!("Bot map file refused ({why}); built again"),
        }
    } else if at_load == AtLoad::Refuse {
        // The file's name is its key: a release without the file, or a key that changed since the pre-build.
        return Err(Unbuilt::Missing { others: others_of_kind(built, &file_name), path });
    } else {
        log::warn!("Bot map file {} is not there: built here now ({}=on)", path.display(), AtLoad::ENV);
    }
    stage::detail("building");
    let value = build();
    stage::detail("writing the built file");
    let written = std::fs::create_dir_all(built)
        .map_err(|e| mapdata::Error(format!("{}: {e}", built.display())))
        .and_then(|()| write(&value, &path));
    if let Err(why) = written {
        log::warn!("Bot map file not written ({why}); built at each load");
    }
    Ok((value, Source::Built))
}

/// A map file read: the map, and the digest of its bytes (the tactics' key has it).
pub(super) fn read_map(path: &Path) -> Result<(MapData, u64), String> {
    stage::set("reading the map file");
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    stage::set("parsing the map file");
    let mut map_file = mapdata::digest::Digest::new();
    map_file.bytes(&bytes);
    let map_file = map_file.finish();
    let map = MapData::from_bytes(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok((map, map_file))
}

/// The key of `map`'s walk grid as `grid_tuning` builds it (`walker`: the map's walker triangles): [`World::map_grid_key`], the
/// key of the build's own call ([`World::map_grid`]). The one definition the build ([`build`]) and the pre-built files' names
/// ([`Maps::built_file_names`]) share. Before, it held the walker triangles but not the game's shapes the rim jumps fly on, nor
/// the spawns: a grid built for other objects or spawns on the same walker triangles was read back (a pre-built file) or shared
/// (another project). [grid-key-inputs] `_map_file`, the digest of the whole file's bytes ([`read_map`]), is the tactics' key's
/// only: the grid's holds what the grid reads of the file (`MapData::grid_inputs_digest`).
pub(super) fn grid_key(map: &MapData, walker: &[mapdata::Triangle], _map_file: u64, grid_tuning: &GridTuning) -> u64 {
    World::map_grid_key(map, walker, mapdata::CELL, grid_tuning.body())
}

/// [A389] The players' positions file (`positions.tsv` of the routes corpus: `project x y z visits ...`), when set: every
/// spot of the map the build lost is logged with its rule ([`log_removed_floors`]). A log's only: no decision reads it.
pub(super) const PLAYER_SPOTS_ENV: &str = "SRP_BOT_PLAYER_SPOTS";

/// [A389] One line per map built: the floors each grid rule took and the gap links it made, and with [`PLAYER_SPOTS_ENV`] set
/// each player's spot the build lost (a floor `held_floors` took covers it, within 0.35 m across and 0.3 m in height, and no
/// kept floor does). `walk_face_stands` takes no floor and `gap_flights` none either (they make and price links). Logs only.
pub(super) fn log_removed_floors(name: &str, grid: &mapdata::WalkGrid) {
    let taken = grid.held_taken();
    let off = grid.off_links();
    let flown = off.iter().filter(|l| l.share.flown().is_some()).count();
    log::info!(
        "Bot map {name} grid rules: held_floors took {} floors; walk_face_stands took 0; gap links {} ({flown} flown by the client's jump, {} not)",
        taken.len(),
        off.len(),
        off.len() - flown
    );
    let Ok(path) = std::env::var(PLAYER_SPOTS_ENV) else { return };
    let Ok(text) = std::fs::read_to_string(&path) else {
        log::warn!("Bot map {name}: {PLAYER_SPOTS_ENV} {path} unreadable");
        return;
    };
    let project = name.replace('/', "_");
    let kept = |p: mapdata::Vec3| grid.locate_within(p, 0.35, 0.3).is_some_and(|n| (grid.position(n).y - p.y).abs() <= 0.3);
    let mut lost = 0usize;
    for row in text.lines().skip(1) {
        let f: Vec<&str> = row.split('\t').collect();
        if f.len() < 5 || f[0].replace('/', "_") != project {
            continue;
        }
        let (Ok(x), Ok(y), Ok(z)) = (f[1].parse::<f32>(), f[2].parse::<f32>(), f[3].parse::<f32>()) else { continue };
        let p = mapdata::Vec3::new(x, y, z);
        if let Some(q) = grid.held_taken_near(p, 0.35, 0.3)
            && !kept(p)
        {
            lost += 1;
            log::info!(
                "Bot map {name}: player spot {} ({} visits) lost: held_floors took the floor at {}",
                super::super::nav_log::at(p),
                f[4],
                super::super::nav_log::at(q)
            );
        }
    }
    log::info!("Bot map {name}: {lost} player spots lost to the grid rules");
}

/// Reads one map, takes or builds its grid and tree, and builds its
/// tactics for the default margin.
pub(super) fn build(
    path: &Path,
    built: Option<&Path>,
    at_load: AtLoad,
    cache: &Mutex<Cache>,
    rules: &GridRules,
    grid_memo: Option<&GridMemo>,
) -> Result<(TacticsBase, Built), BuildFail> {
    let &GridRules { tuning: ref grid_tuning, wall_clearance, open_sides } = rules;
    let started = Instant::now();
    let (mut map, map_file) = read_map(path)?;
    let built = catch_unwind(AssertUnwindSafe(|| {
        stage::set("the grid key");
        let (cell, body) = (mapdata::CELL, grid_tuning.body());
        let walker = map.walker_triangles();
        let grid_key = grid_key(&map, &walker, map_file, grid_tuning);
        stage::set("the grid");
        let mut memo_run = None;
        let shared = lock(cache).grids.get(&grid_key).and_then(Weak::upgrade);
        let (grid, grid_source) = match shared {
            Some(grid) => (grid, Source::Shared),
            None => {
                let (grid, source) = read_or_build(
                    built,
                    at_load,
                    mapdata::built::grid_file_name(grid_key),
                    |path| WalkGrid::read(path, grid_key, body),
                    // [A364 C2 rows 11/12] The rim jumps fly on the game's shapes (a format 6 map), built for the grid only: by the
                    // one entry the bench's worlds build their grids by too.
                    || {
                        let started = Instant::now();
                        let ties_before = mapdata::controller::sweep_ties();
                        let cull_before = mapdata::controller::sweep_cull();
                        let top_before = mapdata::controller::top_check_start();
                        let stands_before = mapdata::grid::give_back_stands();
                        // [incremental grids] With a pre-build's job memo, the build takes the jobs whose keys it has; the grid is
                        // the full build's ([`GridMemo`]).
                        let (grid, stats) = match grid_memo {
                            None => World::map_grid_with_stats(&map, &walker, cell, body),
                            Some(grid_memo) => {
                                let global = World::memo_global(&map, &walker, map_file, cell, body);
                                let mut memo = grid_memo.memo(global);
                                let (grid, stats) = World::map_grid_memo(&map, &walker, cell, body, &mut memo);
                                memo_run = Some(MemoRun::of(&memo, grid_memo.folder(global)));
                                (grid, stats)
                            }
                        };
                        // A grid its own file's read would refuse (the off-mesh links' rule): an error, naming the link; written, it
                        // would be built again at every start.
                        if let Some(problem) = grid.off_links_problem() {
                            log::error!("Bot map {} grid breaks the off-mesh links' rule: {problem}", path.display());
                        }
                        // [S3] The same for the line tops' rule.
                        if let Some(problem) = grid.line_tops_problem() {
                            log::error!("Bot map {} grid breaks the line tops' rule: {problem}", path.display());
                        }
                        // [L36] The sweeps' ties at their closest fraction during this build (the process's counters' growth: a
                        // build that runs beside another counts its ties too). A log's only.
                        let ties = mapdata::controller::sweep_ties();
                        log::info!(
                            "Bot map {} sweep ties: {} sweeps tied; one mesh {}, one object's parts {} (in the port's order {}), across objects {}, faces {}",
                            path.display(),
                            ties.sweeps - ties_before.sweeps,
                            ties.one_mesh - ties_before.one_mesh,
                            ties.same_object_parts - ties_before.same_object_parts,
                            ties.same_object_unordered - ties_before.same_object_unordered,
                            ties.across_objects - ties_before.across_objects,
                            ties.faces - ties_before.faces
                        );
                        // [L36] Where the sweeps' compound-child cull parted from the old world-box test during this build (the
                        // process's counters' growth, as the ties). A log's only.
                        let cull = mapdata::controller::sweep_cull();
                        log::info!(
                            "Bot map {} sweep child cull: {} children skipped that the world box offered, {} offered that it did not; {} sweeps' ends not rebuilt to their bits",
                            path.display(),
                            cull.skipped - cull_before.skipped,
                            cull.added - cull_before.added,
                            cull.end_rebuilt_differs - cull_before.end_rebuilt_differs
                        );
                        // [L36] Where the move test's top check, with the main start, answered otherwise than with each shape's
                        // own start during this build (the counters' growth). A log's only.
                        let top = mapdata::controller::top_check_start();
                        log::info!(
                            "Bot map {} top check start: {} fraction-0 contacts and {} wall rays answered otherwise than with the shape's own start",
                            path.display(),
                            top.fraction_zero - top_before.fraction_zero,
                            top.wall_ray - top_before.wall_ray
                        );
                        // A log's only: what each pass of the build did (a grid read from the cache has no such line). The wall
                        // give-back's stand tests are the process's counters' growth, as the ties.
                        let stands = mapdata::grid::give_back_stands();
                        log::info!(
                            "Bot map {} grid built: {} floors; wall give-back {} (stand tests {}, stood {} of them on the ring {}, jammed {}), rest floors {}, held floors (a jam at the centre is held) {:?}, drops walked {:?} re-aimed {} (one link a pair: {:?}), gaps {:?}",
                            path.display(),
                            grid.len(),
                            stats.wall_given_back,
                            stands.tests - stands_before.tests,
                            stands.stood - stands_before.stood,
                            stands.stood_on_ring - stands_before.stood_on_ring,
                            stands.jammed - stands_before.jammed,
                            stats.rest_floors,
                            stats.held,
                            stats.drops_walked,
                            stats.drops_reaimed,
                            stats.drops_reaim_pairs,
                            stats.gaps
                        );
                        // [D2] At debug, each Drop link a walk overshot past the harmless fall that no way within it took down,
                        // kept at the walk's deep landing (its count is in the drops walked above).
                        if log::log_enabled!(log::Level::Debug) {
                            for (from, to) in &stats.drops_past_harmless_cut {
                                log::debug!(
                                    "Bot map {} drop past the harmless fall, kept at its depth: ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2})",
                                    path.display(),
                                    from.x,
                                    from.y,
                                    from.z,
                                    to.x,
                                    to.y,
                                    to.z
                                );
                            }
                            // [deep walk-offs] And each deep landing kept beside a way within the harmless fall.
                            for (from, to) in &stats.drops_past_harmless_also {
                                log::debug!(
                                    "Bot map {} drop past the harmless fall, kept beside a way within it: ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2})",
                                    path.display(),
                                    from.x,
                                    from.y,
                                    from.z,
                                    to.x,
                                    to.y,
                                    to.z
                                );
                            }
                        }
                        // [give-back ids] A log's only: per link table the passes before the wall give-back made (the walk check's
                        // marked and crouched walks, the risers' presses, the lips, the drops' landing speeds), its entries, how many
                        // the give-back moved to new ids, and how many name no link after it (the final grid drops those).
                        let t = stats.give_back_tables;
                        let ids = |t: mapdata::grid::TableIds| format!("{}/{}/{}", t.entries, t.moved, t.not_links);
                        log::info!(
                            "Bot map {} link tables after the wall give-back (entries/moved/naming no link): marked {}, crouched {}, risers {}, lips {}, landing speeds {}",
                            path.display(),
                            ids(t.marked),
                            ids(t.crouched),
                            ids(t.risers),
                            ids(t.lips),
                            ids(t.drop_speeds)
                        );
                        // [tie-safe] A log's only: the settled plays by kind: played / of them met a tie turning on the order of
                        // its contacts and played again in another order / of those answered otherwise there (the answer that
                        // claims less was taken). The map builder has no logger: there the line goes to its standard error, as
                        // the memo's lines do.
                        let ties: Vec<String> = stats.ties.iter().map(|(site, plays, again, decided)| format!("{site} {plays}/{again}/{decided}")).collect();
                        let line = format!(
                            "Bot map {} ties settled (played/played again/decided): {}; walked links both orders walk on other lines (marked): {}",
                            path.display(),
                            if ties.is_empty() { "none".to_owned() } else { ties.join(", ") },
                            stats.controlled.checks_unsure_line
                        );
                        if log::log_enabled!(log::Level::Info) {
                            log::info!("{line}");
                        } else {
                            eprintln!("{line}");
                        }
                        // [item 2] Each held floor's drop a steep landing closes for a full pool: its take-off, the point the
                        // walk aimed at and its landing (what re-walks it from data), and its landings' speeds, all of them and
                        // on walkable ground alone. A log's only.
                        for closed in &stats.steep_closed {
                            let v = |l: mapdata::grid::held_floors::Landings| match l.also {
                                Some(also) => format!("{:.3} and {also:.3}", l.most),
                                None => format!("{:.3}", l.most),
                            };
                            let p = |p: mapdata::Vec3| format!("({:.3}, {:.3}, {:.3})", p.x, p.y, p.z);
                            log::info!(
                                "Bot map {} drop from {} closed by a steep landing: walked at {}, lands at {}; landings {} m/s, on walkable ground {} m/s",
                                path.display(),
                                p(closed.from),
                                p(closed.aim),
                                p(closed.to),
                                v(closed.landed.all),
                                v(closed.landed.walkable)
                            );
                        }
                        // [R83] The aimed presses' line (debug): made, tried, flights, and the grid's build time.
                        let rim = stats.rim;
                        log::info!(
                            "Bot map {} grid built in {:.1} s: aimed presses made {} of {} near misses tried, {} aimed flights of {} rim flights; \
                             jumps the carry rule took away flown: {} made of {}; held sprints made {} of {} tried, {} held flights; share-0 aimed presses {}, held sweeps over them {}, replaced {}",
                            path.display(),
                            started.elapsed().as_secs_f32(),
                            rim.aimed_made,
                            rim.aimed_tried,
                            rim.aimed_flights,
                            rim.flights,
                            stats.carry_flown.walked + stats.carry_flown.sprinted + stats.carry_flown.slowed + stats.carry_flown.climbed,
                            stats.carry_flown.tried,
                            rim.held_made,
                            rim.held_tried,
                            rim.held_flights,
                            rim.aimed_share0,
                            rim.held_over_share0,
                            rim.held_replaced
                        );
                        // [row 6] The walk check's counts (on the game's shapes): walks checked, failed and taken away, failed and
                        // kept as a floor's only way (marked), walked crouched; and the marked walks in the grid.
                        let walked = &stats.controlled;
                        log::info!(
                            "Bot map {} walk check: {} checked, {} failed and cut, {} failed and kept (marked {}), {} crouched, {} no way round",
                            path.display(),
                            walked.checks,
                            walked.checks_dropped,
                            walked.checks_kept,
                            grid.walk_marked_count(),
                            walked.checks_crouched,
                            walked.checks_no_way_round
                        );
                        // [crouch arrival] The crouch-only risers walked again: kept as they were (a crouched body climbs them in the
                        // walk's own ticks), jumped (a press lands on the top) or marked; the low crouched walks untouched.
                        let crouch = stats.crouch_arrive;
                        log::info!(
                            "Bot map {} crouched risers walked again: {} of {} climbed, {} jumped, {} marked; {} low crouched walks left as they are",
                            path.display(),
                            crouch.kept,
                            crouch.walked,
                            crouch.pressed,
                            crouch.marked,
                            crouch.low
                        );
                        // [bridge spare ticks] The walked bridges: tried, kept (added new), too narrow, the later bridges' tried and
                        // added, and of every kept one those a line of which arrived only in the spare ticks.
                        log::info!(
                            "Bot map {} bridges: {} tried, {} walked ({} new), {} narrow, later {} tried {} added, {} walked by the spare ticks",
                            path.display(),
                            walked.bridges_tried,
                            walked.bridges_walked,
                            walked.bridges_added,
                            walked.bridges_narrow,
                            walked.bridges_later_tried,
                            walked.bridges_later,
                            walked.bridges_by_spare
                        );
                        // [given-back walks] The wall give-back's walks walked after it: checked, failed and cut, failed and kept as a
                        // floor's only way (marked), failed and kept for no walking way round (marked).
                        log::info!(
                            "Bot map {} given-back walks: {} checked, {} failed and cut, {} failed and kept, {} no way round",
                            path.display(),
                            walked.given_back_checks,
                            walked.given_back_dropped,
                            walked.given_back_kept,
                            walked.given_back_no_way_round
                        );
                        // [incremental grids] Where the build's time went: per pass and per `parallel` call (`mapdata::grid::timing`).
                        let fin = stats.off_finalized;
                        if fin.reordered > 0 || fin.self_loops > 0 || fin.duplicates > 0 || fin.in_cap_trimmed > 0 {
                            log::info!(
                                "Bot map {} off-links finalized: reordered {} self_loops {} duplicates {} in_cap_trimmed {}",
                                path.display(),
                                fin.reordered,
                                fin.self_loops,
                                fin.duplicates,
                                fin.in_cap_trimmed
                            );
                        }
                        for line in stats.timing.table().lines() {
                            log::info!("Bot map {} build time: {line}", path.display());
                        }
                        // [item 10] Each held sprint built (`Takeoff::SprintHeld`: the forward key held on after the landing).
                        for l in grid.off_links().iter().filter(|l| matches!(l.press, mapdata::grid::gap::Takeoff::SprintHeld(_))) {
                            let (from, to) = (grid.position(l.from), grid.position(l.to));
                            log::debug!(
                                "Bot map {} held sprint built: ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}), press {:?}, aim {:?}, share {:?}",
                                path.display(),
                                from.x,
                                from.y,
                                from.z,
                                to.x,
                                to.y,
                                to.z,
                                l.press,
                                l.aim,
                                l.share
                            );
                        }
                        grid
                    },
                    |grid, path| grid.write(path, grid_key),
                )?;
                // [A346] The tables the tuning in force needs ([`Tuning::needs_wall_clearance`], [`Tuning::needs_open_sides`]) and
                // the client's walker, in neither the cached file nor the key: by the one step every world uses
                // ([`mapdata::GridExtras::apply`]; the bench's and the tests' worlds through `World::build_with_extras`).
                let grid = mapdata::GridExtras { wall_clearance, open_sides, pull_hold: None, pull_walk: true, walker_shapes: true }
                    .apply(grid, &walker, &map);
                let grid = Arc::new(grid);
                lock(cache).grids.insert(grid_key, Arc::downgrade(&grid));
                (grid, source)
            }
        };
        drop(walker);
        stage::set("the sight tree key");
        let bullet = map.bullet_mesh();
        let sight_key = bullet.key();
        stage::set("the sight tree");
        let shared = lock(cache).sights.get(&sight_key).and_then(Weak::upgrade);
        let (sight, sight_source) = match shared {
            Some(sight) => (sight, Source::Shared),
            None => {
                let (sight, source) = read_or_build(
                    built,
                    at_load,
                    mapdata::built::sight_file_name(sight_key),
                    |path| RayTree::read(path, sight_key),
                    || bullet.build_tree(),
                    |sight, path| sight.write(path, sight_key),
                )?;
                let sight = Arc::new(sight);
                lock(cache).sights.insert(sight_key, Arc::downgrade(&sight));
                (sight, source)
            }
        };
        drop(bullet);
        // The meshes are not read once the grid and the tree are built.
        map.libraries = Vec::new();
        map.placements = Vec::new();
        stage::set("assembling the world");
        let world = Arc::new(World::assemble(map, grid, sight));
        stage::set("the tactics");
        let marking = Maps::marking();
        let key = TacticsBase::key(map_file, grid_key, marking);
        let tactics_started = Instant::now();
        let (mut base, tactics_source) = read_or_build(
            built,
            at_load,
            mapdata::built::tactics_file_name(key),
            |path| TacticsBase::read(path, key, world.clone(), marking),
            || TacticsBase::build(world.clone(), marking),
            |base, path| base.write(path, key),
        )?;
        // [NV3] The map's list of dead links outlives its base: the store's own for this key.
        base.keep_dead_links(lock(cache).dead_links.entry(key).or_default().clone());
        Ok::<_, Unbuilt>((base, grid_source, sight_source, tactics_source, tactics_started.elapsed().as_secs_f32(), grid_key, memo_run))
    }))
    .map_err(|panic| BuildFail::Panicked(format!("{}: the build panicked: {}", path.display(), panic_message(&*panic))))?
    .map_err(BuildFail::NotPrebuilt)?;
    let (mut base, grid, sight, tactics, tactics_s, grid_key, memo) = built;
    if tactics == Source::Built {
        base = super::super::spawn_check::check_built(base)?;
    }
    Ok((
        base,
        Built {
            seconds: started.elapsed().as_secs_f32(),
            grid,
            sight,
            tactics,
            tactics_s,
            grid_key,
            memo,
        },
    ))
}

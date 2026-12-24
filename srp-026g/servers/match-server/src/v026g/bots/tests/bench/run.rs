//! The bench's run (what its settings ask for) and each map of it: its world, and the audits of its grid.

use super::*;
use std::time::Instant;
use survarium::v026g::lobby::rooms::RoomSize;
use survarium::v026g::maps::{RuleMode, Sides};

/// What the run's settings ask for, read once.
pub(super) struct Run {
    pub(super) dir: std::path::PathBuf,
    /// The run is on the live game data (`real_maps::game_data`).
    pub(super) live_data: bool,
    pub(super) table: Option<super::super::routes::RouteTable>,
    pub(super) length: Length,
    /// The sizes of the matches of two teams (`SRP_BENCH_SIDES`), and of those of lone players (`SRP_BENCH_PLACES`).
    a_side: Vec<u8>,
    in_all: Vec<u8>,
    pub(super) seed: u32,
    pub(super) maps: Vec<(u8, RuleMode)>,
}

/// The most a match lasts (`SRP_BENCH_SECONDS`); its goal may end it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Length {
    /// So long, whatever the mode: a cell read for its rates.
    Seconds(u32),
    /// The mode's own match time (`MapMode::match_time`), and in Artifact Hunt the longest its rule can last, with sudden death: a cell
    /// played to its end.
    OfTheMode,
}

impl Length {
    fn of(settings: &BenchSettings) -> Self {
        match settings.var("SRP_BENCH_SECONDS").ok().as_deref() {
            None | Some("") => Self::Seconds(240),
            Some("match") => Self::OfTheMode,
            Some(text) => Self::Seconds(text.parse().unwrap_or_else(|_| panic!("SRP_BENCH_SECONDS={text:?}: seconds, or match"))),
        }
    }
}

/// The settings of a match of two teams alone.
const OF_TEAMS: [&str; 3] = ["SRP_BENCH_ONE_SIDE", "SRP_BENCH_START", "SRP_BENCH_UPGRADES_ONLY"];
/// The stand-in camper's settings that the one who keeps the artefact (`standin_holder.rs`) does not read: they are about a team's camper.
const OF_A_TEAMS_CAMPER: [&str; 9] = [
    "SRP_BENCH_CAMPER_ARRIVE",
    "SRP_BENCH_CAMPER_AT",
    "SRP_BENCH_CAMPER_DWELL_S",
    "SRP_BENCH_CAMPER_FLANK_ONLY",
    "SRP_BENCH_CAMPER_LEAVE",
    "SRP_BENCH_CAMPER_MOVE",
    "SRP_BENCH_CAMPER_RETURN",
    "SRP_BENCH_CAMPER_SIDE",
    "SRP_BENCH_CAMPER_START",
];

/// Why a match of `mode` cannot be played with `settings`: one of them is about another shape of match.
fn shape_refusal(settings: &BenchSettings, mode: RuleMode) -> Option<String> {
    if mode != RuleMode::ArtefactHunt && settings.flag("SRP_BENCH_HUNT_START") {
        return Some("SRP_BENCH_HUNT_START is a setting of Artifact Hunt alone".to_owned());
    }
    let (others, shape) = match (mode, mode.sides()) {
        (RuleMode::ArtefactHunt, _) => {
            let others = [&["SRP_BENCH_ARMS", "SRP_BENCH_START"][..], &OF_A_TEAMS_CAMPER].concat();
            (others, "Artifact Hunt (SRP_BENCH_HUNT_START gives its rounds won and time gone)")
        }
        (_, Sides::Teams) => {
            (vec!["SRP_BENCH_ARMS", "SRP_BENCH_CAMPER_KEEPS"], "two teams (SRP_BENCH_ONE_SIDE gives team 1 its own tuning)")
        }
        (RuleMode::CatchTheBattery, Sides::Own) => ([&OF_TEAMS[..], &OF_A_TEAMS_CAMPER].concat(), "Catch the Artifact"),
        (_, Sides::Own) => ([&OF_TEAMS[..], &["SRP_BENCH_CAMPER"]].concat(), "lone players (SRP_BENCH_ARMS makes a room two arms)"),
    };
    let set: Vec<&str> = others.into_iter().filter(|name| settings.flag(name)).collect();
    (!set.is_empty()).then(|| format!("{} is no setting of a match of {shape}", set.join(", ")))
}

impl Run {
    /// The sizes of a match of `mode`.
    pub(super) fn sizes(&self, mode: RuleMode) -> Vec<RoomSize> {
        match mode.sides() {
            Sides::Teams => self.a_side.iter().map(|&n| RoomSize::ASide(n)).collect(),
            Sides::Own => self.in_all.iter().map(|&n| RoomSize::InAll(n)).collect(),
        }
    }

    pub(super) fn read(dir: std::path::PathBuf) -> Self {
        // The game data the run is on. `SRP_GAME_DATA` is the server's own file,
        // read as srp reads it (`game_data::init`, with every table check), before
        // any table is used: unset, or a file that fails, refuses the run
        // (`real_maps::game_data`). The built-in archive is the stock game with
        // test patches 14-16, not the live game's items, weapons and modes
        // (`resources/game-026g/README.md`), and builds other grids.
        let live_data = {
            let data = super::super::real_maps::game_data();
            eprintln!(
                "game data: {} ({} files; made of {})",
                data.origin,
                data.len(),
                data.made_of()
            );
            true
        };
        super::super::standin::start_bench_run();
        if let Some(refusal) = one_sided_refusal(bench_settings()) {
            panic!("{refusal}");
        }
        say_the_rusher_kit();
        say_the_switches();
        let table = bench_settings().var_os("SRP_BOT_ROUTES")
            .map(|path| super::super::routes::RouteTable::load(std::path::Path::new(&path)).unwrap());
        let sizes = |name: &str, unset: &[u8]| -> Vec<u8> {
            let text = bench_settings().var(name).ok();
            text.map_or(unset.to_vec(), |s| s.split(',').filter_map(|n| n.parse().ok()).collect())
        };
        let (a_side, in_all) = (sizes("SRP_BENCH_SIDES", &[4, 8, 10]), sizes("SRP_BENCH_PLACES", &[8, 10]));
        // Another match of the same map and size (0: the digests' runs).
        let seed: u32 = bench_settings().number("SRP_BENCH_SEED")
            .unwrap_or(0);
        let maps: Vec<(u8, RuleMode)> = bench_settings().var("SRP_BENCH_MAPS")
            .ok()
            .map(|s| {
                s.split(',')
                    .filter_map(|m| {
                        let (level, mode) = m.split_once('/')?;
                        Some((level.parse().ok()?, RuleMode::of_config(mode.parse().ok()?)?))
                    })
                    .collect()
            })
            .unwrap_or(vec![
                (6, RuleMode::Batteries),
                (1, RuleMode::TeamDeathmatch),
                (3, RuleMode::TimedBatteries),
            ]);
        for &(level, mode) in &maps {
            if let Some(refusal) = shape_refusal(bench_settings(), mode) {
                panic!("map {level}/{mode}: {refusal}");
            }
        }
        Self { dir, live_data, table, length: Length::of(bench_settings()), a_side, in_all, seed, maps }
    }
}

/// One map of the run, built.
pub(super) struct MapBench {
    pub(super) level: u8,
    pub(super) mode: RuleMode,
    /// `level_01/day_2`: the project of the game data's map.
    pub(super) project: String,
    /// The most a match of it lasts, s ([`Length`]).
    pub(super) limit_s: u32,
    pub(super) world: Arc<World>,
    /// How long the world took to build, s.
    pub(super) built_s: f32,
    /// The process's memory with the world, MB.
    pub(super) world_mb: Option<f64>,
}

impl MapBench {
    pub(super) fn build(run: &Run, level: u8, mode: RuleMode) -> Self {
        let Run { ref dir, .. } = *run;
        let row = survarium::v026g::maps::find(level, survarium::v026g::maps::weather::DAY, mode.into());
        let row = row.unwrap_or_else(|| panic!("SRP_BENCH_MAPS: the game data has no map of level {level}, day, mode {mode}"));
        let project = row.project.to_owned();
        let limit_s = match run.length {
            Length::Seconds(s) => s,
            Length::OfTheMode => row.artefact_hunt.map_or(row.match_time, |params| params.horizon().div_ceil(1000)),
        };
        let started = Instant::now();
        let file = dir.join(mapdata::format::file_name(&project));
        let version = mapdata::format::file_version(&file).unwrap_or_else(|e| panic!("{e}"));
        let allow_old = bench_settings().var("SRP_BENCH_MAPDATA_OLD").as_deref() == Ok("allow");
        match super::super::settings::mapdata_format_verdict(&file, version, allow_old) {
            Ok(Some(warning)) => eprintln!("{warning}"),
            Ok(None) => {}
            Err(refusal) => panic!("{refusal}"),
        }
        // The map, and the digest of its file's bytes (the grid cache's key has it when the rim jumps fly on the map's shapes).
        let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let map_file = {
            let mut digest = mapdata::digest::Digest::new();
            digest.bytes(&bytes);
            digest.finish()
        };
        let map = mapdata::MapData::from_bytes(&bytes).unwrap();
        // As the server's map store finishes its grids (`mapdata::GridExtras`), with the pull's hold when the bench tuning has
        // `grid.wall_clear_pull` (A333).
        let extras = mapdata::GridExtras {
            wall_clearance: bench_wall_clearance(),
            open_sides: bench_open_sides(),
            pull_hold: None,
            pull_walk: true,
            walker_shapes: true,
        };
        // From the cache of built grids and sight trees when the run has one (`SRP_BENCH_GRID_CACHE`), else built.
        let world = Arc::new(super::super::grid_cache::world(map, map_file, mapdata::CELL, bench_tuning().grid_body(), extras));
        // The baked-all alternative to the live zones, for what it costs (`SRP_BENCH_BAKE_FIELD_PLACES=<n>`).
        let world = match bench_settings().number::<usize>("SRP_BENCH_BAKE_FIELD_PLACES").filter(|&n| n > 0) {
            Some(n) => {
                let generator = standin_fields::FieldGen::new(&world, 0, 1, standin_fields::Taker::None, 0, 0.0);
                let radius = bench_settings().number("SRP_BENCH_FIELD_RADIUS_M").unwrap_or(standin_fields::RADIUS_M);
                let places = &generator.places()[..n.min(generator.places().len())];
                Arc::new(standin_fields::baked_places(&world, places, radius))
            }
            None => world,
        };
        let built_s = started.elapsed().as_secs_f32();
        // What the build freed handed back (glibc keeps it otherwise): the
        // memory of the world as the server holds it.
        mapdata::free_search_memory();
        let world_mb = memory_mb().map(|(now, _)| now);
        Self { level, mode, project, limit_s, world, built_s, world_mb }
    }
}

/// The audit of the grid's erosion (the exact erosion, every grid's): the floors with a wall nearer than the exact clearance
/// (none with the exact pass on) and the nearest such wall, metres.
fn erosion_audit(world: &World) {
    let walker = world.map.walker_triangles();
    let clearance = world.grid.exact_clearance();
    let (near, nearest) = world.grid.floors_near_walls(&walker, clearance);
    eprintln!(
        "  exact_erosion audit: {} floors, {near} nearer to a wall than {clearance:.3} m (nearest {nearest:.3} m)",
        world.grid.len()
    );
}

/// A269c: the floors near an open side (`WalkGrid::near_open_side`, with the table only) by the route cost they carry: a lip's
/// (`near_lip` / `is_lip`), a deep fall's (`near_fall`), none.
fn open_sides_audit(world: &World) {
    if world.grid.has_open_sides() {
        let grid = &world.grid;
        let (mut near, mut lip, mut fall, mut bare) = (0, 0, 0, 0);
        for node in (0..grid.len() as mapdata::NodeId).filter(|&n| grid.near_open_side(n)) {
            near += 1;
            if grid.near_lip(node) || grid.is_lip(node) {
                lip += 1;
            } else if grid.near_fall(node) {
                fall += 1;
            } else {
                bare += 1;
            }
        }
        eprintln!("  open_side_floors {near} lip {lip} fall {fall} bare {bare} of {} floors", grid.len());
        // The open sides themselves on floors with no route cost (neither a lip's nor a deep fall's): what the cell beside holds
        // (the highest floor under the step, by its depth; only floors higher; none), and how many of those floors have a drop
        // link (a Drop or a gap drop) another way.
        const DIRS: [(f32, f32); 8] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)];
        let step = grid.body().step;
        let (mut sides, mut floors, mut with_drop) = ([0u32; 6], 0u32, 0u32);
        for node in 0..grid.len() as mapdata::NodeId {
            if grid.near_lip(node) || grid.is_lip(node) || grid.near_fall(node) {
                continue;
            }
            let at = grid.position(node);
            let open: Vec<(f32, f32)> = DIRS.iter().copied().filter(|&(dx, dz)| grid.open_toward(node, dx, dz) == Some(true)).collect();
            if open.is_empty() {
                continue;
            }
            floors += 1;
            with_drop += u32::from(grid.links(node).any(|(_, kind)| matches!(kind, mapdata::grid::LinkKind::Drop | mapdata::grid::LinkKind::GapDrop)));
            for (dx, dz) in open {
                let (x, z) = (at.x + dx * mapdata::CELL, at.z + dz * mapdata::CELL);
                let heights: Vec<f32> = grid.floors_in([x - 0.01, z - 0.01, x + 0.01, z + 0.01]).map(|b| grid.position(b).y).collect();
                let under = heights.iter().copied().filter(|&h| h < at.y - step).fold(None, |best: Option<f32>, h| Some(best.map_or(h, |b| b.max(h))));
                let k = match under.map(|h| at.y - h) {
                    Some(d) if d <= 1.0 => 0,
                    Some(d) if d <= 2.0 => 1,
                    Some(d) if d <= 5.0 => 2,
                    Some(_) => 3,
                    None if !heights.is_empty() => 4,
                    None => 5,
                };
                sides[k] += 1;
            }
        }
        eprintln!(
            "  open_sides_bare floors {floors} with_drop_link {with_drop} sides beside: under<=1m {} 1-2m {} 2-5m {} >5m {} higher_only {} empty {}",
            sides[0], sides[1], sides[2], sides[3], sides[4], sides[5]
        );
    }
}

/// The audits of the map's grid, a line each.
pub(super) fn audits(map: &MapBench) {
    let world = &map.world;
    let audits = Instant::now();
    erosion_audit(world);
    open_sides_audit(world);
    eprintln!("  world audits {:.2} s", audits.elapsed().as_secs_f32());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_seconds_or_the_modes_own() {
        let of = |text: &str| Length::of(&BenchSettings::from_pairs(&[("SRP_BENCH_SECONDS", text)]));
        assert_eq!(Length::of(&BenchSettings::from_pairs(&[])), Length::Seconds(240));
        assert_eq!((of(""), of("600"), of("match")), (Length::Seconds(240), Length::Seconds(600), Length::OfTheMode));
        assert!(std::panic::catch_unwind(|| of("15:00")).is_err());
    }

    /// A setting of the other shape of match stops the run: it would change nothing and the run would look as if it had.
    #[test]
    fn a_setting_of_the_other_shape_refuses_the_run() {
        let refused = |name: &str, mode| shape_refusal(&BenchSettings::from_pairs(&[(name, "1")]), mode).is_some();
        let (teams, lone, catch) = (RuleMode::TeamDeathmatch, RuleMode::ArmsRace, RuleMode::CatchTheBattery);
        assert!(refused("SRP_BENCH_ARMS", teams) && !refused("SRP_BENCH_ARMS", lone));
        assert!(refused("SRP_BENCH_ONE_SIDE", lone) && refused("SRP_BENCH_ONE_SIDE", catch) && !refused("SRP_BENCH_ONE_SIDE", teams));
        // The stand-in camper plays in team matches and holds the artefact in Catch; where nothing lies to hold he would be a bot.
        assert!(refused("SRP_BENCH_CAMPER", lone) && !refused("SRP_BENCH_CAMPER", catch) && !refused("SRP_BENCH_CAMPER", teams));
        assert!(refused("SRP_BENCH_CAMPER_MOVE", catch) && !refused("SRP_BENCH_CAMPER_MOVE", teams));
        assert!(!refused("SRP_BENCH_CAMPER_SPOT", catch) && !refused("SRP_BENCH_HUMAN", lone));
        // In both modes with an artefact he keeps it as the settings say.
        let hunt = RuleMode::ArtefactHunt;
        assert!(refused("SRP_BENCH_CAMPER_MOVE", hunt) && !refused("SRP_BENCH_CAMPER", hunt));
        assert!([catch, hunt].into_iter().all(|mode| !refused("SRP_BENCH_CAMPER_KEEPS", mode)) && refused("SRP_BENCH_CAMPER_KEEPS", teams));
        // How far a match is: the batteries in the containers, or the hunt's rounds.
        assert!(refused("SRP_BENCH_START", hunt) && !refused("SRP_BENCH_START", RuleMode::Batteries));
        assert!([teams, lone, catch].into_iter().all(|mode| refused("SRP_BENCH_HUNT_START", mode)) && !refused("SRP_BENCH_HUNT_START", hunt));
    }
}

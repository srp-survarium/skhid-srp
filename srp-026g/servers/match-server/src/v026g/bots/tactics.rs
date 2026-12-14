//! Where to stand and how to get there: the `tactics` layer
//! (`player_bots_research.md` B1, B6). Plays ask; they never walk the grid
//! themselves.
//!
//! - **Routes** keep off the floors a body must not be on: a damage zone
//!   while it is active (`hazards`), and a spawn area (the owner's rule:
//!   never into the enemy's; never back into one's own once out of it).
//! - **Spots** ([`SpotQuery`]): floors at a distance band from a point,
//!   with a line of sight to it or hidden from another, higher or lower,
//!   off the hazards and spawn areas. Cheap filters first, rays last
//!   (research B5).
//! - **Exits** of a side's base: points 30-60 m out on the ways from its
//!   spawns toward the other side (play 15).

use std::sync::Arc;

use mapdata::regions::Regions;
use mapdata::{NodeId, RayTree, Shape, Vec3, World};

mod base;
mod carrier;
mod lines;
mod no_way;
mod progress;
mod route_search;
mod spots;
mod walk_up;
mod way_out;

use super::hazards::{Hazards, Marking};

use base::ExitField;
use base::ExitFields;
use base::walk_from_spawns;
use carrier::CarrierPitsKept;
pub(super) use carrier::HomeCarry;
pub(super) use lines::WalkRoute;
pub(super) use lines::ZoneExit;
#[cfg(test)]
pub(super) use lines::shut_flights;
use no_way::DryParts;
use no_way::DryPartsKey;
use no_way::DryReach;
use no_way::NeverOpenParts;
use no_way::OpenFromKey;
use no_way::PastFixed;
use no_way::ReachFrom;
use no_way::ReachKept;
use no_way::RefusalKey;
use no_way::RuledOut;
pub(super) use no_way::WayTo;
#[cfg(test)]
pub(super) use no_way::goal_check_counts;
#[cfg(test)]
pub(super) use no_way::never_open_counts;
#[cfg(test)]
pub(super) use no_way::reach_counts;
pub(super) use route_search::AllMatchAsk;
use route_search::AllMatchSearch;
pub(super) use route_search::BandEnd;
use route_search::BandLegs;
pub(super) use route_search::CrossFloors;
use route_search::BandWay;
pub(super) use route_search::NoGate;
use route_search::REGION_WALK_FACTOR;
use route_search::ROUTE_ALL_MATCH_MIN_SHARE;
use route_search::ROUTE_ALL_MATCH_PASS;
pub(super) use route_search::ROUTE_ALL_MATCH_SLICE;
use route_search::SoftNoWays;
use route_search::WALKS_MOST;
use route_search::WalkCache;
pub(super) use route_search::WalkStats;
pub(super) use route_search::way_in_share;
pub(super) use spots::BATTERY_USE_REACH_M;
use spots::CoverEvent;
use spots::CoverTally;
use spots::ExposureCache;
use spots::Fire;
use spots::KeptSpots;
pub(super) use spots::SPOTS_KEPT_COLD_CAP_PER_TICK;
use spots::Spot;
use spots::SpotEvent;
pub(super) use spots::SpotKey;
pub(super) use spots::SpotQuery;
#[cfg(test)]
use spots::SpotSample;
use spots::SpotsColdScope;
pub(super) use spots::USE_REACH_M;
use walk_up::WalkParts;
use walk_up::WalkUp;
use walk_up::WalkUpKey;
#[cfg(test)]
pub(super) use walk_up::walk_up_counts;
pub(super) use way_out::EscapeEnd;
pub(super) use way_out::StepOut;
pub(super) use way_out::StepOutPick;
pub(super) use way_out::clear_escape_scratch;
#[cfg(test)]
pub(super) use way_out::escapes;
#[cfg(test)]
pub(super) use way_out::islands;

/// A spawn area: this far round a side's spawn points, metres (GUESS from
/// the maps: spawn points of a side lie in a few clusters 10-20 m across).
pub(super) const SPAWN_AREA_M: f32 = 20.0;
/// A point is looked for on the grid within this, metres.
const LOCATE_M: f32 = 3.0;
/// A crossing's walk across a zone's floor, m/s: the walk is 3.5 m/s
/// forward (`kin`, PROVEN); less for side steps, the 0.3 s blend and a
/// carrier's load. GUESS.
pub(super) const CROSS_MPS: f32 = 2.5;
/// A crossing's dry edge is looked for this far off what it crosses to at
/// most, metres, along `CROSS_WAYS` ways; the line's damage is summed
/// every `CROSS_STEP_M`. GUESS: of the real maps' batteries in zones on
/// all match, those any dry floor sees in a walkable line lie within
/// about 20 m of one (the survey in `docs/notes/player_bots_batteries.md`).
pub(super) const CROSS_MAX_M: f32 = 25.0;
/// `Feel::arrive_m` as the bots' feel has it: a route's end is reached this near, metres. A way out of a zone ends clear
/// of it by more ([`super::tactics::EXIT_CLEAR_M`]).
pub(super) const ARRIVE_M: f32 = 0.6;
/// [zone exit clear] The exit field's way out ([`Tactics::exit_of`]) ends on a floor no zone marks within this, metres
/// across: the motor's arrival radius ([`ARRIVE_M`]) and the half of a floor's spacing the feet are located
/// by. A body arrived at it stands on a floor no zone marks. The edge's own floor (one link out) was arrived at from the
/// last marked floor: Cologne batteries s1, 48 s at 0.25 m from it, on the zone's floor, its route walked each tick.
const EXIT_CLEAR_M: f32 = ARRIVE_M + 0.2;
/// A region of a zone's floors is tried at distances this far apart,
/// metres (0.4 s of a sprint, a tenth of [`PASS_MS`]).
const REGION_STEP_M: f32 = 2.0;
/// What one map's tactics hold for one hazard margin: the same for every
/// match on the map, so matches share it ([`Tactics::of`]). Read-only once
/// built; a match's own state (the anomalies' clocks, the human routes)
/// is in [`Tactics`].
pub struct TacticsBase {
    pub(crate) world: Arc<World>,
    /// The zones and the floors they mark, every zone counting as active
    /// (no anomalies attached): each match clones it and attaches its own.
    hazards: Hazards,
    /// The bases' exits by map side, worked out once.
    exits: Vec<(i32, Vec<Vec3>)>,
    /// Per floor, a bit per side (`1 << side`, sides 0-7) whose spawn area
    /// it lies in ([`Tactics::allowed`]).
    spawn_areas: Vec<u8>,
    /// The grid's regions cut by the floors' labels (the zones' set and the
    /// spawn areas), so [`Tactics::allowed`] is the same on every floor of
    /// a region (`mapdata::regions`).
    regions: Regions,
    /// [CPU hot paths] The grid's route-search lookups ([`mapdata::grid::HotIndex`]), made with the base, once for the map,
    /// off the match loop, not stored with it: the bots' searches read them ([`path::plan_start`]).
    hot: mapdata::grid::HotIndex,
    /// Per floor, a bit: a walk from a spawn gets there (any link, every
    /// zone off). A goal on any other floor (a roof one only drops from, a
    /// shelf's top past the jump) has no way from where bots are.
    walkable: Vec<u64>,
    /// Per floor, a bit: within [`LETHAL_RIM_M`] of a fixed lethal damage zone (`rate_per_s >= 1.0`)
    /// or with an adjacent drop-off landing inside one; empty when the map has no fixed lethal zones.
    /// Derived from `world` and `hazards` in both [`Self::build`] and [`Self::read`] (not serialized in `.srptactics`).
    near_lethal_zone: Vec<u64>,
    /// The map's walker-mesh walls for the reckoning's jump arc ([`super::body::walker_walls`]), built with the base, once for
    /// the map, off the match loop (the map store's thread) and shared by its matches. Built by each match's tracker at its
    /// first use before, inside a match tick: the first world or the first decided tick paid it, 0.17-0.32 s on Rudnya and
    /// Cologne (the bench's first world at 500 or 1,000 ms, on the thread's CPU clock).
    walker_walls: Arc<RayTree>,
    /// [F4] The map's objective contract (`mapdata::objective`): a row per battery spawner and team (take stand, way in, way
    /// home, put stand, verdict), built with the base once for the map, off the match loop, not stored with it; every row is
    /// logged once as it is built ([`objective_contract`]). Collect reads it (`plays::collect`, `Ctx::take_block`).
    contract: mapdata::objective::Contract,
    /// How far forward each region is, by the walk ([`progress`]): worked out
    /// with the base, once for the map, off the match loop (the map store's
    /// thread), not stored with it. [A276] Made at its first ask (before), it
    /// was built inside a poll: the first Roam start of a map's first match
    /// (`roam.join_ahead`, on by default) drew a route in the opening
    /// commander tick and paid both floods there, 104-214 ms of a 125-245 ms
    /// poll on the bench's Team Deathmatch maps.
    progress: progress::Progress,
    /// [exit fields at load] [`Tactics::exit_of`]'s fields, made with the base, once for the map, off the match loop, not stored
    /// with it. Made at a match's first escape before, inside a tick: part of Cologne batteries s1's 0.39 s tick at 95.1 s.
    exit_fields: ExitFields,
    /// [bot CPU] M4: the parts of the grid the Walk links join ([`WalkParts`]), made with the base, once for the map, off the
    /// match loop, not stored with it: a walk-up set's floor in another part than its start is answered with no search.
    walk_parts: WalkParts,
    /// [carrier ahead] The carriers' static ways home ([`Tactics::carrier_static_way`], `carrier_home::Ways`), kept for the map:
    /// shared by its matches, the key holding all the search reads. At most `carrier_home::KEPT` ways (about 1 MB).
    carrier_ways: std::sync::Mutex<super::carrier_home::Ways>,
    /// [NV3] The links dead in earlier matches on the map (`dead_links::MapDeadLinks`): each match takes them at its start
    /// ([`Tactics::dead_links_known`]) and writes its own as they die or are made. The server's store hands every base it makes
    /// for a map the store's own list ([`Self::keep_dead_links`]), so the list outlives the base; a base made apart from the
    /// store (a match's own marking, a test, the bench) has a list of its own.
    dead_links: super::dead_links::MapList,
    /// [map tables] [`Tactics::walk_estimate`]'s distances by goal region, kept for the map: they depend on its regions alone,
    /// so every match on it reads the same table for a goal. The most recent [`WALKS_MOST`].
    walks: std::sync::Mutex<WalkCache>,
}

/// Who asks for a way, and when: what opens a floor or shuts it ([`Tactics::allowed`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Access {
    /// The match's clock, ms: which zones are on.
    pub(super) time: u32,
    /// The body's map side: the other side's spawn area is shut to it.
    pub(super) side: Option<i32>,
    /// Bound for their base: that area is open.
    pub(super) objective: bool,
}

/// [`Tactics::spawn_ok`] on the spawn areas' bits a floor (`TacticsBase::spawn_areas`): no spawn area of another side than
/// `side`'s, unless bound for their base (`objective`) or of no side.
fn spawn_ok_in(spawn_areas: &[u8], node: NodeId, side: Option<i32>, objective: bool) -> bool {
    let Some(side) = side.filter(|_| !objective) else {
        return true;
    };
    let own = 1u32 << side.clamp(0, SPAWN_BITS as i32 - 1);
    let spawn_areas = spawn_areas.get(node as usize).map_or(0, |&bits| u32::from(bits));
    spawn_areas & !own == 0
}

/// One map's tactics for a match: the shared [`TacticsBase`] and the
/// match's own hazard clocks and human routes.
pub struct Tactics {
    base: Arc<TacticsBase>,
    pub world: Arc<World>,
    pub hazards: Hazards,
    /// The routes humans took on this map and mode (play 17), on its
    /// floors; empty without `SRP_BOT_ROUTES`.
    pub(super) routes: Vec<super::routes::HumanRoute>,
    /// The places humans spend time high on this map, put on its floors, and
    /// their share of alive time (V-S2b); empty without the table's keys.
    pub(super) perches: Vec<super::routes::Perch>,
    pub(super) perch_share: Option<super::routes::PerchShare>,
    /// [`Self::past_fixed_zones`]'s regions, and the zones it was made for
    /// ([`Hazards::fixed_zones`]): made again only when they change (at
    /// the anomalies' attach).
    past_fixed: std::sync::Mutex<Option<PastFixed>>,
    /// [map tables] [`Self::walk_estimate`]'s asks in this match: served by a table kept (the map's, `TacticsBase::walks`), and
    /// made (the owner-test line, [`Self::walk_stats`]).
    walk_hits: std::sync::atomic::AtomicU64,
    walk_misses: std::sync::atomic::AtomicU64,
    /// [`Self::spots_kept`]'s lists.
    spot_lists: std::sync::Mutex<Vec<KeptSpots>>,
    /// Scoped per-commander-tick budget for cold [`Self::spots_kept`] builds (`None` when uncapped).
    spots_cold_left: std::sync::Mutex<Option<usize>>,
    /// [`Self::walk_up_set`]'s sets, the latest [`WALK_UP_KEPT`]: they depend
    /// on the map alone and the point asked.
    walk_ups: std::sync::Mutex<Vec<(WalkUpKey, Arc<WalkUp>)>>,
    /// [map tables] What the walk cache and the walk-up sets did (TEST ONLY: the bench's line).
    #[cfg(test)]
    map_tables_trace: std::sync::Mutex<MapTablesTrace>,
    /// [bot CPU] The strongly connected parts of the floors no zone always on shuts ([`NeverOpenParts`]), by which zones are
    /// always on.
    never_open: std::sync::Mutex<Option<(Vec<bool>, Arc<NeverOpenParts>)>>,
    /// [bot CPU] Soft-filtered route searches that ended over the whole grid with no way ([`SoftNoWays`]).
    soft_noways: std::sync::Mutex<SoftNoWays>,
    /// [bot traps] [`Self::regions_reached`]'s sets by start region, the latest [`REACHED_KEPT`]: they depend on the map alone.
    reached: std::sync::Mutex<Vec<(u32, Arc<Vec<u64>>)>>,
    /// [bot traps] [`Self::reach`]'s sets, by strongly joined part of the regions, side and objective.
    reaches: std::sync::Mutex<ReachKept>,
    /// [carrier ahead] What this match's asks for a carrier's static way found (`carrier_home::Asks`; the ways themselves are the
    /// map's, `TacticsBase::carrier_ways`).
    carrier_asks: std::sync::Mutex<super::carrier_home::Asks>,
    /// [bot traps] The carrier forecasts' searches for a way round a shut floor (`carrier_home::Rounds`).
    carrier_rounds: std::sync::Mutex<super::carrier_home::Rounds>,
    /// [sliced way-in] The camper job's searches for a way in under way ([`Tactics::route_all_match_ask`]).
    all_match_searches: std::sync::Mutex<Vec<AllMatchSearch>>,
    /// [sliced way-in] The passes in a row each team's way-in search has waited ([`Tactics::route_all_match_waits`]): the team,
    /// the ends, the passes.
    all_match_waits: std::sync::Mutex<Vec<(u8, NodeId, NodeId, u32)>>,
    /// [sliced way-in] New searches of a team that ran an ask's floors with no slot free and did not end: the team, the ends,
    /// the floors that ask gave ([`Tactics::route_all_match_ask`]).
    all_match_tried: std::sync::Mutex<Vec<(u8, NodeId, NodeId, usize)>>,
    /// [`Self::exit_of`]'s fields the base has none for (`TacticsBase::exit_fields`), each made once when first wanted: [zone exit clear] one per spawn rule (the side whose
    /// others' spawn areas a body may not enter, [`Self::spawn_ok`]; none when it is bound for their base).
    exit_field: std::sync::Mutex<std::collections::HashMap<Option<i32>, ExitField>>,
    /// [pit carry] The stands' pits this match made and what the ways from them found ([`CarrierPitsKept`]).
    carrier_pits: std::sync::Mutex<CarrierPitsKept>,
    /// [goal check] [`Self::search_rules_out`]'s sets of regions a plain search lets through from a start, by start floor, clock,
    /// side and objective, the latest [`OPEN_FROM_KEPT`].
    open_from: std::sync::Mutex<Vec<(OpenFromKey, Arc<Vec<u64>>)>>,
    /// [goal check] [`Self::refusal_kept`]'s answers: by start floor, goal floor, bot, clock, side and objective.
    refusals_kept: std::sync::Mutex<std::collections::HashMap<RefusalKey, bool>>,
    /// [goal check] [`Self::dry_parts`]' labels, by side and objective.
    dry_parts: std::sync::Mutex<Vec<(DryPartsKey, DryParts)>>,
    /// [commander cost] [`Self::dry_reach`]'s sets, with the marks and the zones' switching they were made for.
    dry_reach: std::sync::Mutex<DryReach>,
    /// The teams' escapes from pockets that worked, and their trapped bots
    /// (`escape.rs`), for the match.
    pub(super) escapes: super::escape::Board,
    /// The bushes a sight line crosses (`foliage.rs`); none without the file.
    pub(super) foliage: Arc<super::foliage::Foliage>,
    /// The grass a sight line crosses (`grass.rs`); none without the file.
    pub(super) grass: Arc<super::grass::Grass>,
    /// Whether the fight's side step is refused onto the band of a lip
    /// (`Tuning::aim.combat.clear_step_sees_lip`, [`Self::clear_step_for`]).
    pub(super) clear_step_sees_lip: bool,
    /// The length of the client's use ray the bots count with, metres (the use stands, a take's or a put's reach, the
    /// press on the move): the match-wide `SenseTuning::use_ray_m`, which `Bots::tactics_ready` gives the match's tactics;
    /// [`mapdata::stands::USE_RAY_M`] (2.0, the client's compiled default) until then. The client runs with 1.80.
    pub(super) use_ray_m: f32,
    /// What [`Self::shot_reaches`] answered, and the lines the pierce opened (the logs' counts).
    pub(super) cover_tally: CoverTally,
    /// What the commander's gang-up cap counted (PR C item 20), by play.
    pub(super) gang_tally: super::team::GangTally,
    /// [A395a] [`Self::band_way`]'s ways, the latest [`BAND_WAYS_KEPT`]: they depend on the map alone and the floor.
    band_ways: std::sync::Mutex<Vec<(NodeId, BandEnd, BandWay)>>,
    /// Per-match cache for [`Self::exposure_approach`] and [`Self::spot_exposure`]'s 12-bit sector masks.
    exposure_cache: std::sync::Mutex<ExposureCache>,
    /// Monotonic counter bumped in [`Self::set_routes`] so per-tick route-derived caches invalidate on replacement.
    routes_version: u64,
}

/// The label's bits for the sides' spawn areas.
const SPAWN_BITS: u32 = 8;

/// The version of what [`TacticsBase::build`] gives, in its key: raised
/// with any change that changes the tactics of a map (the hazard marks,
/// the spawn areas, the regions, the exits and the searches
/// they come from), so a stored base of the old build is never read for the new.
/// `the_base_and_its_digest_are_fixed` fails until then.
const TACTICS_ALGO: u32 = 5;

/// [map tables] How many goals and anchors the trace lists.
#[cfg(test)]
const TRACED: usize = 16;

#[cfg(test)]
thread_local! {
    /// [map tables] The walk-up sets' floors grown on this thread ([`Tactics::map_tables_line`]).
    static UP_FLOORS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// [map tables] What the walk cache and the walk-up sets did ([`Tactics::map_tables_line`]; TEST ONLY).
#[cfg(test)]
#[derive(Default)]
struct MapTablesTrace {
    walk_goals: Vec<u32>,
    walk_remade: u64,
    walk_missed: Vec<u32>,
    walk_cpu_ns: u64,
    up_made: u64,
    up_hits: u64,
    up_evicted: u64,
    up_remade: u64,
    up_keys: Vec<WalkUpKey>,
}

impl Tactics {
    /// A match's tactics, built for it alone ([`TacticsBase::build`]).
    pub(crate) fn new(world: Arc<World>, marking: impl Into<Marking>) -> Self {
        Self::of(Arc::new(TacticsBase::build(world, marking)))
    }

    /// [F4] The map's objective contract (`TacticsBase::contract`).
    pub(super) fn contract(&self) -> &mapdata::objective::Contract {
        &self.base.contract
    }

    /// The map's walker walls (`TacticsBase::walker_walls`), for the tracker's jump arc.
    pub(super) fn walker_walls(&self) -> Arc<RayTree> {
        self.base.walker_walls.clone()
    }

    /// [fix-team trap ray] What a trap's release ray meets (`traps::client_landing`): the map's walker objects, the same tree
    /// as [`Self::walker_walls`]. The client casts it with group 0x404 / mask 0x202 (`get_visible_place_transform` 0x306490,
    /// pushed at 0x3064B6), which meets an object when `cgroup & 0x202` and `cmask & 0x404`, and refuses a hit in group 0x200
    /// (0x306598). The 16 offered map files' placements are 0x2/0x4, 0xA/0x14 and 0x8/0x10 only, so the ray meets exactly
    /// the walker's objects there, never the bullet-only ones the sight tree has (PROVEN). Not checked: a map object that
    /// neither body meets, which the map files leave out, in group 0x2 with mask 0x400 and no 0x4.
    pub(super) fn trap_mesh(&self) -> &RayTree {
        &self.base.walker_walls
    }

    /// [exit fields at load] The base's exit fields line ([`TacticsBase::exit_fields_line`]).
    pub(super) fn base_exit_fields_line(&self) -> String {
        self.base.exit_fields_line()
    }

    /// A match's tactics on a shared base: its own copy of the zones (the
    /// marks stay shared), no routes yet.
    pub fn of(base: Arc<TacticsBase>) -> Self {
        Self {
            world: base.world.clone(),
            hazards: base.hazards.clone(),
            routes: Vec::new(),
            perches: Vec::new(),
            perch_share: None,
            past_fixed: Default::default(),
            walk_hits: Default::default(),
            walk_misses: Default::default(),
            spot_lists: Default::default(),
            spots_cold_left: Default::default(),
            walk_ups: Default::default(),
            #[cfg(test)]
            map_tables_trace: Default::default(),
            never_open: Default::default(),
            soft_noways: Default::default(),
            reached: Default::default(),
            reaches: Default::default(),
            carrier_asks: Default::default(),
            carrier_rounds: Default::default(),
            all_match_searches: Default::default(),
            all_match_waits: Default::default(),
            all_match_tried: Default::default(),
            exit_field: Default::default(),
            carrier_pits: Default::default(),
            open_from: Default::default(),
            refusals_kept: Default::default(),
            dry_parts: Default::default(),
            dry_reach: Default::default(),
            escapes: Default::default(),
            foliage: Default::default(),
            grass: Default::default(),
            clear_step_sees_lip: false,
            use_ray_m: mapdata::stands::USE_RAY_M,
            cover_tally: CoverTally::default(),
            gang_tally: Default::default(),
            band_ways: Default::default(),
            exposure_cache: Default::default(),
            routes_version: 0,
            base,
        }
    }

    fn base(&self) -> &Arc<TacticsBase> {
        &self.base
    }

    /// [NV3] The map's list of the links dead in its earlier matches (`TacticsBase::dead_links`), shared by its matches.
    pub(super) fn dead_links_known(&self) -> super::dead_links::MapList {
        self.base.dead_links.clone()
    }

    /// Monotonic version of [`Self::routes`] (bumped by [`Self::set_routes`]).
    pub(super) fn routes_version(&self) -> u64 {
        self.routes_version
    }

    /// The human routes of this map and mode, put on its floors; a route
    /// left with no point is dropped.
    pub(super) fn set_routes(&mut self, routes: Vec<super::routes::HumanRoute>) {
        self.routes = routes
            .into_iter()
            .map(|route| route.on_floors(&self.world.grid))
            .filter(|route| !route.points.is_empty())
            .collect();
        self.routes_version = self.routes_version.wrapping_add(1);
        *self.exposure_cache.lock().unwrap_or_else(|e| e.into_inner()) = ExposureCache::default();
    }

    /// The humans' perches of this map (and their share of time), each put on
    /// the floor under it within a storey of its height; one with none is
    /// dropped, and one the planner cannot get to from the spawns of both
    /// sides (a floor the owner reached, 2026-10-26, that no walk of the
    /// planner leads to) is dropped here, once, not tried at every pick.
    pub(super) fn set_perches(&mut self, perches: Vec<super::routes::Perch>, share: Option<super::routes::PerchShare>) {
        let world = self.world.clone();
        let grid = &world.grid;
        let teams: std::collections::BTreeSet<i32> = world.map.spawns.iter().map(|s| s.team).collect();
        let reach: Vec<Vec<u64>> = if perches.is_empty() {
            Vec::new()
        } else {
            teams
                .iter()
                .map(|&team| walk_from_spawns(&world, |s| s.team == team))
                .collect()
        };
        self.perches = perches
            .into_iter()
            .filter_map(|perch| {
                let node = grid.locate(perch.at, 1.5)?;
                let on = grid.position(node);
                let reached = |bits: &Vec<u64>| bits.get(node as usize / 64).is_some_and(|w| w >> (node % 64) & 1 == 1);
                ((on.y - perch.at.y).abs() < 1.5 && reach.iter().all(reached))
                    .then_some(super::routes::Perch { at: on, ..perch })
            })
            .collect();
        self.perch_share = share;
    }

    /// The human routes out of `side`'s base.
    pub(super) fn routes_of(&self, side: i32) -> impl Iterator<Item = &super::routes::HumanRoute> {
        self.routes.iter().filter(move |route| route.team == side)
    }

    /// Whether a walk from a spawn gets to `node` (any link, every zone
    /// off): bots are only ever on such floors, so a goal elsewhere has no
    /// way.
    pub(super) fn walkable(&self, node: NodeId) -> bool {
        self.base.walkable(node)
    }

    /// Whether `node` lies within [`LETHAL_RIM_M`] of a fixed lethal damage zone (`rate_per_s >= 1.0`)
    /// or on a rim/drop-off landing inside one. O(1) bitset lookup.
    pub(super) fn near_lethal_zone(&self, node: NodeId) -> bool {
        self.base.near_lethal_zone(node)
    }

    /// [map tables] The walk cache's and the walk-up sets' trace (TEST ONLY: the bench's line): the goals missed, made again
    /// after their eviction, their Dijkstras' thread CPU, the first goals missed (a floor of the goal region); the walk-up
    /// sets made, served, evicted, made again after their eviction, floors grown, distinct keys and the first anchors.
    #[cfg(test)]
    pub(super) fn map_tables_line(&self) -> String {
        let t = self.map_tables_trace.lock().unwrap_or_else(|e| e.into_inner());
        let grid = &self.world.grid;
        let regions = &self.base.regions;
        let goals: Vec<String> = t
            .walk_missed
            .iter()
            .map(|&g| {
                (0..grid.len() as NodeId)
                    .find(|&n| regions.of(n) == g)
                    .map_or("?".to_owned(), |n| super::nav_log::at(grid.position(n)))
            })
            .collect();
        let anchors: Vec<String> = t
            .up_keys
            .iter()
            .take(TRACED)
            .map(|k| {
                let at = Vec3::new(f32::from_bits(k[0]), f32::from_bits(k[1]), f32::from_bits(k[2]));
                format!("{} r {:.1}", super::nav_log::at(at), f32::from_bits(k[3]))
            })
            .collect();
        format!(
            "map tables: walk goals {} distinct, {} made again after their eviction, {:.1} ms of the thread's CPU; first goals missed [{}]; walk-up sets made {}, served {}, evicted {}, made again {} ({} distinct keys), {} floors grown; first anchors [{}]",
            t.walk_goals.len(),
            t.walk_remade,
            t.walk_cpu_ns as f64 / 1e6,
            goals.join("; "),
            t.up_made,
            t.up_hits,
            t.up_evicted,
            t.up_remade,
            t.up_keys.len(),
            UP_FLOORS.with(std::cell::Cell::get),
            anchors.join("; ")
        )
    }

    /// Whether `point` is in a spawn area of `side` (any side if `None`).
    pub(super) fn in_spawn_area(&self, point: Vec3, side: Option<i32>) -> bool {
        self.base.in_spawn_area(point, side)
    }

    /// How far forward `point` is for `side` by the walk: 0 at its own
    /// spawns, 1 at the enemy's, 0.5 where unknown ([`progress`]).
    pub(super) fn progress_at(&self, point: Vec3, side: i32) -> f32 {
        let base = &self.base;
        base.progress().at(&base.world.grid, &base.regions, point, side)
    }

    /// The map side whose spawn is nearest `point`.
    pub(super) fn side_at(&self, point: Vec3) -> Option<i32> {
        self.world
            .map
            .spawns
            .iter()
            .min_by(|a, b| {
                a.position
                    .distance_xz(point)
                    .total_cmp(&b.position.distance_xz(point))
            })
            .map(|spawn| spawn.team)
    }

    /// Whether a body of map side `side` may walk on `node` at `time`: no
    /// active hazard, and not the other side's spawn area unless the goal
    /// is in their base (`objective`: their container, which lies 6-23 m
    /// from their spawns on the shipped maps). Its own spawn area is open:
    /// its container is there.
    pub(super) fn allowed(&self, node: NodeId, time: u32, side: Option<i32>, objective: bool) -> bool {
        self.hazards.allowed(node, time) && self.spawn_ok(node, side, objective)
    }

    /// [`Self::allowed`] for a body `from` now: a zone's floor by the
    /// soonest it gets there ([`Hazards::allowed_arriving`], the line's
    /// length a lower bound on the way's), so a route is not planned
    /// through a zone that will be on when the body comes to it, and is
    /// through one on now that will be off by then.
    fn allowed_from(
        &self,
        node: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        from: Vec3,
    ) -> bool {
        let zoned = self.hazards.marked_at(node);
        (!zoned || {
            let d = self.world.grid.position(node).distance_xz(from);
            self.hazards.allowed_arriving(node, time, d)
        }) && self.spawn_ok(node, side, objective)
    }

    /// Not the other side's spawn area for a body of map side `side`,
    /// unless bound for their base (`objective`).
    pub fn spawn_ok(&self, node: NodeId, side: Option<i32>, objective: bool) -> bool {
        spawn_ok_in(&self.base.spawn_areas, node, side, objective)
    }

    /// [A395a] Whether a body of map side `side` may stand on `node` at `time` (a goal, a take's stand): [`Self::allowed`]
    /// with the zones' part by the client's contact test ([`Hazards::stand_allowed`]). A stand on the margin's band is
    /// reached by the band's shortest walk in ([`Self::band_way`]).
    pub(super) fn stand_allowed(&self, node: NodeId, time: u32, side: Option<i32>, objective: bool) -> bool {
        self.hazards.stand_allowed(node, time) && self.spawn_ok(node, side, objective)
    }

    /// [`Self::allowed`] for a whole region (its floors share their label).
    fn region_allowed(
        &self,
        region: u32,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) -> bool {
        self.allowed(self.base.regions.middle(region), time, side, objective)
    }

    /// [`Self::allowed_from`] for a whole region: open when any of its
    /// floors may be, so the regions' search never answers "no way" where
    /// the floors' would find one (`Regions::route_search`). Its floors
    /// share their zones but lie at different distances: the zones' bounds
    /// give their range, tried every [`REGION_STEP_M`].
    pub(super) fn region_allowed_from(
        &self,
        region: u32,
        time: u32,
        side: Option<i32>,
        objective: bool,
        from: Vec3,
    ) -> bool {
        let middle = self.base.regions.middle(region);
        if !self.spawn_ok(middle, side, objective) {
            return false;
        }
        let Some(zone) = self.hazards.zone_of(middle) else {
            return true;
        };
        let (near, far) = self.zone_distances(zone.zone, from);
        let steps = ((far - near) / REGION_STEP_M).ceil().clamp(0.0, 64.0) as u32;
        (0..=steps).any(|k| {
            let d = (near + k as f32 * REGION_STEP_M).min(far);
            self.hazards.allowed_arriving(middle, time, d)
        })
    }

    /// The nearest and farthest a floor a zone (index into
    /// `MapData::zones`) marks may lie from `from`, in a line: its shapes'
    /// bounds, widened by the hazard margin.
    fn zone_distances(&self, zone: usize, from: Vec3) -> (f32, f32) {
        let margin = self.hazards.margin;
        let shapes = &self.world.map.zones[zone].shapes;
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (a, b) in shapes.iter().map(Shape::bounds) {
            lo = [lo[0].min(a.x - margin), lo[1].min(a.z - margin)];
            hi = [hi[0].max(b.x + margin), hi[1].max(b.z + margin)];
        }
        if lo[0] > hi[0] {
            return (0.0, 0.0);
        }
        let dx = (lo[0] - from.x).max(from.x - hi[0]).max(0.0);
        let dz = (lo[1] - from.z).max(from.z - hi[1]).max(0.0);
        let fx = (from.x - lo[0]).abs().max((hi[0] - from.x).abs());
        let fz = (from.z - lo[1]).abs().max((hi[1] - from.z).abs());
        (dx.hypot(dz), fx.hypot(fz))
    }

    /// The regions of the floors as a shared lookup (the threat spots').
    pub(super) fn region_lookup(&self) -> super::threat::RegionOf {
        let base = self.base.clone();
        std::sync::Arc::new(move |node| base.regions.of(node))
    }

    /// The regions the routes go by.
    pub(super) fn regions(&self) -> &Regions {
        &self.base.regions
    }

    /// The ground the routes are searched on.
    fn ground(&self) -> super::path::Ground<'_> {
        super::path::Ground { grid: &self.world.grid, regions: &self.base.regions, hot: &self.base.hot }
    }

    /// The start and goal floor nodes for [`Self::route`] and [`Self::route_for`].
    pub(super) fn route_endpoints(&self, from: Vec3, to: Vec3) -> Option<(NodeId, NodeId)> {
        let grid = &self.world.grid;
        Some((grid.locate(from, 1.5)?, grid.locate(to, LOCATE_M)?))
    }

    /// Whether `point` is a place a goal may be: on a floor a walk gets to,
    /// off hazards and the other side's spawn area.
    pub(super) fn fine_goal(&self, point: Vec3, time: u32, side: Option<i32>) -> bool {
        self.world
            .grid
            .locate(point, LOCATE_M)
            .is_some_and(|node| self.walkable(node) && self.allowed(node, time, side, false))
    }

    /// The exits of `side`'s base: points 30-60 m out on the ways from its
    /// spawns toward the other side's, outside the spawn areas.
    pub(super) fn exits(&self, side: i32) -> &[Vec3] {
        self.base.exits(side)
    }
}

#[cfg(test)]
pub(super) mod tests;


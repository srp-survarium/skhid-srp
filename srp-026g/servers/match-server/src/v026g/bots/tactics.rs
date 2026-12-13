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

use mapdata::grid::{MARGINAL_JUMP_M, STEP_UP_M};
use mapdata::regions::Regions;
use mapdata::{NodeId, RayTree, Shape, Vec3, WalkGrid, World};

mod progress;

use super::hazards::{Activity, HazardMarks, Hazards, Marking, PASS_MS};
use super::path::{self, Route};
use super::route_filter::RouteFilter;
use super::rng::Rng;
use super::tuning::CoverRule;
use super::tuning::Exposure;
use super::view::still_eye;

/// A spawn area: this far round a side's spawn points, metres (GUESS from
/// the maps: spawn points of a side lie in a few clusters 10-20 m across).
pub const SPAWN_AREA_M: f32 = 20.0;
/// A point is looked for on the grid within this, metres.
const LOCATE_M: f32 = 3.0;
/// A body on refused floors may test a line over them this much beyond the way to the nearest allowed floor
/// ([`Tactics::zone_exit`]), metres: the turns of a way out, a stride's overshoot.
const ZONE_EXIT_SLACK_M: f32 = 1.0;
/// … and looks for that floor within this height of its feet (one storey) and this far, metres.
const ZONE_EXIT_STOREY_M: f32 = 2.5;
const ZONE_EXIT_MAX_M: f32 = 64.0;
/// How much height a spot earns [`SpotQuery::prefer_high`] for, metres: raised
/// to 4.5 m so genuine 2nd-floor rooms, balconies, and ramparts at 3-5 m
/// outscore 1.5 m ground crates while keeping extreme heights capped.
const HIGH_CREDIT_M: f32 = 4.5;
/// Floors of one storey are this far apart at least, metres: a spot search
/// takes one floor a band of this height of a column.
const STOREY_BAND_M: f32 = 2.0;
/// How far round a ring's probe a storey above is looked for, metres.
const STOREY_RADIUS_M: f32 = 1.0;
/// A spot higher than this over its anchor is on a storey above it, metres:
/// the old search's reach.
const STOREY_FROM_M: f32 = 2.0;
/// How far past the ring's outer edge the walk up to a storey may go, and
/// how many floors it may visit, metres and floors.
const WALK_UP_MARGIN_M: f32 = 20.0;
const WALK_UP_MAX_FLOORS: usize = 40_000;
/// A use reaches this far from the eye, metres: the client's ray is
/// `usable_objects_detection_distance`, 2.0 (PROVEN), and must hit the
/// object's own shape; 0.2 is kept for the aim and the body's sway.
pub const USE_REACH_M: f32 = 1.8;
/// Client use reach onto a battery's inner ball (`USE_RAY_CLIENT_M + BATTERY_INNER_M`
/// less 0.03 m margin): matches `mapdata::objective::battery_reach` so jump-free
/// ground stands beside elevated props are admitted consistently with `Contract`.
pub const BATTERY_USE_REACH_M: f32 =
    mapdata::stands::USE_RAY_CLIENT_M + mapdata::objective::BATTERY_INNER_M - 0.03;
/// A way out of a zone is looked for over at most this many floors.
const ESCAPE_FLOORS: usize = 20_000;
/// Maximum A* floor expansions for planning a route out of a zone (`escape_way`, `out_of_ring`).
const ESCAPE_PLAN_ITERS: usize = 16_000;
/// [sliced way-in] Floors the camper job's search for one place's way in pops at most in one commander pass
/// ([`Tactics::route_all_match_ask`], `traps::camper_tick`): the old cap of the whole search, so a pass costs a place no more than
/// one search did (about 10 ms of a core on the test PC), and a way found within it is found in the same pass as before. A
/// pass runs every 500 ms (`think.commander_ms`): a search of twice as many floors ends in the second pass. Before, the search
/// was cut there for good and the place kept as one with no way in.
pub const ROUTE_ALL_MATCH_SLICE: usize = 24_000;
/// [sliced way-in] Floors one team's commander pass pops at most over all its places' way-in searches, shared fairly
/// ([`way_in_share`]): a pass never costs more than two slices whatever the places held.
pub const ROUTE_ALL_MATCH_PASS: usize = 2 * ROUTE_ALL_MATCH_SLICE;
/// [sliced way-in] The smallest share of a pass a place asks with ([`way_in_share`]): with more places than the pass gives this
/// many floors each, they take turns.
pub const ROUTE_ALL_MATCH_MIN_SHARE: usize = 4_000;
/// [sliced way-in] Of the [`ROUTE_ALL_MATCH_KEPT`] slots, the most one team's searches hold: one team's backlog never starves
/// the other's.
const ROUTE_ALL_MATCH_KEPT_TEAM: usize = 2;

/// [sliced way-in] A pass's share for each of `asking` places: `(floors each, how many places ask this pass)`. Every asking place
/// gets the same share of [`ROUTE_ALL_MATCH_PASS`], at most [`ROUTE_ALL_MATCH_SLICE`] and at least
/// [`ROUTE_ALL_MATCH_MIN_SHARE`]; past `ROUTE_ALL_MATCH_PASS / ROUTE_ALL_MATCH_MIN_SHARE` places, that many ask a pass in
/// turn. A place behind long searches is not held at none: a short way is found in the first pass.
pub fn way_in_share(asking: usize) -> (usize, usize) {
    let share = (ROUTE_ALL_MATCH_PASS / asking.max(1)).clamp(ROUTE_ALL_MATCH_MIN_SHARE, ROUTE_ALL_MATCH_SLICE);
    (share, ROUTE_ALL_MATCH_PASS / share)
}
/// [sliced way-in] Searches [`Tactics::route_all_match_ask`] keeps under way at most (both teams): each holds the grid's search
/// arrays (8 bytes a floor, 5.6 MB on the largest grid, `mapdata::grid::SlicedSearch`). A search under way is never dropped for
/// a new one: a new one that does not end in its ask is not kept and starts again later ([`AllMatchAsk::Waiting`]); a team's
/// searches for places it no longer asks are freed ([`Tactics::route_all_match_keep`]).
const ROUTE_ALL_MATCH_KEPT: usize = 4;
/// Cap on cached 12-bit sector masks in [`ExposureCache`] per match (~1.5 MB worst case).
const SPOT_EXPOSURE_CACHE_MAX: usize = 65_536;
/// A step out of a grenade's blast ([`Tactics::step_out`]) looks over at most
/// this many floors: its reach is a few seconds' walk, about 14 m, a disc of
/// some 10,000 floors at the grid's 0.25 m.
const STEP_OUT_FLOORS: usize = 12_000;
/// With no floor outside the blast in reach, the one as far as it gets is
/// taken only if it is this much farther than where the body stands, metres.
const STEP_OUT_GAIN_M: f32 = 0.5;
/// How many floors outside a blast [`Tactics::step_out_routes`] plans a route to, at most.
const STEP_OUT_CANDIDATES: usize = 6;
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
/// [pit carry] Floors of the zones on all match round a carrier's stand its way home may cross ([`Tactics::carrier_pit`]), at
/// most: the carriers' queue's slice a poll (`carrier_ahead::POPS_A_POLL`, about 3 ms to find them), a disc of some 12 m round
/// the stand where all are such floors.
const CARRIER_PIT_FLOORS: usize = super::carrier_ahead::POPS_A_POLL;
/// [pit carry] A pit's floors lie within this walk of its stand, metres: the crossings' bound on a walk through zones on all
/// match ([`CROSS_MAX_M`]), one value for every map.
const CARRIER_PIT_WALK_M: f32 = CROSS_MAX_M;
/// [pit carry] What a pool's whole loss counts on a carrier's way home over its pit's floors ([`Tactics::carrier_pit`]), metres:
/// as the cheapest entry's ([`zone_search`](super::zone_search)), so the way leaves the zones where they hurt least, then is the
/// shortest.
const CARRIER_PIT_DAMAGE_M: f32 = 1_000.0;
/// [pit carry] Stands whose pits a match keeps ([`Tactics::carrier_pit`]), at most: the batteries' stands of a map.
const CARRIER_PITS_KEPT: usize = 32;

/// [sliced way-in] [`Tactics::route_all_match_ask`]'s answer.
#[derive(Debug)]
pub enum AllMatchAsk {
    /// The search ended: the route (none: no way), the asks it took and the floors it popped in all.
    Ended {
        route: Option<Route>,
        asks: u32,
        popped: usize,
    },
    /// It goes on at the next ask.
    Pending,
    /// Not kept: the team's slots are taken by its searches under way ([`ROUTE_ALL_MATCH_KEPT_TEAM`]), and its ask's floors did
    /// not end it (or, having tried once, it waits with no floors); it starts again once a slot is free or its share grows.
    Waiting,
}

/// [sliced way-in] A [`Tactics::route_all_match`] search under way: its ends (start, goal, side), the team that asked it, the
/// search, the asks so far and the floors they popped.
struct AllMatchSearch {
    ends: (NodeId, NodeId, Option<i32>),
    owner: u8,
    planning: path::Planning,
    asks: u32,
    popped: usize,
}

/// What [`Tactics::step_out_scan`] found.
struct StepOutScan {
    /// The floors outside the radius, in the order found.
    outside: Vec<NodeId>,
    /// The floor in reach farthest from the blast, and how far.
    farthest: Option<(NodeId, f32)>,
    /// How far the start is from the blast.
    start_far: f32,
}

/// [pit carry] Where a carrier's static way starts ([`Tactics::carrier_static_way`]).
#[derive(Clone)]
enum CarrierStart {
    /// On a floor the way may cross.
    Dry,
    /// In zones that never switch off: the floors of those zones round the stand the way may cross ([`Tactics::carrier_pit`]),
    /// sorted.
    Pit(Arc<[NodeId]>),
}

/// [pit carry] The carriers' ways home this match's searches made from a stand in zones on all match, for the ways' line:
/// found, with no way (no way out of the pit, or none home from it), the longest walk out of the pit, m; the carries from such
/// stands the bots' own pools refused (`carry_forecast`: at the fetch, at the take) and those taken at the take.
#[derive(Clone, Copy, Debug, Default)]
struct CarrierPits {
    out: u32,
    shut: u32,
    longest_m: f32,
    refused_fetch: u32,
    refused_take: u32,
    taken: u32,
}

/// [pit carry] The ways' line lists at most this many ways from pits (stand, side, walk out).
const CARRIER_PIT_WAYS_LISTED: usize = 24;
/// [pit carry] A place's pit carry verdict asked again within this many ms of its last ask is the same fetch or take
/// ([`Tactics::count_pit_carry`]).
const PIT_VERDICT_GAP_MS: u32 = 10_000;

/// [pit carry] What a stand's pit is kept by: the stand's floor, the side, the zones that never switch off
/// (`carrier_home::fixed_key`).
type PitKey = (NodeId, Option<i32>, u64);

/// [pit carry] A match's pits ([`Tactics::carrier_pit`]) by [`PitKey`] ([`CARRIER_PITS_KEPT`], the oldest out first), and what
/// the ways from pits found.
#[derive(Default)]
struct CarrierPitsKept {
    pits: Vec<(PitKey, CarrierStart)>,
    counts: CarrierPits,
    /// The first [`CARRIER_PIT_WAYS_LISTED`] ways searched from pits: the stand, the side, the walk out (m; none: no way).
    ways: Vec<(Vec3, Option<i32>, Option<f32>)>,
    /// [pit carry] Each place's last pit carry verdict counted ([`Tactics::count_pit_carry`]): the stand's floor, at the take,
    /// refused, and when it was last asked.
    verdicts: Vec<(super::view::Place, NodeId, bool, bool, u32)>,
}

/// Which floor [`Tactics::step_out_routes`] gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepOutPick {
    /// The nearest floor outside the radius by link distance, its route within reach.
    Nearest,
    /// A later one: the nearer floors' routes were longer than the reach.
    Later,
    /// None outside within reach by its route: the farthest floor in reach.
    Farthest,
}

/// [`Tactics::ledge_ahead`]: a ledge to jump up is looked for from this far
/// ahead of the stuck body …
const LEDGE_NEAR_M: f32 = 0.2;
/// … to this far (a stuck body stands at the ledge's face, a world is up to
/// 0.7 s old at the press), metres …
const LEDGE_FAR_M: f32 = 1.0;
/// … and this far to either side of its facing, metres.
const LEDGE_ASIDE_M: f32 = 0.4;

/// [`Tactics::floor_free_step`]: a point of the way has a floor under it when one is this near across, metres: a grid
/// cell's diagonal (0.25 m cells) and a little, so a point half a metre off a 0.10 m rail has none.
const FLOOR_STEP_NEAR_M: f32 = 0.3;
/// `Feel::arrive_m` as the bots' feel has it: a route's end is reached this near, metres. A way out of a zone ends clear
/// of it by more ([`super::tactics::EXIT_CLEAR_M`]).
pub(super) const ARRIVE_M: f32 = 0.6;
/// A way out ends at least this far from where it starts, metres: past the
/// motor's arrival distance, so the body really walks out.
const ESCAPE_MIN_M: f32 = 1.5;
/// [zone exit clear] The exit field's way out ([`Tactics::exit_of`]) ends on a floor no zone marks within this, metres
/// across: the motor's arrival radius ([`ARRIVE_M`]) and the half of a floor's spacing the feet are located
/// by. A body arrived at it stands on a floor no zone marks. The edge's own floor (one link out) was arrived at from the
/// last marked floor: Cologne batteries s1, 48 s at 0.25 m from it, on the zone's floor, its route walked each tick.
pub(super) const EXIT_CLEAR_M: f32 = ARRIVE_M + 0.2;
/// The ways out a body chooses from lie within this of the nearest, metres
/// of the way to them. GUESS: round a zone a few metres across, both sides
/// (the Cologne anomaly bench's comparison took 6).
const ESCAPE_BAND_M: f32 = 6.0;
/// Ways out are taken this far apart round a zone, metres. GUESS: a body's
/// width or two.
const ESCAPE_SPACING_M: f32 = 1.0;
/// A metre of the way out inside the zone weighs as this many metres of
/// the way on to the goal. GUESS (the bench's comparison took 3).
const ESCAPE_IN_WEIGHT: f32 = 3.0;
/// A body walks out of a zone at least this fast, m/s: a walk aiming
/// forward (`kin`: 3.18, rev 76).
const ESCAPE_WALK_MPS: f32 = 3.18;
/// A zone's hit a second is read at most this, of a body's health, where
/// ways out are compared by it ([`Tactics::escape`]): a zone the map file
/// gives no hit for is infinite (`Hazard::hit_per_s`).
const ESCAPE_HIT_CAP: f32 = 1.0;
/// The floors [`Tactics::live_exit_of`] looks over for the way out of a live field: most of a big map's, for a field
/// wider than [`ESCAPE_FLOORS`] reaches (it runs only when the escape search found nothing).
const LIVE_EXIT_FLOORS: usize = 100_000;
/// A zone whose hit a second is at most this, of a body's health (`[0, 1]`,
/// as `BodyView::health` and the zones' hits), may be walked on through to a
/// way out further on while on. GUESS: under a tenth of a body's health in a
/// crossing of 2 s. It was 5.0, as if in health points: every zone of the
/// maps but one (Mamayev Kurgan's 120 a second) was mild, those of 0.8-1.2
/// a second too, a body's death in about a second.
const MILD_HIT_PS: f32 = 0.05;

/// Whether a zone that hits `hit_per_s` a second is mild ([`MILD_HIT_PS`]).
fn mild(hit_per_s: f32) -> bool {
    hit_per_s <= MILD_HIT_PS
}
/// A held route is looked over this far ahead for zones it would meet on,
/// metres (GUESS: 3 s of a sprint, past the time a zone's prediction is
/// sure).
const HELD_AHEAD_M: f32 = 15.0;
/// ... at points this far apart along it, metres (two floors).
const HELD_STEP_M: f32 = 0.5;
/// A region of a zone's floors is tried at distances this far apart,
/// metres (0.4 s of a sprint, a tenth of [`PASS_MS`]).
const REGION_STEP_M: f32 = 2.0;
/// A sight ray's first hit this near a body is on the body, metres: on the
/// real maps the rays toward a container's use box stop on its faces (0.00
/// from the box, 2026-10-16 bench); this is for rounding.
const BODY_HIT_M: f32 = 0.1;
/// Fixed damage-zone rate (health/s; full health is 1.0) at or above which a zone kills fast enough
/// to warrant rim avoidance and extra lip-guard drop safety margin (`fire_dead_damage`, `death_damage_zone`, fatal pits).
const LETHAL_HIT_PS: f32 = 1.0;
/// Extra horizontal rim margin (m) around a fixed lethal damage zone's refused boundary
/// flagged in [`TacticsBase::near_lethal_zone`].
const LETHAL_RIM_M: f32 = 0.85;
/// Horizontal search radius (m) above a fixed lethal floor to catch drop-off links landing inside it.
const LETHAL_DROP_REACH_M: f32 = 1.5;

/// What one map's tactics hold for one hazard margin: the same for every
/// match on the map, so matches share it ([`Tactics::of`]). Read-only once
/// built; a match's own state (the anomalies' clocks, the human routes)
/// is in [`Tactics`].
pub struct TacticsBase {
    pub world: Arc<World>,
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

/// [exit fields at load] [`Tactics::exit_of`]'s fields by spawn rule ([`Tactics::spawn_ok`]: the side whose others' spawn areas
/// are refused, none when bound for their base), and how long they took to make (for the log).
#[derive(Default)]
struct ExitFields {
    fields: Vec<(Option<i32>, ExitField)>,
    built_ms: f32,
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

/// The past-fixed-zones regions and the zones they were made for
/// ([`Tactics::past_fixed_zones`]).
type PastFixed = (Vec<bool>, Arc<Vec<u64>>);

/// One map's tactics for a match: the shared [`TacticsBase`] and the
/// match's own hazard clocks and human routes.
pub struct Tactics {
    base: Arc<TacticsBase>,
    pub world: Arc<World>,
    pub hazards: Hazards,
    /// The routes humans took on this map and mode (play 17), on its
    /// floors; empty without `SRP_BOT_ROUTES`.
    pub routes: Vec<super::routes::HumanRoute>,
    /// The places humans spend time high on this map, put on its floors, and
    /// their share of alive time (V-S2b); empty without the table's keys.
    pub perches: Vec<super::routes::Perch>,
    pub perch_share: Option<super::routes::PerchShare>,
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
    pub escapes: super::escape::Board,
    /// The bushes a sight line crosses (`foliage.rs`); none without the file.
    pub foliage: Arc<super::foliage::Foliage>,
    /// The grass a sight line crosses (`grass.rs`); none without the file.
    pub grass: Arc<super::grass::Grass>,
    /// Whether the fight's side step is refused onto the band of a lip
    /// (`Tuning::aim.combat.clear_step_sees_lip`, [`Self::clear_step_for`]).
    pub clear_step_sees_lip: bool,
    /// The length of the client's use ray the bots count with, metres (the use stands, a take's or a put's reach, the
    /// press on the move): the match-wide `SenseTuning::use_ray_m`, which `Bots::tactics_ready` gives the match's tactics;
    /// [`mapdata::stands::USE_RAY_M`] (2.0, the client's compiled default) until then. The client runs with 1.80.
    pub use_ray_m: f32,
    /// What [`Self::shot_reaches`] answered, and the lines the pierce opened (the logs' counts).
    pub cover_tally: CoverTally,
    /// What the commander's gang-up cap counted (PR C item 20), by play.
    pub gang_tally: super::team::GangTally,
    /// [A395a] [`Self::band_way`]'s ways, the latest [`BAND_WAYS_KEPT`]: they depend on the map alone and the floor.
    band_ways: std::sync::Mutex<Vec<(NodeId, BandEnd, BandWay)>>,
    /// Per-match cache for [`Self::exposure_approach`] and [`Self::spot_exposure`]'s 12-bit sector masks.
    exposure_cache: std::sync::Mutex<ExposureCache>,
    /// Monotonic counter bumped in [`Self::set_routes`] so per-tick route-derived caches invalidate on replacement.
    routes_version: u64,
}

/// Per-match cache for flattened enemy approach points and 12-bit sector visibility masks used by [`Tactics::spot_exposure`].
#[derive(Default)]
struct ExposureCache {
    routes_fp: (usize, usize, u64),
    approaches: Vec<(i32, Arc<Vec<Vec3>>)>,
    masks: std::collections::HashMap<(NodeId, i32, u32, u32), u16>,
}

/// [A395a] The floors of the margin's band on the shortest way between a band floor and the floors out of every zone's
/// margin ([`Tactics::band_way`]), the band floor first; empty where none is found.
type BandWay = Arc<[NodeId]>;

/// [A395a] Which way a band way goes ([`Tactics::band_way`]): in to a route's goal on the band, or out from its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandEnd {
    In,
    Out,
}

/// [A395a] [`Tactics::band_way`] keeps this many ways: a match's goals and starts on the band are a handful.
const BAND_WAYS_KEPT: usize = 32;

/// [A395a] [`Tactics::band_way`] expands at most this many floors: a band is a metre wide round a zone and a zone's flat
/// top under it (the Vector Laboratory battery floor over its pit, about 100 m2: 1600 floors of 0.25 m).
const BAND_WAY_FLOORS: usize = 8192;

/// [A395a] The band floors a plain route may walk ([`Tactics::band_legs`]): the way out from its start and the way in to
/// its goal, each where that end is on the band.
pub struct BandLegs {
    ways: [Option<BandWay>; 2],
}

impl BandLegs {
    /// The floors of both ways.
    fn floors(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.ways.iter().flatten().flat_map(|way| way.iter().copied())
    }

    /// Whether `node` is a floor of either way.
    pub fn has(&self, node: NodeId) -> bool {
        self.ways.iter().flatten().any(|way| way.contains(&node))
    }

    /// Whether either way walks a floor of `region`.
    fn crosses(&self, regions: &Regions, region: u32) -> bool {
        self.ways.iter().flatten().any(|way| way.iter().any(|&node| regions.of(node) == region))
    }
}

/// [A395a] The route a body walking out of a zone's floors holds ([`Tactics::route_shut_ahead`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkRoute {
    /// The route it held when its walk out began: planned for the zones as they were then.
    Held,
    /// One planned since, from inside the zone (its search's start there, [`Tactics::escape`]).
    Planned,
}

/// How a body on floors routes keep off walks out of them ([`Tactics::zone_exit`]): the lines its walk tests may cross
/// the refused floors of their first stretch, within `reach` metres ([`Tactics::clear_line_leaving`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZoneExit {
    /// Out of a zone's floors: on the floors the marking hurts (the margin's under `Marking::Margin`, the client's
    /// capsule's under `Marking::Capsule`), or a dry island. Its lines cross any refused floor within the reach.
    Out { reach: f32 },
    /// [A395a] Off the margin's band (`Marking::Capsule`), where the client hurts no body: its lines cross only the
    /// floors a body may stand on (`Hazards::stand_allowed`), never one the zone hurts.
    Band { reach: f32 },
}

impl ZoneExit {
    /// How far the lines may cross the refused floors, metres.
    pub fn reach(self) -> f32 {
        match self {
            Self::Out { reach } | Self::Band { reach } => reach,
        }
    }
}

/// What [`Tactics::line_of_fire`] finds: whether the line is open to fire and the share of the bullet's damage that reaches its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub open: bool,
    pub share: f32,
}

/// The verdicts of [`Tactics::shot_reaches`] and the lines it opened where the solid mesh had shut them.
#[derive(Debug, Default)]
pub struct CoverTally {
    /// Asked with the cover tuning off (answered as sight).
    pub plain: std::sync::atomic::AtomicU64,
    /// A clear line.
    pub open_clear: std::sync::atomic::AtomicU64,
    /// Open through cover the solid mesh counts as a wall (`opened`): over the tuning's share reached.
    pub open_through: std::sync::atomic::AtomicU64,
    /// Shut: some of the damage reached, no more than the tuning's share.
    pub shut_partial: std::sync::atomic::AtomicU64,
    /// Shut: the bullet stopped.
    pub shut_stopped: std::sync::atomic::AtomicU64,
    /// The wall share's trace (client patch 175, `damage::wall_share`): the tests whose bullet crossed one face or
    /// more and was not stopped, and the share of the damage they kept (thousandths) summed: as the test left it, so a
    /// shut line's is where it gave up (at most the tuning's share).
    pub walled: std::sync::atomic::AtomicU64,
    pub walled_share_milli: std::sync::atomic::AtomicU64,
    /// The first [`COVER_EVENTS`] of `open_through`, drained by the bench's event file.
    events: std::sync::Mutex<Vec<CoverEvent>>,
    /// Hiding-spot queries weighed by the share that reaches (`CoverRule::spot_cost`) that found a spot.
    pub spot_weighed: std::sync::atomic::AtomicU64,
    /// Of those, the ones where the weighed best is not the spot the filter alone would have given first (the
    /// nearest by the base score that passes).
    pub spot_changed: std::sync::atomic::AtomicU64,
    /// The share (thousandths) that reaches the first spot the filter alone would have given, summed over `spot_weighed`.
    pub spot_share_filter_milli: std::sync::atomic::AtomicU64,
    /// The share (thousandths) that reaches the spot given, summed over `spot_weighed`.
    pub spot_share_weighed_milli: std::sync::atomic::AtomicU64,
    /// [A195] Spot lists ranked with an [`Exposure`] term; those whose best is not the best by height and nearness; the
    /// bearings (other than the anchor's) of the best by height and nearness, and of the best given, summed over the lists.
    pub exposure_lists: std::sync::atomic::AtomicU64,
    pub exposure_changed: std::sync::atomic::AtomicU64,
    pub exposure_other_filter: std::sync::atomic::AtomicU64,
    pub exposure_other_weighed: std::sync::atomic::AtomicU64,
    spot_events: std::sync::Mutex<Vec<SpotEvent>>,
    /// All of them, drained or not.
    pub events_seen: std::sync::atomic::AtomicU64,
    /// Those kept for the logs, drained or not ([`COVER_EVENTS`] at most).
    #[cfg(test)]
    events_kept: std::sync::atomic::AtomicU64,
}

/// A line the pierce opened: one note per event (`from` shoots at `to`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverEvent {
    pub from: Vec3,
    pub to: Vec3,
    /// The share of the damage that reaches, and the front faces it crossed.
    pub share: f32,
    pub crossed: u32,
}

/// A hiding spot the weighing changed: the spot the filter alone gives and the one given, and the share of the bullet
/// that reaches each (`around` is where the bot stands, `from` the enemy).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotEvent {
    pub around: Vec3,
    pub from: Vec3,
    pub filter: (Vec3, f32),
    pub weighed: (Vec3, f32),
}

/// Events kept for the logs per match.
#[cfg(test)]
const COVER_EVENTS: usize = 100;

/// Changed hiding spots kept for the logs per match.
const SPOT_EVENTS: usize = 300;

impl CoverTally {
    /// The events not yet drained.
    pub fn drain_events(&self) -> Vec<CoverEvent> {
        std::mem::take(&mut *self.events.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// The changed hiding spots not yet drained.
    pub fn drain_spot_events(&self) -> Vec<SpotEvent> {
        std::mem::take(&mut *self.spot_events.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// [`Tactics::exit_of`]'s field: each marked floor's way out.
type ExitField = Arc<std::collections::HashMap<NodeId, NodeId>>;

/// A key for [`Tactics::spots_kept`]: full `u32` tag (never truncated to 8 bits), side, and 4 m cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpotKey {
    tag: u32,
    side: u8,
    cell: [u16; 3],
}

impl std::ops::BitXor<u64> for SpotKey {
    type Output = u64;

    fn bitxor(self, rhs: u64) -> u64 {
        let bits = u64::from(self.tag) << 56
            | u64::from(self.side) << 48
            | u64::from(self.cell[0]) << 32
            | u64::from(self.cell[1]) << 16
            | u64::from(self.cell[2]);
        bits ^ u64::from(self.tag >> 8).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ rhs
    }
}

/// A list of [`Tactics::spots_kept`]: (key, kept until, the spots).
type KeptSpots = (SpotKey, u32, Arc<Vec<Vec3>>);

/// Maximum cold [`Tactics::spots_kept`] builds permitted per commander tick.
pub const SPOTS_KEPT_COLD_CAP_PER_TICK: usize = 4;

/// Scoped RAII guard for [`Tactics::spots_cold_cap_scope`]; restores the previous cap on drop.
pub struct SpotsColdScope<'a> {
    tactics: &'a Tactics,
    prev: Option<usize>,
}

impl Drop for SpotsColdScope<'_> {
    fn drop(&mut self) {
        *self.tactics.spots_cold_left.lock().unwrap_or_else(|e| e.into_inner()) = self.prev;
    }
}

/// How many of [`Tactics::walk_up_set`]'s sets are kept (each is a bit a floor of the
/// grid, a few hundred KB on the biggest map).
const WALK_UP_KEPT: usize = 128;
/// [bot traps] Why [`Tactics::gate_walk`] finds no gate to wait for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoGate {
    /// No way over the side's floors at all (or no floor at an end).
    NoWay,
    /// The first floor of the way the schedule does not open: why ([`Hazards::no_gate_why`]), and the soonest switch the
    /// boards know there.
    At { at: Vec3, why: &'static str, next_switch: Option<u32> },
}

/// [bot traps] [`Tactics::regions_reached`]'s sets kept.
const REACHED_KEPT: usize = 32;

/// [goal check] [`Tactics::search_rules_out`]'s sets kept: a bot asks about many goals from one floor at one clock (a play's
/// spots, one think), and a match has 16 bots.
const OPEN_FROM_KEPT: usize = 64;

/// [goal check] The key of [`Tactics::dry_parts`]: side, objective.
type DryPartsKey = (Option<i32>, bool);

/// [goal check] [`Tactics::dry_parts`]' labels: per region its part, none for a region no part holds.
type DryParts = Arc<Vec<Option<u32>>>;

/// [commander cost] [`Tactics::dry_reach`]'s sets: by start region, side and objective, made for the zones' marks (their
/// address) and for which zones switch, in the zones' order. Others are dropped when either differs.
#[derive(Default)]
struct DryReach {
    marks: usize,
    switches: Vec<bool>,
    sets: std::collections::HashMap<(u32, Option<i32>, bool), Arc<Vec<u64>>>,
}

/// [commander cost] [`Tactics::dry_reach`]'s sets kept at most.
const DRY_REACH_KEPT: usize = 4_096;

/// [goal check] [`Tactics::refusal_kept`]'s answers kept at most (all clocks).
const REFUSALS_KEPT: usize = 4_096;

/// [goal check] The key of [`Tactics::refusal_kept`]: start floor, goal floor, bot, clock, side, objective.
type RefusalKey = (NodeId, NodeId, usize, u32, Option<i32>, bool);

/// [goal check] The key of a set of [`Tactics::search_rules_out`]: start floor, clock, side, objective.
type OpenFromKey = (NodeId, u32, Option<i32>, bool);

/// [goal check] Which of the checks a plain route search makes before a floor is searched refuses its goal
/// ([`Tactics::search_rules_out`], `mapdata::regions::Regions::start_route_search_reaching`): it ends "the regions rule it out"
/// (`path::SearchEnd::Regions`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuledOut {
    /// The two floors lie in different pieces of the grid's links.
    Pieces,
    /// No floor the search lets through links into the goal: a goal inside a zone, or its floors in round it.
    Entry,
    /// No chain of regions the search lets through joins the start's region to the goal's: an island, an allowed goal floor
    /// that refused regions enclose (inside a zone's ring).
    Corridor,
}

impl RuledOut {
    pub fn word(self) -> &'static str {
        match self {
            Self::Pieces => "pieces",
            Self::Entry => "entry",
            Self::Corridor => "corridor",
        }
    }
}

/// [bot traps] [`Tactics::reach`]'s sets kept (a match's bots stand in a few strongly joined parts of the regions a side).
const REACHES_KEPT: usize = 64;

/// [bot traps] How a goal is reached from a start for a side ([`ReachFrom::way`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WayTo {
    /// No chain of planned links from the start to the goal off the other sides' spawn areas, with every zone off: no route
    /// search and no crossing ever finds one (both keep to planned links and the spawn rule; time, filters and the body's reach
    /// only shut more).
    Never,
    /// A way only across floors zones on all match mark ([`Hazards::fixed_at`]): a crossing's.
    CrossingOnly,
    /// A way with the zones that switch counted off and those on all match shut.
    Plain,
}

/// [bot traps] The regions a start's region reaches for a side and objective, a bit a region ([`Tactics::reach`]): `open`
/// entering only regions off the other sides' spawn areas (`Tactics::spawn_ok` on the region's middle: a region's floors share
/// their label, the spawn areas and the zones), `dry` those that no zone on all match marks too; and the regions that reach
/// `root` back by each rule, so that a start of the same strongly joined part (by both rules) reads the same sets.
struct ReachSets {
    side: Option<i32>,
    objective: bool,
    root: u32,
    open: Vec<u64>,
    open_back: Vec<u64>,
    dry: Vec<u64>,
    dry_back: Vec<u64>,
}

impl ReachSets {
    /// Whether a start in region `r` reads these sets: the root's own, or one that the root reaches and that reaches the root
    /// back by both rules (each set from `r` is then the root's).
    fn holds(&self, r: u32, side: Option<i32>, objective: bool) -> bool {
        self.side == side
            && self.objective == objective
            && (r == self.root
                || (region_bit(&self.open, r)
                    && region_bit(&self.open_back, r)
                    && region_bit(&self.dry, r)
                    && region_bit(&self.dry_back, r)))
    }
}

/// [bot traps] [`Tactics::reach`]'s kept sets and the zones on all match they were made for.
#[derive(Default)]
struct ReachKept {
    fixed: Vec<bool>,
    sets: Vec<Arc<ReachSets>>,
}

/// Whether region `r`'s bit is set in `bits`.
fn region_bit(bits: &[u64], r: u32) -> bool {
    bits.get(r as usize / 64).is_some_and(|word| word >> (r % 64) & 1 == 1)
}

/// [bot traps] A start's reach for a side ([`Tactics::reach`]): asks of its goals.
pub struct ReachFrom<'a> {
    tactics: &'a Tactics,
    sets: Arc<ReachSets>,
    /// The start's grid pocket (`WalkGrid::pocket_of`).
    pocket: Option<mapdata::grid::PocketId>,
}

impl ReachFrom<'_> {
    /// How `goal` is reached from the start. A goal in a shut pocket the start is not in is entered by no planned link
    /// (`WalkGrid::plans`). Else, by the regions: the goal is in a set when its region is, or a floor of the set links into it by a
    /// planned link (a search lets the goal in whatever its own floor), and for `dry` also when the band's walk in starts from
    /// one (`Tactics::band_way_from`: a route may walk a goal's band legs).
    pub fn way(&self, goal: NodeId) -> WayTo {
        let tactics = self.tactics;
        let (grid, regions) = (&tactics.world.grid, &tactics.base.regions);
        if grid.in_shut_pocket(goal) && grid.pocket_of(goal) != self.pocket {
            return WayTo::Never;
        }
        let inside = |set: &[u64]| {
            region_bit(set, regions.of(goal)) || grid.entered_from(goal, |b| grid.plans(b, goal) && region_bit(set, regions.of(b)))
        };
        if !inside(&self.sets.open) {
            return WayTo::Never;
        }
        let dry = &self.sets.dry;
        if inside(dry) || tactics.band_way_from(goal, |b| region_bit(dry, regions.of(b))) {
            WayTo::Plain
        } else {
            WayTo::CrossingOnly
        }
    }
}

/// [route shut] The bench's count of the route checks ([`Tactics::route_shut_ahead`]) that looked over a jump or drop leg by
/// its take-off and landing (test builds; logging only).
#[cfg(test)]
pub(crate) mod shut_flights {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    pub fn count() {
        COUNT.fetch_add(1, Relaxed);
    }
    pub fn counts() -> [u64; 1] {
        [COUNT.load(Relaxed)]
    }
}

/// [bot CPU] How many [`SoftNoWays`] a match keeps (a bot stuck asking keeps one; the oldest goes first).
const SOFT_NOWAYS_KEPT: usize = 8;

/// [bot CPU] The route searches with a soft part in their filter ([`RouteFilter::has_soft`]: the spots a body got stuck at, the
/// traps it noticed, a held threat's lanes, all shut) that ended over the whole grid with no way: by start, goal and the body's
/// reach, the floor test's answers on every floor the search tested ([`path::Exhausted`]). Such a search costs the whole grid
/// (290,000-520,000 floors on the bench's Mamayev and Chemical Plant cells, 70-200 ms), and the poll then searches through the
/// soft part and finds the way, so a bot standing there asks the same failing search again at its next ask (59 times in 31 s for
/// one bot of tdm m6 s2). The search asked again from the same start to the same goal with the same reach, unweighed, whose
/// floor test gives each of those floors the same answer, tests and expands the same floors and ends the same: it is answered
/// with no floor searched ([`path::plan_start_known`]). Any floor whose answer changed (a zone that switched, a spot or a trap
/// more or less, another side or objective) refuses it, and the search runs.
#[derive(Default)]
struct SoftNoWays(Vec<(SoftNoWayKey, path::Exhausted)>);

/// [`SoftNoWays`]' key: the start floor, the goal floor, and the body's reach.
#[derive(Clone, Copy, PartialEq)]
struct SoftNoWayKey {
    start: NodeId,
    goal: NodeId,
    reach: mapdata::Reach,
}

impl SoftNoWays {
    /// The key of a search with `filter`: none for a filter with no soft part, or a weighed one (a weight may shut a floor).
    fn key(start: NodeId, goal: NodeId, filter: &RouteFilter) -> Option<SoftNoWayKey> {
        // [held fail-fast] Not with walk steps shut: a kept search's floor tests do not say what its shut steps took out.
        (filter.has_soft() && !filter.weighs() && filter.walks().is_none()).then(|| SoftNoWayKey { start, goal, reach: filter.reach() })
    }

    /// The kept search of `key` whose every tested floor `allowed` answers the same; one that does not is dropped.
    fn known(&mut self, key: SoftNoWayKey, allowed: impl Fn(NodeId) -> bool) -> Option<&path::Exhausted> {
        let i = self.0.iter().position(|(k, _)| *k == key)?;
        if self.0[i].1.holds(&allowed) {
            return Some(&self.0[i].1);
        }
        #[cfg(test)]
        path::noway_memo::count(path::noway_memo::REFUSED, 1);
        self.0.remove(i);
        None
    }

    /// Keeps `exhausted` for `key`, in place of the one kept for it.
    fn keep(&mut self, key: SoftNoWayKey, exhausted: path::Exhausted) {
        #[cfg(test)]
        path::noway_memo::count(path::noway_memo::KEPT, 1);
        self.0.retain(|(k, _)| *k != key);
        if self.0.len() >= SOFT_NOWAYS_KEPT {
            self.0.remove(0);
        }
        self.0.push((key, exhausted));
    }
}

/// [bot CPU] The floors no zone always on shuts, in their strongly connected parts by the links the search plans
/// (`WalkGrid::plans`): the floors of a part reach each other, and a part reaches another only along [`Self::next`]. A floor such
/// a zone shuts is in none ([`Tactics::never_open_no_way`]).
pub struct NeverOpenParts {
    /// Per floor, its part; none for a floor a zone always on shuts.
    part: Vec<Option<u32>>,
    /// The parts each part's floors link into (the condensation's steps, each once): `next[from[p]..from[p + 1]]` for part `p`.
    from: Vec<u32>,
    next: Vec<u32>,
}

impl NeverOpenParts {
    fn build(grid: &WalkGrid, never: impl Fn(NodeId) -> bool) -> Self {
        let floors = grid.len();
        let shut: Vec<bool> = (0..floors as NodeId).map(&never).collect();
        // The planned links between open floors, by floor: `to[row[a]..row[a + 1]]`.
        let mut row: Vec<u32> = Vec::with_capacity(floors + 1);
        let mut to: Vec<NodeId> = Vec::new();
        row.push(0);
        for a in 0..floors as NodeId {
            if !shut[a as usize] {
                to.extend(grid.links(a).map(|(b, _)| b).filter(|&b| !shut[b as usize] && grid.plans(a, b)));
            }
            row.push(to.len() as u32);
        }
        // Tarjan's strongly connected parts, with its own stack of calls (a floor and its next link).
        let mut index: Vec<Option<u32>> = vec![None; floors];
        let mut low = vec![0u32; floors];
        let mut on_stack = vec![false; floors];
        let mut stack: Vec<NodeId> = Vec::new();
        let mut part: Vec<Option<u32>> = vec![None; floors];
        let (mut parts, mut next_index) = (0u32, 0u32);
        let mut calls: Vec<(NodeId, u32)> = Vec::new();
        for root in 0..floors as NodeId {
            if shut[root as usize] || index[root as usize].is_some() {
                continue;
            }
            index[root as usize] = Some(next_index);
            low[root as usize] = next_index;
            next_index += 1;
            stack.push(root);
            on_stack[root as usize] = true;
            calls.push((root, row[root as usize]));
            while let Some(&(v, e)) = calls.last() {
                if e < row[v as usize + 1] {
                    let top = calls.len() - 1;
                    calls[top].1 += 1;
                    let w = to[e as usize];
                    match index[w as usize] {
                        None => {
                            index[w as usize] = Some(next_index);
                            low[w as usize] = next_index;
                            next_index += 1;
                            stack.push(w);
                            on_stack[w as usize] = true;
                            calls.push((w, row[w as usize]));
                        }
                        Some(at) if on_stack[w as usize] => low[v as usize] = low[v as usize].min(at),
                        Some(_) => {}
                    }
                    continue;
                }
                calls.pop();
                if let Some(&(u, _)) = calls.last() {
                    low[u as usize] = low[u as usize].min(low[v as usize]);
                }
                if index[v as usize] == Some(low[v as usize]) {
                    while let Some(w) = stack.pop() {
                        on_stack[w as usize] = false;
                        part[w as usize] = Some(parts);
                        if w == v {
                            break;
                        }
                    }
                    parts += 1;
                }
            }
        }
        // The condensation: each part's steps into other parts, once each.
        let mut steps: Vec<(u32, u32)> = Vec::new();
        for a in 0..floors {
            let Some(pa) = part[a] else { continue };
            for &b in &to[row[a] as usize..row[a + 1] as usize] {
                if let Some(pb) = part[b as usize]
                    && pb != pa
                {
                    steps.push((pa, pb));
                }
            }
        }
        steps.sort_unstable();
        steps.dedup();
        let mut from = vec![0u32; parts as usize + 1];
        for &(p, _) in &steps {
            from[p as usize + 1] += 1;
        }
        for p in 0..parts as usize {
            from[p + 1] += from[p];
        }
        let next = steps.into_iter().map(|(_, q)| q).collect();
        Self { part, from, next }
    }

    /// The part of `node`; none for a floor a zone always on shuts (or one off the grid).
    fn part(&self, node: NodeId) -> Option<u32> {
        self.part.get(node as usize).copied().flatten()
    }

    /// The parts `part`'s floors link into.
    fn next(&self, part: u32) -> &[u32] {
        &self.next[self.from[part as usize] as usize..self.from[part as usize + 1] as usize]
    }
}

/// [bot CPU] The bench's counts of [`Tactics::never_open_no_way`] (test builds; logging only): the unbounded route searches it
/// answered, the parts' builds and their µs, and the keys its proofs walked.
#[cfg(test)]
pub(crate) mod never_open_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const PROVEN: usize = 0;
    pub const BUILDS: usize = 1;
    pub const BUILD_US: usize = 2;
    /// The keys the proofs walked.
    pub const WALKED: usize = 3;
    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub fn count(what: usize, n: u64) {
        COUNTS[what].fetch_add(n, Relaxed);
    }
    pub fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// [bot traps] The bench's counts of [`Tactics::reach`] (test builds; logging only): its sets made (four region floods) and
/// read again, and the goals [`Ctx::reachable`](super::plays::Ctx::reachable) refused as [`WayTo::Never`].
#[cfg(test)]
pub(crate) mod reach_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const FLOODS: usize = 0;
    pub const HITS: usize = 1;
    pub const REFUSED_NEVER: usize = 2;
    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    pub fn count(what: usize) {
        COUNTS[what].fetch_add(1, Relaxed);
    }
    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// [goal check] The plays' asks of [`Tactics::search_rules_out`] that it refused, by case ([`RuledOut`]), and those of them kept
/// for a crossing of zones (`Ctx::search_refuses`) (TEST ONLY: the bench's line).
#[cfg(test)]
pub(crate) mod goal_check_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
    pub fn count(why: super::RuledOut) {
        COUNTS[why as usize].fetch_add(1, Relaxed);
    }
    pub fn crossing() {
        COUNTS[3].fetch_add(1, Relaxed);
    }
    /// A play left at its new goal by `think` for it.
    pub fn left() {
        COUNTS[4].fetch_add(1, Relaxed);
    }
    /// Pieces, entry, corridor, kept for a crossing, plays left at their new goal.
    pub fn counts() -> [u64; 5] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// The point and radius a [`WalkUp`] was made for, as bits.
type WalkUpKey = [u32; 4];

/// A bit a floor of the grid, in place of a hash set (the profile of the spot lists: 92 % of a build was the walk-up search,
/// 6 ms of 5.2-5.7).
struct FloorBits(Vec<u64>);

impl FloorBits {
    fn new(floors: usize) -> Self {
        Self(vec![0; floors.div_ceil(64)])
    }

    /// Adds `node`; whether it was not in.
    fn insert(&mut self, node: NodeId) -> bool {
        let (word, bit) = (node as usize >> 6, 1u64 << (node & 63));
        let was = self.0[word] & bit != 0;
        self.0[word] |= bit;
        !was
    }

    fn contains(&self, node: NodeId) -> bool {
        self.0
            .get(node as usize >> 6)
            .is_some_and(|word| word >> (node & 63) & 1 == 1)
    }
}

/// [bot CPU] M4: the parts of the grid that the Walk links join, links taken both ways (the weak components): a walk over Walk links
/// never leaves its part, so a floor of another part is in no walk-up set from this one ([`Tactics::walk_up_has`]).
#[derive(Default)]
struct WalkParts {
    /// Per floor, its part's number (the least floor of the part).
    part: Vec<u32>,
    /// The parts.
    parts: usize,
    built_ms: f64,
}

impl WalkParts {
    fn build(grid: &mapdata::WalkGrid) -> Self {
        let started = std::time::Instant::now();
        let floors = grid.len();
        let mut up: Vec<u32> = (0..floors as u32).collect();
        fn root(up: &mut [u32], mut a: u32) -> u32 {
            while up[a as usize] != a {
                let next = up[up[a as usize] as usize];
                up[a as usize] = next;
                a = next;
            }
            a
        }
        for u in 0..floors as NodeId {
            for (v, kind) in grid.links(u) {
                if kind == mapdata::LinkKind::Walk {
                    let (a, b) = (root(&mut up, u), root(&mut up, v));
                    // The lesser floor leads: the numbers do not hang on the links' order.
                    match a.cmp(&b) {
                        std::cmp::Ordering::Less => up[b as usize] = a,
                        std::cmp::Ordering::Greater => up[a as usize] = b,
                        std::cmp::Ordering::Equal => {}
                    }
                }
            }
        }
        let mut parts = 0;
        for i in 0..floors as u32 {
            let r = root(&mut up, i);
            up[i as usize] = r;
            parts += usize::from(r == i);
        }
        Self { part: up, parts, built_ms: started.elapsed().as_secs_f64() * 1000.0 }
    }

    /// The part of `node` (a floor off the grid: a part of its own).
    fn of(&self, node: NodeId) -> u32 {
        self.part.get(node as usize).copied().unwrap_or(u32::MAX)
    }
}

/// The floors a walk up from a point gets to ([`Tactics::walk_up_has`]): the breadth-first search over the Walk links within the
/// radius ([`WALK_UP_MAX_FLOORS`] at most), run only as far as a question needs ([bot CPU] M4). A floor is in the set when the
/// search, in its order, comes to it; one in another part of the Walk links than the start's ([`WalkParts`]) never is, and is
/// answered with no search. The set is the whole search's, floor for floor, whenever and in whatever order it is asked.
pub(super) struct WalkUp(std::sync::Mutex<WalkUpSearch>);

/// [`WalkUp`]'s search, as far as it has gone.
enum WalkUpSearch {
    /// No floor at the start point: the set is empty.
    NoStart,
    /// From the start floor: the floors seen so far, and the queue (its first `head` taken).
    From { around: Vec3, radius: f32, part: u32, seen: FloorBits, queue: Vec<NodeId>, head: usize },
}

impl WalkUpSearch {
    /// Whether the search has more floors to take: not at the cap, and the queue not done (the whole search's own end).
    fn open(queue: &[NodeId], head: usize) -> bool {
        head < queue.len() && queue.len() < WALK_UP_MAX_FLOORS
    }
}

/// The label's bits for the sides' spawn areas.
const SPAWN_BITS: u32 = 8;

/// The version of what [`TacticsBase::build`] gives, in its key: raised
/// with any change that changes the tactics of a map (the hazard marks,
/// the spawn areas, the regions, the exits and the searches
/// they come from), so a stored base of the old build is never read for the new.
/// `the_base_and_its_digest_are_fixed` fails until then.
pub const TACTICS_ALGO: u32 = 5;

/// How many goal regions' distances [`Tactics::walk_estimate`] keeps: each is
/// one `f32` a region (823-4,477 on the offered maps, 3-18 KB), so at most
/// 9.2 MB a map, against 80 MB for all of them. [map tables] A map's, shared by its matches (128 a match before): a
/// match asked 269-316 goals (batt-m3-s11, batt-m4-s14 of the rev-75 data, 2026-11-29), and 205-222 of them were made
/// again after the 128 put them out.
pub const WALKS_MOST: usize = 512;

/// The kept distances to goal regions, oldest first out, and how often
/// they served ([`Tactics::walk_stats`]).
#[derive(Default)]
struct WalkCache {
    kept: std::collections::HashMap<u32, Arc<Vec<f32>>>,
    order: std::collections::VecDeque<u32>,
}

impl WalkCache {
    /// Keeps `walks` for `goal`, the oldest of more than `most` going out.
    fn keep(&mut self, goal: u32, walks: Arc<Vec<f32>>, most: usize) {
        if self.kept.insert(goal, walks).is_none() {
            self.order.push_back(goal);
            while self.order.len() > most {
                if let Some(old) = self.order.pop_front() {
                    self.kept.remove(&old);
                }
            }
        }
    }
}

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

/// What the walk cache has done: hits and misses, goals kept now, and the
/// bytes they hold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WalkStats {
    pub hits: u64,
    pub misses: u64,
    pub kept: usize,
    pub bytes: usize,
}

/// The grid's own A* over the regions' costs, in metres: the mean of its
/// length over the regions' sum, measured on School's walks to a battery a
/// storey up (1.10, 1.14, 1.00, 1.04, 1.18).
pub const REGION_WALK_FACTOR: f32 = 1.1;

/// The cost of a walk from each region to `goal` along the directed links:
/// a Dijkstra on the reversed graph, infinite where no way leads.
fn region_walks_to(regions: &Regions, goal: u32) -> Vec<f32> {
    use std::cmp::Reverse;
    let mut dist = vec![f32::INFINITY; regions.len()];
    dist[goal as usize] = 0.0;
    let mut heap = std::collections::BinaryHeap::new();
    heap.push(Reverse((0f32.to_bits(), goal)));
    while let Some(Reverse((bits, r))) = heap.pop() {
        let d = f32::from_bits(bits);
        if d > dist[r as usize] {
            continue;
        }
        for &p in regions.into(r) {
            let cost = regions
                .out(p)
                .iter()
                .filter(|&&(to, _)| to == r)
                .map(|&(_, cost)| cost)
                .fold(f32::INFINITY, f32::min);
            let next = d + cost;
            if next < dist[p as usize] {
                dist[p as usize] = next;
                heap.push(Reverse((next.to_bits(), p)));
            }
        }
    }
    dist
}

/// At most this many of the enemy's route points are cast to for one spot's exposure.
const EXPOSURE_POINTS: usize = 160;

/// [fix-team D5] One sample of a spot query, as [`Tactics::spots_samples`] judges it.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct SpotSample {
    pub stage: &'static str,
    /// The floor judged (a stage of a floor).
    pub at: Option<Vec3>,
    /// A probe with no floor at the anchor's height: the nearest floor's height over the anchor in the probe's column.
    pub column: Option<f32>,
}

/// What a spot is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotQuery {
    pub around: Vec3,
    pub min_m: f32,
    pub max_m: f32,
    /// The spot must see this point (from crouched eyes).
    pub sight_to: Option<Vec3>,
    /// The solid `sight_to` lies in (a container's box): a sight line that
    /// ends on it sees it ([`Tactics::sees_body`]).
    pub sight_body: Option<Shape>,
    /// The spot must be out of this point's sight (no clear line on the bullet mesh): will he see me there, so will he
    /// fire. Ambush spots, the way point of a flank.
    pub unseen_by: Option<Vec3>,
    /// The spot must be out of the fire of this point: no line a bullet of [`Self::cover`] reaches the spot by
    /// (crates, cars and thin walls are no cover). Hide spots, heal cover.
    pub out_of_fire_of: Option<Vec3>,
    /// The bullet [`Self::out_of_fire_of`] means (the bot's `Tuning::cover.rule()`); none: every surface is cover.
    pub cover: Option<CoverRule>,
    /// Prefer spots higher than `around` (by this weight per metre, up to
    /// [`HIGH_CREDIT_M`] of height).
    pub prefer_high: f32,
    /// Also look at the floors of the storeys above the one the ring is
    /// on, up to this many metres over `around` (0: only the floor the
    /// grid's [`WalkGrid::locate`] finds, which lies at most 2 m above it).
    /// Only with a `sight_to`: a spot up there must see the point.
    pub up_m: f32,
    /// Also look at the floors of the storeys under the ring's, down to this many metres under `around` (0: none).
    /// Only with a `sight_to`, as `up_m`.
    pub down_m: f32,
    /// [fix-team D5] A probe with no floor at the anchor's height (the grid's `locate`: 1.5 m under to 2 m over it) takes
    /// its column's floor nearest that height within this many metres over or under it (0: none). The ground round a held
    /// spot is not at the camper's height: of a job flank's samples round 135 real held spots on Rudnya, 51.5 % had no
    /// floor at it and every one of them a floor within 8 m in its column.
    pub column_m: f32,
    /// The bot's map side: the other side's spawn area is out.
    pub side: Option<i32>,
    /// Candidates sampled before the rays.
    pub samples: usize,
    /// Prefer spots the enemy's way does not see from many bearings ([`Exposure`]); none: the order is by height and nearness.
    pub exposure: Option<Exposure>,
}

impl SpotQuery {
    pub fn ring(around: Vec3, min_m: f32, max_m: f32) -> Self {
        Self {
            around,
            min_m,
            max_m,
            sight_to: None,
            sight_body: None,
            unseen_by: None,
            out_of_fire_of: None,
            cover: None,
            prefer_high: 0.0,
            up_m: 0.0,
            down_m: 0.0,
            column_m: 0.0,
            side: None,
            samples: 48,
            exposure: None,
        }
    }
}

/// A spot found, with its score (higher is better).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec3,
    pub node: NodeId,
    pub score: f32,
}

/// [F4] The objective contract of `world`'s map (`mapdata::objective::Contract::build`) at the client's use ray, with the take's
/// own eye heights and look-down stop (`plays::collect::contract_inputs`); each row logged once (the map's table).
fn objective_contract(world: &World) -> mapdata::objective::Contract {
    let stands = mapdata::UseStands::build_ray(
        world,
        mapdata::stands::EYE_STANDING,
        mapdata::stands::EYE_CROUCHED,
        mapdata::stands::USE_RAY_CLIENT_M,
    );
    let started = std::time::Instant::now();
    let contract = mapdata::objective::Contract::build(world, &stands, &super::plays::collect::contract_inputs());
    log::info!(
        "objective contract: {} rows on {} floors in {} ms",
        contract.rows.len(),
        world.grid.len(),
        started.elapsed().as_millis()
    );
    for row in &contract.rows {
        log::info!("objective contract: {}", row.line(&world.grid));
    }
    contract
}

impl TacticsBase {
    /// Builds them: the hazard marks, the floors' labels, the regions, the
    /// bases' exits, the walker walls. 0.15-0.3 s on the big maps on a fast
    /// machine (the walker walls as much again), so off the match loop.
    pub fn build(world: Arc<World>, marking: impl Into<Marking>) -> Self {
        let hazards = Hazards::build(&world, marking);
        let grid = &world.grid;
        // The zones' set in the high bits, the sides' spawn areas in the low.
        let mut labels: Vec<u32> = (0..grid.len() as NodeId)
            .map(|node| u32::from(hazards.set_of(node).baked()) << SPAWN_BITS)
            .collect();
        for spawn in &world.map.spawns {
            let bit = 1u32 << (spawn.team.clamp(0, SPAWN_BITS as i32 - 1));
            let p = spawn.position;
            let area = [
                p.x - SPAWN_AREA_M,
                p.z - SPAWN_AREA_M,
                p.x + SPAWN_AREA_M,
                p.z + SPAWN_AREA_M,
            ];
            for node in grid.floors_in(area) {
                if grid.position(node).distance_xz(p) < SPAWN_AREA_M {
                    labels[node as usize] |= bit;
                }
            }
        }
        let regions = Regions::build(grid, Some(&labels));
        let hot = mapdata::grid::HotIndex::for_grid(grid);
        // Only the spawn areas are read from here on: the zones' set is
        // the hazards' own.
        let spawn_areas = labels.iter().map(|&label| label as u8).collect();
        drop(labels);
        let walkable = walkable_from_spawns(&world);
        let near_lethal_zone = near_lethal_zones(&world, &hazards);
        let progress = progress::Progress::build(&world.grid, &regions, &world.map.spawns);
        let walker_walls = super::body::walker_walls(&world);
        let contract = objective_contract(&world);
        let mut base = Self {
            walker_walls,
            contract,
            world,
            hazards,
            exits: Vec::new(),
            spawn_areas,
            regions,
            hot,
            walkable,
            near_lethal_zone,
            progress,
            exit_fields: ExitFields::default(),
            walk_parts: WalkParts::default(),
            carrier_ways: Default::default(),
            dead_links: Default::default(),
            walks: Default::default(),
        };
        base.exit_fields = base.exit_fields();
        base.walk_parts = WalkParts::build(&base.world.grid);
        let sides: Vec<i32> = {
            let mut sides: Vec<i32> = base.world.map.spawns.iter().map(|s| s.team).collect();
            sides.sort_unstable();
            sides.dedup();
            sides
        };
        for side in sides {
            let exits = base.find_exits(side);
            base.exits.push((side, exits));
        }
        base
    }

    /// [exit fields at load] The exit fields of every spawn rule a match asks ([`ExitFields`]): none (bound for the others'
    /// base), and each map side. The edge field is made once and shared by the rules.
    fn exit_fields(&self) -> ExitFields {
        let started = std::time::Instant::now();
        let edge = self.exit_field_edge();
        let mut rules: Vec<Option<i32>> = vec![None];
        for spawn in &self.world.map.spawns {
            if !rules.contains(&Some(spawn.team)) {
                rules.push(Some(spawn.team));
            }
        }
        let fields = rules.into_iter().map(|rule| (rule, Arc::new(self.exit_field(rule, &edge)))).collect();
        ExitFields { fields, built_ms: started.elapsed().as_secs_f32() * 1000.0 }
    }

    /// [`Tactics::exit_of`]'s field for the spawn rule `rule` (the side whose others' spawn areas are refused, [`Tactics::spawn_ok`]):
    /// each marked floor's way out. [zone exit clear] To a floor clear of the zones and the refused spawn floors by
    /// [`EXIT_CLEAR_M`] ([`Self::exit_field_clear`]); where none is reached, the edge's own floor as before.
    fn exit_field(&self, rule: Option<i32>, edge: &std::collections::HashMap<NodeId, NodeId>) -> std::collections::HashMap<NodeId, NodeId> {
        let mut field = edge.clone();
        for (floor, out) in self.exit_field_clear(rule) {
            field.insert(floor, out);
        }
        field
    }

    /// [zone exit clear] Each marked floor's way out to a floor clear of the zones by [`EXIT_CLEAR_M`]: the floors no zone
    /// marks within it of a marked floor (by its links) are the zones' band, walked as the marked ones; the field is the
    /// breadth-first search inward from the floors past the band.
    fn exit_field_clear(&self, rule: Option<i32>) -> std::collections::HashMap<NodeId, NodeId> {
        let grid = &self.world.grid;
        let marked = |n: NodeId| self.hazards.set_of(n).baked() != 0;
        // Refused as an end: a zone's floor, or a spawn area the rule refuses (the field's end is any route's end).
        let refused = |n: NodeId| marked(n) || !spawn_ok_in(&self.spawn_areas, n, rule, false);
        // The band: the floors not refused within EXIT_CLEAR_M of a refused floor at its edge, by the links over them.
        let mut near: std::collections::HashSet<NodeId> = std::collections::HashSet::new();
        for a in (0..grid.len() as NodeId).filter(|&a| refused(a)) {
            if grid.links(a).all(|(b, _)| refused(b)) {
                continue;
            }
            let at = grid.position(a);
            let mut stack: Vec<NodeId> = grid.links(a).map(|(b, _)| b).filter(|&b| !refused(b)).collect();
            while let Some(b) = stack.pop() {
                if grid.position(b).distance_xz(at) > EXIT_CLEAR_M || !near.insert(b) {
                    continue;
                }
                stack.extend(grid.links(b).map(|(c, _)| c).filter(|&c| !refused(c)));
            }
        }
        let band = |n: NodeId| refused(n) || near.contains(&n);
        let mut field = std::collections::HashMap::new();
        let mut into: std::collections::HashMap<NodeId, Vec<NodeId>> = std::collections::HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        let mut floors: Vec<NodeId> = (0..grid.len() as NodeId).filter(|&a| refused(a)).collect();
        floors.extend(near.iter().copied());
        floors.sort_unstable();
        for &a in &floors {
            for (b, _) in grid.links(a) {
                if !grid.plans(a, b) {
                    continue;
                }
                if !band(b) {
                    if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                        entry.insert(b);
                        queue.push_back(a);
                    }
                } else {
                    into.entry(b).or_default().push(a);
                }
            }
        }
        while let Some(b) = queue.pop_front() {
            let out = field[&b];
            for &a in into.get(&b).map_or(&[][..], Vec::as_slice) {
                if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                    entry.insert(out);
                    queue.push_back(a);
                }
            }
        }
        field.retain(|&floor, _| marked(floor));
        field
    }

    /// The edge field: each marked floor's way out to the first unmarked floor (the field before [zone exit clear]).
    pub(super) fn exit_field_edge(&self) -> std::collections::HashMap<NodeId, NodeId> {
        let grid = &self.world.grid;
        let marked = |n: NodeId| self.hazards.set_of(n).baked() != 0;
        let mut field = std::collections::HashMap::new();
        // The marked floors each marked floor is a link from.
        let mut into: std::collections::HashMap<NodeId, Vec<NodeId>> =
            std::collections::HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        for a in (0..grid.len() as NodeId).filter(|&a| marked(a)) {
            for (b, _) in grid.links(a) {
                if !grid.plans(a, b) {
                    continue;
                }
                if !marked(b) {
                    if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                        entry.insert(b);
                        queue.push_back(a);
                    }
                } else {
                    into.entry(b).or_default().push(a);
                }
            }
        }
        while let Some(b) = queue.pop_front() {
            let out = field[&b];
            for &a in into.get(&b).map_or(&[][..], Vec::as_slice) {
                if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                    entry.insert(out);
                    queue.push_back(a);
                }
            }
        }
        field
    }

    /// [exit fields at load] The exit fields' rules and the ms they took to make (for the log).
    pub fn exit_fields_line(&self) -> String {
        let floors: usize = self.exit_fields.fields.iter().map(|(_, f)| f.len()).sum();
        format!(
            "exit fields: {} rules, {} floor answers, made in {:.0} ms; walk-up parts: {} over {} floors, made in {:.0} ms",
            self.exit_fields.fields.len(),
            floors,
            self.exit_fields.built_ms,
            self.walk_parts.parts,
            self.walk_parts.part.len(),
            self.walk_parts.built_ms
        )
    }

    /// The marking it was built for ([`Marking`]).
    pub fn marking(&self) -> Marking {
        self.hazards.marking
    }

    /// [NV3] The map's list of links dead in earlier matches, as the server's store keeps it for the map (`maps::Cache::dead_links`,
    /// by [`Self::key`]): this base's matches take it and write to it in place of a list of the base's own.
    pub fn keep_dead_links(&mut self, list: super::dead_links::MapList) {
        self.dead_links = list;
    }

    /// The key of the base built for `margin` from the map file whose
    /// bytes digest to `map_file` (`mapdata::digest::Digest::bytes`: the
    /// map's zones, anomalies and spawns) on the grid of `grid_key`
    /// (`mapdata::grid_key`, of the triangles as this machine placed them:
    /// a base is never read onto another grid).
    pub fn key(map_file: u64, grid_key: u64, marking: impl Into<Marking>) -> u64 {
        let mut digest = mapdata::digest::Digest::new();
        digest.u32(TACTICS_ALGO);
        digest.u64(map_file);
        digest.u64(grid_key);
        marking.into().digest_into(&mut digest);
        digest.f32(SPAWN_AREA_M);
        digest.u32(SPAWN_BITS);
        digest.u32(PASS_MS);
        digest.finish()
    }

    /// Writes the base to `path` as the base of `key` (`mapdata::built`).
    pub fn write(&self, path: &std::path::Path, key: u64) -> Result<(), mapdata::Error> {
        mapdata::built::write(
            path,
            mapdata::built::TACTICS_MAGIC,
            key,
            self.digest(),
            |out| {
                self.hazards.marks().write_body(out)?;
                out.plain(&self.spawn_areas, |&bits| [bits])?;
                self.regions.write_body(out)?;
                out.plain(&self.walkable, |&bits| bits.to_le_bytes())?;
                out.plain(&self.exits, |(side, exits)| {
                    let mut bytes = [0u8; 8];
                    bytes[..4].copy_from_slice(&side.to_le_bytes());
                    bytes[4..].copy_from_slice(&(exits.len() as u32).to_le_bytes());
                    bytes
                })?;
                let points: Vec<Vec3> = self.exits.iter().flat_map(|(_, e)| e).copied().collect();
                out.plain(&points, |p| {
                    let mut bytes = [0u8; 12];
                    for (chunk, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip([p.x, p.y, p.z]) {
                        *chunk = v.to_bits().to_le_bytes();
                    }
                    bytes
                })
            },
        )
    }

    /// Reads the base of `key` on `world` (built for `margin`) that
    /// [`Self::write`] wrote: the zones are the world's own, the rest is
    /// read, checked index by index and then by the digest.
    pub fn read(
        path: &std::path::Path,
        key: u64,
        world: Arc<World>,
        marking: impl Into<Marking>,
    ) -> Result<Self, mapdata::Error> {
        let marking = marking.into();
        let zones = Hazards::zones_of(&world);
        let floors = world.grid.len();
        mapdata::built::read(
            path,
            mapdata::built::TACTICS_MAGIC,
            key,
            |input| {
                let marks = HazardMarks::read_body(input, floors, zones.len())?;
                let spawn_areas: Vec<u8> = input.plain(|[bits]: [u8; 1]| bits)?;
                let regions = Regions::read_body(input, floors)?;
                let walkable: Vec<u64> = input.plain(u64::from_le_bytes)?;
                let sides: Vec<(i32, u32)> = input.plain(|bytes: [u8; 8]| {
                    let (side, count) = bytes.split_at(4);
                    (
                        i32::from_le_bytes(side.try_into().expect("4 bytes")),
                        u32::from_le_bytes(count.try_into().expect("4 bytes")),
                    )
                })?;
                let points: Vec<Vec3> = input.plain(|bytes: [u8; 12]| {
                    let v = bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|chunk| f32::from_bits(u32::from_le_bytes(*chunk)))
                        .collect::<Vec<_>>();
                    Vec3::new(v[0], v[1], v[2])
                })?;
                let total: u64 = sides.iter().map(|&(_, count)| u64::from(count)).sum();
                if spawn_areas.len() != floors
                    || walkable.len() != floors.div_ceil(64)
                    || total != points.len() as u64
                {
                    return Err("tactics out of range".into());
                }
                let mut rest = points.as_slice();
                let exits = sides
                    .into_iter()
                    .map(|(side, count)| {
                        let (exits, after) = rest.split_at(count as usize);
                        rest = after;
                        (side, exits.to_vec())
                    })
                    .collect();
                let progress = progress::Progress::build(&world.grid, &regions, &world.map.spawns);
                let walker_walls = super::body::walker_walls(&world);
                let contract = objective_contract(&world);
                let hot = mapdata::grid::HotIndex::for_grid(&world.grid);
                let hazards = Hazards::with_marks(zones, Arc::new(marks), marking);
                let near_lethal_zone = near_lethal_zones(&world, &hazards);
                let mut base = Self {
                    walker_walls,
                    contract,
                    world,
                    hazards,
                    exits,
                    spawn_areas,
                    regions,
                    hot,
                    walkable,
                    near_lethal_zone,
                    progress,
                    exit_fields: ExitFields::default(),
                    walk_parts: WalkParts::default(),
                    carrier_ways: Default::default(),
                    dead_links: Default::default(),
                    walks: Default::default(),
                };
                base.exit_fields = base.exit_fields();
                base.walk_parts = WalkParts::build(&base.world.grid);
                Ok(base)
            },
            Self::digest,
        )
    }

    /// The progress of each region: two floods of the walk grid, made with
    /// the base (shared by the map's matches).
    fn progress(&self) -> &progress::Progress {
        &self.progress
    }

    /// Bytes held, beyond the world (the walker walls when they are not the world's sight tree).
    pub fn memory_bytes(&self) -> usize {
        let walker_walls = if Arc::ptr_eq(&self.walker_walls, &self.world.sight) { 0 } else { self.walker_walls.memory_bytes() };
        walker_walls
            + self.contract.rows.len() * std::mem::size_of::<mapdata::objective::Row>()
            + self.hazards.marks().memory_bytes()
            + self.spawn_areas.len()
            + self.regions.memory_bytes()
            + self.hot.hot_bytes()
            + self.walkable.len() * 8
            + self.near_lethal_zone.len() * 8
            + self.walk_parts.part.len() * 4
            + self
                .exits
                .iter()
                .map(|(_, exits)| exits.len() * 12)
                .sum::<usize>()
    }

    /// What the tactics answer, as one number (`mapdata::digest`): the
    /// zones, their marks, the spawn areas, the regions, the walkable
    /// floors and the exits.
    /// Equal digests, equal answers.
    pub fn digest(&self) -> u64 {
        let mut digest = mapdata::digest::Digest::new();
        self.hazards.marking.digest_into(&mut digest);
        digest.u32(self.hazards.pass_ms);
        digest.len(self.hazards.zones.len());
        for zone in &self.hazards.zones {
            digest.len(zone.zone);
            for v in [zone.centre.x, zone.centre.y, zone.centre.z] {
                digest.f32(v);
            }
        }
        self.hazards.marks().digest_into(&mut digest);
        digest.len(self.spawn_areas.len());
        self.spawn_areas
            .iter()
            .for_each(|&bits| digest.u32(u32::from(bits)));
        self.regions.digest_into(&mut digest);
        digest.len(self.walkable.len());
        self.walkable.iter().for_each(|&bits| digest.u64(bits));
        digest.len(self.exits.len());
        for (side, exits) in &self.exits {
            digest.u32(*side as u32);
            digest.len(exits.len());
            for exit in exits {
                for v in [exit.x, exit.y, exit.z] {
                    digest.f32(v);
                }
            }
        }
        digest.finish()
    }

    /// [`Tactics::exits`].
    pub fn exits(&self, side: i32) -> &[Vec3] {
        self.exits
            .iter()
            .find(|(s, _)| *s == side)
            .map_or(&[], |(_, exits)| exits.as_slice())
    }

    /// [`Tactics::walkable`].
    fn walkable(&self, node: NodeId) -> bool {
        self.walkable
            .get(node as usize / 64)
            .is_some_and(|bits| bits >> (node % 64) & 1 == 1)
    }

    /// [`Tactics::near_lethal_zone`].
    fn near_lethal_zone(&self, node: NodeId) -> bool {
        self.near_lethal_zone
            .get(node as usize / 64)
            .is_some_and(|bits| bits >> (node % 64) & 1 == 1)
    }

    /// [`Tactics::in_spawn_area`].
    fn in_spawn_area(&self, point: Vec3, side: Option<i32>) -> bool {
        self.world
            .map
            .spawns
            .iter()
            .filter(|spawn| side.is_none_or(|side| spawn.team == side))
            .any(|spawn| spawn.position.distance_xz(point) < SPAWN_AREA_M)
    }

    fn find_exits(&self, side: i32) -> Vec<Vec3> {
        let map = &self.world.map;
        let ours: Vec<Vec3> = map
            .spawns
            .iter()
            .filter(|s| s.team == side)
            .map(|s| s.position)
            .collect();
        let theirs: Vec<Vec3> = map
            .spawns
            .iter()
            .filter(|s| s.team != side)
            .map(|s| s.position)
            .collect();
        let Some(target) = centroid(&theirs) else {
            return Vec::new();
        };
        let mut exits: Vec<Vec3> = Vec::new();
        for spawn in ours.iter().step_by(ours.len().div_ceil(6).max(1)) {
            // The whole grid's search, the very cheapest way (once a map).
            let grid = &self.world.grid;
            let Some(route) = grid
                .locate(*spawn, 1.5)
                .zip(grid.locate(target, LOCATE_M))
                .and_then(|(from, to)| {
                    // Every zone counts as active here: no anomalies are
                    // attached to the base.
                    path::plan_where(grid, from, to, |node| self.hazards.allowed(node, 0))
                })
            else {
                continue;
            };
            // The first point 30-60 m along that is out of every spawn area.
            let mut s = 30.0;
            while s <= 60.0_f32.min(route.length()) {
                let point = route.point_at(s);
                if !self.in_spawn_area(point, None) {
                    if exits.iter().all(|e| e.distance_xz(point) > 10.0) {
                        exits.push(point);
                    }
                    break;
                }
                s += 5.0;
            }
        }
        exits
    }
}

impl Tactics {
    /// A match's tactics, built for it alone ([`TacticsBase::build`]).
    pub fn new(world: Arc<World>, marking: impl Into<Marking>) -> Self {
        Self::of(Arc::new(TacticsBase::build(world, marking)))
    }

    /// A match's tactics on a shared base: its own copy of the zones (the
    /// marks stay shared), no routes yet.
    /// [F4] The map's objective contract (`TacticsBase::contract`).
    pub fn contract(&self) -> &mapdata::objective::Contract {
        &self.base.contract
    }

    /// The map's walker walls (`TacticsBase::walker_walls`), for the tracker's jump arc.
    pub fn walker_walls(&self) -> Arc<RayTree> {
        self.base.walker_walls.clone()
    }

    /// [fix-team trap ray] What a trap's release ray meets (`traps::client_landing`): the map's walker objects, the same tree
    /// as [`Self::walker_walls`]. The client casts it with group 0x404 / mask 0x202 (`get_visible_place_transform` 0x306490,
    /// pushed at 0x3064B6), which meets an object when `cgroup & 0x202` and `cmask & 0x404`, and refuses a hit in group 0x200
    /// (0x306598). The 16 offered map files' placements are 0x2/0x4, 0xA/0x14 and 0x8/0x10 only, so the ray meets exactly
    /// the walker's objects there, never the bullet-only ones the sight tree has (PROVEN). Not checked: a map object that
    /// neither body meets, which the map files leave out, in group 0x2 with mask 0x400 and no 0x4.
    pub fn trap_mesh(&self) -> &RayTree {
        &self.base.walker_walls
    }

    /// [exit fields at load] The base's exit fields line ([`TacticsBase::exit_fields_line`]).
    pub fn base_exit_fields_line(&self) -> String {
        self.base.exit_fields_line()
    }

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

    pub fn base(&self) -> &Arc<TacticsBase> {
        &self.base
    }

    /// [NV3] The map's list of the links dead in its earlier matches (`TacticsBase::dead_links`), shared by its matches.
    pub fn dead_links_known(&self) -> super::dead_links::MapList {
        self.base.dead_links.clone()
    }

    /// Monotonic version of [`Self::routes`] (bumped by [`Self::set_routes`]).
    pub(crate) fn routes_version(&self) -> u64 {
        self.routes_version
    }

    /// The human routes of this map and mode, put on its floors; a route
    /// left with no point is dropped.
    pub fn set_routes(&mut self, routes: Vec<super::routes::HumanRoute>) {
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
    pub fn set_perches(&mut self, perches: Vec<super::routes::Perch>, share: Option<super::routes::PerchShare>) {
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
    pub fn routes_of(&self, side: i32) -> impl Iterator<Item = &super::routes::HumanRoute> {
        self.routes.iter().filter(move |route| route.team == side)
    }

    /// Whether a walk from a spawn gets to `node` (any link, every zone
    /// off): bots are only ever on such floors, so a goal elsewhere has no
    /// way.
    pub fn walkable(&self, node: NodeId) -> bool {
        self.base.walkable(node)
    }

    /// Whether `node` lies within [`LETHAL_RIM_M`] of a fixed lethal damage zone (`rate_per_s >= 1.0`)
    /// or on a rim/drop-off landing inside one. O(1) bitset lookup.
    pub fn near_lethal_zone(&self, node: NodeId) -> bool {
        self.base.near_lethal_zone(node)
    }

    /// Whether a walk from a spawn gets to `node` over floors no zone that
    /// is on all match marks ([`Hazards::fixed_at`]; the zones that switch
    /// count as off): no route to any other floor is ever found this
    /// match, whatever the clock (a battery in a pocket ringed by toxic
    /// ground: level_01's, level_03's). Walked on the regions (their
    /// labels hold the zones, so a region is shut whole or not at all, and
    /// a way between floors is one between their regions,
    /// `mapdata::regions`): a few thousand, well under a millisecond, made
    /// for the zones' controls and again only if they change.
    pub fn past_fixed_zones(&self, node: NodeId) -> bool {
        let region = self.base.regions.of(node) as usize;
        self.past_fixed_regions()
            .get(region / 64)
            .is_some_and(|bits| bits >> (region % 64) & 1 == 1)
    }

    fn past_fixed_regions(&self) -> Arc<Vec<u64>> {
        let mut cache = self
            .past_fixed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((made_for, bits)) = cache.as_ref()
            && made_for.len() == self.hazards.zones.len()
            && made_for
                .iter()
                .zip(&self.hazards.zones)
                .all(|(&fixed, zone)| fixed != zone.switches())
        {
            return bits.clone();
        }
        let fixed = self.hazards.fixed_zones();
        let regions = &self.base.regions;
        let grid = &self.world.grid;
        let mut bits = vec![0u64; regions.len().div_ceil(64)];
        let mut queue: Vec<u32> = Vec::new();
        let mark = |bits: &mut Vec<u64>, queue: &mut Vec<u32>, r: u32| {
            let (word, bit) = (r as usize / 64, r % 64);
            if bits[word] >> bit & 1 == 0 {
                bits[word] |= 1 << bit;
                queue.push(r);
            }
        };
        for spawn in &self.world.map.spawns {
            if let Some(node) = grid.locate(spawn.position, 1.5) {
                mark(&mut bits, &mut queue, regions.of(node));
            }
        }
        if bits.iter().all(|&w| w == 0) {
            bits.iter_mut().for_each(|w| *w = u64::MAX);
        }
        while let Some(a) = queue.pop() {
            for &(b, _) in regions.out(a) {
                if !self.hazards.fixed_at(regions.middle(b)) {
                    mark(&mut bits, &mut queue, b);
                }
            }
        }
        let bits = Arc::new(bits);
        *cache = Some((fixed, bits.clone()));
        bits
    }

    /// Whether `node` is a dry island: a floor a walk from a spawn gets to and back from (no grid pocket: those are
    /// `escape.rs`'s), that no zone on all match marks, and that no walk from a spawn gets to without crossing one's floors
    /// ([`Self::past_fixed_zones`]). No route leads off it: the planner keeps off such zones, and a crossing does not walk a
    /// floor zones that switch mark too (School's fruit cloud, levels 2-5 nested). Floors no walk reaches (roofs, the
    /// ground past the map's edge: 43 of Vector Laboratory's 124,702 floors past its zones are reached) are not islands.
    pub fn dry_island(&self, node: NodeId) -> bool {
        let grid = &self.world.grid;
        grid.reached(node) && !grid.in_pocket(node) && !self.hazards.fixed_at(node) && !self.past_fixed_zones(node)
    }

    /// [`Self::dry_island`] with `Tuning::hazard.leave_islands` on: a floor no way out of zones ends on, and one a body walks
    /// off over the ring ([`Self::zone_exit`], `drive`'s escape).
    pub fn on_island(&self, node: NodeId) -> bool {
        self.island_test()(node)
    }

    /// [`Self::on_island`] for many floors: the regions read once.
    fn island_test(&self) -> impl Fn(NodeId) -> bool + '_ {
        let bits = self.past_fixed_regions();
        let grid = &self.world.grid;
        move |node| {
            let region = self.base.regions.of(node) as usize;
            grid.reached(node)
                && !grid.in_pocket(node)
                && !self.hazards.fixed_at(node)
                && !bits.get(region / 64).is_some_and(|word| word >> (region % 64) & 1 == 1)
        }
    }

    /// [map tables] The walk cache's and the walk-up sets' trace (TEST ONLY: the bench's line): the goals missed, made again
    /// after their eviction, their Dijkstras' thread CPU, the first goals missed (a floor of the goal region); the walk-up
    /// sets made, served, evicted, made again after their eviction, floors grown, distinct keys and the first anchors.
    #[cfg(test)]
    pub fn map_tables_line(&self) -> String {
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

    /// What the walk cache has done so far.
    pub fn walk_stats(&self) -> WalkStats {
        let cache = self.base.walks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        WalkStats {
            hits: self.walk_hits.load(std::sync::atomic::Ordering::Relaxed),
            misses: self.walk_misses.load(std::sync::atomic::Ordering::Relaxed),
            kept: cache.kept.len(),
            bytes: cache.kept.values().map(|w| w.len() * 4).sum(),
        }
    }

    /// The walk from floor `from` to floor `to` in metres, over the
    /// regions' directed links (a drop is short one way and long the
    /// other), times [`REGION_WALK_FACTOR`]: coarse (a region is a block of
    /// 32 cells), for telling a battery a storey up from one on the ground,
    /// not for a route. `None`: no way over the regions.
    pub fn walk_estimate(&self, from: NodeId, to: NodeId) -> Option<f32> {
        let regions = &self.base.regions;
        let goal = regions.of(to);
        let known = self.base.walks.lock().unwrap_or_else(std::sync::PoisonError::into_inner).kept.get(&goal).cloned();
        let asks = if known.is_some() { &self.walk_hits } else { &self.walk_misses };
        asks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Worked out with nothing locked, then kept.
        #[cfg(test)]
        let cpu_from = known.is_none().then(|| {
            let mut t = self.map_tables_trace.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if t.walk_missed.len() < TRACED && !t.walk_missed.contains(&goal) {
                t.walk_missed.push(goal);
            }
            if t.walk_goals.contains(&goal) {
                t.walk_remade += 1;
            } else {
                t.walk_goals.push(goal);
            }
            super::cpu_time::thread()
        });
        let walks = known.unwrap_or_else(|| {
            let made = Arc::new(region_walks_to(regions, goal));
            #[cfg(test)]
            if let Some(from) = cpu_from {
                let mut t = self.map_tables_trace.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                t.walk_cpu_ns += super::cpu_time::thread().saturating_sub(from).as_nanos() as u64;
            }
            let mut cache = self.base.walks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            cache.keep(goal, made.clone(), WALKS_MOST);
            made
        });
        let d = walks[regions.of(from) as usize];
        d.is_finite().then_some(d * REGION_WALK_FACTOR)
    }

    /// Whether a walk over the regions from `from`'s to `to`'s gets there
    /// with the regions zones on all match mark shut ([`Hazards::fixed_at`],
    /// as [`Self::past_fixed_zones`]) but those `open` gives open, off another
    /// side's spawn area: a crossing of such zones is then the only way
    /// (`crossing::wanted`). Not when it gets there with them shut too (the
    /// plain search failed for something else), nor when it does not with
    /// them open. A few thousand regions at most; the walk with them shut is the start region's kept set
    /// ([`Self::dry_reach`]), the walk with them open is made each time (it reads the body's `open`).
    ///
    /// A goal whose own floor such a zone marks is not reached with them shut, however near: the plain search refuses that
    /// floor as any other, while the walk over the regions lets the goal's region in whatever its floors (Chemical Plant's
    /// battery 0, match 1f52a49c of 2026-11-22: from the dry edge 5 m off, every take of the team ended "no way to its
    /// goal", "the regions rule it out", no crossing's search asked, while that search finds a 5.7 m way).
    /// Then only a crossing that may walk the goal's floor (`open`) gets there.
    pub fn only_across_fixed(
        &self,
        from: NodeId,
        to: NodeId,
        side: Option<i32>,
        objective: bool,
        open: impl Fn(NodeId) -> bool,
    ) -> bool {
        let regions = &self.base.regions;
        let (start, goal) = (regions.of(from), regions.of(to));
        let reach = |pass: &dyn Fn(NodeId) -> bool| {
            let mut seen = vec![false; regions.len()];
            seen[start as usize] = true;
            let mut queue = vec![start];
            while let Some(a) = queue.pop() {
                if a == goal {
                    return true;
                }
                for &(b, _) in regions.out(a) {
                    let middle = regions.middle(b);
                    if !seen[b as usize]
                        && (b == goal || (self.spawn_ok(middle, side, objective) && pass(middle)))
                    {
                        seen[b as usize] = true;
                        queue.push(b);
                    }
                }
            }
            false
        };
        let opened = |middle: NodeId| !self.hazards.fixed_at(middle) || open(middle);
        if self.hazards.fixed_at(to) {
            return open(to) && reach(&opened);
        }
        let dry = self.dry_reach(start, side, objective);
        dry[goal as usize / 64] >> (goal % 64) & 1 == 0 && reach(&opened)
    }

    /// [commander cost] The regions [`Self::only_across_fixed`]'s walk with the zones on all match shut gets to from region
    /// `start`, for a body of map side `side` (bound for their base if `objective`), a bit a region: `start`, the regions it
    /// passes through (off another side's spawn area, [`Self::spawn_ok`], and no zone on all match marking the middle,
    /// [`Hazards::fixed_at`]), and every region a link out of those leads to (the walk lets a goal in whatever its floors).
    /// The walk got to region `goal` exactly when its bit is set: it pops `start` and each region it passes, and pushes a
    /// region a link out of one leads to when that region is the goal or one it passes.
    ///
    /// Kept for the match by start, side and objective: the set reads the regions and the spawn areas (the base's, made
    /// once), the zones' baked marks (an `Arc` only [`Hazards::with_marks`] sets) and which zones switch
    /// ([`Hazard::switches`]: each zone's control, which only [`Hazards::attach`] sets), and no clock. The kept sets are
    /// dropped when the marks or the zones' switching differ from those they were made with (a test's attach after its
    /// first asks). Why: the plays' goal check (`Ctx::search_refuses`) asks `crossing::wanted` twice a refused goal, and
    /// each made this walk again; the bench's level_03 Batteries spent 22 ms a second of play in them (2026-12-11).
    ///
    /// [`Hazard::switches`]: super::hazards::Hazard::switches
    fn dry_reach(&self, start: u32, side: Option<i32>, objective: bool) -> Arc<Vec<u64>> {
        let marks = std::ptr::from_ref(self.hazards.marks()) as usize;
        let made_for = |kept: &DryReach| {
            kept.marks == marks && kept.switches.iter().copied().eq(self.hazards.zones.iter().map(|z| z.switches()))
        };
        let key = (start, side, objective);
        {
            let kept = self.dry_reach.lock().unwrap_or_else(|e| e.into_inner());
            if made_for(&kept)
                && let Some(set) = kept.sets.get(&key)
            {
                return set.clone();
            }
        }
        let regions = &self.base.regions;
        let n = regions.len();
        let mut set = vec![0u64; n.div_ceil(64)];
        let mut passed = vec![false; n];
        let mut mark = |r: u32| set[r as usize / 64] |= 1 << (r % 64);
        mark(start);
        passed[start as usize] = true;
        let mut queue = vec![start];
        while let Some(a) = queue.pop() {
            for &(b, _) in regions.out(a) {
                mark(b);
                let middle = regions.middle(b);
                if !passed[b as usize] && self.spawn_ok(middle, side, objective) && !self.hazards.fixed_at(middle) {
                    passed[b as usize] = true;
                    queue.push(b);
                }
            }
        }
        let set = Arc::new(set);
        let mut kept = self.dry_reach.lock().unwrap_or_else(|e| e.into_inner());
        if !made_for(&kept) {
            kept.marks = marks;
            kept.switches = self.hazards.zones.iter().map(|z| z.switches()).collect();
            kept.sets.clear();
        }
        // A match's bots stand in a few hundred regions; a bound all the same.
        if kept.sets.len() >= DRY_REACH_KEPT {
            kept.sets.clear();
        }
        kept.sets.insert(key, set.clone());
        set
    }

    /// Whether `point` is in a spawn area of `side` (any side if `None`).
    pub fn in_spawn_area(&self, point: Vec3, side: Option<i32>) -> bool {
        self.base.in_spawn_area(point, side)
    }

    /// How far forward `point` is for `side` by the walk: 0 at its own
    /// spawns, 1 at the enemy's, 0.5 where unknown ([`progress`]).
    pub fn progress_at(&self, point: Vec3, side: i32) -> f32 {
        let base = &self.base;
        base.progress().at(&base.world.grid, &base.regions, point, side)
    }

    /// The map side whose spawn is nearest `point`.
    pub fn side_at(&self, point: Vec3) -> Option<i32> {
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
    pub fn allowed(&self, node: NodeId, time: u32, side: Option<i32>, objective: bool) -> bool {
        self.hazards.allowed(node, time) && self.spawn_ok(node, side, objective)
    }

    /// [`Self::allowed`] for a body `from` now: a zone's floor by the
    /// soonest it gets there ([`Hazards::allowed_arriving`], the line's
    /// length a lower bound on the way's), so a route is not planned
    /// through a zone that will be on when the body comes to it, and is
    /// through one on now that will be off by then.
    pub fn allowed_from(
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
    pub fn stand_allowed(&self, node: NodeId, time: u32, side: Option<i32>, objective: bool) -> bool {
        self.hazards.stand_allowed(node, time) && self.spawn_ok(node, side, objective)
    }

    /// [A395a] For a floor of the margin's band a route may end on (`BandEnd::In`) or start from (`BandEnd::Out`)
    /// ([`Hazards::band_end`]): the band floors of the shortest way between it and the floors out of every zone's margin,
    /// it first. Inside the band the way walks (walk links, which join both ways: no jump or drop along a zone's rim,
    /// where the A395a bench's bodies fell and landed on hurt floors); its last floor is the one a link of any kind
    /// joins to a floor out of the margin, from it (`Out`) or into it (`In`: a drop onto Vector Laboratory's battery
    /// floor). A route walks the band over these floors and no others ([`Self::band_legs`]). None for any other floor;
    /// empty where no such way is found within [`BAND_WAY_FLOORS`].
    pub fn band_way(&self, node: NodeId, end: BandEnd) -> Option<BandWay> {
        if !self.hazards.band_end(node) {
            return None;
        }
        let mut kept = self.band_ways.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, way)) = kept.iter().find(|(at, e, _)| *at == node && *e == end) {
            return Some(way.clone());
        }
        let way = self.find_band_way(node, end);
        if kept.len() >= BAND_WAYS_KEPT {
            kept.remove(0);
        }
        kept.push((node, end, way.clone()));
        Some(way)
    }

    /// [`Self::band_way`] searched: a Dijkstra over walk links from `from` through band floors only
    /// ([`Hazards::in_band`]), to the first floor joined to one out of the margin the way `end` asks.
    fn find_band_way(&self, from: NodeId, end: BandEnd) -> BandWay {
        use std::cmp::Reverse;
        use std::collections::{BinaryHeap, HashMap};
        let grid = &self.world.grid;
        let hazards = &self.hazards;
        let outside = |node: NodeId| hazards.zone_of(node).is_none();
        let joined = |a: NodeId| match end {
            BandEnd::Out => grid.links(a).any(|(b, _)| outside(b)),
            BandEnd::In => grid.entered_from(a, outside),
        };
        let mut best: HashMap<NodeId, (f32, Option<NodeId>)> = HashMap::from([(from, (0.0, None))]);
        let mut open = BinaryHeap::from([(Reverse(0.0f32.to_bits()), from)]);
        let mut expanded = 0;
        while let Some((Reverse(bits), a)) = open.pop() {
            let price = f32::from_bits(bits);
            if best.get(&a).is_some_and(|&(p, _)| price > p) {
                continue;
            }
            if joined(a) {
                let mut way = Vec::new();
                let mut at = Some(a);
                while let Some(node) = at {
                    way.push(node);
                    at = best[&node].1;
                }
                way.reverse();
                return way.into();
            }
            expanded += 1;
            if expanded > BAND_WAY_FLOORS {
                break;
            }
            for (b, kind) in grid.links(a) {
                if kind != mapdata::grid::LinkKind::Walk || !hazards.in_band(b) {
                    continue;
                }
                let step = grid.link_cost(a, b, kind);
                if !step.is_finite() {
                    continue;
                }
                let through = price + step;
                if best.get(&b).is_none_or(|&(p, _)| through < p) {
                    best.insert(b, (through, Some(a)));
                    open.push((Reverse(through.to_bits()), b));
                }
            }
        }
        Arc::from([])
    }

    /// [A395a] Whether `node` is on the margin's band and its shortest way in ([`Self::band_way`], [`BandEnd::In`]) is
    /// entered from a floor `enters` lets through: a goal there is reached from such a floor by the band's way in.
    pub fn band_way_from(&self, node: NodeId, enters: impl Fn(NodeId) -> bool) -> bool {
        self.band_way(node, BandEnd::In)
            .and_then(|way| way.last().copied())
            .is_some_and(|last| self.world.grid.entered_from(last, enters))
    }

    /// [A395a] The band floors a route from `start` to `goal` may walk ([`Self::band_way`] of each end): the first leg
    /// out from a start on the band, the last leg in to a goal on it. Empty for ends off the band.
    pub fn band_legs(&self, start: NodeId, goal: NodeId) -> BandLegs {
        BandLegs { ways: [self.band_way(start, BandEnd::Out), self.band_way(goal, BandEnd::In)] }
    }

    /// [`Self::allowed`] for a whole region (its floors share their label).
    pub fn region_allowed(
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
    pub fn region_allowed_from(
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
    pub fn region_lookup(&self) -> super::threat::RegionOf {
        let base = self.base.clone();
        std::sync::Arc::new(move |node| base.regions.of(node))
    }

    /// The regions the routes go by.
    pub fn regions(&self) -> &Regions {
        &self.base.regions
    }

    /// [bot traps] The regions reached from floor `from`'s region by the regions' links, a bit a region: a superset of the
    /// floors any search from `from` can walk to (`unreachable.rs`'s part of the grid). Kept by region: it depends on the map
    /// alone.
    pub fn regions_reached(&self, from: NodeId) -> Arc<Vec<u64>> {
        let regions = self.regions();
        let start = regions.of(from);
        let mut kept = self.reached.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, set)) = kept.iter().find(|(r, _)| *r == start) {
            return set.clone();
        }
        let mut seen = vec![0u64; regions.len().div_ceil(64)];
        let mut queue = vec![start];
        seen[start as usize / 64] |= 1 << (start % 64);
        while let Some(r) = queue.pop() {
            for &(to, _) in regions.out(r) {
                let (word, bit) = (to as usize / 64, 1u64 << (to % 64));
                if seen[word] & bit == 0 {
                    seen[word] |= bit;
                    queue.push(to);
                }
            }
        }
        let set = Arc::new(seen);
        if kept.len() >= REACHED_KEPT {
            kept.remove(0);
        }
        kept.push((start, set.clone()));
        set
    }

    /// [bot traps] The reach of floor `start` for a body of map side `side` (bound for their base if `objective`): which goals a
    /// route or a crossing may ever get to from there ([`ReachFrom::way`]). Made on the regions, a few thousand: four floods of them
    /// (forward and back, by the spawn rule alone and with the zones on all match shut) once a strongly joined part, side and
    /// objective; then a bit test a goal. Made again when the zones on all match change.
    ///
    /// Exact: a region's floors share one label and reach each other, and regions link where a planned floor link does
    /// (`mapdata::regions`); the start's whole region is let in where a search lets in its floor only. So the sets may only be
    /// too wide: [`WayTo::Never`] is never said of a goal a search or a crossing reaches.
    pub fn reach(&self, start: NodeId, side: Option<i32>, objective: bool) -> ReachFrom<'_> {
        let regions = &self.base.regions;
        let root = regions.of(start);
        let sets = {
            let mut kept = self.reaches.lock().unwrap_or_else(|e| e.into_inner());
            let same_fixed = kept.fixed.len() == self.hazards.zones.len()
                && kept.fixed.iter().zip(&self.hazards.zones).all(|(&fixed, zone)| fixed != zone.switches());
            if !same_fixed {
                kept.sets.clear();
                kept.fixed = self.hazards.fixed_zones();
            }
            match kept.sets.iter().find(|s| s.holds(root, side, objective)) {
                Some(sets) => {
                    #[cfg(test)]
                    reach_counts::count(reach_counts::HITS);
                    sets.clone()
                }
                None => {
                    #[cfg(test)]
                    reach_counts::count(reach_counts::FLOODS);
                    let open = |r: u32| self.spawn_ok(regions.middle(r), side, objective);
                    let dry = |r: u32| open(r) && !self.hazards.fixed_at(regions.middle(r));
                    let sets = Arc::new(ReachSets {
                        side,
                        objective,
                        root,
                        open: self.region_flood(root, &open, false),
                        open_back: self.region_flood(root, &open, true),
                        dry: self.region_flood(root, &dry, false),
                        dry_back: self.region_flood(root, &dry, true),
                    });
                    if kept.sets.len() >= REACHES_KEPT {
                        kept.sets.remove(0);
                    }
                    kept.sets.push(sets.clone());
                    sets
                }
            }
        };
        ReachFrom { tactics: self, sets, pocket: self.world.grid.pocket_of(start) }
    }

    /// [bot traps] The regions `root` reaches entering only regions `enters` lets in (`back`: the regions that reach `root`
    /// so, every region after the first let in, `root` too), a bit a region; `root` is in either.
    fn region_flood(&self, root: u32, enters: &dyn Fn(u32) -> bool, back: bool) -> Vec<u64> {
        let regions = &self.base.regions;
        let mut seen = vec![0u64; regions.len().div_ceil(64)];
        seen[root as usize / 64] |= 1 << (root % 64);
        let mut queue = Vec::new();
        if !back || enters(root) {
            queue.push(root);
        }
        while let Some(a) = queue.pop() {
            let next: Box<dyn Iterator<Item = u32>> =
                if back { Box::new(regions.into(a).iter().copied()) } else { Box::new(regions.out(a).iter().map(|&(b, _)| b)) };
            for b in next {
                let (word, bit) = (b as usize / 64, 1u64 << (b % 64));
                if seen[word] & bit != 0 {
                    continue;
                }
                // Forward a region is marked only when entered; back it is marked as a start (which needs no entry) and
                // gone on from only when entered.
                if back {
                    seen[word] |= bit;
                    if enters(b) {
                        queue.push(b);
                    }
                } else if enters(b) {
                    seen[word] |= bit;
                    queue.push(b);
                }
            }
        }
        seen
    }

    /// [bot traps] The route from `start` to `goal` for a body of map side `side` with the zones that switch counted off and
    /// those on all match shut (but for the floors of the band legs, `Self::band_legs`), off the other sides' spawn areas: the
    /// way a body walks at a time not known yet (the camper trap job's way in to a held place, for his next walk there). One
    /// whole search ([`Self::route_all_match_ask`] with no bound on its floors): for the tools and the tests; the camper job
    /// asks it in slices.
    pub fn route_all_match(&self, start: NodeId, goal: NodeId, side: Option<i32>) -> Option<Route> {
        let mut iters = usize::MAX;
        match self.route_all_match_ask(start, goal, side, 0, &mut iters) {
            AllMatchAsk::Ended { route, .. } => route,
            // An ask with no bound on its floors ends its search, and needs no slot.
            AllMatchAsk::Pending | AllMatchAsk::Waiting => None,
        }
    }

    /// [sliced way-in] Frees `owner`'s searches under way whose ends (start, goal) are not in `wanted`: the places it no longer
    /// asks (no longer held, or answered). The other team's are kept.
    pub fn route_all_match_keep(&self, owner: u8, wanted: &[(NodeId, NodeId)]) -> usize {
        self.all_match_waits
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&(o, start, goal, _)| o != owner || wanted.contains(&(start, goal)));
        self.all_match_tried
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&(o, start, goal, _)| o != owner || wanted.contains(&(start, goal)));
        let mut kept = self.all_match_searches.lock().unwrap_or_else(|e| e.into_inner());
        let before = kept.len();
        kept.retain(|s| s.owner != owner || wanted.contains(&(s.ends.0, s.ends.1)));
        before - kept.len()
    }

    /// [sliced way-in] Whether `owner`'s search between `ends` is kept under way.
    pub fn route_all_match_under_way(&self, owner: u8, ends: (NodeId, NodeId)) -> bool {
        self.all_match_searches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|s| s.owner == owner && (s.ends.0, s.ends.1) == ends)
    }

    /// [sliced way-in] The passes `owner`'s search between `ends` has waited (not kept for want of a slot, or out of its turn for
    /// the pass's floors): one more when `waited`. For the camper job's trace.
    pub fn route_all_match_waits(&self, owner: u8, ends: (NodeId, NodeId), waited: bool) -> u32 {
        let mut waits = self.all_match_waits.lock().unwrap_or_else(|e| e.into_inner());
        let at = waits.iter().position(|&(o, start, goal, _)| (o, start, goal) == (owner, ends.0, ends.1));
        match (at, waited) {
            (Some(at), true) => {
                waits[at].3 += 1;
                waits[at].3
            }
            (None, true) => {
                waits.push((owner, ends.0, ends.1, 1));
                1
            }
            // A pass with floors popped leaves the count as it is (a place taking turns is not traced anew each turn); it is
            // dropped once the place is no longer asked (`route_all_match_keep`).
            (Some(at), false) => waits[at].3,
            (None, false) => 0,
        }
    }

    /// [sliced way-in] [`Self::route_all_match`] in slices: at most `iters` floors popped this ask (taken off it), the search
    /// kept under way for the next ask of the same ends by `owner` (a team). [`AllMatchAsk::Pending`] while it goes on, and at
    /// once with `iters` spent (no search is started then). [`AllMatchAsk::Waiting`] when a new search did not end in its
    /// ask's floors and its team's slots hold searches under way: none is dropped for it, so each of them ends in its own asks. The
    /// same floors in the same order as one search ([`path::Planning::resume`]), so the same route. An ask with no bound on
    /// its floors ends its search and needs no slot.
    ///
    /// Before, one search was cut at 24,000 floors and the place kept as one with no way in while held, though a longer search
    /// finds the way a human walks.
    pub fn route_all_match_ask(
        &self,
        start: NodeId,
        goal: NodeId,
        side: Option<i32>,
        owner: u8,
        iters: &mut usize,
    ) -> AllMatchAsk {
        let regions = &self.base.regions;
        let legs = self.band_legs(start, goal);
        let floor_ok = |node: NodeId| (!self.hazards.fixed_at(node) || legs.has(node)) && self.spawn_ok(node, side, false);
        let region_ok = |region: u32| {
            let middle = regions.middle(region);
            (!self.hazards.fixed_at(middle) && self.spawn_ok(middle, side, false)) || legs.crosses(regions, region)
        };
        let ends = (start, goal, side);
        let given = *iters;
        let kept = {
            let mut kept = self
                .all_match_searches
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            // A new search with no slot of its team's free still runs this ask's floors once: a short way ends in them. Kept
            // only when a slot is free (below), so none under way is ever dropped for it. Not ended in them, it gets no floors
            // until a slot is free or its share is larger than the one it had (`all_match_tried`).
            let at = kept.iter().position(|s| s.ends == ends && s.owner == owner);
            let slot_free = kept.len() < ROUTE_ALL_MATCH_KEPT
                && kept.iter().filter(|s| s.owner == owner).count() < ROUTE_ALL_MATCH_KEPT_TEAM;
            if at.is_none()
                && !slot_free
                && given != usize::MAX
                && self
                    .all_match_tried
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .any(|&(o, s, g, tried)| (o, s, g) == (owner, start, goal) && tried >= given)
            {
                return AllMatchAsk::Waiting;
            }
            at.map(|at| kept.remove(at))
        };
        let search = match kept {
            // Nothing to pop this ask: kept as it is.
            Some(search) if *iters == 0 => search,
            Some(mut search) => {
                let before = *iters;
                let ended = search.planning.resume(
                    &self.world.grid,
                    regions,
                    &self.base.hot,
                    floor_ok,
                    region_ok,
                    &|_| 1.0,
                    iters,
                );
                search.popped += before - *iters;
                search.asks += 1;
                if let Some(route) = ended {
                    return AllMatchAsk::Ended {
                        route,
                        asks: search.asks,
                        popped: search.popped,
                    };
                }
                search
            }
            None => {
                if *iters == 0 {
                    return AllMatchAsk::Pending;
                }
                // Fast-path: when every `Activity::Always` zone is also fixed (never switches), `never_open_no_way`
                // proves unreachable goals with zero floor expansions.
                if self
                    .hazards
                    .zones
                    .iter()
                    .all(|z| z.activity != Activity::Always || !z.switches())
                    && self.never_open_no_way(start, goal)
                {
                    #[cfg(test)]
                    never_open_counts::count(never_open_counts::PROVEN, 1);
                    let route = path::plan_start_proven_no_way(
                        &self.world.grid,
                        regions,
                        start,
                        goal,
                        floor_ok,
                        region_ok,
                        mapdata::Reach::FULL,
                    );
                    return AllMatchAsk::Ended {
                        route,
                        asks: 1,
                        popped: 0,
                    };
                }
                let before = *iters;
                match path::plan_start(
                    &self.world.grid,
                    regions,
                    &self.base.hot,
                    start,
                    goal,
                    floor_ok,
                    region_ok,
                    mapdata::Reach::FULL,
                    None,
                    None,
                    iters,
                ) {
                    Ok(route) => {
                        return AllMatchAsk::Ended {
                            route,
                            asks: 1,
                            popped: before - *iters,
                        };
                    }
                    Err(planning) => AllMatchSearch {
                        ends,
                        owner,
                        planning,
                        asks: 1,
                        popped: before - *iters,
                    },
                }
            }
        };
        let mut kept = self
            .all_match_searches
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut tried = self.all_match_tried.lock().unwrap_or_else(|e| e.into_inner());
        tried.retain(|&(o, s, g, _)| (o, s, g) != (owner, start, goal));
        // No slot of its team's free (or another ask took the last one meanwhile): not kept, it starts again at a later ask,
        // once a slot is free or with a larger share than this one.
        if kept.len() >= ROUTE_ALL_MATCH_KEPT || kept.iter().filter(|s| s.owner == owner).count() >= ROUTE_ALL_MATCH_KEPT_TEAM {
            tried.push((owner, start, goal, given));
            return AllMatchAsk::Waiting;
        }
        kept.push(search);
        AllMatchAsk::Pending
    }

    /// The route from `from` to `to` for a body of map side `side`, off
    /// their spawn area.
    #[cfg_attr(test, track_caller)]
    pub fn route(&self, from: Vec3, to: Vec3, time: u32, side: Option<i32>) -> Option<Route> {
        self.route_for(from, to, time, side, false)
    }

    /// The start and goal floor nodes for [`Self::route`] and [`Self::route_for`].
    pub(crate) fn route_endpoints(&self, from: Vec3, to: Vec3) -> Option<(NodeId, NodeId)> {
        let grid = &self.world.grid;
        Some((grid.locate(from, 1.5)?, grid.locate(to, LOCATE_M)?))
    }

    /// [`Self::route`], into their base if `objective`.
    #[cfg_attr(test, track_caller)]
    pub fn route_for(
        &self,
        from: Vec3,
        to: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) -> Option<Route> {
        let (start, goal) = self.route_endpoints(from, to)?;
        self.route_nodes(start, goal, time, side, objective, &RouteFilter::open())
    }

    /// When the way from `from` to `to` opens, if only zones that switch shut it: the way a plain search keeps off no zone
    /// ([`path::plan_where`] over the spawn rule alone) is walked in 1 m steps, and each floor on it a zone shuts at `time`
    /// ([`Hazards::allowed`]) gives the soonest the schedule opens it ([`Hazards::gate_end`]); the latest of them is the
    /// answer. None when the way has no shut floor now (the failure is not a zone's), no way exists even with the zones
    /// open, or some floor on it is shut by a zone that does not switch, a live field, or a span the prediction does not
    /// end (no gate to wait for). It is one search over the whole grid: asked once by a bot that stands, not every tick.
    pub fn gate_opens(&self, from: Vec3, to: Vec3, time: u32, side: Option<i32>) -> Option<u32> {
        self.gate_walk(from, to, time, side).ok().filter(|&opens| opens > time)
    }

    /// [`Self::gate_opens`]'s walk: the latest opening of the way's floors (`time` when none is shut), or why there is none
    /// to wait for ([`NoGate`]).
    pub fn gate_walk(&self, from: Vec3, to: Vec3, time: u32, side: Option<i32>) -> Result<u32, NoGate> {
        let grid = &self.world.grid;
        let (Some(a), Some(b)) = (grid.locate(from, 1.5), grid.locate(to, LOCATE_M)) else {
            return Err(NoGate::NoWay);
        };
        let route = path::plan_where(grid, a, b, |node| self.spawn_ok(node, side, false)).ok_or(NoGate::NoWay)?;
        let mut opens = time;
        let mut prev = from;
        for waypoint in route.points() {
            let (here, there) = (prev, waypoint.at);
            let steps = (here.distance_xz(there).ceil() as u32).max(1);
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let at = Vec3::new(
                    here.x + (there.x - here.x) * t,
                    here.y + (there.y - here.y) * t,
                    here.z + (there.z - here.z) * t,
                );
                if let Some(node) = grid.locate(at, 1.0) {
                    match self.hazards.gate_end(node, time) {
                        Some(end) => opens = opens.max(end),
                        None => {
                            let (why, next_switch) = self.hazards.no_gate_why(node, time).unwrap_or(("no gate", None));
                            return Err(NoGate::At { at, why, next_switch });
                        }
                    }
                }
            }
            prev = there;
        }
        Ok(opens)
    }

    /// [bot traps] A carrier's way home from `stand` to `home` for side `side` over the floors open all match: off the other
    /// sides' spawn areas and the zones that never switch off, without sprint and no jump above the standing jump; its floors'
    /// points, the stand first (`carrier_home.rs`). [pit carry] From a stand inside zones that never switch off, the way also
    /// crosses those zones' floors round the stand ([`Self::carrier_pit`]), each priced by its hit, and no other floor of such
    /// a zone: the carrier walks out of the zones it took the battery in where they hurt least, and never into one. The search's
    /// path itself, never pulled straight (a pull spends walk ticks the poll's other routes share). Kept per stand, home, side
    /// and the zones that never switch; searched when not kept and `search` (one whole search), else none; none too with no
    /// floor at either end. `Some(None)`: no such way.
    pub fn carrier_static_way(
        &self,
        stand: Vec3,
        home: Vec3,
        side: Option<i32>,
        search: bool,
    ) -> Option<super::carrier_home::Way> {
        let key = self.carrier_key(stand, home, side)?;
        let kept = self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).get(key);
        self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).count(key, kept.as_ref().map(|(_, origin)| *origin));
        if let Some((way, _)) = kept {
            return Some(way);
        }
        if !search {
            return None;
        }
        // [carrier ahead] Named in the bench (`bench_cpu::named_ns`): a whole search in a think.
        #[cfg(test)]
        let cpu = super::cpu_time::thread();
        let found = match self.carrier_search_begin(key) {
            Ok(mut search) => {
                let mut iters = usize::MAX;
                // An unbounded step ends the search.
                self.carrier_search_step(key, &mut search, &mut iters)
                    .unwrap_or(mapdata::grid::Search::NoWay)
            }
            Err(answered) => answered,
        };
        let way = match found {
            mapdata::grid::Search::Found(path) => Some(self.carrier_points(key, &path)),
            mapdata::grid::Search::NoWay | mapdata::grid::Search::TooFar => None,
        };
        self.count_carrier_pit(key, way.is_some());
        #[cfg(test)]
        super::carrier_home::cpu::add_think(super::cpu_time::thread().saturating_sub(cpu).as_nanos() as u64);
        self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).put(key, way.clone(), super::carrier_home::Origin::Think);
        self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).searched += 1;
        Some(way)
    }

    /// [carrier ahead] The key [`Self::carrier_static_way`] keeps the way from `stand` to `home` for side `side` by: the floors
    /// under both ends, the side, the zones that never switch off. None with no floor at either end.
    pub fn carrier_key(&self, stand: Vec3, home: Vec3, side: Option<i32>) -> Option<super::carrier_home::Key> {
        let grid = &self.world.grid;
        Some(super::carrier_home::Key {
            stand: grid.locate(stand, 1.5)?,
            home: grid.locate(home, LOCATE_M)?,
            side,
            fixed: super::carrier_home::fixed_key(&self.hazards.fixed_zones()),
        })
    }

    /// The floors a carrier's static way may cross for side `side`: off the other sides' spawn areas, out of the zones that
    /// never switch off.
    fn carrier_floor_ok(&self, node: NodeId, side: Option<i32>) -> bool {
        self.spawn_ok(node, side, false) && !self.hazards.fixed_at(node)
    }

    /// [pit carry] Whether a carrier's stand `stand` lies in a pit: on a floor of zones that never switch off, off the other
    /// sides' spawn areas. The one test of the static way's search ([`Self::carrier_pit`]), the ways' counts, the forecast and
    /// the per-bot price (`plays::collect::carry_forecast`). A stand in another side's spawn area is no pit (no carrier walks
    /// out of there either way).
    pub fn pit_stand(&self, stand: NodeId, side: Option<i32>) -> bool {
        self.hazards.fixed_at(stand) && self.spawn_ok(stand, side, false)
    }

    /// A carrier's reach: no sprint, no jump above the standing jump.
    fn carrier_reach() -> mapdata::grid::Reach {
        RouteFilter::open().without_sprint(Some(mapdata::grid::STANDING_JUMP_M)).reach()
    }

    /// A static way's points: its floors' positions, the stand first. [pit carry] From a stand in a pit, the longest walk out of
    /// it is counted for the ways' line.
    fn carrier_points(
        &self,
        key: super::carrier_home::Key,
        path: &mapdata::grid::Path,
    ) -> Arc<Vec<Vec3>> {
        let grid = &self.world.grid;
        if let CarrierStart::Pit(pit) = self.carrier_start(key) {
            // The walk in the pit's floors along the whole way, wherever the way crosses them (it may leave them and come back).
            let walk_m: f32 = path
                .nodes
                .windows(2)
                .filter(|w| pit.binary_search(&w[0]).is_ok() || pit.binary_search(&w[1]).is_ok())
                .map(|w| (grid.position(w[1]) - grid.position(w[0])).length())
                .sum();
            let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
            kept.counts.longest_m = kept.counts.longest_m.max(walk_m);
            if kept.ways.len() < CARRIER_PIT_WAYS_LISTED {
                kept.ways.push((grid.position(key.stand), key.side, Some(walk_m)));
            }
        }
        Arc::new(path.nodes.iter().map(|&n| grid.position(n)).collect::<Vec<_>>())
    }

    /// [pit carry] Counts a way searched from a stand in a pit for the ways' line: found or not.
    fn count_carrier_pit(&self, key: super::carrier_home::Key, found: bool) {
        if !self.pit_stand(key.stand, key.side) {
            return;
        }
        let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
        if found {
            kept.counts.out += 1;
        } else {
            kept.counts.shut += 1;
            if kept.ways.len() < CARRIER_PIT_WAYS_LISTED {
                kept.ways.push((self.world.grid.position(key.stand), key.side, None));
            }
        }
    }

    /// [pit carry] Counts a bot's carry from a stand in a pit priced by its pools (`plays::collect::carry_forecast`): at the
    /// take or the fetch, refused or not (only the takes are counted then).
    pub fn count_pit_carry(&self, place: super::view::Place, stand: NodeId, now: u32, take: bool, refused: bool) {
        let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
        // Once a fetch or take: the same verdict asked again tick after tick (a take asks it every think in reach) is the same
        // one until the place asks another or none for `PIT_VERDICT_GAP_MS`.
        let same = kept.verdicts.iter_mut().find(|v| v.0 == place);
        let new = match same {
            Some(v) => {
                let new = (v.1, v.2, v.3) != (stand, take, refused) || now.saturating_sub(v.4) > PIT_VERDICT_GAP_MS;
                *v = (place, stand, take, refused, now);
                new
            }
            None => {
                kept.verdicts.push((place, stand, take, refused, now));
                true
            }
        };
        if !new {
            return;
        }
        let c = &mut kept.counts;
        match (take, refused) {
            (false, true) => c.refused_fetch += 1,
            (true, true) => c.refused_take += 1,
            (true, false) => c.taken += 1,
            (false, false) => {}
        }
    }

    /// [pit carry] Where a carrier's static way for `key` starts, if known without working out its pit: dry, or its pit kept
    /// for the match. None: a pit stand whose pit is not worked out yet ([`Self::carrier_start`] works it out).
    fn carrier_start_known(&self, key: super::carrier_home::Key) -> Option<CarrierStart> {
        if !self.pit_stand(key.stand, key.side) {
            return Some(CarrierStart::Dry);
        }
        let id: PitKey = (key.stand, key.side, key.fixed);
        self.carrier_pits
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pits
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, start)| start.clone())
    }

    /// [pit carry] Whether `node` is a floor of `key`'s stand's pit as worked out for the match ([`Self::carrier_pit`]; false
    /// before it is worked out, and for a dry stand).
    pub fn carrier_pit_has(&self, key: super::carrier_home::Key, node: NodeId) -> bool {
        matches!(self.carrier_start_known(key), Some(CarrierStart::Pit(pit)) if pit.binary_search(&node).is_ok())
    }

    /// [pit carry] Where a carrier's static way for `key` starts ([`CarrierStart`]), its pit kept for the match.
    fn carrier_start(&self, key: super::carrier_home::Key) -> CarrierStart {
        if let Some(start) = self.carrier_start_known(key) {
            return start;
        }
        let id: PitKey = (key.stand, key.side, key.fixed);
        let start = self
            .carrier_pit(key.stand, key.side)
            .map_or(CarrierStart::Dry, CarrierStart::Pit);
        let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
        if kept.pits.len() >= CARRIER_PITS_KEPT {
            kept.pits.remove(0);
        }
        kept.pits.push((id, start.clone()));
        start
    }

    /// [pit carry] The pit of a carrier's stand `stand` for side `side`: the floors of the zones that never switch off a walk
    /// with the carrier's reach gets to from the stand without leaving them (none a floor its static way may cross,
    /// [`Self::carrier_floor_ok`]), off the other sides' spawn areas, the stand among them: those within a walk of
    /// [`CARRIER_PIT_WALK_M`] (the crossings' bound), nearest first, at most [`CARRIER_PIT_FLOORS`], so a stand deep in a wide
    /// zone has no floor out next to its pit and no way, as before. Sorted.
    /// None when the stand is no pit stand ([`Self::pit_stand`]).
    ///
    /// A human carrier takes a battery standing in such zones and walks out of them. Before, a carrier's way had to start on a
    /// floor out of them, so the map kept no way home from any stand in them, and no bot of either team took such a battery.
    pub fn carrier_pit(&self, stand: NodeId, side: Option<i32>) -> Option<Arc<[NodeId]>> {
        if !self.pit_stand(stand, side) {
            return None;
        }
        let grid = &self.world.grid;
        let reach = Self::carrier_reach();
        // Nearest first by the walk's metres (millimetres, so the heap orders them): a floor is in the pit once its nearest walk
        // from the stand is found, within the crossings' bound.
        let bound_mm = (CARRIER_PIT_WALK_M * 1_000.0) as u32;
        let mut best = std::collections::HashMap::from([(stand, 0u32)]);
        let mut pit = Vec::new();
        let mut queue = std::collections::BinaryHeap::from([std::cmp::Reverse((0u32, stand))]);
        while let Some(std::cmp::Reverse((mm, a))) = queue.pop() {
            if best.get(&a).is_some_and(|&b| b < mm) {
                continue;
            }
            pit.push(a);
            if pit.len() >= CARRIER_PIT_FLOORS {
                break;
            }
            for (b, kind) in grid.links(a) {
                if self.carrier_floor_ok(b, side)
                    || !self.spawn_ok(b, side, false)
                    || !grid.link_cost_reaching(a, b, kind, reach).is_finite()
                {
                    continue;
                }
                let to = mm.saturating_add(((grid.position(b) - grid.position(a)).length() * 1_000.0) as u32);
                if to > bound_mm || best.get(&b).is_some_and(|&b| b <= to) {
                    continue;
                }
                best.insert(b, to);
                queue.push(std::cmp::Reverse((to, b)));
            }
        }
        let mut floors = pit;
        floors.sort_unstable();
        Some(floors.into())
    }

    /// [carrier ahead] Whether a way is kept for `key` (a think's or the queue's).
    pub fn carrier_way_kept(&self, key: super::carrier_home::Key) -> bool {
        self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).has(key)
    }

    /// [carrier ahead] [`Self::carrier_static_way`]'s search for `key` set up in slices ([`mapdata::grid::SlicedSearch`], as
    /// [`WalkGrid::path_where_reaching`] sets it up): `Err` when it is answered at once.
    pub fn carrier_search_begin(&self, key: super::carrier_home::Key) -> Result<mapdata::grid::SlicedSearch, mapdata::grid::Search> {
        self.world.grid.start_search_reaching(key.stand, key.home, usize::MAX, Self::carrier_reach())
    }

    /// [carrier ahead] A slice of `key`'s search: at most `iters` floors popped (taken off it), its floors' test and weight
    /// those of [`Self::carrier_static_way`]'s search. The answer once it ends.
    pub fn carrier_search_step(
        &self,
        key: super::carrier_home::Key,
        search: &mut mapdata::grid::SlicedSearch,
        iters: &mut usize,
    ) -> Option<mapdata::grid::Search> {
        // [pit carry] A pit not worked out yet is worked out only with a whole poll's floors left (the queue's slice a poll,
        // `carrier_ahead::POPS_A_POLL`, what each poll starts with), and its floors are charged to them: a poll works out one pit at most, never one per search it
        // begins after cheap ones ended.
        let start = match self.carrier_start_known(key) {
            Some(start) => start,
            None if *iters < super::carrier_ahead::POPS_A_POLL => {
                *iters = 0;
                return None;
            }
            None => {
                let start = self.carrier_start(key);
                if let CarrierStart::Pit(pit) = &start {
                    *iters = iters.saturating_sub(pit.len());
                }
                start
            }
        };
        match start {
            CarrierStart::Pit(pit) => {
                let in_pit = |node: NodeId| pit.binary_search(&node).is_ok();
                search.step(
                    &self.world.grid,
                    |node| self.carrier_floor_ok(node, key.side) || in_pit(node),
                    |node| {
                        if in_pit(node) {
                            1.0 + self.hazards.cost_per_s(node, None).most()
                                / CROSS_MPS
                                * CARRIER_PIT_DAMAGE_M
                        } else {
                            1.0
                        }
                    },
                    iters,
                )
            }
            CarrierStart::Dry => search.step(
                &self.world.grid,
                |node| self.carrier_floor_ok(node, key.side),
                |_| 1.0,
                iters,
            ),
        }
    }

    /// [carrier ahead] Keeps the queue's answer for `key` as [`Self::carrier_static_way`] keeps its own: the path's points, or
    /// no way. Not kept when the zones that never switch off are not those of the key now (the search read other floors).
    pub fn keep_carrier_ahead(&self, key: super::carrier_home::Key, found: mapdata::grid::Search) {
        if super::carrier_home::fixed_key(&self.hazards.fixed_zones()) != key.fixed {
            return;
        }
        let way = match found {
            mapdata::grid::Search::Found(path) => Some(self.carrier_points(key, &path)),
            mapdata::grid::Search::NoWay | mapdata::grid::Search::TooFar => None,
        };
        self.count_carrier_pit(key, way.is_some());
        self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).put(key, way, super::carrier_home::Origin::Ahead);
    }

    /// [carrier ahead] What the ways' asks found (the tests').
    #[cfg(test)]
    pub fn carrier_way_counts(&self) -> super::carrier_home::Asks {
        self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// [carrier ahead] The ways' line: the asks and what served them, the ways kept and their bytes.
    pub fn carrier_ways_line(&self) -> String {
        let c = self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let ways = self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner());
        let grid = &self.world.grid;
        let misses: Vec<String> = c
            .missed_keys
            .iter()
            .map(|key| {
                format!(
                    "stand {} home {} side {:?} (the nearest kept key differs in {})",
                    super::nav_log::at(grid.position(key.stand)),
                    super::nav_log::at(grid.position(key.home)),
                    key.side,
                    ways.nearest_differs(*key).join(", ")
                )
            })
            .collect();
        let (pits, pit_ways) = {
            let kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
            let ways: Vec<String> = kept
                .ways
                .iter()
                .map(|(at, side, out)| {
                    format!(
                        "{} side {side:?} {}",
                        super::nav_log::at(*at),
                        out.map_or("none".to_owned(), |m| format!("{m:.1} m"))
                    )
                })
                .collect();
            (kept.counts, ways.join(", "))
        };
        format!(
            "carriers' ways home: asks served by a think's way {}, by one made ahead {}, not kept {} (searched in a think {}); the map's ways {} ({} KB); [pit carry] from stands in zones on all match {} (the longest walk out {:.1} m), none {}; refused by the bot's pools at the fetch {}, at the take {}; taken from a pit {}; ways from pits [{}]; first misses: [{}]",
            c.kept,
            c.ahead,
            c.missed,
            c.searched,
            ways.len(),
            ways.bytes() / 1024,
            pits.out,
            pits.longest_m,
            pits.shut,
            pits.refused_fetch,
            pits.refused_take,
            pits.taken,
            pit_ways,
            misses.join("; ")
        )
    }

    /// [bot traps] The forecast of a carry of side `side` from `stand`, the battery taken at `taken`, home to `home` at
    /// `speed` m/s, holds of at most `max_hold_ms` (`carrier_home::forecast`): over [`Self::carrier_static_way`] (searched
    /// when `search`), the zones' schedule (`Hazards`) as the carrier gets to each floor, and for a shut one the drive's
    /// search for a way round it then ([`path::way_exists`] with [`Self::start_route`]'s tests for the carrier: one search, at
    /// a shut floor only). [pit carry] On a way from a stand in zones that never switch off, those zones shut none of its
    /// floors (the carrier stands in them already and its way crosses no others); the zones that switch and the live fields do.
    /// None when the static way is not kept and not searched, or with no floor at either end.
    #[allow(clippy::too_many_arguments)]
    pub fn carrier_forecast(
        &self,
        stand: Vec3,
        home: Vec3,
        taken: u32,
        side: Option<i32>,
        speed: f32,
        max_hold_ms: u32,
        search: bool,
    ) -> Option<super::carrier_home::Forecast> {
        self.carrier_forecast_way(stand, home, taken, side, speed, max_hold_ms, search)
            .map(|(forecast, _)| forecast)
    }

    /// [pit carry] [`Self::carrier_forecast`] with the static way it went over (none when there is none): a price of the walk
    /// out reads the very way the forecast read, never a second read of the store.
    #[allow(clippy::too_many_arguments)]
    pub fn carrier_forecast_way(
        &self,
        stand: Vec3,
        home: Vec3,
        taken: u32,
        side: Option<i32>,
        speed: f32,
        max_hold_ms: u32,
        search: bool,
    ) -> Option<(super::carrier_home::Forecast, Option<Arc<Vec<Vec3>>>)> {
        use super::carrier_home::{forecast, Floors, Forecast};
        let Some(way) = self.carrier_static_way(stand, home, side, search)? else {
            return Some((
                Forecast::Refuse { at: None, reached: taken, opens: None, why: super::carrier_home::RefuseWhy::Way },
                None,
            ));
        };
        struct Carry<'a> {
            tactics: &'a Tactics,
            home: NodeId,
            side: Option<i32>,
            filter: RouteFilter,
            /// [pit carry] The way starts in zones that never switch off: those shut none of its floors.
            from_pit: bool,
        }
        impl Carry<'_> {
            /// [`Hazards::allowed_for`], but for the zones that never switch off on a way from a pit.
            fn dry(&self, node: NodeId, t: u32, ms: u32) -> bool {
                let hazards = &self.tactics.hazards;
                if !self.from_pit {
                    return hazards.allowed_for(node, t, ms);
                }
                hazards
                    .zones_at(node)
                    .filter(|zone| zone.switches())
                    .all(|zone| zone.activity.off_for(t, ms))
                    && hazards.live.allowed_for(node, t, ms)
            }
        }
        impl Floors for Carry<'_> {
            fn node(&self, p: Vec3) -> Option<NodeId> {
                self.tactics.world.grid.locate(p, 1.0)
            }
            fn open(&self, node: NodeId, t: u32) -> bool {
                self.dry(node, t, self.tactics.hazards.pass_ms)
            }
            fn opens(&self, node: NodeId, t: u32) -> Option<u32> {
                self.tactics.hazards.gate_end(node, t)
            }
            fn dry_for(&self, node: NodeId, t: u32, ms: u32) -> bool {
                self.dry(node, t, ms)
            }
            fn way_round(&self, from: Vec3, t: u32) -> bool {
                let tactics = self.tactics;
                let grid = &tactics.world.grid;
                let Some(start) = grid.locate(from, 1.5) else {
                    return false;
                };
                let key = super::carrier_home::RoundKey { from: start, home: self.home, side: self.side, hazards: tactics.hazards.version() };
                if let Some(round) = tactics.carrier_rounds.lock().unwrap_or_else(|e| e.into_inner()).get(key, t) {
                    return round;
                }
                let legs = tactics.band_legs(start, self.home);
                #[cfg(test)]
                let _asker = path::slowest::Scope::label("Tactics carrier way_round");
                let round = path::way_exists(
                    grid,
                    &tactics.base.regions,
                    &tactics.base.hot,
                    start,
                    self.home,
                    |node| tactics.route_floor_open(node, t, self.side, false, from, &self.filter, &legs),
                    |region| tactics.route_region_open(region, t, self.side, false, from, &self.filter, &legs),
                    self.filter.reach(),
                    self.filter.walks().as_deref(),
                );
                tactics.carrier_rounds.lock().unwrap_or_else(|e| e.into_inner()).put(key, round, t);
                round
            }
        }
        let carry = Carry {
            tactics: self,
            home: self.world.grid.locate(home, LOCATE_M)?,
            side,
            filter: RouteFilter::open().without_sprint(Some(mapdata::grid::STANDING_JUMP_M)),
            from_pit: self.carrier_key(stand, home, side).is_some_and(|key| self.pit_stand(key.stand, side)),
        };
        let verdict = forecast(&way, taken, speed, max_hold_ms, &carry);
        Some((verdict, Some(way)))
    }

    /// [`Self::route_for`] between floors, keeping off what `filter` keeps
    /// out too (the spots a bot got stuck at, the landings of the jumps it
    /// gave up).
    #[cfg_attr(test, track_caller)]
    pub fn route_nodes(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<Route> {
        // [bot CPU] A goal no walk reaches over the floors a zone may open: the unbounded search would expand every floor it may
        // walk to find that out (a camper job's held spot under a zone always on: 490,207-777,728 floors, 97-178 ms in one
        // commander poll); it ends so with no floor searched ([`Self::never_open_no_way`]).
        if self.never_open_no_way(start, goal) {
            #[cfg(test)]
            never_open_counts::count(never_open_counts::PROVEN, 1);
            let grid = &self.world.grid;
            let at = grid.position(start);
            let legs = self.band_legs(start, goal);
            return path::plan_start_proven_no_way(
                grid,
                &self.base.regions,
                start,
                goal,
                |node| self.route_floor_open(node, time, side, objective, at, filter, &legs),
                |region| self.route_region_open(region, time, side, objective, at, filter, &legs),
                filter.reach(),
            );
        }
        let mut iters = usize::MAX;
        match self.start_route(start, goal, time, side, objective, filter, &mut iters) {
            Ok(route) => route,
            Err(_) => unreachable!("an unbounded search ends"),
        }
    }

    /// [`Self::route_nodes`] capped at `max_iters` floor expansions (with the same `never_open_no_way` fast-path),
    /// returning `None` if no route is found within the budget.
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn route_nodes_bounded(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        max_iters: usize,
    ) -> Option<Route> {
        if self.never_open_no_way(start, goal) {
            #[cfg(test)]
            never_open_counts::count(never_open_counts::PROVEN, 1);
            let grid = &self.world.grid;
            let at = grid.position(start);
            let legs = self.band_legs(start, goal);
            return path::plan_start_proven_no_way(
                grid,
                &self.base.regions,
                start,
                goal,
                |node| self.route_floor_open(node, time, side, objective, at, filter, &legs),
                |region| self.route_region_open(region, time, side, objective, at, filter, &legs),
                filter.reach(),
            );
        }
        let mut iters = max_iters;
        match self.start_route(start, goal, time, side, objective, filter, &mut iters) {
            Ok(route) => route,
            Err(_) => {
                log::debug!(
                    "tactics: route_nodes_bounded capped at {max_iters} iters ({start} -> {goal}, side {side:?})"
                );
                None
            }
        }
    }

    /// [bot CPU] The strongly connected parts of the floors no zone always on shuts ([`NeverOpenParts`]): made at the first ask after the
    /// anomalies are attached (`Bots::map_ready` asks it then, off the match loop), kept while the same zones are always on
    /// (`Hazards::refresh` turns a zone always on when it does not switch or its schedule is not known; made again when that
    /// changes).
    pub fn never_open_parts(&self) -> Arc<NeverOpenParts> {
        let always: Vec<bool> = self.hazards.zones.iter().map(|zone| zone.activity == Activity::Always).collect();
        let mut kept = self.never_open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((key, parts)) = kept.as_ref()
            && *key == always
        {
            return parts.clone();
        }
        #[cfg(test)]
        let started = std::time::Instant::now();
        let parts = Arc::new(NeverOpenParts::build(&self.world.grid, |node| {
            self.hazards.zones_at(node).any(|zone| zone.activity == Activity::Always)
        }));
        #[cfg(test)]
        {
            never_open_counts::count(never_open_counts::BUILDS, 1);
            never_open_counts::count(never_open_counts::BUILD_US, started.elapsed().as_micros() as u64);
        }
        *kept = Some((always, parts.clone()));
        parts
    }

    /// [bot CPU] Whether no route from `start` to `goal` can exist now, whatever the side, objective or filter: the search's floor
    /// test ([`Self::route_floor_open`]) never opens a floor a zone always on shuts (`Activity::Always` is never off:
    /// `Hazards::allowed_for`), but for the floors of the start's and the goal's band legs, and it takes only the links it plans
    /// (`WalkGrid::plans`). Over the strongly connected parts of the other floors ([`NeverOpenParts`]) and the start, the goal
    /// and the band legs' floors under such a zone, each a key, with the steps between keys the way their links go: no walk of
    /// steps from the start's key to the goal's is no way. A proof only: false says nothing.
    pub fn never_open_no_way(&self, start: NodeId, goal: NodeId) -> bool {
        if start == goal {
            return false;
        }
        let parts = self.never_open_parts();
        if parts.part(start).is_some() && parts.part(start) == parts.part(goal) {
            return false;
        }
        let grid = &self.world.grid;
        let legs = self.band_legs(start, goal);
        // The keys a route may stand on: a part (its floors reach each other), or the start, the goal or a band leg's floor under a
        // zone always on, alone.
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        enum Key {
            Floor(NodeId),
            Part(u32),
        }
        let key_of = |node: NodeId| match parts.part(node) {
            Some(part) => Some(Key::Part(part)),
            None => (node == start || node == goal || legs.has(node)).then_some(Key::Floor(node)),
        };
        // The steps between keys, each the way its link goes and only by a link the search plans (`WalkGrid::plans`: none into
        // a shut pocket from outside it, which the search prices past any way): out of each of those floors by its links, into
        // each by the floors that link into it, and from part to part by the parts' own ([`NeverOpenParts::next`]). Every step
        // of a route from key to key is one of them.
        let mut steps: std::collections::HashMap<Key, Vec<Key>> = std::collections::HashMap::new();
        let mut floors: Vec<NodeId> = vec![start, goal];
        floors.extend(legs.floors());
        for &node in &floors {
            let Some(here) = key_of(node) else { continue };
            for (b, _) in grid.links(node) {
                if let Some(there) = key_of(b)
                    && grid.plans(node, b)
                {
                    steps.entry(here).or_default().push(there);
                }
            }
            // `entered_from` takes a plain closure: the steps in are gathered through a cell.
            let into = std::cell::RefCell::new(Vec::new());
            grid.entered_from(node, |b| {
                if grid.plans(b, node) {
                    into.borrow_mut().extend(key_of(b));
                }
                false
            });
            for there in into.into_inner() {
                steps.entry(there).or_default().push(here);
            }
        }
        let (Some(s), Some(g)) = (key_of(start), key_of(goal)) else { return false };
        let mut seen = std::collections::HashSet::from([s]);
        let mut queue = vec![s];
        while let Some(k) = queue.pop() {
            if k == g {
                return false;
            }
            for &next in steps.get(&k).map_or(&[][..], Vec::as_slice) {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
            if let Key::Part(part) = k {
                for &next in parts.next(part) {
                    if seen.insert(Key::Part(next)) {
                        queue.push(Key::Part(next));
                    }
                }
            }
        }
        #[cfg(test)]
        never_open_counts::count(never_open_counts::WALKED, seen.len() as u64);
        true
    }

    /// [`Self::route_nodes`] for at most `iters` floors expanded (taken off
    /// it, [`path::plan_start`]): the route, or none, once the search ends
    /// within them; else the search, to go on with in
    /// [`Self::resume_route`] with the same arguments.
    #[allow(clippy::too_many_arguments)]
    // The Err is the search under way (`path::plan_start`).
    #[allow(clippy::result_large_err)]
    #[cfg_attr(test, track_caller)]
    pub fn start_route(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        iters: &mut usize,
    ) -> Result<Option<Route>, path::Planning> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::intent_counts::stale() {
            super::intent_counts::count(super::intent_counts::SEARCHES);
        }
        let grid = &self.world.grid;
        let at = grid.position(start);
        let weighs = filter.weighs();
        let weight = |node| filter.weight(grid, node);
        let legs = self.band_legs(start, goal);
        let allowed = |node| self.route_floor_open(node, time, side, objective, at, filter, &legs);
        let region_ok = |region| self.route_region_open(region, time, side, objective, at, filter, &legs);
        // [bot CPU] A soft-filtered search that ended over the whole grid with no way lately, from this start to this goal: when
        // the floor test gives every floor it tested the same answer now, it would end the same ([`SoftNoWays`]).
        let key = SoftNoWays::key(start, goal, filter);
        if let Some(key) = key {
            let mut kept = self.soft_noways.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(known) = kept.known(key, allowed) {
                return Ok(path::plan_start_known(grid, &self.base.regions, start, goal, allowed, region_ok, filter.reach(), known));
            }
        }
        let (started, exhausted) = path::plan_start_keeping(
            grid,
            &self.base.regions,
            &self.base.hot,
            start,
            goal,
            allowed,
            region_ok,
            filter.reach(),
            weighs.then_some(&weight as &dyn Fn(NodeId) -> f32),
            filter.walks(),
            filter.failing(),
            iters,
        );
        if let (Some(key), Some(exhausted)) = (key, exhausted) {
            self.soft_noways.lock().unwrap_or_else(|e| e.into_inner()).keep(key, exhausted);
        }
        started
    }

    /// A plain route's floor test ([`Self::start_route`], [`Self::resume_route`], [`Self::partial_route`]):
    /// [`Self::allowed_from`], or a floor of its band legs ([`Self::band_legs`]) off another side's spawn area; and open
    /// by `filter`.
    #[allow(clippy::too_many_arguments)]
    fn route_floor_open(
        &self,
        node: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        at: Vec3,
        filter: &RouteFilter,
        legs: &BandLegs,
    ) -> bool {
        (self.allowed_from(node, time, side, objective, at) || (legs.has(node) && self.spawn_ok(node, side, objective)))
            && filter.floor_open(&self.world.grid, node)
    }

    /// A plain route's region test: [`Self::region_allowed_from`] and open by `filter`, or a region a band leg walks
    /// through ([`Self::band_legs`]: its floors decide).
    #[allow(clippy::too_many_arguments)]
    fn route_region_open(
        &self,
        region: u32,
        time: u32,
        side: Option<i32>,
        objective: bool,
        at: Vec3,
        filter: &RouteFilter,
        legs: &BandLegs,
    ) -> bool {
        (self.region_allowed_from(region, time, side, objective, at) && filter.region_open(region))
            || legs.crosses(&self.base.regions, region)
    }

    /// [goal check] Whether a plain route search ([`Self::start_route`]) from floor `start` to floor `goal` at `time`, with no
    /// filter of the body's own ([`RouteFilter::open`]), is answered "no way" before a floor is searched, and by which check: the
    /// checks of `Regions::start_route_search_reaching`, with this search's floor and region tests ([`Self::route_floor_open`],
    /// [`Self::route_region_open`]: the zones as the body arriving finds them, the spawn rule, the band legs). The plays ask it
    /// of a goal before they pick it, so a goal the drive's search refuses at once is never picked: the bench's "no way" ticks
    /// were bots standing at such goals, searched again every 0.5 s and given up for 5 s at a time (`unreachable.rs`).
    ///
    /// Exact for the open filter: the regions' search finds a chain of regions exactly when a breadth-first walk over the same
    /// links and the same region test does (the goal's region let in whatever its test, the start's always). A filter of the
    /// body's own (its shut landings, its team's traps' floors) only shuts more, so a goal refused here is refused by every search
    /// the drive makes for a plain route; a crossing of zones is the caller's to allow for (`crossing::wanted`).
    ///
    /// The regions let through from a start are kept by start, clock, side and objective: a bot's spots at one think share one walk
    /// over the regions (a few thousand), and each goal then costs a few bit tests (a goal on a zone margin's band walks again
    /// with its band leg in).
    pub fn search_rules_out(&self, start: NodeId, goal: NodeId, time: u32, side: Option<i32>, objective: bool) -> Option<RuledOut> {
        let grid = &self.world.grid;
        let n = grid.len();
        if start as usize >= n || goal as usize >= n || !grid.may_reach(start, goal) {
            return Some(RuledOut::Pieces);
        }
        if start == goal {
            return None;
        }
        let filter = RouteFilter::open();
        let at = grid.position(start);
        let legs = self.band_legs(start, goal);
        if !grid.entered_from(goal, |b| b == start || self.route_floor_open(b, time, side, objective, at, &filter, &legs)) {
            return Some(RuledOut::Entry);
        }
        let regions = &self.base.regions;
        let (rf, rt) = (regions.of(start), regions.of(goal));
        if rf == rt {
            return None;
        }
        // Joined over regions no zone marks and the spawn rule lets in: every one passes the region test at any clock, so the
        // regions' search finds a chain (most goals; no walk over the regions at this clock).
        let dry = self.dry_parts(side, objective);
        if let Some(part) = dry[rf as usize]
            && (dry[rt as usize] == Some(part) || regions.into(rt).iter().any(|&u| dry[u as usize] == Some(part)))
        {
            return None;
        }
        let has = |set: &[u64], r: u32| set[r as usize / 64] >> (r % 64) & 1 == 1;
        let joined = if legs.ways[1].as_ref().is_some_and(|way| !way.is_empty()) {
            // A goal on the band: its leg in opens its regions too, so this walk is its own.
            let open = self.open_regions_from(rf, |r| self.route_region_open(r, time, side, objective, at, &filter, &legs));
            has(&open, rt) || regions.into(rt).iter().any(|&u| has(&open, u))
        } else {
            let open = self.open_from(start, time, side, objective);
            has(&open, rt) || regions.into(rt).iter().any(|&u| has(&open, u))
        };
        (!joined).then_some(RuledOut::Corridor)
    }

    /// [goal check] Whether a goal floor `goal` that [`Self::search_rules_out`] refused from floor `start` at `time` is one the
    /// caller refuses (`refuses`: no crossing of zones is asked for it, `Ctx::search_refuses`), kept by start, goal, bot (`place`:
    /// the crossing's test reads its body, its health, pools and armour, which hold within one clock), clock, side and objective:
    /// the plays ask of one goal again and again at one think and at the commander's poll (the bench's level_03 Batteries:
    /// 287,079 refused asks in one match, each crossing test two floods of the regions). With whether the answer was made now
    /// (the caller's log line once).
    pub fn refusal_kept(
        &self,
        (start, goal, place): (NodeId, NodeId, usize),
        (time, side, objective): (u32, Option<i32>, bool),
        refuses: impl FnOnce() -> bool,
    ) -> (bool, bool) {
        let key = (start, goal, place, time, side, objective);
        if let Some(&kept) = self.refusals_kept.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return (kept, false);
        }
        let answer = refuses();
        let mut kept = self.refusals_kept.lock().unwrap_or_else(|e| e.into_inner());
        // One clock's answers are of no use at the next: dropped once there are many.
        if kept.len() >= REFUSALS_KEPT {
            kept.clear();
        }
        kept.insert(key, answer);
        (answer, true)
    }

    /// [goal check] The regions a plain search from floor `start` at `time` lets through with no goal on the band (the start's
    /// band leg out only), a bit a region ([`Self::search_rules_out`]), kept.
    fn open_from(&self, start: NodeId, time: u32, side: Option<i32>, objective: bool) -> Arc<Vec<u64>> {
        let key = (start, time, side, objective);
        if let Some((_, set)) = self.open_from.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) {
            return set.clone();
        }
        let filter = RouteFilter::open();
        let at = self.world.grid.position(start);
        let legs = BandLegs { ways: [self.band_way(start, BandEnd::Out), None] };
        let regions = &self.base.regions;
        let set = Arc::new(self.open_regions_from(regions.of(start), |r| {
            self.route_region_open(r, time, side, objective, at, &filter, &legs)
        }));
        let mut kept = self.open_from.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() >= OPEN_FROM_KEPT {
            kept.remove(0);
        }
        kept.push((key, set.clone()));
        set
    }

    /// [goal check] The strongly joined parts of the regions no zone marks and the spawn rule lets in for `side` (bound for their
    /// base if `objective`), over the regions' links among them: per region its part's label, none for the others. Two
    /// regions of one part reach each other through regions [`Self::region_allowed_from`] lets through at every clock and from
    /// every start ([`Self::search_rules_out`]'s shortcut). Made once a match for each side and objective (the zones' baked
    /// marks and the spawn areas are the map's).
    fn dry_parts(&self, side: Option<i32>, objective: bool) -> DryParts {
        let key = (side, objective);
        if let Some((_, parts)) = self.dry_parts.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) {
            return parts.clone();
        }
        let regions = &self.base.regions;
        let n = regions.len();
        let dry: Vec<bool> = (0..n as u32)
            .map(|r| {
                let middle = regions.middle(r);
                self.spawn_ok(middle, side, objective) && self.hazards.zone_of(middle).is_none()
            })
            .collect();
        // Kosaraju: the finishing order over the links out, then the parts over the links in, in reverse of it.
        let mut order = Vec::with_capacity(n);
        let mut seen = vec![false; n];
        for root in 0..n as u32 {
            if !dry[root as usize] || seen[root as usize] {
                continue;
            }
            seen[root as usize] = true;
            let mut stack = vec![(root, 0usize)];
            while let Some(&(r, next)) = stack.last() {
                match regions.out(r).get(next) {
                    Some(&(v, _)) => {
                        if let Some(top) = stack.last_mut() {
                            top.1 += 1;
                        }
                        if dry[v as usize] && !seen[v as usize] {
                            seen[v as usize] = true;
                            stack.push((v, 0));
                        }
                    }
                    None => {
                        order.push(r);
                        stack.pop();
                    }
                }
            }
        }
        let mut parts: Vec<Option<u32>> = vec![None; n];
        let mut label = 0;
        for &root in order.iter().rev() {
            if parts[root as usize].is_some() {
                continue;
            }
            parts[root as usize] = Some(label);
            let mut stack = vec![root];
            while let Some(r) = stack.pop() {
                for &u in regions.into(r) {
                    if dry[u as usize] && parts[u as usize].is_none() {
                        parts[u as usize] = Some(label);
                        stack.push(u);
                    }
                }
            }
            label += 1;
        }
        let parts = Arc::new(parts);
        self.dry_parts.lock().unwrap_or_else(|e| e.into_inner()).push((key, parts.clone()));
        parts
    }

    /// [goal check] The regions reached from region `start` over the regions' links through regions `open` lets through (the
    /// start's always), a bit a region.
    fn open_regions_from(&self, start: u32, open: impl Fn(u32) -> bool) -> Vec<u64> {
        let regions = &self.base.regions;
        let mut seen = vec![0u64; regions.len().div_ceil(64)];
        let mut queue = vec![start];
        seen[start as usize / 64] |= 1 << (start % 64);
        while let Some(r) = queue.pop() {
            for &(to, _) in regions.out(r) {
                let (word, bit) = (to as usize / 64, 1u64 << (to % 64));
                if seen[word] & bit == 0 && open(to) {
                    seen[word] |= bit;
                    queue.push(to);
                }
            }
        }
        seen
    }

    /// The way so far of a [`Self::start_route`] search under way
    /// ([`path::Planning::partial`]), with the arguments it started with
    /// (`start`: its start floor).
    pub fn partial_route(
        &self,
        planning: &path::Planning,
        (start, goal): (NodeId, NodeId),
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<Route> {
        let grid = &self.world.grid;
        let at = grid.position(start);
        let legs = self.band_legs(start, goal);
        planning.partial(grid, |node| self.route_floor_open(node, time, side, objective, at, filter, &legs))
    }

    /// A [`Self::start_route`] search goes on: the route, or none, once it
    /// ends; `None` while it goes on. The floors let through must be those
    /// it started with: the same arguments (`start`: its start floor), and
    /// the hazards as they were ([`Hazards::version`]).
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn resume_route(
        &self,
        planning: &mut path::Planning,
        (start, goal): (NodeId, NodeId),
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::intent_counts::stale() {
            super::intent_counts::count(super::intent_counts::SEARCHES);
        }
        let grid = &self.world.grid;
        let at = grid.position(start);
        let weight = |node| filter.weight(grid, node);
        let legs = self.band_legs(start, goal);
        let ended = planning.resume(
            grid,
            &self.base.regions,
            &self.base.hot,
            |node| self.route_floor_open(node, time, side, objective, at, filter, &legs),
            |region| self.route_region_open(region, time, side, objective, at, filter, &legs),
            &weight,
            iters,
        );
        // [bot CPU] A soft-filtered search that ended over the whole grid with no way, kept for the next ask ([`SoftNoWays`]).
        if let (Some(key), Some(exhausted)) = (SoftNoWays::key(start, goal, filter), planning.take_exhausted()) {
            self.soft_noways.lock().unwrap_or_else(|e| e.into_inner()).keep(key, exhausted);
        }
        ended
    }

    /// [`Self::start_route`] with the floors `crossable` gives open as well
    /// (floors of zones on all match a bot may walk across,
    /// `crossing::crossable`), off another side's spawn area all the same: a
    /// crossing's search, after the plain one found no way or a long one
    /// (`crossing.rs`). Regions are let through but for another side's spawn
    /// area: the floors decide. Every floor is also one `hard` keeps open (the search filter's hard part,
    /// `RouteFilter::hard_open`: the landings this body gave up), as for the plain search ([`Self::crossing_allowed`]).
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::result_large_err)]
    #[cfg_attr(test, track_caller)]
    pub fn start_crossing(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        reach: mapdata::Reach,
        walks: Option<Arc<mapdata::regions::ShutWalks>>,
        iters: &mut usize,
    ) -> Result<Option<Route>, path::Planning> {
        self.start_crossing_weighted(start, goal, time, side, objective, hard, crossable, None, reach, walks, iters)
    }

    /// [`Self::start_crossing`] with an optional per-floor A* weight (`weight >= 1.0`):
    /// used strictly for `Collect` battery crossings (`CrossBody::battery_hurt`) so motor routing
    /// follows the same low-intensity fringe route as `collect::routed_crossing_on`.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::result_large_err)]
    #[cfg_attr(test, track_caller)]
    pub fn start_crossing_weighted(
        &self,
        start: NodeId,
        goal: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        weight: Option<&dyn Fn(NodeId) -> f32>,
        reach: mapdata::Reach,
        walks: Option<Arc<mapdata::regions::ShutWalks>>,
        iters: &mut usize,
    ) -> Result<Option<Route>, path::Planning> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::intent_counts::stale() {
            super::intent_counts::count(super::intent_counts::SEARCHES);
        }
        let at = self.world.grid.position(start);
        path::plan_start(
            &self.world.grid,
            &self.base.regions,
            &self.base.hot,
            start,
            goal,
            |node| self.crossing_allowed(node, time, side, objective, at, &hard, &crossable),
            |region| self.spawn_ok(self.base.regions.middle(region), side, objective),
            reach,
            weight,
            walks,
            iters,
        )
    }

    /// A [`Self::start_crossing`] search goes on, as
    /// [`Self::resume_route`] (the same arguments, `hard` and `crossable` too).
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn resume_crossing(
        &self,
        planning: &mut path::Planning,
        start: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        self.resume_crossing_weighted(planning, start, time, side, objective, hard, crossable, &|_| 1.0, iters)
    }

    /// A [`Self::start_crossing_weighted`] search goes on with `weight`.
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(test, track_caller)]
    pub fn resume_crossing_weighted(
        &self,
        planning: &mut path::Planning,
        start: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        hard: impl Fn(NodeId) -> bool,
        crossable: impl Fn(NodeId) -> bool,
        weight: &dyn Fn(NodeId) -> f32,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        #[cfg(test)]
        let _asker = path::slowest::Scope::at(std::panic::Location::caller());
        #[cfg(test)]
        if super::intent_counts::stale() {
            super::intent_counts::count(super::intent_counts::SEARCHES);
        }
        let at = self.world.grid.position(start);
        planning.resume(
            &self.world.grid,
            &self.base.regions,
            &self.base.hot,
            |node| self.crossing_allowed(node, time, side, objective, at, &hard, &crossable),
            |region| self.spawn_ok(self.base.regions.middle(region), side, objective),
            weight,
            iters,
        )
    }

    /// A crossing's floors: [`Self::allowed_from`]'s, and those `crossable`
    /// gives off another side's spawn area; every one of them open by `hard` (the search filter's hard part). Before,
    /// `hard` reached the zone floors alone (inside `crossable`): an ordinary floor was open to the crossing whatever the
    /// body had shut, so a jump's landing it gave up was routed onto again by the crossing that follows the plain
    /// search's "no way", and the motor, out of tries at the link, failed it on its first tick, every tick (the bench's
    /// Mamayev Kurgan batteries, seed 3: 1,146 failures of one link by one bot, `drive` setting the crossing's route).
    #[allow(clippy::too_many_arguments)]
    fn crossing_allowed(
        &self,
        node: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        from: Vec3,
        hard: &impl Fn(NodeId) -> bool,
        crossable: &impl Fn(NodeId) -> bool,
    ) -> bool {
        hard(node) && (self.allowed_from(node, time, side, objective, from) || (crossable(node) && self.spawn_ok(node, side, objective)))
    }

    /// Whether the floors a body on `from` may walk to
    /// ([`Self::allowed_from`]) are at most `max` and walled by zones on all
    /// match: every floor refused at their edge is one only such zones mark
    /// ([`Hazards::only_fixed_at`]), none another side's spawn area or a zone
    /// that switches. A bot that fell or was pushed into such a patch has no
    /// route anywhere (Mamayev Kurgan's fire soft damage, 0.04 a second,
    /// rings 92 floors below a Cut spot).
    pub fn ringed(
        &self,
        from: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        max: usize,
    ) -> bool {
        self.ringed_for(from, time, side, objective, max, |_| true)
    }

    /// [no-way crossing] [`Self::ringed`] for a body that takes no link onto a floor `open` shuts (the landings of the jumps
    /// and drops it gave up, the team's dead links: `RouteFilter::hard_open`): such a link is no way out of the patch, nor
    /// its wall. Mamayev Kurgan's pit: its ways out of the fire's ring are gap jumps the client does not make from rest; with
    /// them shut the body is ringed, with them open it is not.
    #[allow(clippy::too_many_arguments)]
    pub fn ringed_for(
        &self,
        from: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
        max: usize,
        open: impl Fn(NodeId) -> bool,
    ) -> bool {
        let grid = &self.world.grid;
        let at = grid.position(from);
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = vec![from];
        let mut walled = false;
        while let Some(n) = queue.pop() {
            for (b, _) in grid.links(n) {
                if seen.contains(&b) || !open(b) {
                    continue;
                }
                if self.allowed_from(b, time, side, objective, at) {
                    if seen.len() >= max {
                        return false;
                    }
                    seen.insert(b);
                    queue.push(b);
                } else if self.hazards.only_fixed_at(b) && self.spawn_ok(b, side, objective) {
                    walled = true;
                } else {
                    return false;
                }
            }
        }
        walled
    }

    /// The way out for a body on `from`, a floor it may not walk on now
    /// (inside a zone it was pushed or stepped into, or one about to come
    /// on): to a floor at least [`ESCAPE_MIN_M`] off that it may walk on
    /// and every floor next to it too (clear of the zone's edge). No route
    /// to any goal starts there, so without it the body would stand in the
    /// fire.
    ///
    /// The search never goes down into a zone stronger than the body's own
    /// (`Tactics::escape`): the floors open to it are those no zone
    /// marks, those of the start's own zones, those it may walk on, and
    /// those whose hit a second is not above the start's. From a mild zone
    /// the nearest way out may be over a strong one beside it (the 0.90
    /// stretch of the zone-damage bench); this goes round it, a few metres
    /// more. When that finds no way (nested zones, deep in a big zone) the
    /// ceiling is lifted and the nearest way over any floors is taken, as
    /// it was; so is the route to the way out when none stays under it.
    ///
    /// Which way out: the ways out within [`ESCAPE_BAND_M`] of the nearest,
    /// one a metre round the zone ([`ESCAPE_SPACING_M`]).
    /// - With no `goal`, the nearest.
    /// - With a goal, the one with the least way in the zone (×
    ///   [`ESCAPE_IN_WEIGHT`]) plus the line from it to the goal. A way out
    ///   other than the nearest only when the zone stays off till the body
    ///   is out at a walk ([`ESCAPE_WALK_MPS`]), or it is mild
    ///   ([`MILD_HIT_PS`]): forward through a zone that is off, back out of
    ///   one that is on. The Cologne anomaly bench (runs 2b and 8): the
    ///   nearest way out alone went back the way it came, then in again.
    /// - None within [`ESCAPE_FLOORS`] (deep in a big zone): the way out
    ///   the zone's exit field gives ([`Self::exit_of`]).
    ///
    /// `filter`: its hard part (the landings of jumps and drops the body gave up,
    /// [`super::stuck::Stuck::shut_landings`]): neither the search nor the
    /// route to the way out goes over what it shuts.
    pub fn escape(
        &self,
        from: NodeId,
        goal: Option<Vec3>,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<Route> {
        self.escape_way(from, goal, time, side, objective, filter).map(|(route, _)| route)
    }

    /// [`Self::escape`] and how its way out was found ([`EscapeEnd`]). [zone exit clear] A search that stops at
    /// [`ESCAPE_FLOORS`] with no way out (a zone wider than it reaches: Cologne's batteries zone marks 466,125 floors) takes
    /// the exit field's way ([`Self::exit_of`]) at once: the search with the ceiling lifted reaches no farther.
    pub fn escape_way(
        &self,
        from: NodeId,
        goal: Option<Vec3>,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<(Route, EscapeEnd)> {
        let grid = &self.world.grid;
        let shut = |n: NodeId| !filter.hard_open(grid, n);
        let ok = |n: NodeId| self.allowed(n, time, side, objective);
        let (start_hit, start_set) = (
            self.hazards.hit_per_s(from).min(ESCAPE_HIT_CAP),
            self.hazards.set_of(from),
        );
        // Floors open to the search under a ceiling on a zone's hit.
        let open_under = |ceiling: f32| {
            move |n: NodeId| {
                self.hazards.set_of(n).is_none()
                    || self.hazards.set_of(n) == start_set
                    || ok(n)
                    || self.hazards.hit_per_s(n).min(ESCAPE_HIT_CAP) <= ceiling
            }
        };
        let start = grid.position(from);
        // [hazard.leave_islands] A dry island is no way out: the search goes on over it to the floors the spawns reach.
        let island = self.island_test();
        let skipped = std::cell::Cell::new(false);
        let search = |open: &dyn Fn(NodeId) -> bool| EscapeScratch::with(grid.len(), from, |seen, queue| {
            // [bot CPU] The floors seen by a stamp a floor and the queue's buffer, kept between calls ([`EscapeScratch`]): the same
            // floors in the same order as the fresh set and queue each call had (a bot borne in a zone asks every tick).
            let mut first: Option<f32> = None;
            // The ways out, each with the way to it.
            let mut outs: Vec<(NodeId, f32)> = Vec::new();
            let mut capped = false;
            while let Some((a, d)) = queue.pop_front() {
                if first.is_some_and(|first| d > first + ESCAPE_BAND_M) {
                    break;
                }
                let at = grid.position(a);
                let out = at.distance_xz(start) >= ESCAPE_MIN_M && ok(a) && grid.links(a).all(|(b, _)| ok(b));
                if out && island(a) {
                    skipped.set(true);
                } else if out {
                    first.get_or_insert(d);
                    if !outs
                        .iter()
                        .any(|&(out, _)| grid.position(out).distance_xz(at) < ESCAPE_SPACING_M)
                    {
                        outs.push((a, d));
                    }
                    continue;
                }
                if seen.len() > ESCAPE_FLOORS {
                    capped = true;
                    break;
                }
                for (b, _) in grid.links(a) {
                    if grid.plans(a, b) && !shut(b) && open(b) && seen.insert(b) {
                        queue.push_back((b, d + grid.position(b).distance_xz(at)));
                    }
                }
            }
            (outs, capped)
        });
        let mut ceiling = start_hit;
        let (mut outs, mut capped) = search(&open_under(ceiling));
        if outs.is_empty() && !capped && ceiling.is_finite() {
            ceiling = f32::INFINITY;
            (outs, capped) = search(&open_under(ceiling));
        }
        let nearest = outs.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1));
        // Out of a spawn area (no zone there): the nearest way, as ever.
        let goal = goal.filter(|_| self.hazards.marked_at(from));
        let out = match (goal, nearest) {
            (Some(goal), Some(nearest)) => {
                let mild = mild(self.hazards.hit_per_s(from));
                let in_time = |d: f32| {
                    let walk_ms = (d / ESCAPE_WALK_MPS * 1000.0) as u32;
                    self.hazards.allowed_for(from, time, walk_ms)
                };
                let score = |&(out, d): &(NodeId, f32)| {
                    d * ESCAPE_IN_WEIGHT + grid.position(out).distance_xz(goal)
                };
                outs.iter()
                    .filter(|&&(out, d)| out == nearest.0 || mild || in_time(d))
                    .min_by(|a, b| score(a).total_cmp(&score(b)))
                    .map(|&(out, _)| out)
            }
            (None, nearest) => nearest.map(|(out, _)| out),
            (Some(_), None) => None,
        };
        #[cfg(test)]
        escapes::count(out.is_some(), out.is_some() && out != nearest.map(|n| n.0));
        #[cfg(test)]
        if skipped.get() {
            islands::count(islands::OUTS_SKIPPED);
        }
        let (out, end) = match out {
            Some(out) => (out, EscapeEnd::Searched),
            None => {
                let end = if capped { EscapeEnd::FieldPastSearch } else { EscapeEnd::FieldNoneFound };
                (self.exit_of(from, side, objective)?, end)
            }
        };
        #[cfg(test)]
        escapes::count_field(end);
        let open = open_under(ceiling);
        let route = self
            .plan_escape_bounded(from, out, |n| !shut(n) && open(n), ESCAPE_PLAN_ITERS)
            .or_else(|| self.plan_escape_bounded(from, out, |n| !shut(n), ESCAPE_PLAN_ITERS));
        #[cfg(test)]
        if let Some(route) = &route {
            self.count_escape_route(route, from, time, side, objective);
        }
        route.map(|route| (route, end))
    }

    /// Region-corridored, iteration-bounded route plan used for escaping a zone or ring (`escape_way`, `out_of_ring`),
    /// preventing uncapped whole-grid A* floods on large maps.
    pub(crate) fn plan_escape_bounded(
        &self,
        from: NodeId,
        to: NodeId,
        allowed: impl Fn(NodeId) -> bool,
        max_iters: usize,
    ) -> Option<Route> {
        let mut iters = max_iters;
        match path::plan_start(
            &self.world.grid,
            &self.base.regions,
            &self.base.hot,
            from,
            to,
            allowed,
            |_| true,
            mapdata::Reach::FULL,
            None,
            None,
            &mut iters,
        ) {
            Ok(route) => route,
            Err(_) => {
                log::debug!("tactics: plan_escape_bounded capped at {max_iters} iters ({from} -> {to})");
                None
            }
        }
    }

    /// [`grenade_avoid`](super::tuning::AvoidTuning) The floor a body at
    /// `from` steps to, to be out of the blast of a grenade at `rest`: the
    /// nearest floor it may stand on whose chest is `radius` or more from
    /// `rest`, by the way over the floors it may walk (what
    /// [`Self::allowed`] and `filter` let through; a link the planner does
    /// not use is not walked), within `reach_m` of walking. With none in
    /// reach, the floor in reach farthest from `rest`, if that is
    /// [`STEP_OUT_GAIN_M`] farther than where the body stands (it goes as far
    /// as it gets, and stays when it is at the best of it). From a floor
    /// already outside, the nearest floor outside is its own: it stays.
    ///
    /// One breadth-first search like [`Self::escape`]'s, over the floors
    /// within the reach only: about 10,000 at most, once for each body that
    /// steps out of each grenade.
    #[allow(clippy::too_many_arguments)]
    pub fn step_out(
        &self,
        from: NodeId,
        rest: Vec3,
        radius: f32,
        reach_m: f32,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<Vec3> {
        self.step_out_where(from, rest, radius, reach_m, time, side, objective, filter, false)
    }

    /// [`Self::step_out`], with `never_nearer`: a floor nearer `rest` than where the body stands (by more than
    /// [`STEP_OUT_GAIN_M`]) is not walked over, so the way found never leads toward the blast and back out of it.
    #[allow(clippy::too_many_arguments)]
    pub fn step_out_where(
        &self,
        from: NodeId,
        rest: Vec3,
        radius: f32,
        reach_m: f32,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        never_nearer: bool,
    ) -> Option<Vec3> {
        let grid = &self.world.grid;
        let scan = self.step_out_scan(from, rest, radius, reach_m, time, side, objective, filter, 1, never_nearer);
        match scan.outside.first() {
            Some(&node) => Some(grid.position(node)),
            None => scan.farthest.filter(|&(_, far)| far > scan.start_far + STEP_OUT_GAIN_M).map(|(node, _)| grid.position(node)),
        }
    }

    /// [`Self::step_out`] checked by the route the body will walk (register #30): the floors outside `radius`, nearest by link
    /// distance first (at most [`STEP_OUT_CANDIDATES`] of them, so the planner runs on few), the first whose planned route
    /// ([`Self::route_nodes`], the walker's own) is within `reach_m` of walking; else the farthest floor within `far_m` (the
    /// most the time could allow, at the sprint), as [`Self::step_out`] gives it: a body that cannot get out of the blast still
    /// goes as far from it as it gets, the damage falling with the distance. The link distance is a lower bound of a walk, not the walk: a floor a drop below, round a
    /// wall or by stairs is further than it counts.
    #[allow(clippy::too_many_arguments)]
    pub fn step_out_routes(
        &self,
        from: NodeId,
        rest: Vec3,
        radius: f32,
        reach_m: f32,
        far_m: f32,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
    ) -> Option<(Vec3, StepOutPick)> {
        let grid = &self.world.grid;
        let scan = self.step_out_scan(from, rest, radius, reach_m.max(far_m), time, side, objective, filter, STEP_OUT_CANDIDATES, false);
        for (k, &node) in scan.outside.iter().enumerate() {
            let fits = node == from
                || self
                    .route_nodes(from, node, time, side, objective, filter)
                    .is_some_and(|route| route.length() <= reach_m);
            if fits {
                return Some((grid.position(node), if k == 0 { StepOutPick::Nearest } else { StepOutPick::Later }));
            }
        }
        scan.farthest
            .filter(|&(_, far)| far > scan.start_far + STEP_OUT_GAIN_M)
            .map(|(node, _)| (grid.position(node), StepOutPick::Farthest))
    }

    /// The breadth-first search of [`Self::step_out`] over the floors within `reach_m` of walking: the floors outside `radius`
    /// (chest to `rest`) it finds, in order, up to `want` of them, and the floor in reach farthest from `rest`.
    #[allow(clippy::too_many_arguments)]
    fn step_out_scan(
        &self,
        from: NodeId,
        rest: Vec3,
        radius: f32,
        reach_m: f32,
        time: u32,
        side: Option<i32>,
        objective: bool,
        filter: &RouteFilter,
        want: usize,
        never_nearer: bool,
    ) -> StepOutScan {
        use super::view::CHEST;
        let grid = &self.world.grid;
        let up = Vec3::new(0.0, CHEST, 0.0);
        let far = |n: NodeId| (grid.position(n) + up - rest).length();
        let nearest_allowed = if never_nearer { far(from) - STEP_OUT_GAIN_M } else { f32::NEG_INFINITY };
        let open = |n: NodeId| self.allowed(n, time, side, objective);
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = std::collections::VecDeque::from([(from, 0.0f32)]);
        let mut scan = StepOutScan { outside: Vec::new(), farthest: None, start_far: far(from) };
        while let Some((a, d)) = queue.pop_front() {
            let (here, ok) = (far(a), open(a));
            if ok && here >= radius {
                scan.outside.push(a);
                if scan.outside.len() >= want {
                    break;
                }
            } else if ok && scan.farthest.is_none_or(|(_, best)| here > best) {
                scan.farthest = Some((a, here));
            }
            if seen.len() > STEP_OUT_FLOORS {
                break;
            }
            let at = grid.position(a);
            for (b, _) in grid.links(a) {
                // Once on an open floor (`ok`), never expand through active zones/closed floors;
                // a body already starting inside a zone (`!ok`) may traverse zone floors until leaving.
                if !grid.plans(a, b)
                    || !filter.hard_open(grid, b)
                    || (ok && !open(b))
                    || seen.contains(&b)
                    || far(b) < nearest_allowed
                {
                    continue;
                }
                let next = d + grid.position(b).distance_xz(at);
                if next <= reach_m {
                    seen.insert(b);
                    queue.push_back((b, next));
                }
            }
        }
        scan
    }

    /// The bench's counts of what a way out passes ([`escapes::counts`]): a
    /// zone stronger than the one it starts in (sampled every half metre
    /// along the route), and a drop that lands on a floor a zone marks.
    #[cfg(test)]
    fn count_escape_route(
        &self,
        route: &Route,
        from: NodeId,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) {
        let grid = &self.world.grid;
        let start_hit = self.hazards.hit_per_s(from).min(ESCAPE_HIT_CAP);
        let bad = |n: NodeId| {
            !self.hazards.set_of(n).is_none()
                && !self.allowed(n, time, side, objective)
                && self.hazards.hit_per_s(n).min(ESCAPE_HIT_CAP) > start_hit + 1e-6
        };
        let mut s = 0.0;
        let mut crossed = false;
        while s <= route.length() {
            crossed |= grid.locate(route.point_at(s), 1.0).is_some_and(bad);
            s += 0.5;
        }
        let dropped = route
            .points()
            .windows(2)
            .any(|w| w[0].at.y - w[1].at.y >= 1.0 && bad(w[1].node));
        escapes::count_route(crossed, dropped);
    }

    /// The floor no zone marks that the exit field leads to from `from`, a
    /// floor a zone marks: the field is a breadth-first search inward from
    /// the unmarked floors at the zones' edges over the marked ones, made
    /// once a match when first wanted (a few ms on the largest maps' tens
    /// of thousands of marked floors). For a body deeper in a zone than
    /// [`Self::escape`]'s search reaches (the Cologne bench's run 5: 25 m
    /// into a big zone, 73 escapes found nothing and it stood 37 s).
    /// [zone exit clear] The floor it leads to is clear by [`EXIT_CLEAR_M`] of the zones' floors and of the spawn areas a
    /// body of `side` may not enter ([`Self::spawn_ok`]), where the zone has one: an end any route may have.
    pub fn exit_of(&self, from: NodeId, side: Option<i32>, objective: bool) -> Option<NodeId> {
        // The field is made of the baked marks alone; a floor only a live field marks has its own way out.
        if self.hazards.set_of(from).baked() == 0 {
            return self.live_exit_of(from, side, objective);
        }
        let rule = side.filter(|_| !objective);
        // [exit fields at load] The base's, made with the map; a rule it has none for (a side with no spawn) at first want.
        if let Some((_, field)) = self.base.exit_fields.fields.iter().find(|(r, _)| *r == rule) {
            return field.get(&from).copied();
        }
        let field = {
            let mut cache = self
                .exit_field
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            cache
                .entry(rule)
                .or_insert_with(|| Arc::new(self.base.exit_field(rule, &self.base.exit_field_edge())))
                .clone()
        };
        field.get(&from).copied()
    }

    /// The floor no zone marks that a breadth-first walk from `from`, a floor only live fields mark (`Hazards::live`),
    /// first comes to over the marked floors, within [`LIVE_EXIT_FLOORS`] (the live fields come and go, so there is
    /// no field kept as for the baked zones). None when no live field lies on `from`.
    fn live_exit_of(&self, from: NodeId, side: Option<i32>, objective: bool) -> Option<NodeId> {
        if self.hazards.live.set_of(from) == 0 {
            return None;
        }
        let grid = &self.world.grid;
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(a) = queue.pop_front() {
            for (b, _) in grid.links(a) {
                if !grid.plans(a, b) || !seen.insert(b) {
                    continue;
                }
                // [zone exit clear] The first floor no field marks that is clear of the marked ones and of the refused
                // spawn floors by EXIT_CLEAR_M.
                let refused = |n: NodeId| !self.hazards.set_of(n).is_none() || !self.spawn_ok(n, side, objective);
                if !refused(b) && self.clear_of(b, refused) {
                    return Some(b);
                }
                if seen.len() < LIVE_EXIT_FLOORS {
                    queue.push_back(b);
                }
            }
        }
        None
    }

    /// [zone exit clear] Whether no floor `marked` takes lies within [`EXIT_CLEAR_M`] across of `end` (the floors its links
    /// reach within it): a body arrived at `end` ([`ARRIVE_M`]) stands on none.
    fn clear_of(&self, end: NodeId, marked: impl Fn(NodeId) -> bool) -> bool {
        let grid = &self.world.grid;
        let at = grid.position(end);
        let mut seen = vec![end];
        let mut next = 0;
        while let Some(&a) = seen.get(next) {
            next += 1;
            if marked(a) {
                return false;
            }
            for (b, _) in grid.links(a) {
                if grid.position(b).distance_xz(at) <= EXIT_CLEAR_M && !seen.contains(&b) {
                    seen.push(b);
                }
            }
        }
        true
    }

    /// Whether the route a body at `feet` holds is shut ahead: a floor a
    /// zone marks within [`HELD_AHEAD_M`] along it is not open when the
    /// body can get there ([`Self::allowed_from`]'s test). A route is
    /// planned for the zones as they were then; a zone that came on since,
    /// or one the body is late for, would be walked into (the Cologne
    /// anomaly bench, runs 1 and 3: 1.2 s on a zone's floors while on).
    ///
    /// On a crossing (`crossing`, `crossing.rs`), the floors only zones on all
    /// match mark do not shut it: the crossing was weighed when planned.
    ///
    /// [A395a] A body on a zone's refused floors (`walk`: its walk out's route) is not looked over on a route planned
    /// since its walk began ([`WalkRoute::Planned`]): the search's start inside the zone ([`Self::escape`]) took the way
    /// out, or forward through a zone that stays off till the body is out; nor with no walk (`Feel::zone_lines` off). The
    /// route it held before ([`WalkRoute::Held`]) is shut when it does not leave those floors within the way out's reach
    /// ([`Self::zone_exit`]): a floor shut when the body gets there, farther off than that reach, before any open one.
    /// Its walk would follow such a route on across the zone, each tick's lines within the reach of where the feet are
    /// then ([`Self::clear_line_leaving`]): 29 to 33 of the 42 bot-seconds on hurt floors after a walk out in a
    /// Mamayev Kurgan trace. Planned again from where it stands, it takes the way out.
    pub fn route_shut_ahead(
        &self,
        route: &mut Route,
        feet: Vec3,
        time: u32,
        crossing: bool,
        walk: Option<WalkRoute>,
    ) -> bool {
        if self.hazards.zones.is_empty() && self.hazards.live.is_empty() {
            return false;
        }
        let grid = &self.world.grid;
        let (from, _) = route.progress(feet);
        let to = (from + HELD_AHEAD_M).min(route.length());
        let steps = ((to - from) / HELD_STEP_M).ceil().max(0.0) as u32;
        // [route shut] The floors the route stands on, in order: a walked leg's floor every `HELD_STEP_M`; a jump or drop leg
        // its take-off and its landing, never a point of its flight (a gap jump's air over a zone's floor in the gap is no walk
        // there: the search crossed it by the link, and `grid.locate` of the air point found the floor 2.4 m under it, tdm m6
        // s2's place 15 standing 20 s while its every route was shut so).
        let mut stood: Vec<Vec3> = Vec::with_capacity(steps as usize + 3);
        let mut last_leg = None;
        for k in 0..=steps {
            let s = (from + k as f32 * HELD_STEP_M).min(to);
            match route.flight_leg(s) {
                Some(leg) if last_leg != Some(leg) => {
                    last_leg = Some(leg);
                    stood.push(route.points()[leg - 1].at);
                    stood.push(route.points()[leg].at);
                }
                Some(_) => {}
                None => stood.push(route.floor_point(s)),
            }
        }
        #[cfg(test)]
        if last_leg.is_some() {
            shut_flights::count();
        }
        let mut points = stood.into_iter();
        // Shut at `point` when the body gets there.
        let shut_at = |point: &Vec3| {
            grid.locate(*point, 0.6).is_some_and(|node| {
                self.hazards.marked_at(node)
                    && !(crossing && self.hazards.only_fixed_at(node))
                    && !self.hazards.allowed_arriving(node, time, point.distance_xz(feet))
            })
        };
        if !grid.locate(feet, 1.5).is_some_and(|node| !self.hazards.allowed(node, time)) {
            return points.any(|point| shut_at(&point));
        }
        match (walk, self.zone_exit(feet, time)) {
            (None | Some(WalkRoute::Planned), _) | (_, None) => false,
            (Some(WalkRoute::Held), Some(exit)) => {
                let reach = exit.reach();
                points.take_while(shut_at).any(|point| point.distance_xz(feet) > reach)
            }
        }
    }

    /// Whether a step from `a` to `b` keeps off the zones' floors that are
    /// not open now ([`Hazards::allowed`]): walls and edges are not looked
    /// at (the stuck watch's keys are for those).
    pub fn zone_free_step(&self, a: Vec3, b: Vec3, time: u32) -> bool {
        let grid = &self.world.grid;
        (1..=3).all(|k| {
            let point = a + (b - a) * (k as f32 / 3.0);
            grid.locate(point, 1.0)
                .is_none_or(|node| self.hazards.allowed(node, time))
        })
    }

    /// Whether the way from `a` to `b` has a floor under it all along, every half metre: a floor a body stands on within
    /// [`FLOOR_STEP_NEAR_M`] across, no more than a lip's drop ([`mapdata::grid::LIP_DROP_M`]) under `a`'s feet and no more
    /// than the client's step ([`WalkGrid::body`]'s) over them. An edge with a fall past it, or a wall a walk does not get
    /// up, fails it. The stuck recovery's keys (`UnstickTuning::escape_floor`).
    pub fn floor_free_step(&self, a: Vec3, b: Vec3) -> bool {
        let grid = &self.world.grid;
        let step = grid.body().step;
        let n = (a.distance_xz(b) / 0.5).ceil().max(1.0) as u32;
        (1..=n).all(|k| {
            let point = a + (b - a) * (k as f32 / n as f32);
            grid.locate_within(point, FLOOR_STEP_NEAR_M, step).is_some_and(|node| {
                let y = grid.position(node).y;
                y >= a.y - mapdata::grid::LIP_DROP_M && grid.can_stand(node)
            })
        })
    }

    /// [ledge-drop escape] The fall of a way from `a` to `b` that goes down off an edge the body may take: every half metre a
    /// floor a body stands on within [`FLOOR_STEP_NEAR_M`] across (the highest under the point), no more than the client's step
    /// over the floor before it and no more than the harmless fall ([`mapdata::Body::max_drop`]) under `a`'s feet; the last one
    /// a lip's drop ([`mapdata::grid::LIP_DROP_M`]) or more under them (else [`Self::floor_free_step`] takes the way), on a
    /// floor the spawns walk to and that walks back to the main area ([`WalkGrid::reached`],
    /// [`WalkGrid::returns`]), so the step off ends on ground the routes go on from. `None` for any other way. The stuck
    /// recovery's last tries at a lip (`Bots::fixed`).
    pub fn drop_free_step(&self, a: Vec3, b: Vec3) -> Option<f32> {
        let grid = &self.world.grid;
        let (step, deepest) = (grid.body().step, a.y - grid.body().max_drop);
        let n = (a.distance_xz(b) / 0.5).ceil().max(1.0) as u32;
        let mut level = a.y;
        let mut last = None;
        for k in 1..=n {
            let point = a + (b - a) * (k as f32 / n as f32);
            let near = FLOOR_STEP_NEAR_M;
            let node = grid
                .floors_in([point.x - near, point.z - near, point.x + near, point.z + near])
                .filter(|&node| {
                    let at = grid.position(node);
                    at.distance_xz(point) <= near && at.y <= level + step && at.y >= deepest && grid.can_stand(node)
                })
                .max_by(|&p, &q| grid.position(p).y.total_cmp(&grid.position(q).y))?;
            level = grid.position(node).y;
            last = Some(node);
        }
        let fall = a.y - level;
        last.filter(|&node| fall >= mapdata::grid::LIP_DROP_M && grid.reached(node) && grid.returns(node)).map(|_| fall)
    }

    /// The rise of the lowest ledge a stuck body at `feet` facing `yaw` can
    /// jump up, if there is one ahead: a floor to stand on more than the
    /// client's step-up ([`STEP_UP_M`], which it walks up by itself) and at
    /// most [`MARGINAL_JUMP_M`] above the feet (under the standing jump's top,
    /// [`mapdata::grid::STANDING_JUMP_M`]), [`LEDGE_NEAR_M`]..[`LEDGE_FAR_M`]
    /// ahead along `yaw` and within [`LEDGE_ASIDE_M`] to a side. The
    /// unstick's forward jump (`Bots::fixed`): a body held by a ledge it
    /// walks at gets up it, any other stop backs off with no jump.
    pub fn ledge_ahead(&self, feet: Vec3, yaw: f32) -> Option<f32> {
        let grid = &self.world.grid;
        let [fx, fz] = super::kin::forward(yaw);
        let reach = LEDGE_FAR_M + LEDGE_ASIDE_M;
        grid.floors_in([
            feet.x - reach,
            feet.z - reach,
            feet.x + reach,
            feet.z + reach,
        ])
        .filter_map(|node| {
            let at = grid.position(node);
            let (ex, ez) = (at.x - feet.x, at.z - feet.z);
            let ahead = ex * fx + ez * fz;
            let across = (ex * fz - ez * fx).abs();
            let rise = at.y - feet.y;
            ((LEDGE_NEAR_M..=LEDGE_FAR_M).contains(&ahead)
                && across <= LEDGE_ASIDE_M
                && rise > STEP_UP_M
                && rise <= MARGINAL_JUMP_M
                && grid.can_stand(node))
            .then_some(rise)
        })
        .min_by(f32::total_cmp)
    }

    /// Whether a body walks from `a` to `b` in a line, on allowed floors.
    pub fn clear_line(&self, a: Vec3, b: Vec3, time: u32, side: Option<i32>) -> bool {
        self.clear_line_for(a, b, time, side, false)
    }

    /// [`Self::clear_line`], into their base if `objective`.
    pub fn clear_line_for(
        &self,
        a: Vec3,
        b: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) -> bool {
        let grid = &self.world.grid;
        let Some((from, to)) = line_ends(grid, a, b) else {
            return false;
        };
        path::straight_where(grid, from, to, |node| {
            self.allowed(node, time, side, objective)
        })
    }

    /// For a body with its feet at `feet` on floors a zone refuses at `time` ([`Hazards::allowed`]: the refusal
    /// [`Self::clear_line_for`] refuses its lines by): how it walks out ([`ZoneExit`]), and how far its walk may test a
    /// line over the refused floors, metres: the way to the nearest floor the zones allow and [`ZONE_EXIT_SLACK_M`] more.
    /// None where it stands on allowed floors. Its route out runs over the refused floors, so a line from it may cross as
    /// much of them as that way is long ([`Self::clear_line_leaving`]), and no more. A dry island counts as refused
    /// ([`Self::on_island`]): its way off crosses the ring. [A395a] With the capsule's marking
    /// (`HazardTuning::capsule_exits`) the walk out of a zone ([`ZoneExit::Out`]) starts only on the floors the client's
    /// damage zone lists a standing body on (`hazards::capsule_touches`); on the margin's band the body leaves the band
    /// over its floors and never a hurt one ([`ZoneExit::Band`]).
    pub fn zone_exit(&self, feet: Vec3, time: u32) -> Option<ZoneExit> {
        let grid = &self.world.grid;
        let here = grid.locate(feet, 1.5)?;
        let island = self.island_test();
        if self.hazards.allowed(here, time) && !island(here) {
            return None;
        }
        let nearest = |radius: f32| {
            grid.floors_in([feet.x - radius, feet.z - radius, feet.x + radius, feet.z + radius])
                .filter(|&node| {
                    self.hazards.allowed(node, time) && (grid.position(node).y - feet.y).abs() <= ZONE_EXIT_STOREY_M && !island(node)
                })
                .map(|node| grid.position(node).distance_xz(feet))
                .min_by(f32::total_cmp)
        };
        let depth = [2.0, 4.0, 8.0, 16.0, 32.0, ZONE_EXIT_MAX_M].into_iter().find_map(nearest).unwrap_or(ZONE_EXIT_MAX_M);
        let reach = depth + ZONE_EXIT_SLACK_M;
        // On the band by the floor's marks, and the client's capsule at the body's own feet touches no zone (the marks
        // test it at the floor's centre): else a walk out.
        let band = !island(here) && self.hazards.band_exit(here, time) && !self.hazards.hits_feet(grid, here, feet, time);
        Some(if band { ZoneExit::Band { reach } } else { ZoneExit::Out { reach } })
    }

    /// [`Self::clear_line_for`] for a body on refused floors ([`Self::zone_exit`]): the refused floors of the line's
    /// first stretch are walked, within the exit's reach of its start and before the first allowed floor, the way
    /// [`Self::clear_step_for`] lets a body out of a lip's band: out, not across a zone's core or back in. From the
    /// margin's band ([`ZoneExit::Band`]) only floors a body may stand on ([`Hazards::stand_allowed`]): no floor the
    /// zone hurts. The spawn rule still holds.
    pub fn clear_line_leaving(&self, a: Vec3, b: Vec3, time: u32, side: Option<i32>, objective: bool, exit: ZoneExit) -> bool {
        let grid = &self.world.grid;
        let Some((from, to)) = line_ends(grid, a, b) else {
            return false;
        };
        let left = std::cell::Cell::new(false);
        let island = self.island_test();
        let (reach, band) = match exit {
            ZoneExit::Out { reach } => (reach, false),
            ZoneExit::Band { reach } => (reach, true),
        };
        path::straight_where(grid, from, to, |node| {
            if !self.spawn_ok(node, side, objective) {
                return false;
            }
            if self.hazards.allowed(node, time) && !island(node) {
                left.set(true);
                return true;
            }
            !left.get() && grid.position(node).distance_xz(a) <= reach && (!band || self.hazards.capsule_clear(node, time))
        })
    }

    /// [`Self::clear_line_for`] over zones' floors too, those that switch
    /// as well as those on all match (the spawn rule still holds): the
    /// caller weighs every zone's damage (a battery's crossing, `collect`).
    /// No pocket or fall is checked either.
    pub fn clear_line_through_zones(
        &self,
        a: Vec3,
        b: Vec3,
        side: Option<i32>,
        objective: bool,
    ) -> bool {
        let grid = &self.world.grid;
        let Some((from, to)) = line_ends(grid, a, b) else {
            return false;
        };
        path::straight_where(grid, from, to, |node| self.spawn_ok(node, side, objective))
    }

    /// [`Self::clear_line_for`] for the fight's side step: nor into a
    /// pocket with no standing-jump way out (`escape::standing_exit`) the
    /// bot at `a` is not in already. A step off a rim into a pit it never
    /// gets out of costs the bot the match; in its own pocket it steps as
    /// it likes. Once bots sprint, a pocket with a sprint exit counts too,
    /// for one not carrying. Nor onto a floor near an unwalled fall
    /// (`WalkGrid::near_fall`): a stride's overshoot there goes over the
    /// edge (a third of the falls off route that keeping such edges
    /// added were side steps: `player_bots_mapdata.md`, "Grid: walls at
    /// the body's height").
    ///
    /// With [`Self::clear_step_sees_lip`] the same holds for a lip's band
    /// ([`WalkGrid::near_lip`], which holds the lip floors too): the step
    /// does not end in it, and does not cross it unless the body starts in
    /// it (then it may step out of it, over the band's floors; one that
    /// stays in it, or goes along it, is refused). The band is a body's
    /// width past the lip, and a stride's overshoot ends over the lip
    /// (28 % of the unplanned falls on lips in the Cologne trace came from
    /// a step or weave in the last 0.5 s). Where no step is cleared the
    /// caller leaves the keys as they were (`drive_tick`: no weave, the
    /// body stands or walks straight).
    pub fn clear_step_for(
        &self,
        a: Vec3,
        b: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) -> bool {
        self.clear_step_seeing(a, b, time, side, objective, false)
    }

    /// [`Self::clear_step_for`], with `sees_open` (`aim.combat.clear_step_sees_open`, A269c) over the floors near an open side
    /// too ([`WalkGrid::near_open_side`], with the grid's table of open sides): the step does not end on one nor cross one unless the
    /// body starts on one, as at a lip's band, and the way has a floor under it all along no more than a lip's drop down
    /// ([`Self::floor_free_step`]). Such an edge has no link, so the lip's band does not see it, and the client's capsule walks off
    /// it (`kin::Edge::ClientWalksOff`): a side step at it was the lip guard's to stop, a key change a tick (A269b).
    pub fn clear_step_seeing(
        &self,
        a: Vec3,
        b: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
        sees_open: bool,
    ) -> bool {
        let grid = &self.world.grid;
        let (Some(from), Some(to)) = (grid.locate(a, 1.0), grid.locate(b, 0.6)) else {
            return false;
        };
        let open = |node: NodeId| sees_open && grid.near_open_side(node);
        let leaving_open = open(from);
        if open(to) || (sees_open && !self.floor_free_step(a, b)) {
            return false;
        }
        let home = grid.pocket_of(from);
        let trap = |node: NodeId| {
            grid.near_fall(node)
                || grid.pocket_of(node).is_some_and(|pocket| {
                    Some(pocket) != home
                        && !super::escape::standing_exit(grid, &self.escapes, pocket)
                })
        };
        // The lip band: its end always, its floors on the line unless the
        // body starts in it (`near_lip` holds the lip floors themselves).
        let sees_lip = self.clear_step_sees_lip;
        let leaving = grid.near_lip(from);
        !(trap(to) || (sees_lip && grid.near_lip(to)))
            && path::straight_where(grid, from, to, |node| {
                self.allowed(node, time, side, objective)
                    && !trap(node)
                    && !(sees_lip && !leaving && grid.near_lip(node))
                    && !(!leaving_open && open(node))
            })
    }

    /// Whether `point` is a place a goal may be: on a floor a walk gets to,
    /// off hazards and the other side's spawn area.
    pub fn fine_goal(&self, point: Vec3, time: u32, side: Option<i32>) -> bool {
        self.world
            .grid
            .locate(point, LOCATE_M)
            .is_some_and(|node| self.walkable(node) && self.allowed(node, time, side, false))
    }

    /// Where a body stands to take a battery lying at `at`: `at` itself
    /// when the floor there is one a walk gets to (nearly every battery);
    /// else the walkable floor whose crouched eye is nearest it, within client
    /// battery use reach ([`BATTERY_USE_REACH_M`]) and in a clear line (a battery on a
    /// shelf, taken from the floor beside it, as players do); none if no
    /// floor is so.
    pub fn stand_to_take(&self, at: Vec3) -> Option<Vec3> {
        let grid = &self.world.grid;
        if grid
            .locate(at, LOCATE_M)
            .is_some_and(|node| self.walkable(node))
        {
            return Some(at);
        }
        self.stand_to_take_beside(at, None, |_| true)
    }

    /// Fallback walkable stand beside `at` within client battery reach ([`BATTERY_USE_REACH_M`])
    /// and clear line (`mapdata::objective::battery_reach`), excluding `at`'s own floor node and
    /// sibling cells on the same elevated surface. Used when `at`'s prop-top floor is unreachable
    /// or its access jump is shut in `DeadLinks` / `no_way_lately`.
    pub fn stand_to_take_alt(&self, at: Vec3, allowed: impl Fn(Vec3) -> bool) -> Option<Vec3> {
        let own = self.world.grid.locate(at, LOCATE_M);
        self.stand_to_take_beside(at, own, allowed)
    }

    fn stand_to_take_beside(
        &self,
        at: Vec3,
        exclude: Option<NodeId>,
        allowed: impl Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let grid = &self.world.grid;
        let excluded_pos = exclude.map(|n| grid.position(n));
        let r = BATTERY_USE_REACH_M;
        let mut best: Option<(f32, Vec3)> = None;
        for node in grid.floors_in([at.x - r, at.z - r, at.x + r, at.z + r]) {
            if Some(node) == exclude || !self.walkable(node) {
                continue;
            }
            let feet = grid.position(node);
            // When falling back off an elevated prop top (`exclude`), only accept a strictly lower
            // floor beside the prop, never a sideways cell on the same flat surface.
            if let Some(own) = excluded_pos
                && feet.y >= own.y - 0.25
            {
                continue;
            }
            let eye = still_eye(feet, true);
            let d = (at - eye).length();
            if d <= r && best.is_none_or(|(b, _)| d < b) && allowed(feet) && self.sees(eye, at) {
                best = Some((d, feet));
            }
        }
        best.map(|(_, feet)| feet)
    }

    /// Whether `b` is seen from `a` (points at the eyes).
    pub fn sees(&self, a: Vec3, b: Vec3) -> bool {
        super::rays::visible(&self.world.sight, a, b)
    }

    /// Whether a bullet fired at `b` from `a` (points at the eyes) is a threat to `b`: the danger tests' question,
    /// what [`Self::sees`] is to sight (will he fire at me: ask `sees`; can his bullets reach me: ask this). With a
    /// `cover` rule a surface that lets the bullet through is not cover (the client's rule,
    /// `RayTree::damage_share`): the line is open when the share of the damage that reaches `b` is over the rule's.
    /// Without one, as [`Self::sees`].
    pub fn shot_reaches(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3) -> bool {
        self.line_of_fire(cover, a, b).open
    }

    /// [`Self::shot_reaches`] with the share of the damage that reaches `b` (1 for a clear line and 0 for a shut one
    /// when there is no rule).
    pub fn line_of_fire(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3) -> Fire {
        self.fire_line(cover, a, b, false)
    }

    /// [`Self::line_of_fire`] with the flight followed to its end: the share of a shut line is what really reaches
    /// (the plain one gives up as soon as the share is under the rule's, so a shut line's share is only an upper bound).
    pub fn line_of_fire_exact(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3) -> Fire {
        self.fire_line(cover, a, b, true)
    }

    fn fire_line(&self, cover: Option<CoverRule>, a: Vec3, b: Vec3, exact: bool) -> Fire {
        use std::sync::atomic::Ordering::Relaxed;
        let tally = &self.cover_tally;
        let Some(CoverRule { pierce, max_share, .. }) = cover else {
            tally.plain.fetch_add(1, Relaxed);
            let open = self.sees(a, b);
            return Fire { open, share: if open { 1.0 } else { 0.0 } };
        };
        let line = super::rays::follow(&self.world.sight, a, b, pierce, if exact { 0.0 } else { max_share });
        let share = line.share.value();
        if line.crossed > 0 && share > 0.0 {
            tally.walled.fetch_add(1, Relaxed);
            tally.walled_share_milli.fetch_add((share * 1000.0).round() as u64, Relaxed);
        }
        if share > max_share {
            // Open. Through cover where the solid mesh has a wall: the lines the pierce opens.
            // `cover_tally` is only read in test/bench builds; skip the extra BVH raycast in production,
            // and short-circuit when `line.crossed > 0` (which already implies `!self.sees(a, b)`).
            #[cfg(test)]
            if line.crossed == 0 && self.sees(a, b) {
                tally.open_clear.fetch_add(1, Relaxed);
            } else {
                tally.open_through.fetch_add(1, Relaxed);
                tally.events_seen.fetch_add(1, Relaxed);
                // The first events of the match only (the count above has them all): a log is read by its notes.
                if tally.events_kept.load(Relaxed) < COVER_EVENTS as u64 {
                    tally.events_kept.fetch_add(1, Relaxed);
                    let mut events = tally.events.lock().unwrap_or_else(|e| e.into_inner());
                    events.push(CoverEvent { from: a, to: b, share, crossed: line.crossed });
                }
            }
            Fire { open: true, share }
        } else {
            if share > 0.0 {
                tally.shut_partial.fetch_add(1, Relaxed);
            } else {
                tally.shut_stopped.fetch_add(1, Relaxed);
            }
            Fire { open: false, share }
        }
    }

    /// Whether `b`, a point inside `body` (a solid of the sight tree, such
    /// as a container's box), shows from `a`: the ray toward it hits
    /// nothing, or first hits `body` itself. [`Self::sees`] never sees a
    /// point inside a solid: the box's own faces block the ray.
    pub fn sees_body(&self, a: Vec3, b: Vec3, body: &Shape) -> bool {
        let d = b - a;
        let length = d.length();
        if !length.is_finite() {
            return false;
        }
        if length <= 0.02 {
            return true;
        }
        let dir = d * (1.0 / length);
        super::rays::ray_cast(&self.world.sight, a, dir, length - 0.01)
            .is_none_or(|t| body.distance(a + dir * t) <= BODY_HIT_M)
    }

    /// The use box of the map's container used at `at` (its
    /// [`mapdata::Container::use_point`], as the view has it), if the map
    /// has one: the container's solid body for [`Self::sees_body`].
    pub fn container_body(&self, at: Vec3) -> Option<Shape> {
        self.world
            .map
            .containers
            .iter()
            .find(|c| (c.use_point() - at).length() < 0.5)
            .and_then(|c| c.use_shapes.first().copied())
    }

    /// Why [`Self::spots`] gives nothing for `query` (the bench's class; its own `rng`): the stage that lost the most
    /// of its samples. A probe with no floor near the anchor's height is split by whether a floor lies under or over
    /// it within 30 m (`floor_off_height`) or none at all (`no_floor`).
    #[cfg(test)]
    pub fn spots_why(&self, query: &SpotQuery, time: u32, rng: &mut Rng) -> &'static str {
        super::threat::most_failed(&self.spots_stages(query, time, rng))
    }

    /// [`Self::spots_why`]'s stage of each sample (a probe with no floor: one; a probe with floors: one a floor), in
    /// the query's order: the first test of [`Self::spots`] that left it out, `other_filter` for one that passed them all.
    #[cfg(test)]
    pub fn spots_stages(&self, query: &SpotQuery, time: u32, rng: &mut Rng) -> Vec<&'static str> {
        self.spots_samples(query, time, rng).into_iter().map(|s| s.stage).collect()
    }

    /// [fix-team D5] [`Self::spots_stages`] with each sample's floor (a stage of a floor) or, for a probe with no floor at the
    /// anchor's height, the height over the anchor of the nearest floor in the probe's column (1 m round it; none: no floor
    /// there at any height).
    #[cfg(test)]
    pub fn spots_samples(&self, query: &SpotQuery, time: u32, rng: &mut Rng) -> Vec<SpotSample> {
        let grid = &self.world.grid;
        let past_fixed = self.past_fixed_regions();
        let mut fails: Vec<SpotSample> = Vec::new();
        let mut by_walk: Option<Arc<WalkUp>> = None;
        for _ in 0..query.samples {
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let r = rng.range(query.min_m, query.max_m);
            let probe = Vec3::new(query.around.x + r * angle.cos(), query.around.y, query.around.z + r * angle.sin());
            let mut nodes: Vec<NodeId> = grid.locate(Vec3::new(probe.x, probe.y + 1.0, probe.z), 2.0).into_iter().collect();
            if query.up_m > 0.0 && query.sight_to.is_some() {
                self.storeys_over(probe, query.up_m, &mut nodes);
            }
            if query.down_m > 0.0 && query.sight_to.is_some() {
                self.storeys_under(probe, query.down_m, &mut nodes);
            }
            if nodes.is_empty() {
                nodes.extend(self.column_floor(probe, query.column_m));
            }
            if nodes.is_empty() {
                let off = grid.locate(Vec3::new(probe.x, probe.y + 1.0, probe.z), 30.0).is_some();
                let column = grid
                    .floors_in([probe.x - 1.0, probe.z - 1.0, probe.x + 1.0, probe.z + 1.0])
                    .map(|n| grid.position(n).y - probe.y)
                    .min_by(|a, b| a.abs().total_cmp(&b.abs()));
                fails.push(SpotSample { stage: if off { "floor_off_height" } else { "no_floor" }, at: None, column });
                continue;
            }
            for node in nodes {
                let at = grid.position(node);
                let d = at.distance_xz(query.around);
                let region = self.base.regions.of(node) as usize;
                let past_fixed_ok = past_fixed
                    .get(region / 64)
                    .is_some_and(|bits| bits >> (region % 64) & 1 == 1);
                let stage = if d < query.min_m || d > query.max_m {
                    "off_ring"
                } else if !self.walkable(node) {
                    "not_walkable"
                } else if grid.in_pocket(node) {
                    "in_pocket"
                } else if !past_fixed_ok {
                    "dry_island"
                } else if self.near_lethal_zone(node) {
                    "near_lethal_zone"
                } else if !self.allowed(node, time, query.side, false) {
                    "not_allowed"
                } else if at.y > query.around.y + STOREY_FROM_M
                    && !self.walk_up_has(
                        by_walk.get_or_insert_with(|| self.walk_up_set(self.walk_up_anchor(query), query.max_m + WALK_UP_MARGIN_M)),
                        node,
                    )
                {
                    "storey_no_walk"
                } else if query.sight_to.is_some_and(|t| !self.sees(still_eye(at, true), t + Vec3::new(0.0, 1.0, 0.0))) {
                    "no_sight"
                } else {
                    "other_filter"
                };
                fails.push(SpotSample { stage, at: Some(at), column: None });
            }
        }
        fails
    }

    /// The best spots for `query`, best first, at most `n`.
    pub fn spots(&self, query: &SpotQuery, time: u32, n: usize, rng: &mut Rng) -> Vec<Spot> {
        #[cfg(test)]
        super::bench_work::add(super::bench_work::Work::Spots, 1);
        let grid = &self.world.grid;
        let past_fixed = self.past_fixed_regions();
        let mut found: Vec<Spot> = Vec::new();
        for _ in 0..query.samples {
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let r = rng.range(query.min_m, query.max_m);
            let probe = Vec3::new(
                query.around.x + r * angle.cos(),
                query.around.y,
                query.around.z + r * angle.sin(),
            );
            // The floor the grid finds near the probe, and with `up_m` the
            // floors of the storeys over it.
            let mut nodes: Vec<NodeId> = grid
                .locate(Vec3::new(probe.x, probe.y + 1.0, probe.z), 2.0)
                .into_iter()
                .collect();
            if query.up_m > 0.0 && query.sight_to.is_some() {
                self.storeys_over(probe, query.up_m, &mut nodes);
            }
            if query.down_m > 0.0 && query.sight_to.is_some() {
                self.storeys_under(probe, query.down_m, &mut nodes);
            }
            if nodes.is_empty() {
                nodes.extend(self.column_floor(probe, query.column_m));
            }
            for node in nodes {
                let at = grid.position(node);
                let d = at.distance_xz(query.around);
                let region = self.base.regions.of(node) as usize;
                let past_fixed_ok = past_fixed
                    .get(region / 64)
                    .is_some_and(|bits| bits >> (region % 64) & 1 == 1);
                if d < query.min_m
                    || d > query.max_m
                    || !self.walkable(node)
                    || grid.in_pocket(node)
                    || !past_fixed_ok
                    || self.near_lethal_zone(node)
                    || !self.allowed(node, time, query.side, false)
                {
                    continue;
                }
                if found.iter().any(|spot| spot.node == node) {
                    continue;
                }
                let rise = (at.y - query.around.y).min(HIGH_CREDIT_M);
                let score = query.prefer_high * rise - d * 0.01;
                found.push(Spot { at, node, score });
            }
        }
        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        // Rays lazily, from the best down.
        let mut out = Vec::new();
        let mut by_walk: Option<Arc<WalkUp>> = None;
        // A hiding spot is weighed by the share of his bullet that reaches it, not only filtered: every candidate is
        // tried, the first to pass in the base order is what the filter alone gives.
        let mut shares: Vec<f32> = Vec::new();
        let cost = query.cover.filter(|_| query.out_of_fire_of.is_some()).map(|rule| rule.spot_cost);
        // The enemy's route points the exposure is cast to, when the query asks for it and the map has them.
        let approach: Option<Arc<Vec<Vec3>>> = if query.exposure.is_some() {
            let pts = self.exposure_approach_arc(query.side);
            (!pts.is_empty()).then_some(pts)
        } else {
            None
        };
        let weighing = query.exposure.filter(|_| approach.is_some());
        // The bearings of each spot in `out`, when weighed.
        let mut seen_from: Vec<u8> = Vec::new();
        for mut spot in found {
            if out.len() >= n && cost.is_none() && weighing.is_none() {
                break;
            }
            let eye = still_eye(spot.at, true);
            if let Some(target) = query.sight_to {
                let target = target + Vec3::new(0.0, 1.0, 0.0);
                let seen = match &query.sight_body {
                    Some(body) => self.sees_body(eye, target, body),
                    None => self.sees(eye, target),
                };
                if !seen {
                    continue;
                }
            }
            if let Some(from) = query.unseen_by
                && self.sees(still_eye(from, false), still_eye(spot.at, false))
            {
                continue;
            }
            // A spot on a storey over the anchor is one a walk up gets to (stairs,
            // a ramp), not one only a jump chain does ([`Self::walk_up_has`]).
            // [CPU] Asked after the sight rays above, which are pure tests as this
            // one is (a spot passes all or is left out, in any order): the walk-up
            // set (a search of up to 40,000 floors, 2.2 ms) is made only when a
            // storey spot is in sight. Most are not: 62 % of the sets made before
            // were never needed on Chemical Plant's batteries, 27 % on Mamayev
            // Kurgan's deathmatch (the gate bench of 2026-11-23, batt m2 s2 and
            // tdm m6 s1). Before the line of fire below, whose tallies count only
            // the spots that pass.
            if spot.at.y > query.around.y + STOREY_FROM_M
                && !self.walk_up_has(
                    by_walk.get_or_insert_with(|| self.walk_up_set(self.walk_up_anchor(query), query.max_m + WALK_UP_MARGIN_M)),
                    spot.node,
                )
            {
                continue;
            }
            if let Some(from) = query.out_of_fire_of {
                let (from, to) = (still_eye(from, false), still_eye(spot.at, false));
                match cost {
                    Some(cost) => {
                        let fire = self.line_of_fire_exact(query.cover, from, to);
                        if fire.open {
                            continue;
                        }
                        spot.score -= cost.get() * fire.share;
                        shares.push(fire.share);
                    }
                    None if self.shot_reaches(query.cover, from, to) => continue,
                    None => {}
                }
            }
            if let (Some(exposure), Some(approach)) = (&weighing, &approach) {
                let bearings = self.spot_exposure_for_node(spot.node, spot.at, query.around, query.side, approach, exposure);
                spot.score -= exposure.weight.get() * f32::from(bearings);
                seen_from.push(bearings);
            }
            out.push(spot);
        }
        if weighing.is_some() && cost.is_none() && !out.is_empty() {
            use std::sync::atomic::Ordering::Relaxed;
            // `seen_from[i]` is `out[i]`'s; `out[0]` is what height and nearness alone give first.
            let mut ranked: Vec<(Spot, u8)> = out.into_iter().zip(seen_from).collect();
            let first = ranked[0];
            ranked.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
            let tally = &self.cover_tally;
            tally.exposure_lists.fetch_add(1, Relaxed);
            tally.exposure_changed.fetch_add(u64::from(ranked[0].0.node != first.0.node), Relaxed);
            tally.exposure_other_filter.fetch_add(u64::from(first.1), Relaxed);
            tally.exposure_other_weighed.fetch_add(u64::from(ranked[0].1), Relaxed);
            ranked.truncate(n);
            out = ranked.into_iter().map(|(spot, _)| spot).collect();
        }
        if cost.is_some() && !out.is_empty() {
            use std::sync::atomic::Ordering::Relaxed;
            // `shares[i]` is `out[i]`'s; the filter alone gives out[0]. Best first by the weighed score.
            let tally = &self.cover_tally;
            let mut ranked: Vec<(Spot, f32)> = out.into_iter().zip(shares).collect();
            let filter_first = ranked[0];
            ranked.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
            tally.spot_weighed.fetch_add(1, Relaxed);
            if ranked[0].0.node != filter_first.0.node
                && tally.spot_changed.fetch_add(1, Relaxed) < SPOT_EVENTS as u64
                && let Some(from) = query.out_of_fire_of
            {
                let mut events = tally.spot_events.lock().unwrap_or_else(|e| e.into_inner());
                events.push(SpotEvent {
                    around: query.around,
                    from,
                    filter: (filter_first.0.at, filter_first.1),
                    weighed: (ranked[0].0.at, ranked[0].1),
                });
            }
            tally.spot_share_filter_milli.fetch_add((filter_first.1 * 1000.0) as u64, Relaxed);
            tally.spot_share_weighed_milli.fetch_add((ranked[0].1 * 1000.0) as u64, Relaxed);
            ranked.truncate(n);
            out = ranked.into_iter().map(|(spot, _)| spot).collect();
        }
        out
    }

    /// Fingerprint of `self.routes` so [`ExposureCache`] automatically invalidates if routes are replaced or mutated.
    fn routes_fingerprint(&self) -> (usize, usize, u64) {
        let mut total = 0usize;
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mix = |h: &mut u64, v: u64| {
            *h ^= v;
            *h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for r in &self.routes {
            total += r.points.len();
            mix(&mut hash, r.team as u64);
            mix(&mut hash, r.points.len() as u64);
            if let Some(first) = r.points.first() {
                mix(&mut hash, u64::from(first.x.to_bits()) << 32 | u64::from(first.z.to_bits()));
            }
            if let Some(last) = r.points.last() {
                mix(&mut hash, u64::from(last.x.to_bits()) << 32 | u64::from(last.z.to_bits()));
            }
        }
        (self.routes.len(), total, hash)
    }

    /// [A195] Cached enemy route points used for [`Self::spot_exposure`], for a bot on `side`.
    fn exposure_approach_arc(&self, side: Option<i32>) -> Arc<Vec<Vec3>> {
        let Some(side) = side else {
            return Arc::new(Vec::new());
        };
        let fp = self.routes_fingerprint();
        let mut cache = self.exposure_cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.routes_fp != fp {
            cache.routes_fp = fp;
            cache.approaches.clear();
            cache.masks.clear();
        }
        if let Some((_, pts)) = cache.approaches.iter().find(|(s, _)| *s == side) {
            return pts.clone();
        }
        let enemy = self.world.map.spawns.iter().map(|s| s.team).find(|team| *team != side);
        let pts = Arc::new(enemy.map_or_else(Vec::new, |enemy| {
            self.routes_of(enemy).flat_map(|r| r.points.iter().copied()).collect()
        }));
        cache.approaches.push((side, pts.clone()));
        pts
    }

    /// [A195] Enemy route points used for [`Self::spot_exposure`], for a bot on `side`.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn exposure_approach(&self, side: Option<i32>) -> Vec<Vec3> {
        self.exposure_approach_arc(side).as_ref().clone()
    }

    /// 12-bit mask of 30-degree sectors strictly outside `anchor_deg` of the bearing from `spot` to `anchor`.
    fn exposure_want_mask(spot: Vec3, anchor: Vec3, anchor_deg: f32) -> u16 {
        const SECTORS: usize = 12;
        let anchor_deg_bearing = (anchor.z - spot.z).atan2(anchor.x - spot.x).to_degrees().rem_euclid(360.0);
        let mut want: u16 = 0;
        for i in 0..SECTORS {
            let centre = (i as f32 + 0.5) * (360.0 / SECTORS as f32);
            let off = (centre - anchor_deg_bearing).rem_euclid(360.0);
            if off.min(360.0 - off) > anchor_deg {
                want |= 1u16 << i;
            }
        }
        want
    }

    /// Evaluates which sectors in `want` (12-bit mask) have at least one visible `approach` point in `[near_m, far_m]`.
    fn spot_exposure_sector_mask(&self, spot: Vec3, approach: &[Vec3], exposure: &Exposure, want: u16) -> u16 {
        const SECTORS: usize = 12;
        if want == 0 {
            return 0;
        }
        let in_range = |p: &&Vec3| (exposure.near_m..=exposure.far_m).contains(&p.distance_xz(spot));
        let count = approach.iter().filter(in_range).count();
        if count == 0 {
            return 0;
        }
        let stride = count.div_ceil(EXPOSURE_POINTS).max(1);
        let eye = still_eye(spot, true);
        let mut seen: u16 = 0;
        for p in approach.iter().filter(in_range).step_by(stride) {
            let angle = (p.z - spot.z).atan2(p.x - spot.x).to_degrees().rem_euclid(360.0);
            let bit = 1u16 << ((angle / (360.0 / SECTORS as f32)) as usize).min(SECTORS - 1);
            if (want & bit) == 0 || (seen & bit) != 0 {
                continue;
            }
            if self.sees(eye, still_eye(*p, false)) {
                seen |= bit;
                if seen == want {
                    break;
                }
            }
        }
        seen
    }

    /// Cached, bit-exact [`Self::spot_exposure`] for a grid floor `node` whose position is `spot`, using the
    /// per-match 12-bit sector mask cache keyed on `(node, side, near_m, far_m)`.
    fn spot_exposure_for_node(
        &self,
        node: NodeId,
        spot: Vec3,
        anchor: Vec3,
        side: Option<i32>,
        approach: &[Vec3],
        exposure: &Exposure,
    ) -> u8 {
        let want = Self::exposure_want_mask(spot, anchor, exposure.anchor_deg);
        if want == 0 {
            return 0;
        }
        let Some(side) = side else {
            return self.spot_exposure_sector_mask(spot, approach, exposure, want).count_ones() as u8;
        };
        let key = (node, side, exposure.near_m.to_bits(), exposure.far_m.to_bits());
        {
            let cache = self.exposure_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(&all_seen) = cache.masks.get(&key) {
                return (all_seen & want).count_ones() as u8;
            }
        }
        const ALL_SECTORS: u16 = (1u16 << 12) - 1;
        let all_seen = self.spot_exposure_sector_mask(spot, approach, exposure, ALL_SECTORS);
        let mut cache = self.exposure_cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.masks.len() >= SPOT_EXPOSURE_CACHE_MAX {
            cache.masks.clear();
        }
        cache.masks.insert(key, all_seen);
        (all_seen & want).count_ones() as u8
    }

    /// [A195] The sectors (30 degrees) of `approach` seen from `spot`, not counting those within `exposure.anchor_deg` of the
    /// bearing to `anchor`: a clear line from the spot's crouched eye to the standing eye of a point `near_m` to `far_m` off.
    /// At most [`EXPOSURE_POINTS`] points are cast to (every k-th of those in range).
    pub fn spot_exposure(&self, spot: Vec3, anchor: Vec3, approach: &[Vec3], exposure: &Exposure) -> u8 {
        let want = Self::exposure_want_mask(spot, anchor, exposure.anchor_deg);
        self.spot_exposure_sector_mask(spot, approach, exposure, want).count_ones() as u8
    }

    /// The floors within `radius` (on the ground plane) of `around` that a
    /// body gets to from the floor at `around` by walking links only (no
    /// jump, no drop): stairs and ramps count, a ledge only a jump gets up
    /// does not.
    ///
    /// Root cause (`push-record.md` V-S2a smoke): the bots' jumps are wrong
    /// 89 % of the time and fail 40 % (the bench's wrong-jump detector, tip
    /// 9ae23278, 1,416 presses in 64 matches); a spot reached only by a jump
    /// chain sent bots to climbs the motor does badly (stuck +21 %, jump
    /// stand-turn +31 % in the smoke of the search without this rule). The
    /// jumps are the grid's and the motor's to mend; until they are, the
    /// storeys over the ring are the ones a walk reaches.
    ///
    /// The search is a breadth-first one in the order of the links, and its cap
    /// ([`WALK_UP_MAX_FLOORS`]) cuts it at the same floor whatever holds the
    /// set; the set is kept for the same point and radius (the grid does
    /// not change), so a list made again 15 s later does not search again.
    fn walk_up_set(&self, around: Vec3, radius: f32) -> Arc<WalkUp> {
        let key = [around.x.to_bits(), around.y.to_bits(), around.z.to_bits(), radius.to_bits()];
        let mut kept = self.walk_ups.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, set)) = kept.iter().find(|(k, _)| *k == key) {
            #[cfg(test)]
            {
                self.map_tables_trace.lock().unwrap_or_else(|e| e.into_inner()).up_hits += 1;
            }
            return set.clone();
        }
        let set = Arc::new(self.walk_up_start(around, radius));
        #[cfg(test)]
        {
            let mut t = self.map_tables_trace.lock().unwrap_or_else(|e| e.into_inner());
            t.up_made += 1;
            if t.up_keys.contains(&key) {
                t.up_remade += 1;
            } else {
                t.up_keys.push(key);
            }
            if kept.len() >= WALK_UP_KEPT {
                t.up_evicted += 1;
            }
        }
        if kept.len() >= WALK_UP_KEPT {
            kept.remove(0);
        }
        kept.push((key, set.clone()));
        set
    }

    /// The search [`Self::walk_up_set`] keeps, begun: nothing searched past the start floor ([`Self::walk_up_has`] goes on).
    fn walk_up_start(&self, around: Vec3, radius: f32) -> WalkUp {
        let grid = &self.world.grid;
        let search = match grid.locate(around, LOCATE_M) {
            None => WalkUpSearch::NoStart,
            Some(start) => {
                let mut seen = FloorBits::new(grid.len());
                seen.insert(start);
                WalkUpSearch::From { around, radius, part: self.base.walk_parts.of(start), seen, queue: vec![start], head: 0 }
            }
        };
        WalkUp(std::sync::Mutex::new(search))
    }

    /// Whether `node` is in the walk-up set `set` ([`WalkUp`]): seen already; else not when it lies in another part of the Walk
    /// links than the start; else the search goes on, a floor's links at a time in its own order, until it comes to `node` or
    /// ends.
    pub(super) fn walk_up_has(&self, set: &WalkUp, node: NodeId) -> bool {
        let mut search = set.0.lock().unwrap_or_else(|e| e.into_inner());
        match &*search {
            WalkUpSearch::NoStart => return false,
            WalkUpSearch::From { seen, .. } if seen.contains(node) => return true,
            WalkUpSearch::From { part, .. } if self.base.walk_parts.of(node) != *part => {
                #[cfg(test)]
                walk_up_counts::count(walk_up_counts::OTHER_PART);
                return false;
            }
            WalkUpSearch::From { .. } => {}
        }
        #[cfg(test)]
        let queued = |s: &WalkUpSearch| match s {
            WalkUpSearch::From { queue, .. } => queue.len(),
            WalkUpSearch::NoStart => 0,
        };
        #[cfg(test)]
        let before = queued(&search);
        let found = self.walk_up_grow(&mut search, Some(node));
        // [map tables] The floors this grow added, on the thread (no lock: a lock a floor cost the bench's own time).
        #[cfg(test)]
        UP_FLOORS.with(|c| c.set(c.get() + (queued(&search) - before) as u64));
        #[cfg(test)]
        walk_up_counts::count(if found { walk_up_counts::FOUND } else { walk_up_counts::SEARCHED_OUT });
        found
    }

    /// Goes on with `search` until it comes to `until` (whether it did), or to its end (`until` none: to its end).
    fn walk_up_grow(&self, search: &mut WalkUpSearch, until: Option<NodeId>) -> bool {
        use mapdata::LinkKind;
        let grid = &self.world.grid;
        let WalkUpSearch::From { around, radius, seen, queue, head, .. } = search else {
            return false;
        };
        while WalkUpSearch::open(queue, *head) {
            let u = queue[*head];
            *head += 1;
            // [CPU hot paths] `grid.links` by the base's load-time lookups: the same links in the same order.
            for (v, kind) in self.base.hot.hot_links(grid, u) {
                if kind == LinkKind::Walk && !seen.contains(v) && grid.position(v).distance_xz(*around) <= *radius {
                    seen.insert(v);
                    queue.push(v);
                }
            }

            if until.is_some_and(|node| seen.contains(node)) {
                return true;
            }
        }
        false
    }

    /// The whole set, its search run to its end: a bit a floor, and its floors (the tests' and the measurement's view).
    #[cfg(test)]
    fn walk_up_from(&self, around: Vec3, radius: f32) -> (Vec<u64>, usize) {
        let mut search = self.walk_up_start(around, radius).0.into_inner().unwrap_or_else(|e| e.into_inner());
        self.walk_up_grow(&mut search, None);
        match search {
            WalkUpSearch::NoStart => (FloorBits::new(self.world.grid.len()).0, 0),
            WalkUpSearch::From { seen, queue, .. } => (seen.0, queue.len()),
        }
    }

    /// [CPU hot paths] [`Self::walk_up_from`] as it was before the base's lookups (`grid.links`), and the new one, uncached:
    /// for the tests and the measurement (`tests/hot_paths.rs`).
    #[cfg(test)]
    pub(super) fn walk_up_both(&self, around: Vec3, radius: f32, hot: bool) -> (Vec<u64>, usize) {
        if hot {
            return self.walk_up_from(around, radius);
        }
        use mapdata::LinkKind;
        let grid = &self.world.grid;
        let mut seen = FloorBits::new(grid.len());
        let Some(start) = grid.locate(around, LOCATE_M) else {
            return (seen.0, 0);
        };
        let mut queue = vec![start];
        let mut count = 1usize;
        seen.insert(start);
        let mut head = 0;
        while head < queue.len() {
            let u = queue[head];
            head += 1;
            if count >= WALK_UP_MAX_FLOORS {
                break;
            }
            for (v, kind) in grid.links(u) {
                if kind == LinkKind::Walk && !seen.contains(v) && grid.position(v).distance_xz(around) <= radius {
                    seen.insert(v);
                    count += 1;
                    queue.push(v);
                }
            }
        }
        (seen.0, count)
    }

    /// The set [`Self::walk_up_from`] was before the bit set and the kept
    /// sets: the reference the test holds the new one to.
    #[cfg(test)]
    pub(super) fn walk_up_reference(&self, around: Vec3, radius: f32) -> std::collections::HashSet<NodeId> {
        use mapdata::LinkKind;
        let grid = &self.world.grid;
        let mut seen = std::collections::HashSet::new();
        let Some(start) = grid.locate(around, LOCATE_M) else {
            return seen;
        };
        let mut queue = std::collections::VecDeque::from([start]);
        seen.insert(start);
        while let Some(u) = queue.pop_front() {
            if seen.len() >= WALK_UP_MAX_FLOORS {
                break;
            }
            for (v, kind) in grid.links(u) {
                if kind == LinkKind::Walk
                    && !seen.contains(&v)
                    && grid.position(v).distance_xz(around) <= radius
                {
                    seen.insert(v);
                    queue.push_back(v);
                }
            }
        }
        seen
    }

    /// Adds to `nodes` the floors over `probe` that the grid's `locate` does
    /// not reach (more than 2 m over `probe.y`, up to `up_m` over it): the
    /// nearest of each [`STOREY_BAND_M`] band within [`STOREY_RADIUS_M`] of
    /// the probe, one that a walk gets to and no pocket holds. Read from the
    /// grid's floors of the cells (no ray).
    /// [fix-team D5] Where a query's walk up to a storey over its anchor starts ([`Self::walk_up_set`]): the anchor, or with
    /// `column_m` the floor of its column nearest it (a flank's centre at the camper's height can lie in the air, where the
    /// walk search finds no start and refused every floor over it).
    fn walk_up_anchor(&self, query: &SpotQuery) -> Vec3 {
        match self.column_floor(query.around, query.column_m) {
            Some(node) if self.world.grid.locate(Vec3::new(query.around.x, query.around.y, query.around.z), LOCATE_M).is_none() => {
                self.world.grid.position(node)
            }
            _ => query.around,
        }
    }

    /// [fix-team D5] The floor in the probe's column (within the grid's cell of it, 1 m) nearest the probe's height, at most
    /// `within_m` over or under it; none with `within_m` 0.
    fn column_floor(&self, probe: Vec3, within_m: f32) -> Option<NodeId> {
        if within_m <= 0.0 {
            return None;
        }
        let grid = &self.world.grid;
        grid.floors_in([probe.x - 1.0, probe.z - 1.0, probe.x + 1.0, probe.z + 1.0])
            .filter(|&n| {
                let at = grid.position(n);
                at.distance_xz(probe) <= 1.0 && (at.y - probe.y).abs() <= within_m
            })
            .min_by(|&a, &b| {
                let key = |n: NodeId| {
                    let at = grid.position(n);
                    ((at.y - probe.y).abs(), at.distance_xz(probe))
                };
                key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    fn storeys_over(&self, probe: Vec3, up_m: f32, nodes: &mut Vec<NodeId>) {
        self.storeys_in(probe, probe.y + 2.0, probe.y + up_m, nodes);
    }

    /// The floors of the storeys under the probe's, down to `down_m` under it: as [`Self::storeys_over`] (the
    /// nearest fine floor a band), under the floor the grid's `locate` finds at the probe (2 m round it).
    fn storeys_under(&self, probe: Vec3, down_m: f32, nodes: &mut Vec<NodeId>) {
        self.storeys_in(probe, probe.y - down_m, probe.y - 1.0, nodes);
    }

    /// The nearest fine floor (walkable, not in a pocket nor by a fall or a lip) of each storey band between `low`
    /// (out) and `high` (in) round the probe.
    fn storeys_in(&self, probe: Vec3, low: f32, high: f32, nodes: &mut Vec<NodeId>) {
        let grid = &self.world.grid;
        let r = STOREY_RADIUS_M;
        let mut best: Vec<(usize, NodeId, f32)> = Vec::new();
        for node in grid.floors_in([probe.x - r, probe.z - r, probe.x + r, probe.z + r]) {
            let at = grid.position(node);
            if at.y <= low || at.y > high || nodes.contains(&node) {
                continue;
            }
            let d = at.distance_xz(probe);
            // Not at an edge: a hold on a ledge strafes and turns in a fight and
            // steps off it (the smoke of the search over every storey: falls off
            // +16 % in all, +75 % on Cologne's decks).
            if d > r
                || !self.walkable(node)
                || grid.in_pocket(node)
                || grid.near_fall(node)
                || grid.near_lip(node)
            {
                continue;
            }
            let band = ((at.y - low) / STOREY_BAND_M) as usize;
            match best.iter_mut().find(|b| b.0 == band) {
                Some(b) if d < b.2 => *b = (band, node, d),
                Some(_) => {}
                None => best.push((band, node, d)),
            }
        }
        best.sort_by_key(|b| b.0);
        nodes.extend(best.into_iter().map(|b| b.1));
    }

    /// Limits cold [`Self::spots_kept`] builds to `max_builds` while the returned guard lives.
    /// Cache hits do not consume budget; cold keys beyond the cap return an uncached empty list.
    pub fn spots_cold_cap_scope(&self, max_builds: usize) -> SpotsColdScope<'_> {
        let prev = self
            .spots_cold_left
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(max_builds);
        SpotsColdScope { tactics: self, prev }
    }

    fn take_cold_spots_budget(&self) -> bool {
        let mut left = self.spots_cold_left.lock().unwrap_or_else(|e| e.into_inner());
        match left.as_mut() {
            None => true,
            Some(0) => false,
            Some(n) => {
                *n -= 1;
                true
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn spot_lists_len(&self) -> usize {
        self.spot_lists.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// The spots `find` gives for `key`, made once and kept for at least `keep_ms` (deterministically
    /// staggered up to `+50%` per key so entries created on the first poll do not all expire in lockstep
    /// on the same boundary) for every bot that asks: a play that offers itself only
    /// where it has a spot (HoldExit, Crossfire) looks at each poll, and
    /// [`Self::spots`]'s sight rays are too dear for that.
    pub fn spots_kept(
        &self,
        key: SpotKey,
        now: u32,
        keep_ms: u32,
        find: impl FnOnce() -> Vec<Vec3>,
    ) -> Arc<Vec<Vec3>> {
        self.spots_kept_inner(key, now, keep_ms, true, find)
    }

    /// As [`Self::spots_kept`], but exempt from the per-commander-tick cold cap (for callers that
    /// already bound themselves to at most one call per tick, e.g. `breach::plan`, where returning
    /// an empty list would be misread as `NoCover`).
    pub fn spots_kept_uncapped(
        &self,
        key: SpotKey,
        now: u32,
        keep_ms: u32,
        find: impl FnOnce() -> Vec<Vec3>,
    ) -> Arc<Vec<Vec3>> {
        self.spots_kept_inner(key, now, keep_ms, false, find)
    }

    fn spots_kept_inner(
        &self,
        key: SpotKey,
        now: u32,
        keep_ms: u32,
        respect_cap: bool,
        find: impl FnOnce() -> Vec<Vec3>,
    ) -> Arc<Vec<Vec3>> {
        {
            let mut lists = self.spot_lists.lock().unwrap_or_else(|e| e.into_inner());
            lists.retain(|&(_, until, _)| now < until);
            if let Some((_, _, spots)) = lists.iter().find(|(k, ..)| *k == key) {
                return spots.clone();
            }
        }
        if respect_cap && !self.take_cold_spots_budget() {
            return Arc::default();
        }
        let spots = Arc::new(find());
        let ttl = spots_keep_staggered(key, keep_ms);
        let mut lists = self.spot_lists.lock().unwrap_or_else(|e| e.into_inner());
        lists.push((key, now.saturating_add(ttl), spots.clone()));
        spots
    }

    /// A key for [`Self::spots_kept`]: the play's full `u32` `tag`, the side and the
    /// point the spots are round, to `KEY_GRID_M`.
    pub fn spot_key(tag: u32, side: Option<i32>, around: Vec3) -> SpotKey {
        const KEY_GRID_M: f32 = 4.0;
        let cell = |v: f32| (v / KEY_GRID_M).round() as i32 as u16;
        SpotKey {
            tag,
            side: side.map_or(0xff, |s| s as u8),
            cell: [cell(around.x), cell(around.y), cell(around.z)],
        }
    }

    /// The exits of `side`'s base: points 30-60 m out on the ways from its
    /// spawns toward the other side's, outside the spawn areas.
    pub fn exits(&self, side: i32) -> &[Vec3] {
        self.base.exits(side)
    }
}

/// Deterministic per-key TTL in `[keep_ms, keep_ms + keep_ms / 2]` so entries created on the same
/// commander tick spread their expiry across subsequent ticks instead of expiring in lockstep.
fn spots_keep_staggered(key: SpotKey, keep_ms: u32) -> u32 {
    let extra_max = keep_ms / 2;
    if extra_max == 0 {
        return keep_ms;
    }
    let mut z = (key ^ 0x9e37_79b9_7f4a_7c15).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    keep_ms.saturating_add((z % (u64::from(extra_max) + 1)) as u32)
}

/// The floors a walk from a spawn's floor gets to, a bit each; every
/// floor when no spawn is on a floor (a map without spawns).
fn walkable_from_spawns(world: &World) -> Vec<u64> {
    walk_from_spawns(world, |_| true)
}

/// The floors a walk from the floors of the spawns `of` gets to
/// ([`walkable_from_spawns`] for all of them).
fn walk_from_spawns(world: &World, of: impl Fn(&mapdata::Spawn) -> bool) -> Vec<u64> {
    let grid = &world.grid;
    let mut bits = vec![0u64; grid.len().div_ceil(64)];
    let mut queue: Vec<NodeId> = Vec::new();
    let mark = |bits: &mut Vec<u64>, node: NodeId, queue: &mut Vec<NodeId>| {
        let (word, bit) = (node as usize / 64, node % 64);
        if bits[word] >> bit & 1 == 0 {
            bits[word] |= 1 << bit;
            queue.push(node);
        }
    };
    for spawn in world.map.spawns.iter().filter(|s| of(s)) {
        if let Some(node) = grid.locate(spawn.position, 1.5) {
            mark(&mut bits, node, &mut queue);
        }
    }
    if queue.is_empty() {
        return vec![u64::MAX; grid.len().div_ceil(64)];
    }
    while let Some(a) = queue.pop() {
        for (b, _) in grid.links(a) {
            if grid.plans(a, b) {
                mark(&mut bits, b, &mut queue);
            }
        }
    }
    bits
}

/// Builds the per-floor [`TacticsBase::near_lethal_zone`] bitset: floors within [`LETHAL_RIM_M`] of a fixed
/// lethal damage zone (`rate_per_s >= LETHAL_HIT_PS`) or on a lip/drop-off landing inside one.
/// Returns an empty `Vec` when no floor is marked so maps without fixed lethal zones pay zero overhead.
fn near_lethal_zones(world: &World, hazards: &Hazards) -> Vec<u64> {
    let anomalies = super::anomalies::Anomalies::new(&world.map, 0);
    let lethal: Vec<&super::hazards::Hazard> = hazards
        .zones
        .iter()
        .filter(|zone| {
            let switches = match anomalies.control(zone.zone) {
                super::anomalies::Control::Static => false,
                super::anomalies::Control::Timer => true,
                super::anomalies::Control::Energy { threshold, per_second } => {
                    threshold > per_second * super::hazards::ENERGY_REACH_S
                }
            };
            !switches
                && zone
                    .damage
                    .as_ref()
                    .is_some_and(|damage| damage.rate_per_s() >= LETHAL_HIT_PS)
        })
        .collect();
    if lethal.is_empty() {
        return Vec::new();
    }
    let grid = &world.grid;
    let words = grid.len().div_ceil(64);
    let mut near = vec![0u64; words];
    let mut lethal_bits = vec![0u64; words];
    let mut lethal_nodes: Vec<NodeId> = Vec::new();
    let (top, heights) = super::hazards::standing_heights(grid);
    let body = grid.body();
    let inside_reach = hazards.margin.max(body.radius);
    let rim_reach = inside_reach + LETHAL_RIM_M;
    for hazard in lethal {
        for shape in &world.map.zones[hazard.zone].shapes {
            let bounds @ (lo, hi) = shape.bounds();
            let area = [lo.x - rim_reach, lo.z - rim_reach, hi.x + rim_reach, hi.z + rim_reach];
            for node in grid.floors_in(area) {
                let feet = grid.position(node);
                if !super::hazards::near_floor(shape, bounds, feet, top, &heights, rim_reach) {
                    continue;
                }
                let (word, bit) = (node as usize / 64, 1u64 << (node % 64));
                near[word] |= bit;
                if lethal_bits[word] & bit == 0
                    && (super::hazards::near_floor(shape, bounds, feet, top, &heights, inside_reach)
                        || super::hazards::capsule_touches(shape, feet, body.radius, body.stand_height))
                {
                    lethal_bits[word] |= bit;
                    lethal_nodes.push(node);
                }
            }
        }
    }
    for &b in &lethal_nodes {
        let pb = grid.position(b);
        let area = [
            pb.x - LETHAL_DROP_REACH_M,
            pb.z - LETHAL_DROP_REACH_M,
            pb.x + LETHAL_DROP_REACH_M,
            pb.z + LETHAL_DROP_REACH_M,
        ];
        for a in grid.floors_in(area) {
            let (word, bit) = (a as usize / 64, 1u64 << (a % 64));
            if near[word] & bit != 0 {
                continue;
            }
            let pa = grid.position(a);
            if pa.y - pb.y < mapdata::grid::LIP_DROP_M {
                continue;
            }
            let lip_over = pa.distance_xz(pb) <= LETHAL_RIM_M && (grid.is_lip(a) || grid.near_lip(a));
            let drops_in = !lip_over
                && grid.links(a).any(|(to, kind)| {
                    to == b && matches!(kind, mapdata::LinkKind::Drop | mapdata::LinkKind::GapDrop)
                });
            if lip_over || drops_in {
                near[word] |= bit;
            }
        }
    }
    if near.iter().all(|&w| w == 0) {
        return Vec::new();
    }
    near
}

fn centroid(points: &[Vec3]) -> Option<Vec3> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f32;
    let sum = points.iter().fold(Vec3::ZERO, |a, &b| a + b);
    Some(Vec3::new(sum.x / n, sum.y / n, sum.z / n))
}

/// The floors a line from `a` to `b` runs between ([`Tactics::clear_line_for`]):
/// `a`'s, and the floor under `b`, in its cell
/// (the nearest in height, in the window [`WalkGrid::locate`] takes). The
/// nearest floor round `b` is not its end when none is under it: a jump's
/// run-up 0.8 m behind its take-off at the end of a corridor one floor wide
/// and on the diagonal was over no floor, `locate` found the bot's own floor
/// 0.55 m from it, so the line to it was clear and the bot walked at it for
/// every try (level_06 day 4's pocket at (92.1, 139.4)).
fn line_ends(grid: &WalkGrid, a: Vec3, b: Vec3) -> Option<(NodeId, NodeId)> {
    let from = grid.locate(a, 1.0)?;
    let dy = |n: NodeId| grid.position(n).y - b.y;
    let to = grid
        .floors_in([b.x, b.z, b.x, b.z])
        .filter(|&n| (-2.5..=1.0).contains(&dy(n)))
        .min_by(|&m, &n| dy(m).abs().total_cmp(&dy(n).abs()))?;
    Some((from, to))
}

/// [zone exit clear] How [`Tactics::escape_way`] found its way out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeEnd {
    /// The breadth-first search's way out.
    Searched,
    /// The exit field's ([`Tactics::exit_of`]): the search stopped at [`ESCAPE_FLOORS`] with none.
    FieldPastSearch,
    /// The exit field's: the search found none within its reach.
    FieldNoneFound,
}

impl EscapeEnd {
    /// The nav log's words for a way out from the exit field; none for a searched one.
    pub fn field_line(self) -> Option<&'static str> {
        match self {
            Self::Searched => None,
            Self::FieldPastSearch => Some("zone way out from the exit field: the zone is wider than the search reaches"),
            Self::FieldNoneFound => Some("zone way out from the exit field: the search found none"),
        }
    }
}

/// [bot CPU] [`Tactics::escape`]'s search state kept between calls on a thread: a stamp a floor for the floors seen (a floor is seen
/// when its stamp is this call's) and the queue's buffer. A call's set and queue answer as the fresh `HashSet` and `VecDeque` did: the
/// same floors inserted, in the same order, and the same count.
struct EscapeScratch {
    stamps: Vec<u32>,
    stamp: u32,
    queue: std::collections::VecDeque<(NodeId, f32)>,
}

/// The floors one search has seen ([`EscapeScratch`]).
struct EscapeSeen<'a> {
    stamps: &'a mut [u32],
    stamp: u32,
    len: usize,
}

impl EscapeSeen<'_> {
    /// Marks `node` seen: true when it was not yet (`HashSet::insert`).
    fn insert(&mut self, node: NodeId) -> bool {
        let slot = &mut self.stamps[node as usize];
        if *slot == self.stamp {
            return false;
        }
        *slot = self.stamp;
        self.len += 1;
        true
    }

    /// How many floors are seen (`HashSet::len`).
    fn len(&self) -> usize {
        self.len
    }
}

thread_local! {
    static ESCAPE_SCRATCH: std::cell::RefCell<EscapeScratch> =
        const { std::cell::RefCell::new(EscapeScratch { stamps: Vec::new(), stamp: 0, queue: std::collections::VecDeque::new() }) };
}

/// Frees the thread-local escape BFS scratch buffer when no bot matches remain, returning reclaimed bytes.
pub(crate) fn clear_escape_scratch() -> usize {
    ESCAPE_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        let bytes = scratch.stamps.capacity() * std::mem::size_of::<u32>()
            + scratch.queue.capacity() * std::mem::size_of::<(NodeId, f32)>();
        scratch.stamps = Vec::new();
        scratch.stamp = 0;
        scratch.queue = std::collections::VecDeque::new();
        bytes
    })
}

impl EscapeScratch {
    /// Runs `search` with a set holding only `from` and a queue holding only `(from, 0)`, on a grid of `floors` floors.
    fn with<R>(
        floors: usize,
        from: NodeId,
        search: impl FnOnce(&mut EscapeSeen<'_>, &mut std::collections::VecDeque<(NodeId, f32)>) -> R,
    ) -> R {
        ESCAPE_SCRATCH.with(|cell| {
            let mut guard = cell.borrow_mut();
            let scratch = &mut *guard;
            if scratch.stamps.len() != floors {
                scratch.stamps = vec![0; floors];
                scratch.stamp = 0;
            }
            // A new stamp a call; at the wrap every floor is cleared once.
            scratch.stamp = scratch.stamp.wrapping_add(1);
            if scratch.stamp == 0 {
                scratch.stamps.fill(0);
                scratch.stamp = 1;
            }
            scratch.queue.clear();
            scratch.queue.push_back((from, 0.0));
            let mut seen = EscapeSeen { stamps: &mut scratch.stamps, stamp: scratch.stamp, len: 0 };
            seen.insert(from);
            search(&mut seen, &mut scratch.queue)
        })
    }
}

/// The bench's counts of [`Tactics::escape`] (all matches of the run): the
/// ways out it found, of them not the nearest (on toward the goal), and
/// none found in its search.
#[cfg(test)]
pub mod escapes {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

    /// [zone exit clear] A way out taken from the exit field: past the search's reach, or none found within it.
    pub fn count_field(end: super::EscapeEnd) {
        let k = match end {
            super::EscapeEnd::Searched => return,
            super::EscapeEnd::FieldPastSearch => 5,
            super::EscapeEnd::FieldNoneFound => 6,
        };
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    /// A way out passed a stronger zone than its start's, or dropped onto a
    /// floor a zone marks.
    pub fn count_route(crossed: bool, dropped: bool) {
        COUNTS[3].fetch_add(u64::from(crossed), Ordering::Relaxed);
        COUNTS[4].fetch_add(u64::from(dropped), Ordering::Relaxed);
    }

    pub fn count(found: bool, on: bool) {
        let k = if !found { 2 } else { usize::from(on) };
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    /// (back the nearest way, on toward the goal, none in the search, over
    /// a stronger zone, a drop onto a zone's floor, the exit field's way past the search's reach, the exit field's way with
    /// none found in the search).
    pub fn counts() -> [u64; 7] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [`HazardTuning::leave_islands`](super::tuning::HazardTuning) The bench's counts of the dry islands, in the thread of the match
/// (the grid owner topic's `islands`): route plans a body made from a dry island floor (it walked off it), and the ways out of
/// zones a dry island would have ended ([`Tactics::escape`], once a search).
#[cfg(test)]
pub mod islands {
    use std::cell::Cell;

    pub const PLANS: usize = 0;
    pub const OUTS_SKIPPED: usize = 1;

    thread_local! {
        static COUNTS: Cell<[u64; 2]> = const { Cell::new([0; 2]) };
    }

    pub fn count(k: usize) {
        COUNTS.with(|counts| {
            let mut now = counts.get();
            now[k] += 1;
            counts.set(now);
        });
    }

    pub fn counts() -> [u64; 2] {
        COUNTS.with(Cell::get)
    }
}

#[cfg(test)]
pub(super) mod tests;

/// [bot CPU] M4: how the walk-up questions were answered (test builds, the bench): seen already is not counted.
#[cfg(test)]
pub(crate) mod walk_up_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const OTHER_PART: usize = 0;
    pub const FOUND: usize = 1;
    pub const SEARCHED_OUT: usize = 2;
    static COUNTS: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];
    pub fn count(what: usize) {
        COUNTS[what].fetch_add(1, Relaxed);
    }
    /// The counts so far: another part, found by the search, searched to its end.
    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

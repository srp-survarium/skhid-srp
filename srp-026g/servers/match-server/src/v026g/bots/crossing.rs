//! Crossing zones on all match on a bot's way: zones that never switch off
//! (`Hazard::switches`), such as a fire's soft damage or a swamp.
//!
//! The planner keeps off every zone's floors (`Tactics::allowed_from`). So
//! where only such a zone lay between a bot and its goal it had no way, and a
//! bot that fell into a patch such a zone rings stood there all match. On
//! Mamayev Kurgan TDM a bot holding the Cut spot fell 1.9 m onto 92 floors
//! ringed by a fire's soft damage of 0.04 a second, and its searches failed
//! for 100 s. Players walk through such a zone when the damage is small.
//!
//! After the motor's plain search (`mod.rs`):
//! - when it found no way, or a way much longer than the line
//!   (`stuck::may_be_long`) while the line crosses such a zone
//!   ([`wanted`]), the search runs again with those zones' floors open
//!   ([`crossable`]: zones the bot would get out of at their thinnest);
//! - that route is taken when the bot's health bears its walk ([`hurt`],
//!   `crossing::CrossBody::bears`, the rule of a battery's crossing too), and in place of
//!   a long plain route only when the plain one is not worth it
//!   (`stuck::worth_round`);
//! - else, from a patch such zones ring (`Tactics::ringed`), the route is
//!   walked only to the first floor past the ring, toward the goal, when that
//!   leaves the bot at least the spend rows' give-up (`ZoneSpend::give_up_left`) (the walk out of a
//!   battery's zone); from there it plans as ever.
//!
//! A route taken is a crossing for the motor (`Bot::crossing`): it is not
//! escaped from (`escaping`) nor shut ahead (`Tactics::route_shut_ahead`) on
//! those zones' floors.
//!
//! Best practice: the usual way is area costs in one search (Detour's
//! `dtQueryFilter::setAreaCost`, Unity's `NavMeshAgent.SetAreaCost`: a dear
//! area is still used when it is the only way). A second search is used
//! instead: the regions' graph is built once from the geometry (as HPA*'s
//! abstract graph), so prices that change with the zones would need a cost
//! hook at both levels and change every route; and health is a hard budget,
//! which a cost alone does not keep (a constrained shortest path: relax,
//! then check the path, as Carlyle, Royset and Wood). Every route a plain
//! search finds is the same as before.

use std::sync::Arc;

use mapdata::regions::ShutWalks;
use mapdata::{NodeId, Vec3};

use super::NoteKind;
use super::features::{Feature, Life};
use super::path::{self, Route};
use super::route_filter::RouteFilter;
use super::stuck;
use super::tactics::{Access, CROSS_MPS, CrossFloors, Tactics};
use super::zone_cost::{Budget, Cost, ZoneArmour};

/// A patch walled by zones on all match is at most this, m² (in floors,
/// [`ring_floors`]). GUESS: a room; the Mamayev Kurgan patch was 6 m²
/// (92 floors). A bigger one is a part of the map, where a bot's way out is
/// its goal's crossing or none.
const RING_M2: f32 = 100.0;

pub(super) const CROSS_STEP_M: f32 = 0.5;

/// A crossing's search for a long plain route that kept the plain one is
/// not made again for this long, ms, to a goal this near, m
/// (`Bot::long_kept`). The bot walks the plain route meanwhile, and its
/// goal (a battery, a spot, a foe) mostly stays near: in the bench 2 in 3
/// crossing searches kept the plain route, on maps whose zones are too
/// wide to cross (Vostok Radar Station, Tarakanovsky Fort, School) nearly
/// all. GUESS: half a play's goal kept (`NO_WAY_KEEP_MS`), a room.
pub(super) const LONG_RETRY_MS: u32 = 10_000;
pub(super) const LONG_RETRY_M: f32 = 10.0;

/// [`RING_M2`] in floors of the grid.
fn ring_floors() -> usize {
    (RING_M2 / (mapdata::CELL * mapdata::CELL)) as usize
}

/// A crossing's search under way (`mod.rs` `Pending`): the plain search's
/// answer, taken if the crossing is not, and the body it is weighed for.
#[derive(Debug)]
pub(super) struct Second {
    pub(super) plain: Option<Route>,
    /// [no-way crossing] Asked by [`wanted_past_shuts`].
    pub(super) past_shuts: bool,
    /// [bot traps] How the plain search ended, put back once the crossing is chosen ([`path::EndsKept`]).
    pub(super) plain_ends: super::path::EndsKept,
}

/// [zone price] The body a crossing is weighed for: its zone budget (`zone_cost::Budget`: the pools that kill and the
/// armour a zone's hit is worked out with, the offer's own, `Ctx::budget`), and the spend its walk may take (`share` of
/// each pool at most, leaving `left`) and where a walk inside gives up (`give_up_left`): with `take.zone_take` the
/// battery's class's (`ZoneSpend::spend`, the live humans' rows: `take.zone_take`'s, else the default rows).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CrossBody {
    budget: Budget,
    share: f32,
    left: f32,
    give_up_left: f32,
    /// Intensity pricing rule for `Collect` battery crossings (`Intent::zone_ok` only):
    /// `None` on all general non-battery crossings, preserving exact `|_| 1.0` `hurt`
    /// and unweighted crossing searches.
    battery_hurt: Option<super::hazards::HurtTest>,
}

impl CrossBody {
    /// The body a crossing's search alone is made for (`collect::routed_crossing_to`: from the spawn, at full health, the
    /// raw hit): [`crossable`] reads only its give-up, the default rows' ([`ZoneSpend`](super::tuning::ZoneSpend)); its
    /// share and reserve are the last batteries' row, the most generous of a take's.
    pub(super) fn searched() -> Self {
        let rows = super::tuning::ZoneSpend::default();
        let spend = rows.spend(super::tuning::ZoneErrand::Take { outside: 0 });
        Self {
            budget: Budget::raw(1.0),
            share: spend.share,
            left: spend.left,
            give_up_left: rows.give_up_left,
            battery_hurt: None,
        }
    }

    /// `me`'s body now, by `tuning`'s rule: its zone budget (`Budget::of_bot`: its pools `pools` and its armour
    /// `armour` with `hazard.zone_pools` routed), and `take.zone_take`'s spend for `me`'s zone errand
    /// (`collect::zone_errand`).
    pub(super) fn of(
        tuning: &super::tuning::Tuning,
        view: &super::view::MatchView,
        me: &super::view::PlaceView,
        pools: Option<super::pools::Pools>,
        armour: &std::sync::Arc<ZoneArmour>,
    ) -> Self {
        let budget = Budget::of_bot(me.health, pools, armour);
        let rows = super::plays::collect::zone_spend_rows(tuning);
        let spend = rows.spend(super::plays::collect::zone_errand(view, me));
        Self {
            budget,
            share: spend.share,
            left: spend.left,
            give_up_left: rows.give_up_left,
            battery_hurt: None,
        }
    }

    /// Attaches intensity-weighted pricing strictly for `Collect` battery crossings (`Intent::zone_ok`).
    pub(super) fn with_battery_hurt(mut self, hurt: super::hazards::HurtTest) -> Self {
        self.battery_hurt = Some(hurt);
        self
    }

    /// The body pool (the health the old rules read).
    pub(super) fn health(&self) -> f32 {
        self.budget.health()
    }

    /// The armour a zone's hit is worked out with (`None`: the raw hit in the body pool).
    fn armour(&self) -> Option<&ZoneArmour> {
        self.budget.armour.as_deref()
    }

    /// Whether a walk that costs `cost` is borne: at most `share` of each pool, leaving `left` (`Reserve::bears`).
    pub(super) fn bears(&self, cost: Cost) -> bool {
        self.budget.reserve.bears(cost, self.share, self.left)
    }

    /// Whether a walk that costs `cost` still leaves `give_up_left` in each pool it takes from (`Reserve::leaves`).
    fn leaves(&self, cost: Cost) -> bool {
        self.budget.reserve.leaves(cost, self.give_up_left)
    }

    /// [A390] The least a walk that costs `cost` leaves in the pools [`Self::leaves`] reads: the body pool, and each other pool
    /// it takes from (its reserve less its cost).
    fn tightest_left(&self, cost: Cost) -> f32 {
        let r = &self.budget.reserve;
        [(r.head, cost.head), (r.infection, cost.infection), (r.pain, cost.pain)]
            .into_iter()
            .filter(|&(_, c)| c > 0.0)
            .map(|(have, c)| have - c)
            .fold(r.body - cost.body, f32::min)
    }
}

/// Whether a crossing's search lets a bot of `health` onto floor `node`:
/// only zones on all match mark it (`Hazards::only_fixed_at`), and a walk
/// across them at their thinnest (the marks' margin each side) leaves it at
/// least its give-up (`CrossBody::give_up_left`), the walk out of a ring's test. Zones that kill
/// in a few metres (Vostok Radar Station's and Cologne's 1.2 a second) stay
/// shut, and so does the margin's band round them (the gate is the zone's full hit, not what a body there loses,
/// `Hazards::hurt_per_s`: a drift into a lethal zone is not crossed for); whether a route over the floors let through
/// is taken is [`choose`]'s.
pub(super) fn crossable(tactics: &Tactics, node: NodeId, body: &CrossBody) -> bool {
    let hazards = &tactics.hazards;
    hazards.only_fixed_at(node) && {
        let thinnest = 2.0 * hazards.margin.max(CROSS_STEP_M);
        let rate = match body.battery_hurt {
            Some(rule) => hazards.leg_cost_per_s(&tactics.world.grid, node, body.armour(), rule),
            None => hazards.cost_per_s(node, body.armour()),
        };
        body.leaves(rate * (thinnest / CROSS_MPS))
    }
}

/// Whether the plain search's answer `plain`, from floor `from` to floor
/// `to`, for a body of map side `side` (bound for their base if
/// `objective`), calls for a crossing's search: on a map with zones on all
/// match, both ends in one piece of the grid, and
/// - no way, where the regions say only a crossing of such zones a bot of
///   `health` may cross gets there (`Tactics::only_across_fixed`): a goal no
///   way leads to for another reason (another side's spawn area, a zone that
///   switches, a floor apart) is not searched again;
/// - or a way much longer than the line (`stuck::may_be_long`) while the
///   line crosses a floor a bot of `health` may cross.
pub(super) fn wanted(
    tactics: &Tactics,
    plain: Option<&Route>,
    from: NodeId,
    to: NodeId,
    side: Option<i32>,
    objective: bool,
    body: &CrossBody,
) -> bool {
    let grid = &tactics.world.grid;
    if !tactics.hazards.zones.iter().any(|zone| !zone.switches()) || !grid.may_reach(from, to) {
        return false;
    }
    let (a, b) = (grid.position(from), grid.position(to));
    match plain {
        None => tactics.only_across_fixed(from, to, side, objective, |middle| {
            crossable(tactics, middle, body)
        }),
        Some(route) => {
            let long =
                stuck::may_be_long(route.length(), a, b) && line_crosses(tactics, a, b, body);
            if long {
                count(Count::Long);
            }
            long
        }
    }
}

/// [no-way crossing] Whether a crossing's search is asked though [`wanted`] says no: the plain search from floor `from` to
/// `to` found no way while the body holds shut landings (`held`: the jumps and drops it gave up, the team's dead links), on
/// a map with zones on all match, both ends in one piece of the grid. [`wanted`] asks the regions' graph
/// (`Tactics::only_across_fixed`), which is the grid's with all its links: it reaches the goal over a link those shuts cut,
/// so it said the plain search failed for something else, and no crossing was searched. Mamayev Kurgan's pit (the bench of
/// 2026-11-23: tdm-m6 s1-s3, batt-m6-s3; probe on level_06 day 4): in a fire's soft damage on all match (0.04 a second), its
/// ways out jumps the client does not make from rest. Its bodies stood 24-83 s after their first proven no-way, until a
/// zone band exit happened to walk them out over the zone's floors. The crossing's own rules then decide ([`choose`]: the
/// start gate on the pools it takes and `bears`, else the walk out of the ring only, else none).
///
/// Only for a body ringed for itself ([`Tactics::ringed_for`] with `hard`'s shuts: at most [`RING_M2`] of floors, walled
/// by zones on all match): asked for every no-way with a shut held, it cost the bench a third more floors searched (the
/// gate of 2026-11-23: 849 asks, 531 of them on Vostok Radar Station's batteries, none found there), for 61 crossings
/// taken. And not while `held_off` (an ask that took nothing, [`past_shuts_held_off`]).
pub(super) fn wanted_past_shuts(
    tactics: &Tactics,
    plain: Option<&Route>,
    from: NodeId,
    to: NodeId,
    access: Access,
    hard: &RouteFilter,
    held_off: bool,
) -> bool {
    let grid = &tactics.world.grid;
    let asked = plain.is_none()
        && !held_off
        && !hard.landings().is_empty()
        && tactics.hazards.zones.iter().any(|zone| !zone.switches())
        && grid.may_reach(from, to);
    if !asked {
        return false;
    }
    let ringed = tactics.ringed_for(from, access, ring_floors(), |n| hard.hard_open(grid, n));
    #[cfg(test)]
    if !ringed {
        past_shuts::count(past_shuts::NOT_RINGED);
    }
    ringed
}

/// [no-way crossing] Whether [`wanted_past_shuts`]'s asks are held off in `state` at `time` (an ask that took nothing,
/// [`past_shuts_took_nothing`]).
pub(super) fn past_shuts_held_off(state: &BotState, time: u32) -> bool {
    state.past_shuts_held_off.is_some_and(|until| time < until)
}

/// [no-way crossing] An ask of [`wanted_past_shuts`] took nothing at `time` (no crossing found, or none borne): none again for
/// [`LONG_RETRY_MS`], the long crossing's own pause.
pub(super) fn past_shuts_took_nothing(state: &mut BotState, time: u32) {
    state.past_shuts_held_off = Some(time + LONG_RETRY_MS);
}

/// [no-way crossing] A crossing route `route` to `goal` taken by [`wanted_past_shuts`]'s search for a body of `health` at
/// `time` from `from`, with `held` shut landings: kept in `state` for its end ([`past_shuts_ended`]), and its log line.
pub(super) fn past_shuts_taken(state: &mut BotState, route: &Route, goal: Vec3, health: f32, from: Vec3, held: usize, time: u32) -> String {
    #[cfg(test)]
    past_shuts::count(past_shuts::TAKEN);
    state.past_shuts = Some(PastShuts { since: time, health, goal });
    format!(
        "{}crossing past its shut landings: no way over the allowed floors from {} with {held} shut landings held; a \
         crossing of {:.1} m to {}, health {health:.3} at its start",
        super::nav_log::PREFIX,
        super::nav_log::at(from),
        route.length(),
        super::nav_log::at(goal),
    )
}

/// [no-way crossing] The end of a crossing [`past_shuts_taken`] kept: the bot's route (its goal `route_goal`) is done or
/// another. Its log line, with the health at its start and now (`health`) and the feet (`feet`).
pub(super) fn past_shuts_ended(state: &mut BotState, route_goal: Option<Vec3>, health: f32, feet: Vec3, time: u32) -> Option<String> {
    let past = state.past_shuts?;
    if route_goal.is_some_and(|goal| goal.distance_xz(past.goal) <= 0.1 && (goal.y - past.goal.y).abs() <= 0.1) {
        return None;
    }
    state.past_shuts = None;
    #[cfg(test)]
    past_shuts::count(past_shuts::ENDED);
    Some(format!(
        "{}crossing past its shut landings ended after {} ms at {}: health {:.3} at its start, {health:.3} now",
        super::nav_log::PREFIX,
        time.wrapping_sub(past.since),
        super::nav_log::at(feet),
        past.health,
    ))
}

/// [no-way crossing] The bench's counts of [`wanted_past_shuts`]'s crossings: asked, found, taken, ended; the no-ways with a
/// shut held whose body was not ringed for itself.
#[cfg(test)]
pub(super) mod past_shuts {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(crate) const ASKED: usize = 0;
    pub(crate) const FOUND: usize = 1;
    pub(super) const TAKEN: usize = 2;
    pub(super) const ENDED: usize = 3;
    pub(super) const NOT_RINGED: usize = 4;
    /// A walk out of a ring only its shut landings close (`out_of_ring`).
    pub(super) const RING_WALK: usize = 5;

    static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

    pub(crate) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 6] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// Whether the line from `a` to `b` passes over a floor a bot of `health`
/// may cross ([`crossable`]), looked at every [`CROSS_STEP_M`].
fn line_crosses(tactics: &Tactics, a: Vec3, b: Vec3, body: &CrossBody) -> bool {
    let grid = &tactics.world.grid;
    let n = ((b - a).length() / CROSS_STEP_M).ceil().max(1.0) as usize;
    (0..=n).any(|k| {
        grid.locate(a + (b - a) * (k as f32 / n as f32), 1.5)
            .is_some_and(|node| crossable(tactics, node, body))
    })
}

/// What a body loses walking `route` from `from_m` to `to_m` along it, in the pools that kill under `armour`
/// (`Hazards::cost_per_s`; `None`: the raw hit in the body pool, the number it always was), at [`CROSS_MPS`]: the zones
/// on all match on its floors, looked at every [`CROSS_STEP_M`] (a zone that switches is crossed only while off). The
/// offer prices a battery's crossing in the same pools (`collect::Crossing`), so a toxic zone a mask makes cheap, or
/// one that takes the infection pool a body has little of, is weighed by both alike.
/// At the zones' full hit on every floor they mark, the margin's band included: the motor's own crossings of any goal
/// are weighed pool-blind (the body's health), so a band priced at the drift's share let the bench's bots into zones
/// they died in (Vector Laboratory, zone deaths 10 -> 15, `hurt_by_shape` alone); only a battery's crossing
/// (`collect`) takes the shape's pricing.
pub(super) fn hurt(tactics: &Tactics, route: &Route, from_m: f32, to_m: f32, armour: Option<&ZoneArmour>) -> Cost {
    let grid = &tactics.world.grid;
    let d = (to_m - from_m).max(0.0);
    let n = (d / CROSS_STEP_M).ceil().max(1.0) as usize;
    let ds = d / n as f32;
    // [Gap 12] By the client's rule of when a zone hits (`zone_cost::WalkPrice`): an interval zone's whole hits.
    let mut walk = super::zone_cost::WalkPrice::default();
    for i in 0..n {
        let point = route.floor_point(from_m + (i as f32 + 0.5) * ds);
        match grid.locate(point, 0.6).filter(|&node| tactics.hazards.only_fixed_at(node)) {
            Some(node) => tactics.hazards.walk_step(&mut walk, node, armour, ds / CROSS_MPS, |_| 1.0),
            None => walk.step(std::iter::empty(), armour, ds / CROSS_MPS, super::zone_cost::Cost::ZERO),
        }
    }
    walk.total()
}

/// Dose weight multiplier (metres per unit pool loss) for `Collect` battery crossings
/// (`CrossBody::battery_hurt` only), steering A* along the same low-intensity fringe route
/// priced by `collect::routed_crossing_on`.
const BATTERY_DOSE_WEIGHT_M: f32 = 200.0;

/// Intensity-weighted walk cost for `Collect` battery crossings only (`CrossBody::battery_hurt`).
fn hurt_with(
    tactics: &Tactics,
    route: &Route,
    from_m: f32,
    to_m: f32,
    armour: Option<&ZoneArmour>,
    rule: super::hazards::HurtTest,
) -> Cost {
    let grid = &tactics.world.grid;
    let d = (to_m - from_m).max(0.0);
    let n = (d / CROSS_STEP_M).ceil().max(1.0) as usize;
    let ds = d / n as f32;
    let mut walk = super::zone_cost::WalkPrice::default();
    for i in 0..n {
        let point = route.floor_point(from_m + (i as f32 + 0.5) * ds);
        match grid.locate(point, 0.6).filter(|&node| tactics.hazards.only_fixed_at(node)) {
            Some(node) => tactics.hazards.leg_walk_step(&mut walk, grid, node, armour, rule, ds / CROSS_MPS),
            None => walk.step(std::iter::empty(), armour, ds / CROSS_MPS, super::zone_cost::Cost::ZERO),
        }
    }
    walk.total()
}

/// Walk cost of `route` for `body`: uses `hurt` (full `|_| 1.0` hit) on all general crossings,
/// and intensity-weighted `hurt_with` strictly when `body.battery_hurt` is set (`Collect` battery crossings).
pub(super) fn hurt_for(tactics: &Tactics, route: &Route, from_m: f32, to_m: f32, body: &CrossBody) -> Cost {
    match body.battery_hurt {
        None => hurt(tactics, route, from_m, to_m, body.armour()),
        Some(rule) => hurt_with(tactics, route, from_m, to_m, body.armour(), rule),
    }
}

/// Per-floor A* weight (>= 1.0) for a `Collect` battery crossing (`CrossBody::battery_hurt`).
fn battery_dose_weight(tactics: &Tactics, node: NodeId, armour: Option<&ZoneArmour>, rule: super::hazards::HurtTest) -> f32 {
    let rate = tactics
        .hazards
        .leg_cost_per_s(&tactics.world.grid, node, armour, rule)
        .most();
    1.0 + rate.clamp(0.0, 100.0) * (BATTERY_DOSE_WEIGHT_M / CROSS_MPS)
}

/// A crossing's search from floor `from` to floor `to` for a bot of
/// `health` ([`Tactics::start_crossing`] with [`crossable`]), counted. It
/// keeps off the hard part of `filter` (the landings of jumps the body gave
/// up), not its spots.
#[allow(clippy::result_large_err)]
pub(super) fn start(
    tactics: &Tactics,
    from: NodeId,
    to: NodeId,
    access: Access,
    body: &CrossBody,
    filter: &RouteFilter,
    floors: &mut usize,
) -> Result<Option<Route>, path::Planning> {
    count(Count::Searched);
    #[cfg(test)]
    let before = path::searches().expanded;
    let weight = body.battery_hurt.map(|rule| move |node: NodeId| battery_dose_weight(tactics, node, body.armour(), rule));
    let cross = CrossFloors {
        filter,
        crossable: |n| crossable(tactics, n, body),
        weight: weight.as_ref().map(|weight| weight as &dyn Fn(NodeId) -> f32),
    };
    let route = tactics.start_crossing(from, to, access, &cross, floors);
    #[cfg(test)]
    expanded(path::searches().expanded - before);
    route
}

/// A crossing's search ([`start`]) goes on.
pub(super) fn resume(
    tactics: &Tactics,
    planning: &mut path::Planning,
    from: NodeId,
    access: Access,
    body: &CrossBody,
    filter: &RouteFilter,
    floors: &mut usize,
) -> Option<Option<Route>> {
    #[cfg(test)]
    let before = path::searches().expanded;
    let weight = body.battery_hurt.map(|rule| move |node: NodeId| battery_dose_weight(tactics, node, body.armour(), rule));
    let cross = CrossFloors {
        filter,
        crossable: |n| crossable(tactics, n, body),
        weight: weight.as_ref().map(|weight| weight as &dyn Fn(NodeId) -> f32),
    };
    let route = tactics.resume_crossing(planning, from, access, &cross, floors);
    #[cfg(test)]
    expanded(path::searches().expanded - before);
    route
}

/// A crossing to a goal is begun only at this health or more: the walk
/// out of a ring is not held to it. The bench (seeds 1-8, zone damage on,
/// with the abort): on Mamayev Kurgan's batteries 97 of the 115 stretches
/// in zones that left a bot under 0.6 health began under 0.7 (C: 10 such
/// stretches in all); 23 began within 3 s of an enemy's hit. GUESS: at
/// 0.7 the dearest crossing borne (half the health) leaves 0.35, over the
/// abort's its give-up. [zone start gate] Read on each pool the crossing takes from (`Reserve::start_refusal`): with
/// `hazard.zone_pools` routed a toxic or radiation zone costs the infection pool, not the body, and a body pool it never
/// touches no longer refuses it (the body is still asked by `bears`, its reserve kept). With the raw model the cost is
/// the body's, and the gate is the body's as before.
pub(super) const START_HEALTH: f32 = 0.7;

/// Whether a crossing walked `walked` m along `route` still leaves a bot
/// of `health` its give-up (`CrossBody::give_up_left`) over the rest of its zones at
/// [`CROSS_MPS`], a carrier's crossing's abort (`collect`). Hurt in a fight
/// or held up in the zone, it stops crossing (`mod.rs`), and the escape
/// walks it out (`Tactics::escape`). The bench (seeds 1-8, zone damage on):
/// without it, on Mamayev Kurgan's batteries, 116 stretches in zones left a
/// bot under 0.6 health (10 before crossings), and bots died 10 s into a
/// zone of 0.25 a second.
pub(super) fn still_borne(tactics: &Tactics, route: &Route, walked: f32, body: &CrossBody) -> bool {
    body.leaves(hurt_for(tactics, route, walked, route.length(), body))
}

/// What a body gave up that its way out of a zone keeps off, besides its filter's landings ([`escape_borne`]).
#[derive(Clone, Default)]
pub(super) struct GivenUp {
    /// The landings of the jumps its motor gave up for the match (`Stuck::spent_landings`).
    pub(super) spent: Vec<Vec3>,
    /// [slid step] The walk steps shut to its searches (`Stuck::shut_walks`), with `UnstickTuning::shut_slid_walks`. The way out went over
    /// them: a body in the fire's zone in level 6's hollow was led up the rock again after its give-ups had shut that step, 1 m from the
    /// zone's edge, and never the 10 m back the way it came.
    pub(super) walks: Option<Arc<ShutWalks>>,
}

impl GivenUp {
    pub(super) fn of(stuck: &stuck::Stuck, rule: &super::tuning::UnstickTuning, time: u32) -> Self {
        Self { spent: stuck.spent_landings(), walks: rule.shut_slid_walks.then(|| stuck.shut_walks(time)).flatten() }
    }
}

/// [`escape_borne_past`] the walk steps the body gave up. When there is no such way, or it would not leave the body its give-up
/// (`CrossBody::leaves`: long through a zone that hurts), the way over them is searched too, and taken when it leaves more in the tightest
/// pool: shut steps are a preference, as in its other searches.
pub(super) fn escape_borne(
    tactics: &Tactics,
    from: NodeId,
    goal: Option<Vec3>,
    access: Access,
    hard: &RouteFilter,
    body: &CrossBody,
    given_up: &GivenUp,
) -> (Option<Route>, Option<(String, NoteKind)>) {
    let past = |walks| escape_borne_past(tactics, from, goal, access, (hard, walks), body, &given_up.spent);
    let cost = |route: &Route| hurt(tactics, route, 0.0, route.length(), body.armour());
    let found = past(given_up.walks.as_ref());
    if given_up.walks.is_none() || found.0.as_ref().is_some_and(|route| body.leaves(cost(route))) {
        return found;
    }
    let over = past(None);
    match (&found.0, &over.0) {
        (Some(_), None) => found,
        (Some(round), Some(way)) if body.tightest_left(cost(way)) <= body.tightest_left(cost(round)) => found,
        _ => over,
    }
}

/// [A390] The way out of a zone from floor `from` for `body` ([`Tactics::escape`] with `hard`, over none of the steps `walks`, toward `goal`), by any way when
/// its pool falls: when that way out would leave a pool under the body's give-up (`CrossBody::leaves`, the zone price rows'
/// `give_up_left`), or there is none, the way out with the landings it gave up open again ([`RouteFilter::landings_opened`]:
/// a jump or a drop it shut, Vector Laboratory's radiation pit's riser; not one its motor gave up for the match, `spent`) is searched too. That one is taken when it leaves the
/// give-up, or when the first is none, or when neither does and it leaves more in its tightest pool
/// ([`CrossBody::tightest_left`]: each pool against what it holds). With the log's line when it is taken (decision-neutral), and
/// [S3] what that line is to the decision digest: the exit field's line alone has no `nav: ` and is hashed.
fn escape_borne_past(
    tactics: &Tactics,
    from: NodeId,
    goal: Option<Vec3>,
    access: Access,
    (hard, walks): (&RouteFilter, Option<&Arc<ShutWalks>>),
    body: &CrossBody,
    spent: &[Vec3],
) -> (Option<Route>, Option<(String, NoteKind)>) {
    // [zone exit clear] A way out from the exit field leaves its line ([`super::tactics::EscapeEnd::field_line`]).
    // [S3] `line` is a [`priced_line`] (the log's); the field's line alone is a decision's.
    let field = |end: super::tactics::EscapeEnd, line: Option<String>| match (end.field_line(), line) {
        (Some(field), Some(line)) => Some((format!("{line}; {field}"), NoteKind::Log)),
        (Some(field), None) => Some((field.to_string(), NoteKind::Decision)),
        (None, line) => line.map(|line| (line, NoteKind::Log)),
    };
    let kept = tactics.escape_way(from, goal, access, hard, walks);
    let cost = |route: &Route| hurt(tactics, route, 0.0, route.length(), body.armour());
    if let Some((route, end)) = kept.as_ref().filter(|(route, _)| body.leaves(cost(route))) {
        return (Some(route.clone()), field(*end, None));
    }
    let opened = if hard.landings().is_empty() {
        None
    } else {
        let opened = hard.landings_opened(spent);
        (opened.landings().len() < hard.landings().len()).then_some(opened)
    };
    let Some(opened) = opened else {
        log::trace!("crossing: escape_borne skipped duplicate escape_way (no landings opened)");
        return match kept {
            Some((kept, end)) => (Some(kept), field(end, None)),
            None => (None, None),
        };
    };
    let any = tactics.escape_way(from, goal, access, &opened, walks);
    match any {
        Some((any, end))
            if body.leaves(cost(&any))
                || kept.as_ref().is_none_or(|(kept, _)| body.tightest_left(cost(&any)) > body.tightest_left(cost(kept))) =>
        {
            let why = if kept.is_some() { "the way out keeping off shut landings leaves too little" } else { "no way out keeping off shut landings" };
            let line = priced_line("zone way out over a shut landing", why, cost(&any), body, any.length());
            (Some(any), field(end, Some(line)))
        }
        _ => match kept {
            Some((kept, end)) => (Some(kept), field(end, None)),
            None => (None, None),
        },
    }
}

/// What the motor takes after a crossing's search from floor `from`: the
/// route, whether it is a crossing, and whether it is the plain route kept
/// (a long one: not searched again soon, [`LONG_RETRY_MS`]). `plain` is the
/// plain search's answer, `crossed` the crossing's. The fourth: the log's line when a crossing found was not taken for its
/// price or its length ([`priced_line`]; written, never read back by a decision). [no-way crossing] `hard`: the filter the
/// crossing was searched with; the landings it shuts are the body's for the walk out of a ring ([`out_of_ring`]).
pub(super) fn choose(
    tactics: &Tactics,
    from: NodeId,
    plain: Option<Route>,
    crossed: Option<Route>,
    body: &CrossBody,
    access: Access,
    hard: &RouteFilter,
) -> (Option<Route>, bool, bool, Option<String>) {
    let Some(crossed) = crossed else {
        count(Count::Refused);
        let kept = plain.is_some();
        return (plain, false, kept, None);
    };
    let cost = hurt_for(tactics, &crossed, 0.0, crossed.length(), body);
    // [zone start gate] Each pool the crossing takes from at `START_HEALTH` or more when entering
    // from outside a zone; a bot already inside a fixed zone finishing a short leg is governed by
    // `body.bears(cost)` without re-applying the start gate.
    let gate = if tactics.hazards.only_fixed_at(from) {
        None
    } else {
        body.budget.reserve.start_refusal(cost, START_HEALTH)
    };
    let borne = cost.most() <= 0.0 || (gate.is_none() && body.bears(cost));
    let not_borne = || gate.clone().map_or_else(|| "not borne".to_string(), |gate| format!("not begun: {gate}"));
    match plain {
        Some(plain) if stuck::worth_round(plain.length(), crossed.length()) || !borne => {
            count(Count::Refused);
            let why = if borne { "the way round is short enough".to_string() } else { not_borne() };
            (Some(plain), false, true, Some(priced_line("crossing refused", &why, cost, body, crossed.length())))
        }
        _ if borne => {
            count(Count::Taken);
            // [zone start gate] Begun where the body's own 0.70 would have refused it: the pools it takes, for the log.
            let line = (cost.most() > 0.0 && body.health() < START_HEALTH).then(|| {
                let why = format!("the start gate on the pools it takes ({}), the body {:.3} not taken", body.budget.reserve.taken(cost), body.health());
                priced_line("crossing begun", &why, cost, body, crossed.length())
            });
            (Some(crossed), cost.most() > 0.0, false, line)
        }
        _ => match out_of_ring(tactics, from, &crossed, body, access, hard) {
            Some((out, by_shuts)) => {
                count(Count::RingWalk);
                // [no-way crossing] A ring only its shut landings close (`Tactics::ringed_for`): said in the line, counted.
                let why = if by_shuts {
                    #[cfg(test)]
                    past_shuts::count(past_shuts::RING_WALK);
                    "walked out of its ring only, a ring its shut landings close"
                } else {
                    "walked out of its ring only"
                };
                (Some(out), true, false, Some(priced_line("crossing refused", why, cost, body, crossed.length())))
            }
            None => {
                count(Count::Refused);
                (None, false, false, Some(priced_line("crossing refused", &format!("{}, no way", not_borne()), cost, body, crossed.length())))
            }
        },
    }
}

/// The log's line of a crossing not taken or given up (`what`, `why`): its priced cost in the pools that kill, against
/// the body's reserve and spend ([`CrossBody`]), and its length. Decision-neutral.
pub(super) fn priced_line(what: &str, why: &str, cost: Cost, body: &CrossBody, metres: f32) -> String {
    let r = &body.budget.reserve;
    format!(
        "{}{what} ({why}): {metres:.1} m, cost body {:.3} head {:.3} infection {:.3} pain {:.3} against reserve body {:.3} \
         head {:.3} infection {:.3} pain {:.3}, share {:.2} left {:.2} give up {:.2}{}",
        super::nav_log::PREFIX,
        cost.body,
        cost.head,
        cost.infection,
        cost.pain,
        r.body,
        r.head,
        r.infection,
        r.pain,
        body.share,
        body.left,
        body.give_up_left,
        if body.budget.armour.is_some() { ", armour worn" } else { ", raw hit" }
    )
}

/// The walk out of a patch ringed by zones on all match, from floor `from`
/// ([`Tactics::ringed`]): `crossed` up to the first floor past the ring that
/// it may walk on with every floor next to it (clear of the zone's edge, as
/// `Tactics::escape`'s ways out), if that walk leaves a bot of `health` at
/// least its give-up (`CrossBody::give_up_left`).
///
/// [no-way crossing] Ringed for the body: [`Tactics::ringed_for`] with the landings `hard` shuts (the jumps and drops it gave
/// up, the team's dead links), and the walk searched keeping off them. Mamayev Kurgan's pit: its ways out of the fire's ring
/// are gap jumps the body gave up, so `ringed` said no and a body under the crossing's start gate got no walk out (#2556's
/// crossing takes it out at full health). With no landing shut it is `ringed` and the open search, as before. The second:
/// whether only those landings make the ring.
fn out_of_ring(
    tactics: &Tactics,
    from: NodeId,
    crossed: &Route,
    body: &CrossBody,
    access: Access,
    hard: &RouteFilter,
) -> Option<(Route, bool)> {
    let grid = &tactics.world.grid;
    let shuts = RouteFilter::shutting_landings(hard.landings().to_vec());
    if !tactics.ringed_for(from, access, ring_floors(), |n| shuts.hard_open(grid, n)) {
        return None;
    }
    let by_shuts = !hard.landings().is_empty() && !tactics.ringed(from, access, ring_floors());
    let Access { time, side, objective } = access;
    let ok = |n: NodeId| tactics.allowed(n, time, side, objective);
    let mut in_zone = false;
    let mut s = 0.0;
    let exit = loop {
        if s > crossed.length() {
            return None;
        }
        let node = grid.locate(crossed.floor_point(s), 0.6);
        if let Some(node) = node {
            if tactics.hazards.only_fixed_at(node) {
                in_zone = true;
            } else if in_zone && ok(node) && grid.links(node).all(|(b, _)| ok(b)) {
                break node;
            }
        }
        s += CROSS_STEP_M;
    };
    if !body.leaves(hurt(tactics, crossed, 0.0, s, body.armour())) {
        return None;
    }
    // A few metres: bounded so an obstructed exit cannot flood the whole grid in one poll.
    const RING_ESCAPE_ITERS: usize = 16_000;
    let mut iters = RING_ESCAPE_ITERS;
    start(tactics, from, exit, access, body, &shuts, &mut iters)
        .ok()
        .flatten()
        .or_else(|| tactics.plan_escape_bounded(from, exit, |n| shuts.hard_open(grid, n), RING_ESCAPE_ITERS))
        .map(|route| (route, by_shuts))
}

/// What became of the crossings' searches, for the bench's counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Count {
    /// A crossing's search was made (started).
    Searched,
    /// Its route was taken to the goal.
    Taken,
    /// Its route was walked out of a ring only.
    RingWalk,
    /// None, or one not borne or not worth it: the plain answer stands.
    Refused,
    /// Floors the searches expanded ([`expanded`]).
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
    Floors,
    /// A search wanted for a long plain route (not for none).
    Long,
    /// A crossing stopped on the way ([`still_borne`]).
    Aborted,
}

#[cfg(test)]
thread_local! {
    static COUNTS: std::cell::Cell<[u64; 7]> = const { std::cell::Cell::new([0; 7]) };
}

#[cfg(test)]
thread_local! {
    static LAST: std::cell::Cell<Option<Count>> = const { std::cell::Cell::new(None) };
}

/// Whether the last count was a ring's walk out (the bench's `why`).
#[cfg(test)]
pub(super) fn last_ring() -> bool {
    LAST.with(|l| l.get()) == Some(Count::RingWalk)
}

/// A crossing's search counted ([`Count`]).
#[cfg(test)]
pub(super) fn count(what: Count) {
    LAST.with(|l| l.set(Some(what)));
    COUNTS.with(|c| {
        let mut n = c.get();
        n[what as usize] += 1;
        c.set(n);
    });
}

#[cfg(not(test))]
pub(super) fn count(_: Count) {}

/// Floors the crossings' searches expanded, counted after each slice.
#[cfg(test)]
fn expanded(floors: u64) {
    COUNTS.with(|c| {
        let mut n = c.get();
        n[Count::Floors as usize] += floors;
        c.set(n);
    });
}

#[cfg(test)]
#[cfg(not(test))]
fn expanded(_: u64) {}

/// The counts so far, by [`Count`]: searched, taken, ring walks, refused,
/// floors expanded, wanted for a long route, stopped on the way.
#[cfg(test)]
pub(super) fn counts() -> [u64; 7] {
    COUNTS.with(|c| c.get())
}

/// The finished answer of a multi-poll route search (`search::Pending`), handed to its bot on the next tick.
pub(super) struct Found {
    pub(super) goal: Vec3,
    pub(super) route: Option<Route>,
    pub(super) crossed: bool,
    /// Whether the search finished on the unshut filter (drops/walks opened again), making `route: None` proof for the plays.
    pub(super) was_unshut: bool,
    /// [shut links] Whether the search it finished on, with no way, reached a link the own traps' links shut to it
    /// (`RouteFilter::met_trap_links`):
    /// `route: None` is then no proof, and the next search for the goal is the narrow fallback's (`traps::BotState::fallback_first`).
    pub(super) trap_links_shut: bool,
}

/// A bot's crossing state, by feature ([`super::features`]): the answer of its route search that went on over
/// several polls ([`Pending`]) and the goal and the plain route it kept.
#[derive(Default)]
pub(super) struct BotState {
    /// The goal, the route or none, whether the route is a crossing, and whether it ran unshut. Taken at its next tick,
    /// and used if it still heads there.
    pub(super) found: Option<Found>,
    /// The goal its route crosses zones on all match to: while it heads there, those zones' floors are not
    /// escaped from nor shut its route ahead.
    pub(super) goal: Option<Vec3>,
    /// A goal a crossing's search for a long plain route kept the plain one to, and until when such a search is
    /// not made again to a goal near it (`LONG_RETRY_MS`).
    pub(super) long_kept: Option<(Vec3, u32)>,
    /// The armour it wears against a zone's hits (`zone_cost.rs`), set at the match's start from its kit; it
    /// outlasts a life.
    pub(super) armour: std::sync::Arc<super::zone_cost::ZoneArmour>,
    /// [no-way crossing] A crossing past its shut landings under way ([`past_shuts_taken`]).
    past_shuts: Option<PastShuts>,
    /// [no-way crossing] Until when [`wanted_past_shuts`] is not asked ([`past_shuts_took_nothing`]).
    past_shuts_held_off: Option<u32>,
}

/// [no-way crossing] A crossing [`past_shuts_taken`] kept: when, the health then, and its goal.
#[derive(Clone, Copy, Debug)]
struct PastShuts {
    since: u32,
    health: f32,
    goal: Vec3,
}

impl Feature for BotState {
    fn new_life(&mut self, _life: &Life) {
        let Self {
            found,
            goal,
            long_kept,
            // The match's, from its kit.
            armour: _,
            past_shuts,
            past_shuts_held_off,
        } = self;
        *found = None;
        *goal = None;
        *long_kept = None;
        *past_shuts = None;
        *past_shuts_held_off = None;
    }
}

#[cfg(test)]
pub(super) mod tests;

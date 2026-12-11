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

use mapdata::{NodeId, Vec3};

use super::NoteKind;
use super::features::{Feature, Life};
use super::path::{self, Route};
use super::route_filter::RouteFilter;
use super::stuck;
use super::tactics::{CROSS_MPS, Tactics};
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
pub const LONG_RETRY_MS: u32 = 10_000;
pub const LONG_RETRY_M: f32 = 10.0;

/// [`RING_M2`] in floors of the grid.
fn ring_floors() -> usize {
    (RING_M2 / (mapdata::CELL * mapdata::CELL)) as usize
}

/// A crossing's search under way (`mod.rs` `Pending`): the plain search's
/// answer, taken if the crossing is not, and the body it is weighed for.
#[derive(Debug)]
pub struct Second {
    pub plain: Option<Route>,
    pub body: CrossBody,
    /// [no-way crossing] Asked by [`wanted_past_shuts`].
    pub past_shuts: bool,
    /// [bot traps] How the plain search ended, put back once the crossing is chosen ([`path::EndsKept`]).
    pub plain_ends: super::path::EndsKept,
}

/// [zone price] The body a crossing is weighed for: its zone budget (`zone_cost::Budget`: the pools that kill and the
/// armour a zone's hit is worked out with, the offer's own, `Ctx::budget`), and the spend its walk may take (`share` of
/// each pool at most, leaving `left`) and where a walk inside gives up (`give_up_left`): with `take.zone_take` the
/// battery's class's (`ZoneSpend::spend`, the live humans' rows: `take.zone_take`'s, else the default rows).
#[derive(Clone, Debug, PartialEq)]
pub struct CrossBody {
    pub budget: Budget,
    pub share: f32,
    pub left: f32,
    pub give_up_left: f32,
    /// Intensity pricing rule for `Collect` battery crossings (`Intent::zone_ok` only):
    /// `None` on all general non-battery crossings, preserving exact `|_| 1.0` `hurt`
    /// and unweighted crossing searches.
    pub battery_hurt: Option<super::hazards::HurtTest>,
}

impl CrossBody {
    /// The body a crossing's search alone is made for (`collect::routed_crossing_to`: from the spawn, at full health, the
    /// raw hit): [`crossable`] reads only its give-up, the default rows' ([`ZoneSpend`](super::tuning::ZoneSpend)); its
    /// share and reserve are the last batteries' row, the most generous of a take's.
    pub fn searched() -> Self {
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
    pub fn of(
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
    pub fn with_battery_hurt(mut self, hurt: super::hazards::HurtTest) -> Self {
        self.battery_hurt = Some(hurt);
        self
    }

    /// The body pool (the health the old rules read).
    pub fn health(&self) -> f32 {
        self.budget.health()
    }

    /// The armour a zone's hit is worked out with (`None`: the raw hit in the body pool).
    pub fn armour(&self) -> Option<&ZoneArmour> {
        self.budget.armour.as_deref()
    }

    /// Whether a walk that costs `cost` is borne: at most `share` of each pool, leaving `left` (`Reserve::bears`).
    pub fn bears(&self, cost: Cost) -> bool {
        self.budget.reserve.bears(cost, self.share, self.left)
    }

    /// Whether a walk that costs `cost` still leaves `give_up_left` in each pool it takes from (`Reserve::leaves`).
    pub fn leaves(&self, cost: Cost) -> bool {
        self.budget.reserve.leaves(cost, self.give_up_left)
    }

    /// [A390] The least a walk that costs `cost` leaves in the pools [`Self::leaves`] reads: the body pool, and each other pool
    /// it takes from (its reserve less its cost).
    pub fn tightest_left(&self, cost: Cost) -> f32 {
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
pub fn crossable(tactics: &Tactics, node: NodeId, body: &CrossBody) -> bool {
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
#[allow(clippy::too_many_arguments)]
pub fn wanted(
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
#[allow(clippy::too_many_arguments)]
pub fn wanted_past_shuts(
    tactics: &Tactics,
    plain: Option<&Route>,
    from: NodeId,
    to: NodeId,
    time: u32,
    side: Option<i32>,
    objective: bool,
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
    let ringed = tactics.ringed_for(from, time, side, objective, ring_floors(), |n| hard.hard_open(grid, n));
    #[cfg(test)]
    if !ringed {
        past_shuts::count(past_shuts::NOT_RINGED);
    }
    ringed
}

/// [no-way crossing] Whether [`wanted_past_shuts`]'s asks are held off in `state` at `time` (an ask that took nothing,
/// [`past_shuts_took_nothing`]).
pub fn past_shuts_held_off(state: &BotState, time: u32) -> bool {
    state.past_shuts_held_off.is_some_and(|until| time < until)
}

/// [no-way crossing] An ask of [`wanted_past_shuts`] took nothing at `time` (no crossing found, or none borne): none again for
/// [`LONG_RETRY_MS`], the long crossing's own pause.
pub fn past_shuts_took_nothing(state: &mut BotState, time: u32) {
    state.past_shuts_held_off = Some(time + LONG_RETRY_MS);
}

/// [no-way crossing] A crossing route `route` to `goal` taken by [`wanted_past_shuts`]'s search for a body of `health` at
/// `time` from `from`, with `held` shut landings: kept in `state` for its end ([`past_shuts_ended`]), and its log line.
pub fn past_shuts_taken(state: &mut BotState, route: &Route, goal: Vec3, health: f32, from: Vec3, held: usize, time: u32) -> String {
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
pub fn past_shuts_ended(state: &mut BotState, route_goal: Option<Vec3>, health: f32, feet: Vec3, time: u32) -> Option<String> {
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
pub mod past_shuts {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub const ASKED: usize = 0;
    pub const FOUND: usize = 1;
    pub const TAKEN: usize = 2;
    pub const ENDED: usize = 3;
    pub const NOT_RINGED: usize = 4;
    /// A walk out of a ring only its shut landings close (`out_of_ring`).
    pub const RING_WALK: usize = 5;

    static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

    pub fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 6] {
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
pub fn hurt(tactics: &Tactics, route: &Route, from_m: f32, to_m: f32, armour: Option<&ZoneArmour>) -> Cost {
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
pub fn hurt_for(tactics: &Tactics, route: &Route, from_m: f32, to_m: f32, body: &CrossBody) -> Cost {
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
#[allow(clippy::too_many_arguments)]
#[allow(clippy::result_large_err)]
pub fn start(
    tactics: &Tactics,
    from: NodeId,
    to: NodeId,
    time: u32,
    side: Option<i32>,
    objective: bool,
    body: &CrossBody,
    filter: &RouteFilter,
    floors: &mut usize,
) -> Result<Option<Route>, path::Planning> {
    count(Count::Searched);
    #[cfg(test)]
    let before = path::searches().expanded;
    let route = if let Some(rule) = body.battery_hurt {
        let weight = |node: NodeId| battery_dose_weight(tactics, node, body.armour(), rule);
        tactics.start_crossing_weighted(
            from,
            to,
            time,
            side,
            objective,
            |n| filter.hard_open(&tactics.world.grid, n),
            |n| crossable(tactics, n, body),
            Some(&weight),
            filter.reach(),
            filter.walks(),
            floors,
        )
    } else {
        tactics.start_crossing(
            from,
            to,
            time,
            side,
            objective,
            |n| filter.hard_open(&tactics.world.grid, n),
            |n| crossable(tactics, n, body),
            filter.reach(),
            filter.walks(),
            floors,
        )
    };
    #[cfg(test)]
    expanded(path::searches().expanded - before);
    route
}

/// A crossing's search ([`start`]) goes on.
#[allow(clippy::too_many_arguments)]
pub fn resume(
    tactics: &Tactics,
    planning: &mut path::Planning,
    from: NodeId,
    time: u32,
    side: Option<i32>,
    objective: bool,
    body: &CrossBody,
    filter: &RouteFilter,
    floors: &mut usize,
) -> Option<Option<Route>> {
    #[cfg(test)]
    let before = path::searches().expanded;
    let route = if let Some(rule) = body.battery_hurt {
        let weight = |node: NodeId| battery_dose_weight(tactics, node, body.armour(), rule);
        tactics.resume_crossing_weighted(
            planning,
            from,
            time,
            side,
            objective,
            |n| filter.hard_open(&tactics.world.grid, n),
            |n| crossable(tactics, n, body),
            &weight,
            floors,
        )
    } else {
        tactics.resume_crossing(
            planning,
            from,
            time,
            side,
            objective,
            |n| filter.hard_open(&tactics.world.grid, n),
            |n| crossable(tactics, n, body),
            floors,
        )
    };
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
pub const START_HEALTH: f32 = 0.7;

/// Whether a crossing walked `walked` m along `route` still leaves a bot
/// of `health` its give-up (`CrossBody::give_up_left`) over the rest of its zones at
/// [`CROSS_MPS`], a carrier's crossing's abort (`collect`). Hurt in a fight
/// or held up in the zone, it stops crossing (`mod.rs`), and the escape
/// walks it out (`Tactics::escape`). The bench (seeds 1-8, zone damage on):
/// without it, on Mamayev Kurgan's batteries, 116 stretches in zones left a
/// bot under 0.6 health (10 before crossings), and bots died 10 s into a
/// zone of 0.25 a second.
pub fn still_borne(tactics: &Tactics, route: &Route, walked: f32, body: &CrossBody) -> bool {
    body.leaves(hurt_for(tactics, route, walked, route.length(), body))
}

/// [A390] The way out of a zone from floor `from` for `body` ([`Tactics::escape`] with `hard`, toward `goal`), by any way when
/// its pool falls: when that way out would leave a pool under the body's give-up (`CrossBody::leaves`, the zone price rows'
/// `give_up_left`), or there is none, the way out with the landings it gave up open again ([`RouteFilter::landings_opened`]:
/// a jump or a drop it shut, Vector Laboratory's radiation pit's riser; not one its motor gave up for the match, `spent`) is searched too. That one is taken when it leaves the
/// give-up, or when the first is none, or when neither does and it leaves more in its tightest pool
/// ([`CrossBody::tightest_left`]: each pool against what it holds). With the log's line when it is taken (decision-neutral), and
/// [S3] what that line is to the decision digest: the exit field's line alone has no `nav: ` and is hashed.
#[allow(clippy::too_many_arguments)]
pub fn escape_borne(
    tactics: &Tactics,
    from: NodeId,
    goal: Option<Vec3>,
    time: u32,
    side: Option<i32>,
    objective: bool,
    hard: &RouteFilter,
    body: &CrossBody,
    spent: &[mapdata::Vec3],
) -> (Option<Route>, Option<(String, NoteKind)>) {
    // [zone exit clear] A way out from the exit field leaves its line ([`super::tactics::EscapeEnd::field_line`]).
    // [S3] `line` is a [`priced_line`] (the log's); the field's line alone is a decision's.
    let field = |end: super::tactics::EscapeEnd, line: Option<String>| match (end.field_line(), line) {
        (Some(field), Some(line)) => Some((format!("{line}; {field}"), NoteKind::Log)),
        (Some(field), None) => Some((field.to_string(), NoteKind::Decision)),
        (None, line) => line.map(|line| (line, NoteKind::Log)),
    };
    let kept = tactics.escape_way(from, goal, time, side, objective, hard);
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
    let any = tactics.escape_way(from, goal, time, side, objective, &opened);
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
#[allow(clippy::too_many_arguments)]
pub fn choose(
    tactics: &Tactics,
    from: NodeId,
    plain: Option<Route>,
    crossed: Option<Route>,
    body: &CrossBody,
    time: u32,
    side: Option<i32>,
    objective: bool,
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
        _ => match out_of_ring(tactics, from, &crossed, body, time, side, objective, hard) {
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
pub fn priced_line(what: &str, why: &str, cost: Cost, body: &CrossBody, metres: f32) -> String {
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
#[allow(clippy::too_many_arguments)]
fn out_of_ring(
    tactics: &Tactics,
    from: NodeId,
    crossed: &Route,
    body: &CrossBody,
    time: u32,
    side: Option<i32>,
    objective: bool,
    hard: &RouteFilter,
) -> Option<(Route, bool)> {
    let grid = &tactics.world.grid;
    let shuts = RouteFilter::shutting_landings(hard.landings().to_vec());
    if !tactics.ringed_for(from, time, side, objective, ring_floors(), |n| shuts.hard_open(grid, n)) {
        return None;
    }
    let by_shuts = !hard.landings().is_empty() && !tactics.ringed(from, time, side, objective, ring_floors());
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
    start(tactics, from, exit, time, side, objective, body, &shuts, &mut iters)
        .ok()
        .flatten()
        .or_else(|| tactics.plan_escape_bounded(from, exit, |n| shuts.hard_open(grid, n), RING_ESCAPE_ITERS))
        .map(|route| (route, by_shuts))
}

/// What became of the crossings' searches, for the bench's counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// A crossing's search was made (started).
    Searched,
    /// Its route was taken to the goal.
    Taken,
    /// Its route was walked out of a ring only.
    RingWalk,
    /// None, or one not borne or not worth it: the plain answer stands.
    Refused,
    /// Floors the searches expanded ([`expanded`]).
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
pub fn last_ring() -> bool {
    LAST.with(|l| l.get()) == Some(Count::RingWalk)
}

/// A crossing's search counted ([`Count`]).
#[cfg(test)]
pub fn count(what: Count) {
    LAST.with(|l| l.set(Some(what)));
    COUNTS.with(|c| {
        let mut n = c.get();
        n[what as usize] += 1;
        c.set(n);
    });
}

#[cfg(not(test))]
pub fn count(_: Count) {}

/// Floors the crossings' searches expanded, counted after each slice.
#[cfg(test)]
pub fn expanded(floors: u64) {
    COUNTS.with(|c| {
        let mut n = c.get();
        n[Count::Floors as usize] += floors;
        c.set(n);
    });
}

#[cfg(not(test))]
pub fn expanded(_: u64) {}

/// The counts so far, by [`Count`]: searched, taken, ring walks, refused,
/// floors expanded, wanted for a long route, stopped on the way.
#[cfg(test)]
pub fn counts() -> [u64; 7] {
    COUNTS.with(|c| c.get())
}

/// The finished answer of a multi-poll route search (`search::Pending`), handed to its bot on the next tick.
pub struct Found {
    pub goal: Vec3,
    pub route: Option<Route>,
    pub crossed: bool,
    /// Whether the search finished on the unshut filter (drops/walks opened again), making `route: None` proof for the plays.
    pub was_unshut: bool,
}

/// A bot's crossing state, by feature ([`super::features`]): the answer of its route search that went on over
/// several polls ([`Pending`]) and the goal and the plain route it kept.
#[derive(Default)]
pub struct BotState {
    /// The goal, the route or none, whether the route is a crossing, and whether it ran unshut. Taken at its next tick,
    /// and used if it still heads there.
    pub found: Option<Found>,
    /// The goal its route crosses zones on all match to: while it heads there, those zones' floors are not
    /// escaped from nor shut its route ahead.
    pub goal: Option<Vec3>,
    /// A goal a crossing's search for a long plain route kept the plain one to, and until when such a search is
    /// not made again to a goal near it (`LONG_RETRY_MS`).
    pub long_kept: Option<(Vec3, u32)>,
    /// The armour it wears against a zone's hits (`zone_cost.rs`), set at the match's start from its kit; it
    /// outlasts a life.
    pub armour: std::sync::Arc<super::zone_cost::ZoneArmour>,
    /// [no-way crossing] A crossing past its shut landings under way ([`past_shuts_taken`]).
    pub past_shuts: Option<PastShuts>,
    /// [no-way crossing] Until when [`wanted_past_shuts`] is not asked ([`past_shuts_took_nothing`]).
    pub past_shuts_held_off: Option<u32>,
}

/// [no-way crossing] A crossing [`past_shuts_taken`] kept: when, the health then, and its goal.
#[derive(Clone, Copy, Debug)]
pub struct PastShuts {
    pub since: u32,
    pub health: f32,
    pub goal: Vec3,
}

impl Feature for BotState {
    fn new_life(&mut self, _life: &Life) {
        let armour = std::mem::take(&mut self.armour);
        *self = Self {
            armour,
            ..Self::default()
        };
    }
}

#[cfg(test)]
pub(crate) mod tests {
    /// The body these checks were written for: the raw hit in the body pool of `health`, a share of 0.5 and a reserve of
    /// 0.4, giving up under 0.25 (a fixture: the bots go by `ZoneSpend`, `CrossBody::of`).
    pub(crate) fn fixture(health: f32) -> CrossBody {
        CrossBody {
            budget: Budget::raw(health),
            share: 0.5,
            left: 0.4,
            give_up_left: 0.25,
            battery_hurt: None,
        }
    }

    use mapdata::{Rotation, Shape, ShapeKind, Vec3, Zone, ZoneKind};

    use super::*;
    use crate::v026g::bots::tactics::tests::field_with;

    /// A zone on all match hurting `per_s` a second: a box at `centre`, its
    /// half size across x and z `half`.
    fn zone(name: &str, per_s: f32, centre: (f32, f32), half: (f32, f32)) -> Zone {
        Zone {
            kind: ZoneKind::Damage,
            name: name.into(),
            team: -1,
            position: Vec3::new(centre.0, 0.0, centre.1),
            protection: None,
            damage_type: "fire".into(),
            damage: Some(mapdata::Damage {
                max_hit: per_s / 2.0,
                parts: 2,
                continuous: true,
                ..mapdata::Damage::default()
            }),
            shapes: vec![Shape {
                kind: ShapeKind::Box,
                center: Vec3::new(centre.0, 1.0, centre.1),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(half.0, 1.0, half.1),
            }],
        }
    }

    /// The field (`tactics::tests::field`: a wall across x = 40 from z = 0 to
    /// 25) with the way round it, past z = 25, under a zone of `gap` a
    /// second, and a 6 x 6 m patch at (20, 10) ringed by zones of `ring` a
    /// second (none at 0).
    fn tactics(gap: f32, ring: f32) -> Tactics {
        let world = field_with(|map| {
            if gap > 0.0 {
                map.zones.push(zone("gap", gap, (40.0, 32.5), (2.0, 7.5)));
            }
            if ring > 0.0 {
                map.zones.push(zone("west", ring, (16.0, 10.0), (1.0, 5.0)));
                map.zones.push(zone("east", ring, (24.0, 10.0), (1.0, 5.0)));
                map.zones.push(zone("south", ring, (20.0, 6.0), (5.0, 1.0)));
                map.zones.push(zone("north", ring, (20.0, 14.0), (5.0, 1.0)));
            }
        });
        Tactics::new(world, 1.0)
    }

    /// The plain search, then the crossing's, as the motor makes them.
    fn plan(tactics: &Tactics, from: Vec3, to: Vec3, health: f32) -> (Option<Route>, bool) {
        let body = &fixture(health);
        let grid = &tactics.world.grid;
        let (a, b) = (grid.locate(from, 1.5).unwrap(), grid.locate(to, 1.5).unwrap());
        let plain = tactics.route_nodes(a, b, 0, Some(0), false, &RouteFilter::open());
        if !wanted(tactics, plain.as_ref(), a, b, Some(0), false, body) {
            return (plain, false);
        }
        let mut iters = usize::MAX;
        let Ok(crossed) = start(tactics, a, b, 0, Some(0), false, body, &RouteFilter::open(), &mut iters) else {
            panic!("an unbounded search ends");
        };
        let (route, crossing, _, _) = choose(tactics, a, plain, crossed, body, 0, Some(0), false, &RouteFilter::open());
        (route, crossing)
    }

    const WEST: Vec3 = Vec3::new(30.0, 0.0, 30.0);
    const EAST: Vec3 = Vec3::new(50.0, 0.0, 10.0);

    /// The only way past the wall under a zone on all match: crossed when
    /// the bot's health bears it (`bears`, a battery's rule), else no way as
    /// before.
    #[test]
    fn the_only_way_under_a_weak_zone_on_all_match_is_crossed_when_health_bears_it() {
        let weak = tactics(0.04, 0.0);
        let (route, crossing) = plan(&weak, WEST, EAST, 1.0);
        let route = route.expect("a crossing");
        assert!(crossing);
        let cost = hurt(&weak, &route, 0.0, route.length(), None).body;
        assert!(cost > 0.0 && cost < 0.2, "{cost}");
        // Too hurt to bear it: no way, as before.
        let (route, crossing) = plan(&weak, WEST, EAST, 0.42);
        assert!(route.is_none() && !crossing);
        // Hurt (under `START_HEALTH`), though it would bear it: not begun.
        let (route, crossing) = plan(&weak, WEST, EAST, START_HEALTH - 0.05);
        assert!(route.is_none() && !crossing);
        // A zone that would take more than half its health: no way.
        let harsh = tactics(0.5, 0.0);
        assert!(plan(&harsh, WEST, EAST, 1.0).0.is_none());
        // One that kills at its thinnest is not even searched over.
        let deadly = tactics(1.2, 0.0);
        let grid = &deadly.world.grid;
        let mid = grid.locate(Vec3::new(40.0, 0.0, 32.5), 1.5).unwrap();
        assert!(!crossable(&deadly, mid, &fixture(1.0)));
    }

    /// [jump loop] A crossing's search keeps off the landings the body gave up on every floor, as the plain search does: with a
    /// floor its crossing walks over shut (a jump's landing failed there), the crossing it finds walks over no floor of that
    /// landing. Before, the shut reached the zone's floors alone, and an ordinary floor it had shut was routed onto again (the
    /// bench's Mamayev Kurgan batteries, seed 3: 1,146 jump failures of one link at the route's first tick). Not the goal's own
    /// floor: a search reaches the goal's floor whatever the filter (T2's "a goal's floor is never shut"), so the test as first
    /// written (the goal shut, no way expected) failed from its merge (#2457, gated on compile alone).
    #[test]
    fn a_crossing_keeps_off_a_landing_the_body_gave_up_on_an_ordinary_floor() {
        let weak = tactics(0.04, 0.0);
        let grid = &weak.world.grid;
        let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
        assert!(weak.hazards.allowed(b, 0), "the goal is an ordinary floor");
        let cross = |filter: &RouteFilter| {
            let mut iters = usize::MAX;
            match start(&weak, a, b, 0, Some(0), false, &fixture(1.0), filter, &mut iters) {
                Ok(route) => route,
                Err(_) => panic!("an unbounded search ends"),
            }
        };
        // Every 0.1 m of a route's legs: whether any lies on `landing`'s floors.
        let over = |route: &Route, landing: &super::super::stuck::Shut| {
            route.points().windows(2).any(|w| {
                let (p, q) = (w[0].at, w[1].at);
                let steps = (p.distance_xz(q) / 0.1).ceil().max(1.0) as usize;
                (0..=steps).any(|k| landing.covers(p + (q - p) * (k as f32 / steps as f32)))
            })
        };
        let open = cross(&RouteFilter::open()).expect("the crossing");
        // A floor the open crossing walks over, halfway, away from both ends: a landing the body gave up there.
        let mid = grid.position(grid.locate(open.point_at(open.length() * 0.5), 1.5).expect("its floor"));
        let landing = super::super::stuck::Shut::jump(mid);
        assert!(mid.distance_xz(WEST) > 3.0 && mid.distance_xz(EAST) > 3.0 && over(&open, &landing), "the open crossing walks over it");
        let shut = RouteFilter::shutting_landings(vec![landing]);
        let mid_node = grid.locate(mid, 0.5).expect("the landing's floor");
        assert!(!shut.hard_open(grid, mid_node));
        let around = cross(&shut).expect("a crossing round the landing");
        assert!(!over(&around, &landing), "the crossing keeps off the landing it gave up");
    }

    /// A goal on a zone's floor (a battery lying in a zone on all match) from the dry floor by the zone, both in one 8 m
    /// block of the regions (x 32-40): the regions' walk with the zones shut reached the goal's region next door, so no
    /// crossing's search was asked and the plain search refused the goal's floor ("no way"); now the crossing's search is
    /// asked and finds the way in. Too hurt to bear the zone's floor: no search, as before. Chemical Plant's battery 0
    /// (match 1f52a49c): every take of the team ended "no way to its goal" from the dry edge 5 m off.
    #[test]
    fn a_goal_on_a_zone_floor_asks_the_crossings_search_from_the_dry_floor_by_it() {
        let weak = tactics(0.04, 0.0);
        let grid = &weak.world.grid;
        let (edge, goal) = (Vec3::new(36.25, 0.0, 32.5), Vec3::new(38.75, 0.0, 32.5));
        let (from, to) = (grid.locate(edge, 1.5).unwrap(), grid.locate(goal, 1.5).unwrap());
        assert!(weak.hazards.only_fixed_at(to) && !weak.hazards.fixed_at(from), "a dry edge, the goal on the zone's floor");
        let plain = weak.route_nodes(from, to, 0, Some(0), false, &RouteFilter::open());
        assert!(plain.is_none(), "the plain search refuses the goal's floor");
        assert!(wanted(&weak, None, from, to, Some(0), false, &fixture(1.0)));
        let mut iters = usize::MAX;
        let Ok(crossed) = start(&weak, from, to, 0, Some(0), false, &fixture(1.0), &RouteFilter::open(), &mut iters) else {
            panic!("an unbounded search ends");
        };
        let crossed = crossed.expect("the crossing's search finds the way in");
        assert!(crossed.end().distance_xz(goal) < 1.0, "{:?}", crossed.end());
        // A body that may not walk the goal's floor (`crossable`): no search, as before.
        assert!(!wanted(&weak, None, from, to, Some(0), false, &fixture(0.2)));
    }

    /// The gate reads the client's rate, the interval included: a continuous zone of 0.8 a second raw whose interval is 500 ms
    /// takes 1.6 a second (Vector Laboratory's `death_damage_zone`), more than the walk across its thinnest bears; the
    /// same hit every 1000 ms is borne.
    #[test]
    fn the_gate_reads_a_continuous_zones_rate_over_its_interval() {
        let gate = |interval_ms: u32| {
            let world = field_with(|map| {
                let mut gap = zone("gap", 0.8, (40.0, 32.5), (2.0, 7.5));
                gap.damage.as_mut().unwrap().interval_ms = interval_ms;
                map.zones.push(gap);
            });
            let tactics = Tactics::new(world, 1.0);
            let mid = tactics.world.grid.locate(Vec3::new(40.0, 0.0, 32.5), 1.5).unwrap();
            crossable(&tactics, mid, &fixture(1.0))
        };
        assert!(gate(1000), "0.8 a second leaves 0.36 after the thinnest walk");
        assert!(!gate(500), "1.6 a second does not");
    }

    /// A crossing hurt on the way is stopped once the rest of it would leave
    /// the bot under its give-up; past the zone it is borne.
    #[test]
    fn a_crossing_is_stopped_once_its_rest_would_leave_too_little_health() {
        let weak = tactics(0.04, 0.0);
        let route = plan(&weak, WEST, EAST, 1.0).0.expect("a crossing");
        let cost = hurt(&weak, &route, 0.0, route.length(), None).body;
        assert!(still_borne(&weak, &route, 0.0, &fixture(1.0)));
        let low = fixture(1.0).give_up_left + cost / 2.0;
        assert!(!still_borne(&weak, &route, 0.0, &fixture(low)));
        assert!(still_borne(&weak, &route, route.length(), &fixture(low)));
    }

    /// [no-way crossing] A plain search that found no way while the body holds shut landings asks the crossing's search though
    /// the regions may see a way (Mamayev Kurgan's pit: its gap jumps the body gave up); not with no shut held (`wanted`'s call
    /// alone), not past a plain way found, not on a map with no zone on all match.
    #[test]
    fn a_no_way_with_shut_landings_held_asks_the_crossings_search() {
        let weak = tactics(0.04, 0.0);
        let grid = &weak.world.grid;
        let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
        // A landing shut far off (a jump it gave up elsewhere): held, but the body is not ringed.
        let far = RouteFilter::shutting_landings(vec![super::super::stuck::Shut::jump(Vec3::new(60.0, 0.0, 5.0))]);
        assert!(!wanted_past_shuts(&weak, None, a, b, 0, Some(0), false, &far, false), "not ringed: no search");
        // In the patch the weak zone rings, holding a landing it gave up (anywhere): asked.
        let ringed = tactics(0.0, 0.04);
        let rg = &ringed.world.grid;
        let inside = rg.locate(Vec3::new(20.0, 0.0, 10.0), 1.5).unwrap();
        let goal = rg.locate(EAST, 1.5).unwrap();
        let open = RouteFilter::open();
        assert!(ringed.ringed_for(inside, 0, Some(0), false, ring_floors(), |n| open.hard_open(rg, n)), "the patch is ringed");
        let held = RouteFilter::shutting_landings(vec![super::super::stuck::Shut::jump(Vec3::new(60.0, 0.0, 5.0))]);
        assert!(wanted_past_shuts(&ringed, None, inside, goal, 0, Some(0), false, &held, false));
        assert!(!wanted_past_shuts(&ringed, None, inside, goal, 0, Some(0), false, &open, false), "no shut held");
        assert!(!wanted_past_shuts(&ringed, None, inside, goal, 0, Some(0), false, &held, true), "held off");
        let plain = tactics(0.0, 0.0);
        let pg = &plain.world.grid;
        let (pa, pb) = (pg.locate(WEST, 1.5).unwrap(), pg.locate(EAST, 1.5).unwrap());
        let route = plain.route_nodes(pa, pb, 0, Some(0), false, &RouteFilter::open());
        assert!(route.is_some());
        assert!(!wanted_past_shuts(&ringed, route.as_ref(), inside, goal, 0, Some(0), false, &held, false), "a plain way is kept");
        assert!(!wanted_past_shuts(&plain, None, pa, pb, 0, Some(0), false, &held, false), "no zone on all match");
        // An ask that took nothing holds the next ones off for LONG_RETRY_MS.
        let mut state = BotState::default();
        assert!(!past_shuts_held_off(&state, 1_000));
        past_shuts_took_nothing(&mut state, 1_000);
        assert!(past_shuts_held_off(&state, 1_000 + LONG_RETRY_MS - 1));
        assert!(!past_shuts_held_off(&state, 1_000 + LONG_RETRY_MS));
    }

    /// [no-way crossing] A crossing past shut landings is kept while the bot's route heads to its goal, and logged with the
    /// health at its start and at its end, once.
    #[test]
    fn a_crossing_past_shut_landings_is_kept_until_its_route_ends() {
        let plain = tactics(0.0, 0.0);
        let grid = &plain.world.grid;
        let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
        let route = plain.route_nodes(a, b, 0, Some(0), false, &RouteFilter::open()).expect("a route");
        let mut state = BotState::default();
        let line = past_shuts_taken(&mut state, &route, EAST, 0.9, WEST, 2, 1_000);
        assert!(line.contains("2 shut landings held") && line.contains("health 0.900 at its start"), "{line}");
        assert_eq!(past_shuts_ended(&mut state, Some(EAST), 0.8, WEST, 2_000), None, "still heading there");
        let end = past_shuts_ended(&mut state, None, 0.75, EAST, 5_000).expect("ended");
        assert!(end.contains("after 4000 ms") && end.contains("health 0.900 at its start, 0.750 now"), "{end}");
        assert!(state.past_shuts.is_none());
        assert_eq!(past_shuts_ended(&mut state, None, 0.7, EAST, 6_000), None, "told once");
        // Another route's goal ends it too.
        past_shuts_taken(&mut state, &route, EAST, 0.9, WEST, 1, 7_000);
        assert!(past_shuts_ended(&mut state, Some(WEST), 0.9, WEST, 8_000).is_some());
    }

    /// With no zone, the plain route stands and no second search is made.
    #[test]
    fn a_plain_route_is_kept_and_no_crossing_is_searched_where_no_zone_is_on_all_match() {
        let plain = tactics(0.0, 0.0);
        let grid = &plain.world.grid;
        let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
        let route = plain.route_nodes(a, b, 0, Some(0), false, &RouteFilter::open());
        assert!(route.is_some());
        assert!(!wanted(&plain, route.as_ref(), a, b, Some(0), false, &fixture(1.0)));
    }

    /// A bot in a patch ringed by a weak zone on all match (fallen in): out
    /// by its crossing to the goal when it bears it; else, too hurt for that,
    /// only to the first floor past the ring toward the goal, when that walk
    /// leaves it its give-up; from there it plans as ever.
    #[test]
    fn a_bot_ringed_by_a_weak_zone_on_all_match_walks_out_toward_its_goal() {
        let ringed = tactics(0.0, 0.04);
        let inside = Vec3::new(20.0, 0.0, 10.0);
        let grid = &ringed.world.grid;
        let from = grid.locate(inside, 1.5).unwrap();
        assert!(ringed.ringed(from, 0, Some(0), false, ring_floors()));
        let (route, crossing) = plan(&ringed, inside, EAST, 1.0);
        assert!(crossing);
        let route = route.expect("a crossing");
        assert!(route.end().distance_xz(EAST) < 1.0, "{:?}", route.end());
        // Too hurt to bear the whole walk: out of the ring only, east.
        let (route, crossing) = plan(&ringed, inside, EAST, 0.41);
        assert!(crossing);
        let out = route.expect("a way out of the ring").end();
        assert!(out.x > 25.0 && out.x < 28.0, "{out:?}");
        let out = grid.locate(out, 0.6).unwrap();
        assert!(ringed.allowed(out, 0, Some(0), false));
        // Too hurt even for that: it stays, as before.
        assert!(plan(&ringed, inside, EAST, 0.26).0.is_none());
        // Off the patch the field is no ring.
        let west = grid.locate(WEST, 1.5).unwrap();
        assert!(!ringed.ringed(west, 0, Some(0), false, ring_floors()));
    }

    /// [no-way crossing] A patch the weak zone rings on three sides, its fourth (north) a strip of landings the body gave up:
    /// no ring by the grid (`ringed`), a ring for the body (`ringed_for`). Too hurt for the whole crossing, it walks out of
    /// the ring only, keeping off those landings, and the walk is told as one its shut landings make; with none shut, no walk
    /// (the patch opens north), as before.
    #[test]
    fn a_weak_body_walks_out_of_a_ring_its_shut_landings_close() {
        let world = field_with(|map| {
            map.zones.push(zone("west", 0.04, (16.0, 10.0), (1.0, 5.0)));
            map.zones.push(zone("east", 0.04, (24.0, 10.0), (1.0, 5.0)));
            map.zones.push(zone("south", 0.04, (20.0, 6.0), (5.0, 1.0)));
        });
        let three = Tactics::new(world, 1.0);
        let grid = &three.world.grid;
        let inside = Vec3::new(20.0, 0.0, 10.0);
        let from = grid.locate(inside, 1.5).unwrap();
        assert!(!three.ringed(from, 0, Some(0), false, ring_floors()), "open north");
        let mut strip = Vec::new();
        for i in 0..=48 {
            for z in [13.5, 13.75, 14.0] {
                strip.push(super::super::stuck::Shut::jump(Vec3::new(14.0 + i as f32 * 0.25, 0.0, z)));
            }
        }
        let hard = RouteFilter::shutting_landings(strip);
        assert!(three.ringed_for(from, 0, Some(0), false, ring_floors(), |n| hard.hard_open(grid, n)), "ringed for the body");
        let goal = grid.locate(EAST, 1.5).unwrap();
        let weak = fixture(0.41);
        let mut iters = usize::MAX;
        let crossed = start(&three, from, goal, 0, Some(0), false, &fixture(1.0), &hard, &mut iters)
            .ok()
            .flatten()
            .expect("the crossing over the ring");
        let before = past_shuts::counts()[past_shuts::RING_WALK];
        let (route, crossing, _, line) = choose(&three, from, None, Some(crossed.clone()), &weak, 0, Some(0), false, &hard);
        let out = route.expect("a walk out of the ring");
        assert!(crossing);
        assert!(line.is_some_and(|l| l.contains("a ring its shut landings close")));
        assert_eq!(past_shuts::counts()[past_shuts::RING_WALK], before + 1);
        let shut = hard.landings();
        assert!(
            out.points().iter().all(|w| !shut.iter().any(|s| s.covers(w.at))),
            "the walk keeps off the landings it gave up"
        );
        // No landing shut: the grid's ring alone, which the open north is not: no walk, as before.
        let (route, _, _, _) = choose(&three, from, None, Some(crossed), &weak, 0, Some(0), false, &RouteFilter::open());
        assert!(route.is_none());
    }

    #[test]
    fn escape_borne_skips_duplicate_escape_when_landings_unchanged() {
        let world = field_with(|map| {
            map.zones.push(zone("harsh", 0.50, (30.0, 20.0), (12.0, 12.0)));
        });
        let tactics = Tactics::new(world, 1.0);
        let from = tactics.world.grid.locate(Vec3::new(30.0, 0.0, 20.0), 1.5).unwrap();
        // Low-health body where the kept escape does not leave give_up_left, triggering the fallback path.
        let low = fixture(0.30);
        let before = path::searches().searches;
        let (route_open, line_open) = escape_borne(&tactics, from, None, 0, Some(0), false, &RouteFilter::open(), &low, &[]);
        let searches_open = path::searches().searches - before;
        assert!(route_open.is_some());
        assert!(line_open.is_none());
        assert_eq!(searches_open, 1, "open filter must not re-run identical escape_way: {searches_open}");

        // Filter whose only shut landing is Refused (unchanged by landings_opened) also runs once.
        let refused = RouteFilter::shutting_landings(vec![super::super::stuck::Shut {
            kind: super::super::stuck::ShutKind::Refused,
            landing: Vec3::new(5.0, 0.0, 5.0),
            lasts: super::super::stuck::Lasts::Until(u32::MAX),
        }]);
        let before = path::searches().searches;
        let (route_refused, _) = escape_borne(&tactics, from, None, 0, Some(0), false, &refused, &low, &[]);
        let searches_refused = path::searches().searches - before;
        assert!(route_refused.is_some());
        assert_eq!(searches_refused, 1, "unchanged Refused-only filter must not re-run escape_way");
    }

    /// Fix 4: `crossing::choose` enforces `START_HEALTH` when entering from a dry floor, but
    /// skips `START_HEALTH` when `from` is already inside a fixed zone (still enforcing `body.bears`).
    #[test]
    fn choose_skips_start_health_when_already_inside_fixed_zone() {
        let weak = tactics(0.04, 0.0);
        let grid = &weak.world.grid;
        let dry_from = grid.locate(Vec3::new(36.25, 0.0, 32.5), 1.5).unwrap();
        let in_zone_from = grid.locate(Vec3::new(38.0, 0.0, 32.5), 1.5).unwrap();
        let goal = grid.locate(Vec3::new(39.5, 0.0, 32.5), 1.5).unwrap();
        assert!(!weak.hazards.only_fixed_at(dry_from));
        assert!(weak.hazards.only_fixed_at(in_zone_from));

        let below_start = fixture(START_HEALTH - 0.05);
        let mut iters = usize::MAX;
        let dry_route = start(&weak, dry_from, goal, 0, Some(0), false, &fixture(1.0), &RouteFilter::open(), &mut iters)
            .ok()
            .flatten()
            .expect("route from dry edge");
        let (dry_chosen, _, _, _) = choose(&weak, dry_from, None, Some(dry_route), &below_start, 0, Some(0), false, &RouteFilter::open());
        assert!(dry_chosen.is_none(), "dry-floor entry under START_HEALTH must still be refused");

        let mut iters = usize::MAX;
        let in_zone_route = start(&weak, in_zone_from, goal, 0, Some(0), false, &fixture(1.0), &RouteFilter::open(), &mut iters)
            .ok()
            .flatten()
            .expect("short route inside zone");
        let (in_chosen, in_crossed, _, _) =
            choose(&weak, in_zone_from, None, Some(in_zone_route.clone()), &below_start, 0, Some(0), false, &RouteFilter::open());
        assert!(in_chosen.is_some() && in_crossed, "in-zone borne finish must not be blocked by START_HEALTH");

        // Still refuses when `body.bears(cost)` fails (e.g. health below `left = 0.40`).
        let too_low = fixture(0.35);
        let (low_chosen, _, _, _) = choose(&weak, in_zone_from, None, Some(in_zone_route), &too_low, 0, Some(0), false, &RouteFilter::open());
        assert!(low_chosen.is_none(), "in-zone crossing must still respect body.bears");
    }

    /// Fix 7: `Collect` battery crossings (`CrossBody::battery_hurt = Some(...)`) route around an
    /// intense core via the low-intensity fringe and price using intensity-weighted `hurt_for`,
    /// while general non-battery crossings (`battery_hurt = None`) keep exact unweighted search
    /// and `|_| 1.0` `crossing::hurt`.
    #[test]
    fn battery_crossing_uses_intensity_weighted_route_and_cost_while_general_keeps_raw_hurt() {
        let world = field_with(|map| {
            // Radial linear-falloff radiation cylinder centered at (40, 32) with radius 10 m.
            // Core hits 0.36/s (`intensity = 1.0`), outer fringe at r=8.5 m hits ~0.054/s (`intensity = 0.15`).
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "rad_falloff".into(),
                team: -1,
                position: Vec3::new(40.0, 0.0, 32.0),
                protection: None,
                damage_type: "fire".into(),
                damage: Some(mapdata::Damage {
                    max_hit: 0.18,
                    parts: 2,
                    continuous: true,
                    hit_curve: vec![(0.0, 1.0), (1.0, 0.0)],
                    ..mapdata::Damage::default()
                }),
                shapes: vec![Shape {
                    kind: ShapeKind::Cylinder,
                    center: Vec3::new(40.0, 1.0, 32.0),
                    rotation: Rotation::IDENTITY,
                    half: Vec3::new(10.0, 2.0, 10.0),
                }],
            });
        });
        let tactics = Tactics::new(world, 1.0);
        let grid = &tactics.world.grid;
        // Dry entry on the west fringe to a goal on the east fringe; straight line cuts through the core.
        let from = grid.locate(Vec3::new(28.0, 0.0, 32.0), 1.5).unwrap();
        let to = grid.locate(Vec3::new(48.5, 0.0, 32.0), 1.5).unwrap();
        let rule = super::super::hazards::HurtTest {
            floors: super::super::hazards::HurtFloors::Margin,
            by_intensity: true,
        };
        let general_body = fixture(1.0);
        let battery_body = fixture(1.0).with_battery_hurt(rule);

        // General crossing (`battery_hurt = None`): unweighted search through the core, priced at `|_| 1.0`.
        let mut iters = usize::MAX;
        let gen_route = start(&tactics, from, to, 0, Some(0), false, &general_body, &RouteFilter::open(), &mut iters)
            .ok()
            .flatten()
            .expect("general route");
        let raw_cost = hurt(&tactics, &gen_route, 0.0, gen_route.length(), None);
        assert_eq!(
            hurt_for(&tactics, &gen_route, 0.0, gen_route.length(), &general_body),
            raw_cost,
            "non-battery hurt_for must stay bit-for-bit identical to crossing::hurt"
        );
        let (gen_chosen, _, _, _) = choose(&tactics, from, None, Some(gen_route.clone()), &general_body, 0, Some(0), false, &RouteFilter::open());
        assert!(gen_chosen.is_none(), "general raw-priced route through core ({raw_cost:?}) must be refused");

        // Battery crossing (`battery_hurt = Some(rule)`): dose-weighted search arcs along the cheap fringe
        // and intensity-weighted `hurt_for` admits it.
        let mut iters = usize::MAX;
        let bat_route = start(&tactics, from, to, 0, Some(0), false, &battery_body, &RouteFilter::open(), &mut iters)
            .ok()
            .flatten()
            .expect("battery fringe route");
        let bat_cost = hurt_for(&tactics, &bat_route, 0.0, bat_route.length(), &battery_body);
        assert!(
            bat_cost.body < raw_cost.body * 0.5,
            "battery fringe cost ({:.3}) must be much lower than raw core cost ({:.3})",
            bat_cost.body,
            raw_cost.body
        );
        assert!(
            bat_route.length() > gen_route.length(),
            "battery fringe route ({:.1} m) should arc around the core vs direct ({:.1} m)",
            bat_route.length(),
            gen_route.length()
        );
        let (bat_chosen, bat_crossed, _, _) =
            choose(&tactics, from, None, Some(bat_route.clone()), &battery_body, 0, Some(0), false, &RouteFilter::open());
        assert!(bat_chosen.is_some() && bat_crossed, "battery crossing must be borne ({bat_cost:?})");
        assert!(still_borne(&tactics, &bat_route, 0.0, &battery_body));
    }

    /// [commander cost] `Tactics::only_across_fixed` with its walk with the zones on all match shut kept
    /// (`Tactics::dry_reach`) answers as it did with both walks made each time (`walked`, its code before): for pairs of
    /// regions all over the field, each side and objective, a body that crosses and one that does not; and again after a
    /// zone's control changed (a switching zone no longer shuts its floors all match: the kept sets are made again).
    #[test]
    fn only_across_fixed_with_its_dry_walk_kept_answers_as_both_walks_made() {
        // `Tactics::only_across_fixed` before its first walk was kept: both walks over the regions made each time.
        fn walked(tactics: &Tactics, from: NodeId, to: NodeId, side: Option<i32>, objective: bool, open: impl Fn(NodeId) -> bool) -> bool {
            let regions = tactics.regions();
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
                        if !seen[b as usize] && (b == goal || (tactics.spawn_ok(middle, side, objective) && pass(middle))) {
                            seen[b as usize] = true;
                            queue.push(b);
                        }
                    }
                }
                false
            };
            let opened = |middle: NodeId| !tactics.hazards.fixed_at(middle) || open(middle);
            if tactics.hazards.fixed_at(to) {
                return open(to) && reach(&opened);
            }
            !reach(&|middle| !tactics.hazards.fixed_at(middle)) && reach(&opened)
        }
        fn check(tactics: &Tactics) -> [usize; 2] {
            let regions = tactics.regions();
            let n = regions.len() as u32;
            let step = (n / 60).max(1) as usize;
            let mut answers = [0; 2];
            for health in [1.0, 0.42] {
                let body = fixture(health);
                let open = |middle| crossable(tactics, middle, &body);
                for side in [None, Some(0), Some(1)] {
                    for objective in [false, true] {
                        for a in (0..n).step_by(step) {
                            for b in (0..n).step_by(step) {
                                let (from, to) = (regions.middle(a), regions.middle(b));
                                let kept = tactics.only_across_fixed(from, to, side, objective, open);
                                let made = walked(tactics, from, to, side, objective, open);
                                assert_eq!(kept, made, "regions {a} -> {b}, side {side:?}, objective {objective}, health {health}");
                                answers[usize::from(kept)] += 1;
                            }
                        }
                    }
                }
            }
            answers
        }
        for (gap, ring) in [(0.04, 0.0), (0.0, 0.04), (0.04, 0.04), (0.5, 0.04)] {
            let mut tactics = tactics(gap, ring);
            let [no, yes] = check(&tactics);
            assert!(no > 0 && yes > 0, "gap {gap} ring {ring}: both answers asked ({no} no, {yes} yes)");
            for zone in &mut tactics.hazards.zones {
                zone.control = crate::v026g::bots::anomalies::Control::Timer;
            }
            check(&tactics);
        }
    }
}

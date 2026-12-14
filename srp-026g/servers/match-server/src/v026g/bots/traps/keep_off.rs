//! The floors a bot keeps off for its team's traps: the fields, the searches' filters, the check of the route ahead ([`keep_off`]),
//! and the narrow fallback's field.

use std::sync::Arc;

use mapdata::{NodeId, Vec3, WalkGrid};

use super::super::{Bot, TeamState};
use super::super::route_end::RouteEnd;
use super::super::route_filter::RouteFilter;
use super::super::think::Due;
use super::super::trap_clear::{OWN_TRAP_CONTACT_M, off_route_m};
use super::super::trap_know::TrapField;
use super::super::tuning::TrapTuning;
use super::BotState;
use super::guard::PROMISE_MARGIN_M;
use super::own_route::{own_trap_note, route_keeps_clear, route_points};

/// How far from a trap's centre a foot point catches it, metres: 565 of 566
/// catches in the recordings had the foot within 0.6 m (PROVEN; the sensor
/// is 0.25 m and a foot reaches the rest).
pub const TRIGGER_M: f32 = 0.6;

/// The metres round a standing own trap the team's bots keep off: the
/// trigger reach and 0.15 m of the route's tolerance. Less than [`AVOID_M`]
/// (which the placer keeps from its own steps): a field of 0.9 m and half a
/// cell shut a floor 1.025 m off, which closed every corridor under 2 m.
pub const FIELD_M: f32 = TRIGGER_M + 0.15;

impl TeamState {
    /// The team's field again if its list changed; whether it did.
    /// [keep_off] With `keep_off` the field shuts its floors within `hard_m` ([`OWN_TRAP_CLEAR_M`]), else within [`FIELD_M`].
    /// [#2081] No narrower fallback field: a search's route is checked by the same clearance ([`own_trap_route`]).
    pub(in crate::v026g::bots) fn refresh_traps(&mut self, grid: &WalkGrid, ring_m: f32, keep_off: Option<super::super::tuning::KeepOff>) -> bool {
        let version = self.knowledge.trapping.traps.version();
        if version == self.features.traps.field_version {
            return false;
        }
        self.features.traps.field = field_of(&self.knowledge.trapping.traps, grid, ring_m, keep_off);
        self.features.traps.field_version = version;
        true
    }
}

/// The field of the standing traps of `list` ([`TeamState::refresh_traps`]).
pub(super) fn field_of(list: &super::super::trap_know::TrapList, grid: &WalkGrid, ring_m: f32, keep_off: Option<super::super::tuning::KeepOff>) -> Arc<TrapField> {
    match keep_off {
        Some(k) => {
            let mut field = TrapField::of_ringed_within(list, grid, ring_m, k.hard_m);
            field.shut_promised_within(list, grid, k.hard_m + PROMISE_MARGIN_M);
            Arc::new(field)
        }
        None => Arc::new(TrapField::of_ringed(list, grid, ring_m)),
    }
}

/// [G61] The fields of a bot's team's traps with the ones only it knows ([`BotState::mine`]), and the versions of the two lists
/// (the team's, its own) they were built for.
pub struct MineFields {
    versions: (u64, u64),
    field: Arc<TrapField>,
}

/// [G61] The trap fields `bot` keeps off: its team's ([`TeamState::refresh_traps`]), and with them the traps only it knows
/// ([`BotState::mine`]) while one of those stands, built once for each version of the two lists.
pub(in crate::v026g::bots) fn take_fields(bot: &mut Bot, state: &TeamState, grid: &WalkGrid, ring_m: f32, keep_off: Option<super::super::tuning::KeepOff>) {
    let traps = &mut bot.features.traps;
    if traps.mine.standing_count() == 0 {
        traps.mine_fields = None;
        traps.field = state.features.traps.field.clone();
        return;
    }
    let versions = (state.knowledge.trapping.traps.version(), traps.mine.version());
    if traps.mine_fields.as_ref().is_none_or(|built| built.versions != versions) {
        let field = field_of(&state.knowledge.trapping.traps.with(&traps.mine), grid, ring_m, keep_off);
        traps.mine_fields = Some(MineFields { versions, field });
    }
    if let Some(built) = &traps.mine_fields {
        traps.field = built.field.clone();
    }
}

/// How far ahead a route is kept off the traps' discs, metres.
const KEEP_OFF_M: f32 = 15.0;

/// A route that runs over a trap's disc within [`KEEP_OFF_M`] is dropped, to
/// be searched again round it (the searches shut the floors of the discs,
/// [`filter`]).
pub(super) fn keep_off(bot: &mut Bot, due: &Due) {
    if bot.features.traps.field.is_empty() {
        return;
    }
    let field = bot.features.traps.field.clone();
    // [#2081] A fallback route is held to the reach it was searched with ([`FALLBACK_REACH_M`]): keep_off never drops the way
    // the fallback found (the search / keep_off loop of the original catches).
    let fallback = on_fallback(bot);
    let reach = if fallback { FALLBACK_REACH_M } else { field.reach().max(FIELD_M) };
    if route_hits_within(bot, &field, due.me.feet, reach) {
        bot.end_route(RouteEnd::TrapAhead, due.now);
        own_trap_note(bot, due.now, format!("the route ahead dropped: it passes an own trap nearer than {reach:.2} m"));
        return;
    }
    if fallback {
        return;
    }
    // The ring: a route planned before the trap, or before this change of the traps, that runs within it is
    // searched again once (the search keeps the ring out as a preference, `soften`); not again for the same
    // change, so a corridor with no way round is not searched for ever.
    if field.has_ring() && bot.features.traps.ringed != field.stamp() && near_a_disc(&field, due.me.feet) {
        bot.features.traps.ringed = field.stamp();
        if route_within(bot, &field, due.me.feet, field.ring_m() - 0.05) {
            bot.end_route(RouteEnd::TrapAhead, due.now);
        }
    }
}

/// Whether a disc of `field` is within [`KEEP_OFF_M`] of `feet`.
fn near_a_disc(field: &TrapField, feet: Vec3) -> bool {
    field.discs().iter().any(|disc| disc.distance_xz(feet) < KEEP_OFF_M)
}

/// Whether the route of the bot, within [`KEEP_OFF_M`] ahead of `feet`, breaks the clearance from a disc of `field`
/// ([`keeps_clear`], the rule its search's route was checked by).
pub(in crate::v026g::bots) fn route_hits(bot: &Bot, field: &TrapField, feet: Vec3) -> bool {
    route_hits_within(bot, field, feet, field.reach().max(FIELD_M))
}

/// [`route_hits`] at `reach`.
fn route_hits_within(bot: &Bot, field: &TrapField, feet: Vec3, reach: f32) -> bool {
    if !near_a_disc(field, feet) {
        return false;
    }
    let Some((route, _)) = bot.routing.route.as_ref() else {
        return false;
    };
    !route_keeps_clear(&route_points(route, feet, KEEP_OFF_M), field.discs(), feet, Some(route.end()), reach)
}

/// [#2081] The reach of the fallback search's own-trap discs, metres: the guard's contact with its largest reckoning margin,
/// [`OWN_TRAP_CONTACT_M`] + the drift lab's 1,000 ms P90 0.230 m ([`reckon_margin_m`]). A search with no way at the clearance
/// searches once more with the team's own traps shut only this far (the bench's batt s4: a battery carrier 2.24 m from its own
/// trap, the only way out of where it stood within 1.47 m of it, stood 140 s); the motor's guard keeps the body off the trap.
pub const FALLBACK_REACH_M: f32 = OWN_TRAP_CONTACT_M + 0.230;

/// [#2081] The route the fallback search gave, marked by its end and length: the route check and keep_off hold it to
/// [`FALLBACK_REACH_M`]; any other route the bot takes is judged at the clearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallbackRoute {
    pub end: Vec3,
    pub length: f32,
}

/// [#2081] Whether the bot walks the route the fallback search gave.
pub(in crate::v026g::bots) fn on_fallback(bot: &Bot) -> bool {
    match (bot.features.traps.fallback, bot.routing.route.as_ref()) {
        (Some(m), Some((route, _))) => route.end().distance_xz(m.end) < 0.01 && (route.end().y - m.end.y).abs() < 0.01 && (route.length() - m.length).abs() < 0.01,
        _ => false,
    }
}

/// [#2081] The team's own traps' field at [`FALLBACK_REACH_M`] for the fallback search, built again only when the field changes.
pub(in crate::v026g::bots) fn fallback_field(bot: &mut Bot, grid: &WalkGrid) -> Arc<TrapField> {
    let field = bot.features.traps.field.clone();
    if let Some((of, narrow)) = &bot.features.traps.fallback_field
        && Arc::ptr_eq(of, &field)
    {
        return narrow.clone();
    }
    let narrow = Arc::new(TrapField::round_within(field.discs().to_vec(), grid, FALLBACK_REACH_M).shutting_links(grid));
    bot.features.traps.fallback_field = Some((field, narrow.clone()));
    narrow
}

/// [#2081] [`filter`] with `field`'s floors as the team's (the fallback search's narrow field).
pub(in crate::v026g::bots) fn filter_within(bot: &Bot, field: &Arc<TrapField>, landings: Vec<super::super::stuck::Shut>, start: Option<NodeId>) -> RouteFilter {
    filter_of(bot, field, landings, start)
}

/// [#2081] Marks the route the bot just took as the fallback search's, with a note: its length, the nearest own trap from its start
/// and its goal.
pub(in crate::v026g::bots) fn mark_fallback(bot: &mut Bot, now: u32) {
    let Some((route, goal)) = bot.routing.route.as_ref() else {
        bot.features.traps.fallback = None;
        return;
    };
    let (end, length, start, goal) = (route.end(), route.length(), route.point_at(0.0), *goal);
    bot.features.traps.fallback = Some(FallbackRoute { end, length });
    let nearest = |p: Vec3| bot.features.traps.field.discs().iter().map(|d| d.distance_xz(p)).fold(f32::INFINITY, f32::min);
    let (from_start, from_goal) = (nearest(start), nearest(goal));
    own_trap_note(
        bot,
        now,
        format!("a fallback route of {length:.1} m: no way at the clearance; the nearest own trap {from_start:.2} m from its start, {from_goal:.2} m from its goal"),
    );
}

/// Whether the route of the bot runs within `reach` metres of a disc of `field` within [`KEEP_OFF_M`] ahead of
/// `feet`.
fn route_within(bot: &Bot, field: &TrapField, feet: Vec3, reach: f32) -> bool {
    if !near_a_disc(field, feet) {
        return false;
    }
    let Some((route, _)) = bot.routing.route.as_ref() else {
        return false;
    };
    // A copy: the motor's own progress along the route is not touched.
    let mut route = route.clone();
    let (s, _) = route.progress(feet);
    let points: Vec<Vec3> = (0..=KEEP_OFF_M as usize)
        .map(|k| route.point_at((s + k as f32).min(route.length())))
        .collect();
    field.discs().iter().any(|disc| off_route_m(&points, *disc) < reach)
}

/// `filter` with the floors of the traps the bot noticed kept out as a
/// preference (soft): a way round them where that is not much longer, else
/// over them. Not the floor the body stands on (`start`).
pub(in crate::v026g::bots) fn soften(bot: &Bot, filter: RouteFilter, start: Option<NodeId>) -> RouteFilter {
    let noticed = bot.features.traps.react.field().clone();
    let team = bot.features.traps.field.clone();
    if noticed.is_empty() && !team.has_ring() {
        return filter;
    }
    filter.avoiding_floors(move |node| Some(node) == start || (noticed.open(node) && team.ring_open(node)))
}

/// The hard part of a search's filter: the landings it gave up shut, and the
/// floors of the team's traps shut, but for the floor the body stands on
/// (`start`: a trap let go of a metre off must not shut the way out).
pub(in crate::v026g::bots) fn filter(bot: &Bot, landings: Vec<super::super::stuck::Shut>, start: Option<NodeId>) -> RouteFilter {
    filter_state(&bot.features.traps, landings, start)
}

/// [`filter`] reading directly from [`BotState`] (for callers borrowing other disjoint `Bot` fields, such as `BlastAround`).
pub(in crate::v026g::bots) fn filter_state(state: &BotState, landings: Vec<super::super::stuck::Shut>, start: Option<NodeId>) -> RouteFilter {
    filter_state_of(state, &state.field, landings, start)
}

/// [`filter`] with the team's traps of `field`.
fn filter_of(bot: &Bot, field: &Arc<TrapField>, landings: Vec<super::super::stuck::Shut>, start: Option<NodeId>) -> RouteFilter {
    filter_state_of(&bot.features.traps, field, landings, start)
}

fn filter_state_of(state: &BotState, field: &Arc<TrapField>, landings: Vec<super::super::stuck::Shut>, start: Option<NodeId>) -> RouteFilter {
    // [shut links] The off-mesh links the field's discs shut, apart from the walk steps a caller shuts (`shutting_walks`); a disc
    // whose reach holds the body's floor keeps its links open (as one holding the goal's, `RouteFilter::with_trap_goal`).
    let filter = RouteFilter::shutting_landings(landings).shutting_trap_links(field.links());
    let fresh = state.fresh_shut.clone();
    // [#2081] The noticed traps whose way over the guard held at rest (`React::block`).
    let blocked = state.react.blocked_field().clone();
    if field.is_empty() && fresh.is_empty() && blocked.is_empty() {
        return filter;
    }
    let field = field.clone();
    let inside = state.keep_off_open.clone();
    filter.with_floors(move |node| {
        Some(node) == start
            || ((field.open(node) || inside.binary_search(&node).is_ok()) && fresh.binary_search(&node).is_err() && blocked.open(node))
    })
}

/// [keep_off] At a think, the floors of the wider field the bot may still take: for each trap within `hard_m` of its feet, the shut
/// floors farther from that trap than the feet (+0.1 m), so a placer by its own trap walks out of the disc and nobody inside it is cut
/// off; none without `keep_off`.
pub(super) fn keep_off_open(bot: &mut Bot, due: &Due, t: &TrapTuning) {
    let k = t.keep_off;
    let feet = due.me.feet;
    let grid = &due.tactics.world.grid;
    let mut open: Vec<NodeId> = Vec::new();
    // [#2081] As far as a promised trap's wider shut floors (`PROMISE_MARGIN_M`): a placer by its fresh trap is never shut in.
    let reach = k.hard_m + PROMISE_MARGIN_M;
    for at in bot.features.traps.field.discs().iter().filter(|d| d.distance_xz(feet) < reach) {
        let mine = feet.distance_xz(*at);
        let area = [at.x - reach, at.z - reach, at.x + reach, at.z + reach];
        open.extend(grid.floors_in(area).filter(|&node| {
            let p = grid.position(node);
            let d = p.distance_xz(*at);
            d <= reach && d >= FIELD_M && d > mine + 0.1 && (p.y - at.y).abs() < 1.0
        }));
    }
    open.sort_unstable();
    open.dedup();
    bot.features.traps.keep_off_open = Arc::new(open);
}

/// [A309] At a think, the floors the placer of a fresh trap may not take (`TrapTuning::fresh_ring`): within `ring_m` of the trap and
/// nearer it than its feet are now, so every way it takes leads away from the trap; none once the time is over.
pub(super) fn fresh_shut(bot: &mut Bot, due: &Due, ring_m: f32) {
    let Some((at, until)) = bot.features.traps.fresh else {
        return;
    };
    if due.now >= until {
        bot.features.traps.fresh = None;
        bot.features.traps.fresh_shut = Default::default();
        return;
    }
    let grid = &due.tactics.world.grid;
    let reach = ring_m.max(FIELD_M);
    let mine = due.me.feet.distance_xz(at);
    let area = [at.x - reach, at.z - reach, at.x + reach, at.z + reach];
    let mut shut: Vec<NodeId> = grid
        .floors_in(area)
        .filter(|&node| {
            let p = grid.position(node);
            let d = p.distance_xz(at);
            d <= reach && d < mine - 0.05 && (p.y - at.y).abs() < 1.0
        })
        .collect();
    shut.sort_unstable();
    bot.features.traps.fresh_shut = std::sync::Arc::new(shut);
}

/// [#2081] Whether a standing trap of the team is missing from `bot`'s field and the bot is its placer or sees its placer's body now
/// (`aimpoint::body_shows`, the sense's body parts from its eye).
pub(super) fn knows_a_new_trap(bot: &Bot, due: &Due, state: &TeamState) -> bool {
    let mine = bot.features.traps.field.discs();
    state.knowledge.trapping.traps.standing().filter(|k| !mine.iter().any(|d| d.distance_xz(k.at) < 0.05)).any(|k| {
        k.by == bot.place
            || due
                .view
                .place(k.by)
                .is_some_and(|p| p.alive && super::super::aimpoint::body_shows(&due.tactics.world.sight, due.me.eye(), p.feet, p.crouched()))
    })
}

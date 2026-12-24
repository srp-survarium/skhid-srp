//! Research (mode 5) only: capture a unit, neutralise an enemy's, or restore one of ours (the Research bots' design 5.2,
//! `docs/notes/research_mode.md`). The bots know what a player sees: the units' owners, rings, timers and the team's own
//! places inside (`MatchView::research`, the HUD), and where the units are; the stands and watch spots are the map's
//! (`unit_spots.rs`, made at the load).
//!
//! - **Who:** each unit has two slots. The first goes inside on a stand. The second covers it from a watch spot with a line
//!   to the station; it goes inside too on an enemy's unit with enemies known near it, where a second body shortens the
//!   capture and two hold the unit against one (design 5.2: one inside and one covering).
//! - **Which unit:** the team's plan over the units (`research_plan.rs`, design 5.1; the commander's, `TeamOrders::research`):
//!   each unit it plans gets the slots it plans (one inside; two: inside, or one inside and a cover; the cover alone of a
//!   human of ours inside, design 5.6), and ours below full with no enemy known near both (the restore). The plan is the
//!   bots': a human (the bench's stand-in) goes for any unit not ours. A bot already on a unit keeps it offered (the slot rule's inertia), so a
//!   plan's change does not pull it off half-way. Nor does another unit: a bot walking to its Capture's stand or watch
//!   spot is offered no other unit's Capture until it arrives, as a player committed to a unit walks on to it (the hops
//!   between units on the way were 155 a match a side).
//! - **Stands:** the map's, best first (`unit_spots.rs`: no zone, a band, then zones that switch; by cover, then away from
//!   the station); one under zones that switch only while `Hazards::stand_allowed` holds there (`Ground::stood_on`).
//! - **The zone errand** (design 5.2): with no such stand usable, a stand under zones on all match (`Ground::Priced`,
//!   level_03/day_5's C in toxic gas), the cheapest first, that the bot pays for: offered and taken only when its pools
//!   bear the crossing in and out and the capture's time on the stand at Research's spend (`ZoneErrand::Capture`, what
//!   humans spent there); walked in by the motor's crossing (`Intent::zone_ok`: the stand is the play's own choice), held
//!   while the way out would still leave the give-up (`ZoneSpend::give_up_left`), else it walks out.
//! - **On the stand:** crouched while our ring runs (humans crouch 39 % of their inside time), looking the way an enemy
//!   comes. A capturer inside with our ring running is held to its play by the slot rule (`Running::capturing`,
//!   `team::Commit::Finish`) and is busy for the team's jobs.
//! - **The cover** stands where it sees a way the enemy comes in by (`cover_spot.rs`), with none known on a watch spot of the map's
//!   that sees the station, and looks at the nearest enemy it knows, else that way in, else past the station away from its team.
//! - **The leash** (design 5.2, N5): a capturer's intent is leashed to its unit (`Intent::leash`): its reflex takes cover,
//!   re-peeks and steps out to throw only onto the unit's stands, pushes on no one and takes no range or side step
//!   (`reflex::Leashed`); with no stand in cover it fights from its own.
//! - **The way in** (`objective_way.rs`): the first slot's bot, on its way to a unit not ours that nobody is capturing and no
//!   enemy is known near, may come by a route humans took instead of the direct way. Not the second body (it goes in to help now),
//!   the cover or a restore.
//! - **Ends** when the unit is ours and full (a capture, or a restore of ours), or as the HUD shows it lost.

use mapdata::NodeId;

use super::collect::{Crossing, zone_spend_rows};
use super::cover_spot::{self, Post};
use super::memo::{Memo, RoutedRule};
use super::objective_way::{Via, objective_way};
use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Play, PlayKind, PlayTuning, Rank, Rng, SlotKey, Step, TargetRef, Vec3,
    considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::research_plan;
use crate::v026g::bots::side::Team;
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::tuning::{Tuning, ZoneErrand};
use crate::v026g::bots::unit_spots::{Ground, Stand, UnitSpot};
use crate::v026g::bots::zone_cost::{Budget, Cost, ZoneArmour};
use crate::v026g::bots::view::{MatchView, PlaceView, Shown, UnitShown, UnitsShown};

super::num::numbers! { Capture {
    /// Enemies known within this of a unit's station are near it, m: no restore then, and a second body goes inside an
    /// enemy's unit.
    ENEMY_NEAR_M = 25.0,
    /// The stands (and watch spots) looked at for a start, best first: of those usable now and reachable, the nearest.
    STANDS_LOOKED = 8.0,
    /// A cover with no mate of its inside the unit this long ends, seconds.
    COVER_ALONE_S = 10.0,
    /// A cover's spot by a way in (`cover_spot.rs`) lies this far at least off the unit's farthest stand, m: the watch spots' ...
    COVER_NEAR_M = 3.0,
    /// ... and at most this far: the good players' covers stand within it at their 80th percentile (median 11.4 m).
    COVER_FAR_M = 20.0,
    /// ... on the unit's storey or one this far over or under it, m.
    COVER_STOREY_M = 8.0,
    /// A bot going inside takes a stand at least this far across from each stand a mate holds or goes to in the unit, m (a
    /// body's width and more: one bot a stand).
    STAND_APART_M = 2.0,
    /// [the team's plan, `research_plan.rs`] The study's chance a capture succeeds (revision 37+): of a neutral unit with one
    /// inside at its start ...
    P_NEUTRAL_SOLO = 0.57,
    /// ... with two or more,
    P_NEUTRAL_PAIR = 0.80,
    /// ... of an enemy's unit with one,
    P_ENEMYS_SOLO = 0.27,
    /// ... with two or more,
    P_ENEMYS_PAIR = 0.45,
    /// ... and of an enemy's unit taken alone with an enemy known near it at its start.
    P_ENEMYS_GUARDED = 0.16,
    /// [the team's plan] How long humans keep a unit they took, s: the study's median for the unit nearest their spawn ...
    HOLD_NEAREST_S = 115.0,
    /// ... the middle one,
    HOLD_MIDDLE_S = 110.0,
    /// ... and the farthest.
    HOLD_FARTHEST_S = 70.0,
    /// [the team's plan, the team's answers] A bot's way to a unit: the straight distance at this pace, m/s (a run, less the
    /// way's bends).
    WAY_MPS = 4.0,
    GIVE_UP_S = 120.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(200.0),
            considerations::health_above(0.3),
            considerations::modifier(Input::ObjectiveUrgency, 0.6),
            Consideration::new(Input::FriendsNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Capture,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

/// A unit's slots: the first inside, the second covering (or inside).
const SLOTS: u32 = research_plan::SLOTS as u32;
/// On its stand: this near it, m. A stand may lie near the unit's edge (the far ones are best, `unit_spots`), so
/// half a metre short of it may be outside the unit.
pub(super) const ON_STAND_M: f32 = 0.25;
/// Pushed off its stand this far, it walks back onto it, m.
pub(super) const OFF_STAND_M: f32 = 0.4;
/// On its stand this long and not inside by its team's HUD, it gives the stand up, ms: two of the PvB server's world periods
/// at their longest (`v026g::DEFAULT_PVB_WORLD_MS`; `SRP_PVB_WORLD_MS` sets them at most that), so one world missed or late
/// is no failure. "Inside" comes with a trusted world (`motor/forecast.rs` holds its press for two periods so).
const NOT_INSIDE_MS: u32 = 2 * crate::v026g::DEFAULT_PVB_WORLD_MS;
/// A cover is at its watch spot within this, m.
const WATCH_M: f32 = 1.0;
/// [zone errand] A priced stand's stay is weighed this far ahead, s: a step of the play and more.
const STAY_CHECK_S: f32 = 1.0;

/// The unit a target names, as the HUD shows it, and its spots.
pub(super) fn unit<'a>(cx: &'a Ctx, target: TargetRef) -> Option<(usize, &'a UnitShown, &'a UnitSpot)> {
    let TargetRef::Unit(index) = target else {
        return None;
    };
    let index = usize::from(index);
    let shown = cx.view.research.as_ref()?.units.get(index)?;
    let spot = cx.memo.unit_spots()?.units().get(index)?;
    Some((index, shown, spot))
}

/// Whether `unit` is ours and below full: an enemy drained it, or a restore has not filled it yet (the HUD's ring of ours).
pub(super) fn ours_below_full(unit: &UnitShown, mine: Team) -> bool {
    unit.owner == Some(mine) && unit.ring.is_some_and(|ring| ring.team == mine && ring.permille < 1000)
}

/// Whether `unit` is ours and full: nothing left to do there.
fn ours_and_full(unit: &UnitShown, mine: Team) -> bool {
    unit.owner == Some(mine) && !ours_below_full(unit, mine)
}

/// Whether the team knows an enemy near `station` (its tracks).
pub(super) fn enemies_near(cx: &Ctx, station: Vec3) -> bool {
    let near = cx.num(n::ENEMY_NEAR_M);
    cx.threats().iter().any(|track| track.at.distance_xz(station) < near)
}

/// Whether a floor of `ground` may be stood on now at no price (a stand or a watch spot, `Ground::stood_on`).
pub(super) fn usable(cx: &Ctx, node: NodeId, ground: Ground) -> bool {
    ground.stood_on(cx.tactics, node, cx.now)
}

/// Whether the play stands on `floor` now: one of no price while it may be stood on ([`usable`]); a priced one, the zone
/// errand's, whatever the zones (its pools are watched instead, [`bears_staying`]).
fn holds_now(cx: &Ctx, floor: Floor) -> bool {
    floor.priced() || usable(cx, floor.node, floor.ground)
}

/// [zone errand] How long a capture of `unit` takes with one inside from what the HUD shows (`shown`), for `team`, s: what
/// is left of ours, or theirs to drain first and then all of ours (`UnitsShown::captures`).
fn stay_s(shown: &UnitsShown, unit: &UnitShown, team: Team) -> Option<f32> {
    let whole_s = shown.captures.with(1)? as f32 / 1000.0;
    let thousandths = match (unit.owner, unit.ring) {
        (Some(owner), ring) if owner != team => 1000 + ring.map_or(1000, |ring| u32::from(ring.permille)),
        (_, Some(ring)) if ring.team == team => 1000 - u32::from(ring.permille).min(1000),
        (_, Some(ring)) => 1000 + u32::from(ring.permille),
        (_, None) => 1000,
    };
    Some(whole_s * thousandths as f32 / 1000.0)
}

/// [zone errand] Who would pay for a priced stand: a bot's team and map side, its pools and what it wears against a zone.
pub(crate) struct Payer<'a> {
    pub(crate) team: Team,
    pub(crate) side: Option<i32>,
    pub(crate) budget: Budget,
    pub(crate) armour: &'a ZoneArmour,
}

/// What a zone errand reads of the match: the map, the memo's crossings and the team's tuning.
pub(crate) struct ErrandMap<'a> {
    pub(crate) tactics: &'a Tactics,
    pub(crate) memo: &'a Memo,
    pub(crate) tuning: &'a Tuning,
}

impl ErrandMap<'_> {
    /// The crossing to a priced stand at `at` for `payer` (straight, else routed over the zones' floors: the memo's ask,
    /// worked out once a match for each kit's armour); none while the routed one's search is under way.
    fn crossing(&self, at: Vec3, payer: &Payer) -> Option<Crossing> {
        let rules = RoutedRule::of(&self.tuning.hazard, self.tactics.world.grid.body().radius);
        self.memo.crossing_ask(self.tactics, at, payer.side, 0.0, Some(payer.armour), rules).answer()
    }
}

/// The unit's stands under zones on all match, the cheapest first (`unit_spots`' order).
pub(crate) fn priced_stands(spot: &UnitSpot) -> impl Iterator<Item = &Stand> {
    spot.stands.iter().filter(|stand| matches!(stand.ground, Ground::Priced { .. }))
}

/// [zone errand] How many of a unit's [`priced_stands`] a match under `tuning` asks a crossing to: [`priced_stand_of`]'s, the
/// second inside's one further. The map's load works these crossings out (`memo::MapLoad`).
pub(crate) fn priced_stands_asked(tuning: &Tuning) -> usize {
    tuning.number(n::STANDS_LOOKED) as usize + 1
}

/// [zone errand] The stand `payer` pays for on unit `index` (shown as `shown` has it, its spots `spot`) when no stand of
/// no price is usable: of its stands under zones on all match, the cheapest first (`unit_spots`' order), past `skip` of
/// them (the second inside takes another), the first of `stands_looked` whose crossing in and out and the capture's time
/// on it with one inside `payer` bears at Research's spend (`ZoneErrand::Capture`). Capture's choice, and the plan's test
/// of whether a team's bots may capture such a unit at all.
pub(crate) fn priced_stand_of(map: &ErrandMap, shown: &UnitsShown, index: usize, spot: &UnitSpot, payer: &Payer, skip: usize) -> Option<Floor> {
    let stay_s = stay_s(shown, shown.units.get(index)?, payer.team)?;
    let spend = zone_spend_rows(map.tuning).spend(ZoneErrand::Capture);
    priced_stands(spot)
        .skip(skip)
        .take(map.tuning.number(n::STANDS_LOOKED) as usize)
        .find(|stand| map.crossing(stand.at, payer).is_some_and(|crossing| crossing.bears_stay(&payer.budget, stay_s, spend)))
        .map(|stand| Floor { node: stand.node, at: stand.at, ground: stand.ground })
}

/// [`priced_stand_of`] for the bot of `cx`.
fn priced_stand(cx: &Ctx, index: usize, spot: &UnitSpot, skip: usize) -> Option<Floor> {
    let shown = cx.view.research.as_ref()?;
    let payer = Payer { team: cx.me.side.team()?, side: cx.bot.map_side, budget: cx.budget(), armour: cx.bot.zone_armour.as_ref() };
    priced_stand_of(&ErrandMap { tactics: cx.tactics, memo: cx.memo, tuning: cx.tuning }, shown, index, spot, &payer, skip)
}

/// [zone errand] Whether a bot on a priced stand stays: its way out (the stand's crossing's) and [`STAY_CHECK_S`] more on
/// the stand leave the give-up (`ZoneSpend::give_up_left`) of every pool they take from.
fn bears_staying(cx: &Ctx, stand: Floor) -> bool {
    let (armour, hurt) = (cx.zone_armour(), cx.rules().hurt);
    let per_s = cx.tactics.hazards.hurt_cost_per_s(&cx.tactics.world.grid, stand.node, armour, hurt);
    // Units are taken by teams: a lone side has no business on a stand.
    let Some(team) = cx.me.side.team() else {
        return false;
    };
    let payer = Payer { team, side: cx.bot.map_side, budget: cx.budget(), armour: cx.bot.zone_armour.as_ref() };
    // No crossing known: the stand's own price alone (the motor walks it out by its own rule).
    let out = ErrandMap { tactics: cx.tactics, memo: cx.memo, tuning: cx.tuning }
        .crossing(stand.at, &payer)
        .map_or(Cost::ZERO, |crossing| crossing.way_out());
    payer.budget.reserve.leaves(out + per_s * STAY_CHECK_S, cx.zone_give_up_left())
}

/// Of the first `stands_looked` spots (best first) usable now and reachable, the nearest by the way.
pub(super) fn nearest_usable(cx: &Ctx, spots: impl Iterator<Item = (NodeId, Vec3, Ground)>) -> Option<(NodeId, Vec3, Ground)> {
    let looked = cx.num(n::STANDS_LOOKED) as usize;
    spots
        .filter(|&(node, at, ground)| usable(cx, node, ground) && cx.reachable(at, true))
        .take(looked)
        .min_by(|a, b| cx.path_dist(a.1).total_cmp(&cx.path_dist(b.1)))
}

/// Whether a unit has a stand of no price to go for: its best usable one is reachable (the start picks among the first
/// few).
fn has_stand(cx: &Ctx, spot: &UnitSpot) -> bool {
    spot.stands.iter().find(|stand| usable(cx, stand.node, stand.ground)).is_some_and(|stand| cx.reachable(stand.at, true))
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let (Some(shown), Some(spots), Some(mine)) = (cx.view.research.as_ref(), cx.memo.unit_spots(), cx.me.side.team()) else {
        return;
    };
    // The plan is the bots': a human (the bench's stand-in) goes for a unit of his own choice.
    let planned = cx.me.bot;
    // The unit of the Capture the bot still walks to: it keeps it, no other unit's is offered until it arrives.
    let kept = cx.bot.capture_arriving;
    for (index, (unit, spot)) in shown.units.iter().zip(spots.units()).enumerate() {
        let target = TargetRef::Unit(index as u8);
        if kept.is_some_and(|kept| kept != target) {
            continue;
        }
        let offered = |slot: u32| match unit.owner {
            Some(owner) if owner == mine => ours_below_full(unit, mine) && !enemies_near(cx, spot.station),
            _ if planned => {
                let mine_now = matches!(cx.bot.current, Some((PlayKind::Capture, running, _)) if running == target);
                mine_now || cx.team.orders.research.offers(index, slot as usize)
            }
            _ => true,
        };
        let slots: Vec<u32> = (0..SLOTS).filter(|&slot| offered(slot)).collect();
        // A stand of no price, else the zone errand's ([`priced_stand`]).
        if slots.is_empty() || !(has_stand(cx, spot) || priced_stand(cx, index, spot, 0).is_some()) {
            continue;
        }
        for k in slots {
            out.extend(cx.candidate(PlayKind::Capture, target, Some(index as u32 * SLOTS + k)));
        }
    }
}

/// The team's plan's numbers (`research_plan.rs`), this play's.
pub(crate) fn plan_numbers(tuning: &crate::v026g::bots::tuning::Tuning) -> research_plan::PlanNumbers {
    research_plan::PlanNumbers {
        near_m: tuning.number(n::ENEMY_NEAR_M),
        p_neutral: [tuning.number(n::P_NEUTRAL_SOLO), tuning.number(n::P_NEUTRAL_PAIR)],
        p_enemys: [tuning.number(n::P_ENEMYS_SOLO), tuning.number(n::P_ENEMYS_PAIR)],
        p_enemys_guarded: tuning.number(n::P_ENEMYS_GUARDED),
        hold_s: [tuning.number(n::HOLD_NEAREST_S), tuning.number(n::HOLD_MIDDLE_S), tuning.number(n::HOLD_FARTHEST_S)],
        way_mps: tuning.number(n::WAY_MPS),
    }
}

/// A floor the play stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Floor {
    pub(super) node: NodeId,
    pub(super) at: Vec3,
    pub(super) ground: Ground,
}

impl Floor {
    /// Under zones on all match: the zone errand's.
    fn priced(self) -> bool {
        matches!(self.ground, Ground::Priced { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// On its way to a stand by a human route's waypoints (the first slot), [`State::Going`] after them.
    ByRoute { stand: Floor, via: Via },
    /// On its way to a stand.
    Going { stand: Floor },
    /// On its stand since `since` (match ms).
    Holding { stand: Floor, since: u32 },
    /// Covering from a watch spot (the second slot), since `since` when a mate of its was last inside; `way_in` the way the enemy
    /// comes in by that it sees from there (`cover_spot.rs`), none on a watch spot of the map's.
    Covering { watch: Floor, way_in: Option<Vec3>, since: u32 },
    /// No stand or watch spot it may use reaches it: the first step gives up.
    Unplaced,
}

pub(super) fn start(target: TargetRef, slot: Option<SlotKey>, cx: &Ctx, rng: &mut Rng) -> State {
    let (Some((index, unit, spot)), Some(mine)) = (unit(cx, target), cx.me.side.team()) else {
        return State::Unplaced;
    };
    let second = slot.is_some_and(|slot| slot.key % SLOTS == 1);
    let enemys = unit.owner.is_some_and(|owner| owner != mine);
    let inside = !second || (enemys && enemies_near(cx, spot.station));
    if inside {
        // A stand apart from each mate's in the unit (one bot a stand); with none of no price, the zone errand's.
        let apart_m = cx.num(n::STAND_APART_M);
        let mates: Vec<Vec3> = cx
            .team
            .running
            .capture_stands
            .iter()
            .filter(|&&(place, unit, _)| place != cx.me.place && usize::from(unit) == index)
            .map(|&(_, _, at)| at)
            .collect();
        let stands = spot
            .stands
            .iter()
            .filter(|s| mates.iter().all(|mate| mate.distance_xz(s.at) >= apart_m))
            .map(|s| (s.node, s.at, s.ground));
        let free = nearest_usable(cx, stands).map(|(node, at, ground)| Floor { node, at, ground });
        if let Some(stand) = free {
            let via = if !second && quiet(cx, unit, mine, spot.station) { objective_way(cx, stand.at, rng) } else { None };
            return via.map_or(State::Going { stand }, |via| State::ByRoute { stand, via });
        }
        return priced_stand(cx, index, spot, usize::from(second)).map_or(State::Unplaced, |stand| State::Going { stand });
    }
    if let Some(Post { spot: watch, way_in }) = cover_spot::post(cx, spot, rng) {
        return State::Covering { watch, way_in: Some(way_in), since: cx.now };
    }
    let watches = spot.watches.iter().filter(|w| w.sees_station).map(|w| (w.node, w.at, w.ground));
    nearest_usable(cx, watches).map_or(State::Unplaced, |(node, at, ground)| State::Covering {
        watch: Floor { node, at, ground },
        way_in: None,
        since: cx.now,
    })
}

/// Where a cover on `watch` looks: the nearest enemy it knows of, else the way in it sees from there; on a watch spot of the map's as
/// a capturer does ([`watch_point`]).
fn cover_look(cx: &Ctx, station: Vec3, watch: Floor, way_in: Option<Vec3>) -> Look {
    Look::At(match way_in {
        Some(way_in) => cx.threats().first().map_or(way_in, |track| track.at),
        None => watch_point(cx, station, watch.at),
    })
}

/// Whether a bot of the team `mine` going inside `unit` has the time for a longer way: the unit is not ours (a restore is), no
/// enemy's ring runs on it and none is known near its `station`.
fn quiet(cx: &Ctx, unit: &UnitShown, mine: Team, station: Vec3) -> bool {
    unit.owner != Some(mine) && !matches!(unit.shown, Shown::Advancing { by, .. } if by != mine) && !enemies_near(cx, station)
}

/// Where a capturer looks: the nearest enemy it knows of, else past the station away from its own team (its mates' middle,
/// or its stand with none alive).
pub(super) fn watch_point(cx: &Ctx, station: Vec3, from: Vec3) -> Vec3 {
    if let Some(track) = cx.threats().first() {
        return track.at;
    }
    let mates: Vec<Vec3> = cx.view.mates_of(cx.me.scope()).filter(|p| p.place != cx.me.place).map(|p| p.feet).collect();
    let ours = if mates.is_empty() { from } else { mates.iter().fold(Vec3::ZERO, |sum, &at| sum + at) * (1.0 / mates.len() as f32) };
    let away = Vec3::new(station.x - ours.x, 0.0, station.z - ours.z);
    let length = away.length();
    if length < 1.0 {
        return station;
    }
    station + away * (15.0 / length)
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let (Some((index, unit, spot)), Some(mine)) = (unit(cx, target), cx.me.side.team()) else {
        return Step::Failed("no such unit");
    };
    if ours_and_full(unit, mine) {
        return Step::Done("the unit is ours and full");
    }
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Done("held long enough");
    }
    let inside = inside_now(cx, unit);
    // On by its route's waypoints; past the last, the stand's own walk.
    if let State::ByRoute { stand, via } = &*state {
        let stand = *stand;
        if !holds_now(cx, stand) {
            return Step::Failed("its stand's zone comes on");
        }
        if let Some(via) = via.clone().onward(cx, stand.at) {
            let leg = via.leg(cx);
            *state = State::ByRoute { stand, via };
            return Step::Continue(leg);
        }
        *state = State::Going { stand };
    }
    match *state {
        State::Unplaced => Step::Failed("no stand it may use"),
        State::ByRoute { stand, .. } | State::Going { stand } => {
            if !holds_now(cx, stand) {
                return Step::Failed("its stand's zone comes on");
            }
            if cx.me.feet.distance_xz(stand.at) < ON_STAND_M {
                *state = State::Holding { stand, since: cx.now };
                return hold(stand, unit, inside.then_some(index as u8), spot.station, cx);
            }
            Step::Continue(on(stand, Intent::to(stand.at, cx.pace_toward(stand.at)).within(ON_STAND_M * 0.8)))
        }
        State::Holding { stand, since } => {
            if !holds_now(cx, stand) {
                return Step::Done("its stand's zone comes on");
            }
            if stand.priced() && !bears_staying(cx, stand) {
                return Step::Done("its pools would not bear more on its stand");
            }
            if !inside && cx.now >= since + NOT_INSIDE_MS {
                return Step::Failed("on its stand and not inside");
            }
            hold(stand, unit, inside.then_some(index as u8), spot.station, cx)
        }
        State::Covering { watch, way_in, since } => {
            if !usable(cx, watch.node, watch.ground) {
                return Step::Done("its watch spot's zone comes on");
            }
            let since = if unit.own_inside(mine) != 0 { cx.now } else { since };
            if cx.now >= since + (cx.num(n::COVER_ALONE_S) * 1000.0) as u32 {
                return Step::Done("no mate inside to cover");
            }
            *state = State::Covering { watch, way_in, since };
            let look = cover_look(cx, spot.station, watch, way_in);
            if cx.me.feet.distance_xz(watch.at) >= WATCH_M {
                return Step::Continue(Intent::to(watch.at, cx.pace_toward(watch.at)).within(0.8).looking(look));
            }
            Step::Continue(Intent::stay().crouched().looking(look))
        }
    }
}

/// On its stand: crouched while our ring runs there, looking the way an enemy comes; pushed off it, back onto it. Inside
/// (`inside`: the unit's index, by its team's HUD) with our ring running, a capturer: leashed to the unit, its reflex's
/// cover and legs keep it on the unit's stands.
pub(super) fn hold(stand: Floor, unit: &UnitShown, inside: Option<u8>, station: Vec3, cx: &Ctx) -> Step {
    let look = Look::At(watch_point(cx, station, stand.at));
    let intent = if cx.me.feet.distance_xz(stand.at) > OFF_STAND_M {
        Intent::to(stand.at, cx.pace_toward(stand.at)).within(ON_STAND_M * 0.8).looking(look)
    } else {
        Intent::stay().looking(look)
    };
    Step::Continue(on(
        stand,
        match (we_advance(cx, unit), inside) {
            (true, Some(index)) => intent.crouched().leashed(index),
            (true, None) => intent.crouched(),
            (false, _) => intent,
        },
    ))
}

/// `intent` for the way to `stand` or on it: on a priced one the zone is the play's own choice (`Intent::zone_ok`: the
/// motor's crossing walks it in, and it is not walked out of the zone while it holds the stand).
fn on(stand: Floor, intent: Intent) -> Intent {
    if stand.priced() { intent.zone_ok() } else { intent }
}

/// Whether the bot is inside `unit` by its team's HUD.
pub(super) fn inside_now(cx: &Ctx, unit: &UnitShown) -> bool {
    cx.me.side.team().is_some_and(|mine| unit.own_inside(mine) >> cx.me.place & 1 != 0)
}

/// Whether the HUD shows the bot's team's capture or neutralisation running on `unit`.
fn we_advance(cx: &Ctx, unit: &UnitShown) -> bool {
    matches!(unit.shown, Shown::Advancing { by, .. } if Some(by) == cx.me.side.team())
}

/// Whether a running Capture is a capturer inside with its team's ring running: held to its play by the slot rule
/// (`team::Commit::Finish`) and busy for the team's jobs.
pub(super) fn capturing(state: &State, target: TargetRef, cx: &Ctx) -> bool {
    matches!(state, State::Holding { .. })
        && unit(cx, target).is_some_and(|(_, unit, _)| inside_now(cx, unit) && we_advance(cx, unit))
}

/// The stand a running Capture holds or goes to; none for a cover.
pub(super) fn stand_of(state: &State) -> Option<Vec3> {
    match state {
        State::ByRoute { stand, .. } | State::Going { stand } | State::Holding { stand, .. } => Some(stand.at),
        State::Covering { .. } | State::Unplaced => None,
    }
}

/// Whether a running Capture still walks to its place: to its stand, or a cover to its watch spot farther than [`WATCH_M`]
/// (`feet` the bot's).
pub(super) fn arriving(state: &State, feet: Vec3) -> bool {
    match state {
        State::ByRoute { .. } | State::Going { .. } => true,
        State::Covering { watch, .. } => feet.distance_xz(watch.at) >= WATCH_M,
        State::Holding { .. } | State::Unplaced => false,
    }
}

/// Whether a running Capture on `target` is a cover waiting on its watch spot (within [`WATCH_M`]) with a mate of its inside the unit by
/// its team's HUD, the bot `me`.
pub(super) fn at_post(state: &State, target: TargetRef, me: &PlaceView, view: &MatchView) -> bool {
    let (State::Covering { watch, .. }, TargetRef::Unit(unit)) = (state, target) else {
        return false;
    };
    let shown = view.research.as_ref().and_then(|shown| shown.units.get(usize::from(unit)));
    let mate_inside = |unit: &UnitShown| me.side.team().is_some_and(|mine| unit.own_inside(mine) & !(1 << me.place) != 0);
    me.feet.distance_xz(watch.at) < WATCH_M && shown.is_some_and(mate_inside)
}

/// Whether a running Capture holds a stand (on it, inside or not yet): busy for the team's jobs.
pub(super) fn on_stand(state: &State) -> bool {
    matches!(state, State::Holding { .. })
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::research_plan::{self, PlanInput, Station};
    use crate::v026g::bots::side;
    use crate::v026g::bots::unit_spots::UnitSpots;
    use crate::v026g::bots::unit_spots::tests::{field_units, zone_over_b};
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::view::UnitsShown;
    use research_rule::{self as rr, Params, Team};

    /// What the HUD shows of the field's three units (`unit_spots`' A, B and C at x 25, 40 and 55, z 20): each owned by its
    /// owner and full; `drained`: a unit of its owner's at this many thousandths; `in_a`: team 0's place of that number
    /// inside A, its capture running half way.
    #[derive(Clone, Copy)]
    struct Hud {
        owners: [Option<Team>; 3],
        drained: Option<(usize, u32)>,
        in_a: Option<usize>,
    }

    const NEUTRAL: Hud = Hud { owners: [None; 3], drained: None, in_a: None };

    fn shown(params: &Params, hud: Hud) -> UnitsShown {
        let mut state = rr::State::ZERO;
        rr::reset(&mut state, params);
        for (zone, owner) in state.zones.iter_mut().zip(hud.owners) {
            zone.owner = owner;
            zone.capturing = owner;
            zone.progress = if owner.is_some() { rr::FULL } else { 0 };
        }
        if let Some((z, permille)) = hud.drained {
            state.zones[z].progress = rr::FULL / 1000 * permille;
        }
        if let Some(place) = hud.in_a {
            let a = &mut state.zones[0];
            a.capturing = Some(Team::Zero);
            a.progress = rr::FULL / 2;
            a.count[0] = 1;
            a.present[0] = rr::Roster(1 << place);
        }
        UnitsShown::of_state(&state, params)
    }

    /// `s` with the field's units: their spots made as the map's load makes them, the HUD showing `hud`.
    fn with_units(mut s: Scenario, hud: Hud) -> Scenario {
        let params = field_units();
        s.memo.keep_unit_spots(UnitSpots::build(&s.tactics, &params));
        s.view.research = Some(shown(&params, hud));
        s
    }

    fn field(hud: Hud) -> Scenario {
        let mut s = with_units(Scenario::field(Mode::Teams(TeamMode::Research)), hud);
        s.bot(0, 0, Vec3::new(15.0, 0.0, 20.0));
        s
    }

    /// [`field`] with a team plan that offers every slot of every unit (`research_plan::tests::every_slot`): the bot's
    /// candidates are every unit not ours and the restores, by its considerations.
    fn every_planned(hud: Hud) -> Scenario {
        let mut s = field(hud);
        s.team.orders.research = research_plan::tests::every_slot();
        s
    }

    /// The bot's Captures, each its target and slot.
    fn capture_slots(s: &Scenario) -> Vec<(TargetRef, u32)> {
        s.candidates(0).iter().filter(|c| c.kind == PlayKind::Capture).filter_map(|c| Some((c.target, c.slot?.key))).collect()
    }

    fn capture_targets(s: &Scenario) -> Vec<TargetRef> {
        s.candidates(0).iter().filter(|c| c.kind == PlayKind::Capture).map(|c| c.target).collect()
    }

    /// The best Capture of the bot's candidates.
    fn best_capture(s: &Scenario) -> Option<TargetRef> {
        s.candidates(0).into_iter().find(|c| c.kind == PlayKind::Capture).map(|c| c.target)
    }

    /// With every slot planned, neutral units: the nearest (A) is the bot's best Capture. A ours and full is no candidate:
    /// B, the next, is.
    #[test]
    fn a_bot_goes_for_the_nearest_unit_not_ours() {
        let s = every_planned(NEUTRAL);
        assert_eq!(best_capture(&s), Some(TargetRef::Unit(0)), "{:#?}", s.candidates(0));
        let s = every_planned(Hud { owners: [Some(Team::Zero), None, None], ..NEUTRAL });
        assert!(!capture_targets(&s).contains(&TargetRef::Unit(0)));
        assert_eq!(best_capture(&s), Some(TargetRef::Unit(1)));
        // Another mode's match has no units: no Capture.
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(15.0, 0.0, 20.0));
        assert!(capture_targets(&s).is_empty());
    }

    /// The units and slots are the team's plan's (`research_plan.rs`): none before the
    /// commander made one; one bot at home and three neutral units, A's first slot. A bot already on another unit keeps it
    /// offered, both slots (the slot rule's inertia).
    #[test]
    fn the_units_and_slots_are_the_teams_plan() {
        let mut s = field(NEUTRAL);
        assert!(capture_targets(&s).is_empty(), "{:#?}", s.candidates(0));
        let params = field_units();
        let stations: Vec<Station> =
            s.memo.unit_spots().unwrap().units().iter().map(|unit| Station::Open(unit.station)).collect();
        let home = s.view.places[0].feet;
        let plan = research_plan::plan(&PlanInput {
            params: &params,
            shown: s.view.research.as_ref().unwrap(),
            team: side::Team::First,
            stations: &stations,
            bots: &[home],
            enemies: &[],
            home,
            time_left_s: s.view.time.left_s(),
            numbers: plan_numbers(&s.tuning),
            humans_inside: &[],
        });
        s.team.orders.research = plan;
        assert_eq!(capture_slots(&s), [(TargetRef::Unit(0), 0)]);
        s.current = Some((PlayKind::Capture, TargetRef::Unit(1), 0));
        let offered = capture_slots(&s);
        assert!(offered.contains(&(TargetRef::Unit(1), 2)) && offered.contains(&(TargetRef::Unit(1), 3)), "{offered:?}");
    }

    /// [design 5.6] A human of ours inside A (the HUD shows his place there) is our capture: the team's plan, three bots at
    /// home, leaves A to him and offers its second slot alone, which covers him from a watch spot (the field's points table
    /// pays for one unit owned, so B and C would earn nothing more). With none of ours inside, A's first slot. A human goes
    /// for any unit not ours: the plan is the bots'.
    #[test]
    fn a_human_inside_is_left_his_unit_and_covered() {
        let mut s = field(Hud { in_a: Some(1), ..NEUTRAL });
        let a = s.memo.unit_spots().unwrap().units()[0].station;
        s.human(1, 0, a);
        let params = field_units();
        let stations: Vec<Station> =
            s.memo.unit_spots().unwrap().units().iter().map(|unit| Station::Open(unit.station)).collect();
        let home = s.view.places[0].feet;
        let plan_with = |s: &Scenario, humans_inside: &[u8]| {
            research_plan::plan(&PlanInput {
                params: &params,
                shown: s.view.research.as_ref().unwrap(),
                team: side::Team::First,
                stations: &stations,
                bots: &[home; 3],
                enemies: &[],
                home,
                time_left_s: s.view.time.left_s(),
                numbers: plan_numbers(&s.tuning),
                humans_inside,
            })
        };
        let humans_inside = research_plan::humans_inside(&s.view, side::Team::First);
        assert_eq!(humans_inside, [1, 0, 0]);
        s.team.orders.research = plan_with(&s, &humans_inside);
        assert_eq!(capture_slots(&s), [(TargetRef::Unit(0), 1)]);
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 1 });
        let state = start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(1));
        assert!(matches!(state, State::Covering { .. }), "{state:?}");
        // None of ours inside: the plan has only its bots.
        s.team.orders.research = plan_with(&s, &[]);
        assert!(capture_slots(&s).contains(&(TargetRef::Unit(0), 0)));
        // A human (no bot) with no plan: every unit not ours.
        s.team.orders.research = Default::default();
        assert!(capture_targets(&s).is_empty());
        s.view.places[0].bot = false;
        assert_eq!(capture_targets(&s).len(), 6, "{:?}", capture_targets(&s));
    }

    /// A bot walking to its Capture's place keeps its unit: with every slot planned, one on its way to A's stand
    /// is offered A's slots alone; arrived, every unit's again. The way to the stand, or to a watch spot farther than
    /// [`WATCH_M`], is the arriving.
    #[test]
    fn a_bot_walking_to_its_capture_keeps_its_unit() {
        let every = |s: &Scenario| (0..3).all(|u| capture_targets(s).contains(&TargetRef::Unit(u)));
        let mut s = every_planned(NEUTRAL);
        assert!(every(&s), "{:?}", capture_targets(&s));
        s.current = Some((PlayKind::Capture, TargetRef::Unit(0), 0));
        assert!(every(&s), "arrived: {:?}", capture_targets(&s));
        s.capture_arriving = Some(TargetRef::Unit(0));
        assert!(capture_targets(&s).iter().all(|&t| t == TargetRef::Unit(0)), "{:?}", capture_targets(&s));
        let floor = Floor { node: 0, at: Vec3::new(10.0, 0.0, 0.0), ground: Ground::Clear };
        assert!(arriving(&State::Going { stand: floor }, Vec3::ZERO));
        assert!(arriving(&State::Covering { watch: floor, way_in: None, since: 0 }, Vec3::ZERO));
        assert!(!arriving(&State::Covering { watch: floor, way_in: None, since: 0 }, Vec3::new(9.5, 0.0, 0.0)));
        assert!(!arriving(&State::Holding { stand: floor, since: 0 }, Vec3::ZERO));
    }

    /// A cover on its watch spot with a mate inside waits at its post; one walking to it, one with nobody inside and a capturer on its
    /// stand do not.
    #[test]
    fn a_cover_on_its_spot_with_a_mate_inside_is_at_its_post() {
        const A: TargetRef = TargetRef::Unit(0);
        let mut s = field(Hud { in_a: Some(1), ..NEUTRAL });
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 1 });
        let state = start(A, s.slot, &s.cx(0), &mut Rng::new(1));
        let State::Covering { watch, .. } = state else { panic!("{state:?}") };
        let waits = |s: &Scenario, state: &State| at_post(state, A, &s.view.places[0], &s.view);
        assert!(!waits(&s, &state), "walking to it");
        s.view.places[0].feet = watch.at;
        assert!(waits(&s, &state));
        s.view.research = Some(shown(&field_units(), NEUTRAL));
        assert!(!waits(&s, &state), "nobody inside");
        let s = field(Hud { in_a: Some(0), ..NEUTRAL });
        let stand = s.memo.unit_spots().unwrap().units()[0].stands[0];
        let holding = State::Holding { stand: Floor { node: stand.node, at: stand.at, ground: stand.ground }, since: 0 };
        assert!(!waits(&s, &holding), "a capturer");
    }

    /// Our unit drained to half is restored, unless an enemy is known near it.
    #[test]
    fn ours_below_full_is_restored_unless_an_enemy_is_known_near() {
        let mut s = field(Hud { owners: [Some(Team::Zero), None, None], drained: Some((0, 500)), ..NEUTRAL });
        assert!(capture_targets(&s).contains(&TargetRef::Unit(0)));
        s.enemy(1, 1, Vec3::new(30.0, 0.0, 20.0), Some(Source::Seen));
        assert!(!capture_targets(&s).contains(&TargetRef::Unit(0)));
    }

    /// The first slot walks to a stand of A and stands there inside the unit by the rule; with our capture running and the
    /// bot inside by the HUD it crouches there; inside by no HUD, it gives the stand up.
    #[test]
    fn the_first_slot_takes_a_stand_inside_and_crouches_while_our_ring_runs() {
        let mut s = field(Hud { in_a: Some(0), ..NEUTRAL });
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 0 });
        let steps = s.run(0, PlayKind::Capture, TargetRef::Unit(0), 40, 250, 5.0);
        let feet = s.view.places[0].feet;
        assert!(rr::inside(&field_units(), 0, &feet.to_array(), 0.55), "{feet:?}");
        assert!(matches!(steps.last(), Some(Step::Continue(Intent { go: Go::Stay, crouch: true, .. }))), "{:?}", steps.last());
        let mut s = field(NEUTRAL);
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 0 });
        let steps = s.run(0, PlayKind::Capture, TargetRef::Unit(0), 80, 250, 5.0);
        assert_eq!(steps.last(), Some(&Step::Failed("on its stand and not inside")));
    }

    /// Inside with our ring running, a capturer's intent is leashed to its unit (its reflex keeps it on the unit's stands);
    /// on the stand with our ring running but not inside by the HUD, crouched and not leashed; with no ring of ours,
    /// neither.
    #[test]
    fn a_capturer_is_leashed_to_its_unit() {
        let s = field(Hud { in_a: Some(0), ..NEUTRAL });
        let a = &s.memo.unit_spots().unwrap().units()[0];
        let floor = Floor { node: a.stands[0].node, at: a.stands[0].at, ground: a.stands[0].ground };
        let running = &s.view.research.as_ref().unwrap().units[0];
        let cx = s.cx(0);
        let intent = |step: Step| match step {
            Step::Continue(intent) => intent,
            other => panic!("{other:?}"),
        };
        let leashed = intent(hold(floor, running, Some(0), a.station, &cx));
        assert_eq!((leashed.crouch, leashed.leash), (true, Some(super::super::Leash { unit: 0 })));
        let outside = intent(hold(floor, running, None, a.station, &cx));
        assert_eq!((outside.crouch, outside.leash), (true, None));
        let neutral = shown(&field_units(), NEUTRAL);
        let idle = intent(hold(floor, &neutral.units[0], Some(0), a.station, &cx));
        assert_eq!((idle.crouch, idle.leash), (false, None));
    }

    /// One bot a stand: a bot going inside takes a stand `stand_apart_m` or more across from each stand a mate in the unit
    /// holds or goes to (the commander's `capture_stands`); a mate on another unit is no matter.
    #[test]
    fn a_bot_going_inside_keeps_apart_from_its_mates_stands() {
        let mut s = field(NEUTRAL);
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 0 });
        let stand_of = |s: &Scenario| match start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(1)) {
            State::Going { stand } => stand.at,
            state => panic!("{state:?}"),
        };
        let alone = stand_of(&s);
        s.team.running.capture_stands = vec![(5, 1, alone)];
        assert_eq!(stand_of(&s), alone, "a mate on another unit");
        s.team.running.capture_stands = vec![(5, 0, alone)];
        let apart = stand_of(&s);
        assert!(apart.distance_xz(alone) >= s.tuning.number(n::STAND_APART_M), "{apart:?} by {alone:?}");
    }

    /// A route humans took round the wall's end to unit C: the first slot's bot walks it when it is drawn, then its stand, and holds
    /// there, leashed on the stand only. The direct way for the cover, a restore, the second body, a unit an enemy's ring runs on
    /// and one with an enemy known near.
    #[test]
    fn the_first_slot_may_come_by_a_human_route() {
        use super::super::objective_way::tests::round_the_wall;
        const C: TargetRef = TargetRef::Unit(2);
        let world = |hud: Hud, key: u32| {
            let mut s = field(hud);
            round_the_wall(&mut s);
            s.slot = Some(SlotKey { kind: PlayKind::Capture, key });
            s
        };
        let by_route = |s: &Scenario| {
            (0..100).filter(|&seed| matches!(start(C, s.slot, &s.cx(0), &mut Rng::new(seed)), State::ByRoute { .. })).count()
        };
        let mut s = world(NEUTRAL, 4);
        assert!((10..60).contains(&by_route(&s)), "{}", by_route(&s));
        // The walk: by the route's waypoints, then onto the stand.
        let seed = (0..100).find(|&seed| matches!(start(C, s.slot, &s.cx(0), &mut Rng::new(seed)), State::ByRoute { .. }));
        let mut rng = Rng::new(seed.expect("drawn"));
        let mut state = start(C, s.slot, &s.cx(0), &mut rng);
        let (mut legs, mut north) = (0, 0.0_f32);
        for _ in 0..80 {
            let Step::Continue(intent) = step(&mut state, C, &s.cx(0), &mut rng) else { break };
            let Go::To { at, .. } = intent.go else { break };
            assert_eq!(intent.way_drawn, matches!(state, State::ByRoute { .. }));
            assert_eq!(intent.leash, None);
            legs += usize::from(intent.way_drawn);
            let me = s.view.places[0].feet;
            let d = me.distance_xz(at);
            s.view.places[0].feet = if d <= 1.25 { at } else { me + (at - me) * (1.25 / d) };
            north = north.max(me.z);
            s.view.clock += 250;
        }
        assert!(legs > 10 && north > 30.0, "{legs} {north}");
        assert!(matches!(state, State::Holding { .. }), "{state:?}");
        // The direct way for the others.
        assert_eq!(by_route(&world(Hud { owners: [None, None, Some(Team::Zero)], drained: Some((2, 500)), ..NEUTRAL }, 4)), 0, "a restore");
        assert!(matches!(start(C, Some(SlotKey { kind: PlayKind::Capture, key: 5 }), &s.cx(0), &mut Rng::new(1)), State::Covering { .. }));
        let mut s = world(Hud { owners: [None, None, Some(Team::One)], ..NEUTRAL }, 4);
        assert!(by_route(&s) > 0, "an enemy's unit with no one known near");
        s.enemy(1, 1, Vec3::new(60.0, 0.0, 10.0), Some(Source::Seen));
        assert_eq!(by_route(&s), 0, "an enemy known near");
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 5 });
        assert_eq!(by_route(&s), 0, "the second body");
    }

    /// The second slot covers from a watch spot that sees the station.
    #[test]
    fn the_second_slot_covers_from_a_watch_spot() {
        let mut s = field(Hud { in_a: Some(1), ..NEUTRAL });
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 1 });
        let state = start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(1));
        let State::Covering { watch, .. } = state else { panic!("{state:?}") };
        let a = &s.memo.unit_spots().unwrap().units()[0];
        assert!(a.watches.iter().any(|w| w.node == watch.node && w.sees_station), "{watch:?}");
    }

    /// A cover on a watch spot of the map's looks at the nearest enemy it knows, else past the station away from its team, walking
    /// there and on it.
    #[test]
    fn a_cover_looks_where_an_enemy_comes_from() {
        let mut s = field(Hud { in_a: Some(1), ..NEUTRAL });
        let a = s.memo.unit_spots().unwrap().units()[0].station;
        s.bot(1, 0, a - Vec3::new(3.0, 0.0, 0.0));
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 1 });
        let looks = |s: &mut Scenario| -> [Vec3; 2] {
            let mut state = start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(1));
            let State::Covering { watch, way_in: None, .. } = state else { panic!("{state:?}") };
            let home = s.view.places[0].feet;
            let looks = [home, watch.at].map(|feet| {
                s.view.places[0].feet = feet;
                match step(&mut state, TargetRef::Unit(0), &s.cx(0), &mut Rng::new(1)) {
                    Step::Continue(Intent { look: Look::At(at), .. }) => at,
                    other => panic!("{other:?}"),
                }
            });
            s.view.places[0].feet = home;
            looks
        };
        for at in looks(&mut s) {
            assert!(at.x > a.x + 10.0, "past the station, away from the mate west of it: {at:?}");
        }
        let him = Vec3::new(30.0, 0.0, 35.0);
        s.enemy(2, 1, him, Some(Source::Seen));
        assert_eq!(looks(&mut s), [him, him]);
    }

    /// With routes of the other side to the unit, a cover stands where it sees the last point of one before the station, 3 to 20 m off
    /// the unit's farthest stand, and looks there: the most walked; with an enemy known, the one nearest him, and looks at him. With
    /// no such route, on a watch spot of the map's.
    #[test]
    fn a_cover_stands_where_it_sees_a_way_in() {
        use crate::v026g::bots::routes::HumanRoute;
        use crate::v026g::bots::view::still_eye;
        let mut s = field(Hud { in_a: Some(1), ..NEUTRAL });
        let unit = s.memo.unit_spots().unwrap().units()[0].clone();
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 1 });
        let (north, south) = (Vec3::new(30.0, 0.0, 36.0), Vec3::new(30.0, 0.0, 5.0));
        let route = |lives: u32, way: Vec3| HumanRoute { team: 1, lives, points: vec![Vec3::new(70.0, 0.0, 30.0), way, unit.station], ..Default::default() };
        s.tactics.set_routes(vec![route(5, south), route(20, north)]);
        let edge = unit.stands.iter().map(|stand| stand.from_station_m).fold(0.0, f32::max);
        let covers = |s: &Scenario, way: Vec3| {
            for seed in 0..10 {
                let mut state = start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(seed));
                let State::Covering { watch, way_in: Some(way_in), .. } = state else { panic!("{state:?}") };
                assert!(way_in.distance_xz(way) < 0.5, "{way_in:?}");
                let off = watch.at.distance_xz(unit.station) - edge;
                assert!((3.0..=20.0).contains(&off), "{off}");
                assert!(s.tactics.sees(still_eye(watch.at, true), way_in + Vec3::new(0.0, 1.0, 0.0)), "{watch:?}");
                let look = match step(&mut state, TargetRef::Unit(0), &s.cx(0), &mut Rng::new(1)) {
                    Step::Continue(Intent { look: Look::At(at), .. }) => at,
                    other => panic!("{other:?}"),
                };
                assert_eq!(look, s.cx(0).threats().first().map_or(way_in, |track| track.at));
            }
        };
        covers(&s, north);
        s.enemy(2, 1, Vec3::new(33.0, 0.0, 3.0), Some(Source::Seen));
        covers(&s, south);
        let watched = |s: &Scenario| matches!(start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(1)), State::Covering { way_in: None, .. });
        assert!(!watched(&s));
        s.tactics.set_routes(vec![HumanRoute { team: 0, ..route(5, south) }]);
        assert!(watched(&s), "no route of theirs");
    }

    /// A unit ours and full ends the play at once; a capturer on its stand counts as capturing only inside with our ring
    /// running.
    #[test]
    fn the_play_ends_ours_and_full_and_captures_only_inside_with_our_ring() {
        let mut s = field(Hud { owners: [Some(Team::Zero), None, None], ..NEUTRAL });
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 0 });
        let steps = s.run(0, PlayKind::Capture, TargetRef::Unit(0), 2, 250, 5.0);
        assert_eq!(steps.first(), Some(&Step::Done("the unit is ours and full")));
        let mut s = field(Hud { in_a: Some(0), ..NEUTRAL });
        let stand = s.memo.unit_spots().unwrap().units()[0].stands[0];
        s.view.places[0].feet = stand.at;
        let holding = State::Holding { stand: Floor { node: stand.node, at: stand.at, ground: stand.ground }, since: 0 };
        assert!(capturing(&holding, TargetRef::Unit(0), &s.cx(0)));
        let going = State::Going { stand: Floor { node: stand.node, at: stand.at, ground: stand.ground } };
        assert!(!capturing(&going, TargetRef::Unit(0), &s.cx(0)));
        s.view.research = Some(shown(&field_units(), NEUTRAL));
        assert!(!capturing(&holding, TargetRef::Unit(0), &s.cx(0)));
    }

    /// The field with B in a zone on all match of `max_hit` a second (its stands all `Ground::Priced`), every slot planned,
    /// the bot off the zone.
    fn priced_b(max_hit: f32) -> Scenario {
        let damage = mapdata::Damage { max_hit, interval_ms: 1000, parts: 1, ..mapdata::Damage::default() };
        let mut s = with_units(zone_over_b(Some(damage)), NEUTRAL);
        s.team.orders.research = research_plan::tests::every_slot();
        s.bot(0, 0, Vec3::new(40.0, 0.0, 10.0));
        s
    }

    /// A unit whose stands are all under zones on all match (`Ground::Priced`) is the zone errand's: offered to a bot whose
    /// pools bear the crossing in and out and the capture's 20 s on its cheapest stand at Research's spend, and walked to
    /// as the play's own choice of the zone (`Intent::zone_ok`); with the zone too dear for the capture's time, to none. A
    /// unit with stands of no price is offered as before.
    #[test]
    fn a_unit_with_priced_stands_only_is_the_zone_errands() {
        let dear = priced_b(0.5);
        assert!(!capture_targets(&dear).contains(&TargetRef::Unit(1)), "{:#?}", dear.candidates(0));
        assert!(capture_targets(&dear).contains(&TargetRef::Unit(0)));
        let mut cheap = priced_b(0.01);
        assert!(capture_targets(&cheap).contains(&TargetRef::Unit(1)), "{:#?}", cheap.candidates(0));
        cheap.slot = Some(SlotKey { kind: PlayKind::Capture, key: 2 });
        let steps = cheap.run(0, PlayKind::Capture, TargetRef::Unit(1), 1, 250, 5.0);
        assert!(matches!(steps.first(), Some(Step::Continue(Intent { zone_ok: true, .. }))), "{steps:?}");
    }

    /// The plan's test of a priced unit, for each living bot of the team (`priced_stand_of`, the commander's
    /// `stations_of`): of full pools a bot bears the cheap zone's errand, with a quarter of its body pool not; the dear
    /// zone's nobody.
    #[test]
    fn the_plan_asks_each_bot_whether_it_bears_the_zone_errand() {
        use crate::v026g::bots::zone_cost::{Budget, ZoneArmour};
        let armour = std::sync::Arc::new(ZoneArmour::of_items(std::iter::empty::<u16>()));
        let payer = |health| Payer { team: side::Team::First, side: Some(0), budget: Budget::of_bot(health, None, &armour), armour: &armour };
        for (max_hit, full, low) in [(0.01, true, false), (0.5, false, false)] {
            let s = priced_b(max_hit);
            let map = ErrandMap { tactics: &s.tactics, memo: &s.memo, tuning: &s.tuning };
            let shown = s.view.research.as_ref().unwrap();
            let b = &s.memo.unit_spots().unwrap().units()[1];
            assert_eq!(priced_stand_of(&map, shown, 1, b, &payer(1.0), 0).is_some(), full, "{max_hit}");
            assert_eq!(priced_stand_of(&map, shown, 1, b, &payer(0.25), 0).is_some(), low, "{max_hit}");
        }
    }

    /// On a priced stand the bot stays while its way out and a second more leave the give-up (0.15); with its pools under
    /// that, it walks out.
    #[test]
    fn a_zone_errand_ends_when_its_pools_would_not_bear_more() {
        let mut s = priced_b(0.01);
        let stand = s.memo.unit_spots().unwrap().units()[1].stands[0];
        let floor = Floor { node: stand.node, at: stand.at, ground: stand.ground };
        assert!(floor.priced());
        s.view.places[0].feet = stand.at;
        let mut state = State::Holding { stand: floor, since: s.view.clock };
        let step_of = |s: &Scenario, state: &mut State| step(state, TargetRef::Unit(1), &s.cx(0), &mut Rng::new(1));
        assert!(matches!(step_of(&s, &mut state), Step::Continue(Intent { zone_ok: true, .. })));
        s.view.places[0].health = 0.15;
        assert_eq!(step_of(&s, &mut state), Step::Done("its pools would not bear more on its stand"));
    }

    /// [zone errand] On the built Research maps every unit is captured from a stand of no price, or from each side reaches
    /// a priced one by a crossing (straight, else routed over the zones' floors, as the memo's ask finds it). For each tier
    /// and role the live bots' kits (`loadouts::bot_profile` with the lobby's equipment, `RusherKits::owners`, and the
    /// bots' skills resolved on the game data given), priced as the live server prices them (`game::zone_armour_of`: the
    /// kit's items and its modifier block), print the cheapest whole capture with one inside of its first
    /// `stands_looked` priced stands, whether it is borne at Research's spend, and the kit's modifiers of a zone's hit:
    /// 8 `anomaly_damage`, Resistance's rank (40), 51 `toxic_damage`, 58 the antitoxin's (level_03/day_5's C in toxic gas);
    /// and fail unless some kit bears each priced unit's capture from each side. On revision 98 the 13-15 kits do (the
    /// tier's Resistance 5 and `edge_resp_3`: 0.90 on the face, 0.016 a second, 0.53 a capture), not the others.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built Research maps); run alone"]
    fn every_unit_of_the_built_research_maps_is_captured_free_or_by_its_zone_errand() {
        use super::super::collect::{crossing_to, routed_crossing_ask};
        use crate::v026g::bots::maps::{AT_ONCE, AtLoad, KEEP};
        use crate::v026g::bots::pools::Pools;
        use crate::v026g::bots::unit_spots::built_tactics;
        use crate::v026g::bots::zone_cost::Budget;
        use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
        use survarium::v026g::skills::modifier_index;
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
        let dir = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
        let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
        let tuning = crate::v026g::bots::tuning::LoadedTuning::from_env().unwrap().tuning().clone();
        let spend = tuning.take.zone_take.spend.spend(ZoneErrand::Capture);
        let looked = tuning.number(n::STANDS_LOOKED) as usize;
        // Each tier's roles' kits as the lobby makes them, the kit's modifiers of a zone's hit, its live armour.
        let mods = ["anomaly_damage", "artefact_power", "toxic_damage", "drug_hit_coeff"].map(|name| modifier_index(name).expect(name));
        let mut kits = Vec::new();
        for tier in [BotTier::Low, BotTier::Mid, BotTier::High] {
            for role in BotRole::ALL {
                let profile = bot_profile(0, 0, role, BotEquipment::of(tier, RusherKits::owners()));
                for k in 0..profile.kits.len() {
                    let modifiers = mods.map(|i| profile.kits[k].modifiers.get(i).copied().unwrap_or(0.0));
                    kits.push((tier, role, k, modifiers, std::sync::Arc::new(crate::v026g::game::zone_armour_of(&profile, k))));
                }
            }
        }
        let maps: Vec<_> = survarium::v026g::maps::all()
            .iter()
            .filter(|map| map.research.is_some() && dir.join(mapdata::format::file_name(map.project)).exists())
            .collect();
        let (mut checked, mut priced) = (0, 0);
        for map in maps {
            let units = map.research.expect("filtered");
            let tactics = built.split(':').filter(|folder| !folder.is_empty()).find_map(|folder| {
                let store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(folder.into()), &tuning, AtLoad::Refuse);
                built_tactics(&store, map.project).ok()
            });
            let Some(tactics) = tactics else {
                eprintln!("{} (map {}): built in none of the folders", map.project, map.id);
                continue;
            };
            let rules = super::super::memo::RoutedRule::of(&tuning.hazard, tactics.world.grid.body().radius);
            let stay_s = units.capture_ms[0] as f32 / 1000.0;
            let mut sides: Vec<i32> = tactics.world.map.spawns.iter().map(|spawn| spawn.team).collect();
            sides.sort_unstable();
            sides.dedup();
            for (index, unit) in UnitSpots::build(&tactics, units).units().iter().enumerate() {
                if unit.stands.iter().any(|stand| !matches!(stand.ground, Ground::Priced { .. })) {
                    continue;
                }
                priced += 1;
                // The zones over its stands: their hit, curve and shapes, and the intensity at each stand (the hit curve
                // at the feet's normalised distance, `Hazard::intensity_at`), which the stand's price is weighed by.
                let mut zones: Vec<&str> = Vec::new();
                for stand in &unit.stands {
                    for zone in tactics.hazards.zones_at(stand.node) {
                        if !zones.contains(&zone.name.as_str()) {
                            zones.push(&zone.name);
                            eprintln!("  zone {} ({}): {:?}; shapes {:?}", zone.name, zone.damage_type, zone.damage, zone.shapes);
                        }
                    }
                }
                let mut intensity: Vec<f32> = unit
                    .stands
                    .iter()
                    .map(|stand| tactics.hazards.zones_at(stand.node).map(|zone| zone.intensity_at(stand.at)).fold(0.0, f32::max))
                    .collect();
                intensity.sort_by(f32::total_cmp);
                let at = |q: f32| intensity[((intensity.len() - 1) as f32 * q) as usize];
                eprintln!(
                    "  {} stands' intensity: min {:.2} p25 {:.2} p50 {:.2} p75 {:.2} max {:.2}; under 1: {}",
                    intensity.len(),
                    at(0.0),
                    at(0.25),
                    at(0.5),
                    at(0.75),
                    at(1.0),
                    intensity.iter().filter(|&&v| v < 1.0).count()
                );
                for &side in &sides {
                    let mut borne_by = Vec::new();
                    for (tier, role, k, modifiers, armour) in &kits {
                        let budget = Budget::of_bot(1.0, Some(Pools::FULL), armour);
                        let crossing = |at: Vec3| {
                            crossing_to(&tactics, at, Some(side), 0.0, Some(armour), rules.hurt)
                                .or_else(|| routed_crossing_ask(&tactics, None, at, Some(side), 0.0, Some(armour), rules).answer())
                        };
                        let best = unit
                            .stands
                            .iter()
                            .take(looked)
                            .filter_map(|stand| crossing(stand.at).map(|crossing| (stand.at, crossing)))
                            .min_by(|a, b| a.1.stay_cost(stay_s).most().total_cmp(&b.1.stay_cost(stay_s).most()));
                        let Some((at, crossing)) = best else {
                            panic!("{} unit {index}: side {side} reaches none of its first {looked} priced stands", map.project);
                        };
                        let per_s = crossing.stay_cost(1.0).infection - crossing.stay_cost(0.0).infection;
                        let cost = crossing.stay_cost(stay_s);
                        let refusal = budget.reserve.refusal(cost, spend.share, spend.left);
                        if refusal.is_none() {
                            borne_by.push((*tier, *role));
                        }
                        eprintln!(
                            "{} (map {}) unit {index}, side {side}, {tier:?} {role:?} kit {k} (mods 8 {:.3}, 40 {}, 51 {:.3}, 58 {:.3}): \
                             on the stand {per_s:.4} infection a second, a {stay_s} s capture at {at:?} costs {cost:?}: {}",
                            map.project,
                            map.id,
                            modifiers[0],
                            modifiers[1],
                            modifiers[2],
                            modifiers[3],
                            refusal.unwrap_or_else(|| "borne".to_owned())
                        );
                    }
                    // Some bot of the lobby's captures it: the plan offers it to a team that has one (`priced_stand_of`).
                    assert!(!borne_by.is_empty(), "{} unit {index}: no live bot kit bears its capture from side {side}", map.project);
                }
            }
            checked += 1;
        }
        assert!(checked > 0, "no built Research map checked");
        eprintln!("{checked} maps, {priced} units with priced stands only");
    }
}

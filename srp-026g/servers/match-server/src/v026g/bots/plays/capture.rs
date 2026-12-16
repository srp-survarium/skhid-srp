//! Research (mode 5) only: capture a unit, neutralise an enemy's, or restore one of ours (the Research bots' design 5.2,
//! `docs/notes/research_mode.md`). The bots know what a player sees: the units' owners, rings, timers and the team's own
//! places inside (`MatchView::research`, the HUD), and where the units are; the stands and watch spots are the map's
//! (`unit_spots.rs`, made at the load).
//!
//! - **Who:** each unit has two slots. The first goes inside on a stand. The second covers it from a watch spot with a line
//!   to the station; it goes inside too on an enemy's unit with enemies known near it, where a second body shortens the
//!   capture and two hold the unit against one, or with `two_inside` (a bench switch: "2 inside" against "1 inside + 1
//!   cover"; the bench decides and the switch goes).
//! - **Which unit:** the team's plan over the units (`research_plan.rs`, design 5.1; the commander's, `TeamOrders::research`):
//!   each unit it plans gets the slots it plans (one inside; two: inside, or one inside and a cover), and ours below full
//!   with no enemy known near both (the restore). A bot already on a unit keeps it offered (the slot rule's inertia), so a
//!   plan's change does not pull it off half-way. With `plan` 0 (the bench's OFF arm: the plan has to beat it; the bench
//!   decides and the switch goes), each bot's candidates are every unit not ours and the restores, by distance.
//! - **Stands:** the map's, best first (`unit_spots.rs`: no zone, a band, then zones that switch; by cover, then away from
//!   the station); one under zones that switch only while `Hazards::stand_allowed` holds there. A unit whose stands are all
//!   under zones on all match (`Ground::Priced`, level_03/day_5's C in toxic gas) is offered to no bot until its capture
//!   is a zone errand.
//! - **On the stand:** crouched while our ring runs (humans crouch 39 % of their inside time), looking the way an enemy
//!   comes. A capturer inside with our ring running is held to its play by the slot rule (`Running::capturing`,
//!   `team::Commit::Finish`) and is busy for the team's jobs.
//! - **The leash** (design 5.2, N5): a capturer's intent is leashed to its unit (`Intent::leash`): its reflex takes cover,
//!   re-peeks and steps out to throw only onto the unit's stands, pushes on no one and takes no range or side step
//!   (`reflex::Leashed`); with no stand in cover it fights from its own.
//! - **Ends** when the unit is ours and full (a capture, or a restore of ours), or as the HUD shows it lost.

use mapdata::NodeId;

use super::{
    Candidate, Ctx, Family, Intent, Look, Play, PlayKind, PlayTuning, Rank, Rng, SlotKey, Step, TargetRef, Vec3,
    considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::unit_spots::{Ground, UnitSpot};
use crate::v026g::bots::view::{Shown, UnitShown};

super::num::numbers! { Capture {
    /// Enemies known within this of a unit's station are near it, m: no restore then, and a second body goes inside an
    /// enemy's unit.
    ENEMY_NEAR_M = 25.0,
    /// The stands (and watch spots) looked at for a start, best first: of those usable now and reachable, the nearest.
    STANDS_LOOKED = 8.0,
    /// On its stand this long and not inside by its team's HUD, it gives the stand up, seconds.
    NOT_INSIDE_S = 3.0,
    /// A cover with no mate of its inside the unit this long ends, seconds.
    COVER_ALONE_S = 10.0,
    GIVE_UP_S = 120.0,
    /// [bench switch, design 5.2] 1: the unit's second slot goes inside too; 0: it covers from a watch spot. The bench
    /// compares the two; the one it keeps stays and the switch goes.
    TWO_INSIDE = 0.0,
    /// [bench switch, design 5.1] 1: the units and slots are the team's plan's; 0: every unit not ours, the nearest first
    /// (the plan's comparator). The bench compares the two; the one it keeps stays and the switch goes.
    PLAN = 1.0,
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
    tuning,
    numbers: NUMBERS,
};

/// A unit's slots: the first inside, the second covering (or inside).
const SLOTS: u32 = 2;
/// On its stand: this near it, m. A stand may lie near the unit's edge (the far ones are best, `unit_spots`), so
/// half a metre short of it may be outside the unit.
const ON_STAND_M: f32 = 0.25;
/// Pushed off its stand this far, it walks back onto it, m.
const OFF_STAND_M: f32 = 0.4;

/// The unit a target names, as the HUD shows it, and its spots.
fn unit<'a>(cx: &'a Ctx, target: TargetRef) -> Option<(usize, &'a UnitShown, &'a UnitSpot)> {
    let TargetRef::Unit(index) = target else {
        return None;
    };
    let index = usize::from(index);
    let shown = cx.view.research.as_ref()?.units.get(index)?;
    let spot = cx.memo.unit_spots()?.units().get(index)?;
    Some((index, shown, spot))
}

/// Whether `unit` is ours and below full: an enemy drained it, or a restore has not filled it yet (the HUD's ring of ours).
fn ours_below_full(unit: &UnitShown, mine: u8) -> bool {
    unit.owner == Some(mine) && unit.ring.is_some_and(|ring| ring.team == mine && ring.permille < 1000)
}

/// Whether `unit` is ours and full: nothing left to do there.
fn ours_and_full(unit: &UnitShown, mine: u8) -> bool {
    unit.owner == Some(mine) && !ours_below_full(unit, mine)
}

/// Whether the team knows an enemy near `station` (its tracks).
fn enemies_near(cx: &Ctx, station: Vec3) -> bool {
    let near = cx.num(n::ENEMY_NEAR_M);
    cx.threats().iter().any(|track| track.at.distance_xz(station) < near)
}

/// Whether a floor of `ground` may be stood on now (a stand or a watch spot, `Ground::stood_on`).
fn usable(cx: &Ctx, node: NodeId, ground: Ground) -> bool {
    ground.stood_on(cx.tactics, node, cx.now)
}

/// Of the first `stands_looked` spots (best first) usable now and reachable, the nearest by the way.
fn nearest_usable(cx: &Ctx, spots: impl Iterator<Item = (NodeId, Vec3, Ground)>) -> Option<(NodeId, Vec3, Ground)> {
    let looked = cx.num(n::STANDS_LOOKED) as usize;
    spots
        .filter(|&(node, at, ground)| usable(cx, node, ground) && cx.reachable(at, true))
        .take(looked)
        .min_by(|a, b| cx.path_dist(a.1).total_cmp(&cx.path_dist(b.1)))
}

/// Whether a unit has a stand to go for: its best usable one is reachable (the start picks among the first few).
fn has_stand(cx: &Ctx, spot: &UnitSpot) -> bool {
    spot.stands.iter().find(|stand| usable(cx, stand.node, stand.ground)).is_some_and(|stand| cx.reachable(stand.at, true))
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let (Some(shown), Some(spots)) = (cx.view.research.as_ref(), cx.memo.unit_spots()) else {
        return;
    };
    let mine = cx.me.team;
    let planned = cx.num(n::PLAN) >= 0.5;
    for (index, (unit, spot)) in shown.units.iter().zip(spots.units()).enumerate() {
        let target = TargetRef::Unit(index as u8);
        let slots = match unit.owner {
            Some(owner) if owner == mine => {
                if ours_below_full(unit, mine) && !enemies_near(cx, spot.station) { SLOTS } else { 0 }
            }
            _ if planned => {
                let mine_now = matches!(cx.bot.current, Some((PlayKind::Capture, running, _)) if running == target);
                if mine_now { SLOTS } else { cx.team.orders.research.slots(index).min(SLOTS) }
            }
            _ => SLOTS,
        };
        if slots == 0 || !has_stand(cx, spot) {
            continue;
        }
        for k in 0..slots {
            out.extend(cx.candidate(PlayKind::Capture, target, Some(index as u32 * SLOTS + k)));
        }
    }
}

/// What the team's plan (`research_plan.rs`) reads of this play's tuning.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlanTuning {
    /// Enemies known within this of a unit's station are near it, m.
    pub(crate) near_m: f32,
    /// The "2 inside" switch.
    pub(crate) two_inside: bool,
}

/// This play's tuning for the team's plan; none with `plan` off.
pub(crate) fn plan_tuning(tuning: &crate::v026g::bots::tuning::Tuning) -> Option<PlanTuning> {
    (tuning.number(n::PLAN) >= 0.5)
        .then(|| PlanTuning { near_m: tuning.number(n::ENEMY_NEAR_M), two_inside: tuning.number(n::TWO_INSIDE) >= 0.5 })
}

/// A floor the play stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Floor {
    node: NodeId,
    at: Vec3,
    ground: Ground,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// On its way to a stand.
    Going { stand: Floor },
    /// On its stand since `since` (match ms).
    Holding { stand: Floor, since: u32 },
    /// Covering from a watch spot (the second slot), since `since` when a mate of its was last inside.
    Covering { watch: Floor, since: u32 },
    /// No stand or watch spot it may use reaches it: the first step gives up.
    Unplaced,
}

pub(super) fn start(target: TargetRef, slot: Option<SlotKey>, cx: &Ctx, _rng: &mut Rng) -> State {
    let Some((_, unit, spot)) = unit(cx, target) else {
        return State::Unplaced;
    };
    let second = slot.is_some_and(|slot| slot.key % SLOTS == 1);
    let enemys = unit.owner.is_some_and(|owner| owner != cx.me.team);
    let inside = !second || cx.num(n::TWO_INSIDE) >= 0.5 || (enemys && enemies_near(cx, spot.station));
    if inside {
        // The second inside takes another stand than the first's best.
        let stands = spot.stands.iter().skip(usize::from(second)).map(|s| (s.node, s.at, s.ground));
        return nearest_usable(cx, stands).map_or(State::Unplaced, |(node, at, ground)| State::Going { stand: Floor { node, at, ground } });
    }
    let watches = spot.watches.iter().filter(|w| w.sees_station).map(|w| (w.node, w.at, w.ground));
    nearest_usable(cx, watches).map_or(State::Unplaced, |(node, at, ground)| State::Covering { watch: Floor { node, at, ground }, since: cx.now })
}

/// Where a capturer looks: the nearest enemy it knows of, else past the station away from its own team (its mates' middle,
/// or its stand with none alive).
fn watch_point(cx: &Ctx, station: Vec3, from: Vec3) -> Vec3 {
    if let Some(track) = cx.threats().first() {
        return track.at;
    }
    let mates: Vec<Vec3> = cx.view.team(cx.me.team).filter(|p| p.place != cx.me.place).map(|p| p.feet).collect();
    let ours = if mates.is_empty() { from } else { mates.iter().fold(Vec3::ZERO, |sum, &at| sum + at) * (1.0 / mates.len() as f32) };
    let away = Vec3::new(station.x - ours.x, 0.0, station.z - ours.z);
    let length = away.length();
    if length < 1.0 {
        return station;
    }
    station + away * (15.0 / length)
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some((index, unit, spot)) = unit(cx, target) else {
        return Step::Failed("no such unit");
    };
    let mine = cx.me.team;
    if ours_and_full(unit, mine) {
        return Step::Done("the unit is ours and full");
    }
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Done("held long enough");
    }
    let inside = unit.own_inside(mine) >> cx.me.place & 1 != 0;
    match *state {
        State::Unplaced => Step::Failed("no stand it may use"),
        State::Going { stand } => {
            if !usable(cx, stand.node, stand.ground) {
                return Step::Failed("its stand's zone comes on");
            }
            if cx.me.feet.distance_xz(stand.at) < ON_STAND_M {
                *state = State::Holding { stand, since: cx.now };
                return hold(stand, unit, inside.then_some(index as u8), spot.station, cx);
            }
            Step::Continue(Intent::to(stand.at, cx.pace_toward(stand.at)).within(ON_STAND_M * 0.8))
        }
        State::Holding { stand, since } => {
            if !usable(cx, stand.node, stand.ground) {
                return Step::Done("its stand's zone comes on");
            }
            if !inside && cx.now >= since + (cx.num(n::NOT_INSIDE_S) * 1000.0) as u32 {
                return Step::Failed("on its stand and not inside");
            }
            hold(stand, unit, inside.then_some(index as u8), spot.station, cx)
        }
        State::Covering { watch, since } => {
            if !usable(cx, watch.node, watch.ground) {
                return Step::Done("its watch spot's zone comes on");
            }
            let since = if unit.own_inside(mine) != 0 { cx.now } else { since };
            if cx.now >= since + (cx.num(n::COVER_ALONE_S) * 1000.0) as u32 {
                return Step::Done("no mate inside to cover");
            }
            *state = State::Covering { watch, since };
            if cx.me.feet.distance_xz(watch.at) >= 1.0 {
                return Step::Continue(Intent::to(watch.at, cx.pace_toward(watch.at)).within(0.8).looking(Look::At(spot.station)));
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(spot.station)))
        }
    }
}

/// On its stand: crouched while our ring runs there, looking the way an enemy comes; pushed off it, back onto it. Inside
/// (`inside`: the unit's index, by its team's HUD) with our ring running, a capturer: leashed to the unit, its reflex's
/// cover and legs keep it on the unit's stands.
fn hold(stand: Floor, unit: &UnitShown, inside: Option<u8>, station: Vec3, cx: &Ctx) -> Step {
    let look = Look::At(watch_point(cx, station, stand.at));
    let intent = if cx.me.feet.distance_xz(stand.at) > OFF_STAND_M {
        Intent::to(stand.at, cx.pace_toward(stand.at)).within(ON_STAND_M * 0.8).looking(look)
    } else {
        Intent::stay().looking(look)
    };
    Step::Continue(match (advancing_by(unit, cx.me.team), inside) {
        (true, Some(index)) => intent.crouched().leashed(index),
        (true, None) => intent.crouched(),
        (false, _) => intent,
    })
}

/// Whether the HUD shows `team`'s capture or neutralisation running on `unit`.
fn advancing_by(unit: &UnitShown, team: u8) -> bool {
    matches!(unit.shown, Shown::Advancing { by, .. } if by == team)
}

/// Whether a running Capture is a capturer inside with its team's ring running: held to its play by the slot rule
/// (`team::Commit::Finish`) and busy for the team's jobs.
pub(super) fn capturing(state: &State, target: TargetRef, cx: &Ctx) -> bool {
    matches!(state, State::Holding { .. })
        && unit(cx, target).is_some_and(|(_, unit, _)| {
            unit.own_inside(cx.me.team) >> cx.me.place & 1 != 0 && advancing_by(unit, cx.me.team)
        })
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
    use crate::v026g::bots::unit_spots::UnitSpots;
    use crate::v026g::bots::unit_spots::tests::{field_units, zone_over_b};
    use crate::v026g::bots::view::{Mode, UnitsShown};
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
        let mut s = with_units(Scenario::field(Mode::Research), hud);
        s.bot(0, 0, Vec3::new(15.0, 0.0, 20.0));
        s
    }

    /// [`field`] with `plan` 0: every unit not ours, the nearest first (the plan's comparator).
    fn nearest(hud: Hud) -> Scenario {
        let mut s = field(hud);
        s.number(n::PLAN, 0.0);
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

    /// With `plan` 0, neutral units: the nearest (A) is the bot's best Capture. A ours and full is no candidate: B, the
    /// next, is.
    #[test]
    fn a_bot_goes_for_the_nearest_unit_not_ours() {
        let s = nearest(NEUTRAL);
        assert_eq!(best_capture(&s), Some(TargetRef::Unit(0)), "{:#?}", s.candidates(0));
        let s = nearest(Hud { owners: [Some(Team::Zero), None, None], ..NEUTRAL });
        assert!(!capture_targets(&s).contains(&TargetRef::Unit(0)));
        assert_eq!(best_capture(&s), Some(TargetRef::Unit(1)));
        // Another mode's match has no units: no Capture.
        let mut s = Scenario::field(Mode::Batteries);
        s.bot(0, 0, Vec3::new(15.0, 0.0, 20.0));
        assert!(capture_targets(&s).is_empty());
    }

    /// With `plan` on (the default) the units and slots are the team's plan's (`research_plan.rs`): none before the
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
            team: 0,
            stations: &stations,
            bots: &[home],
            enemies: &[],
            home,
            time_left_s: s.view.time_left_s,
            near_m: s.tuning.number(n::ENEMY_NEAR_M),
            two_inside: false,
        });
        s.team.orders.research = plan;
        assert_eq!(capture_slots(&s), [(TargetRef::Unit(0), 0)]);
        s.current = Some((PlayKind::Capture, TargetRef::Unit(1), 0));
        let offered = capture_slots(&s);
        assert!(offered.contains(&(TargetRef::Unit(1), 2)) && offered.contains(&(TargetRef::Unit(1), 3)), "{offered:?}");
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

    /// The second slot covers from a watch spot that sees the station; with the bench switch on it goes inside too.
    #[test]
    fn the_second_slot_covers_unless_two_go_inside() {
        let mut s = field(Hud { in_a: Some(1), ..NEUTRAL });
        s.slot = Some(SlotKey { kind: PlayKind::Capture, key: 1 });
        let state = start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(1));
        let State::Covering { watch, .. } = state else { panic!("{state:?}") };
        let a = &s.memo.unit_spots().unwrap().units()[0];
        assert!(a.watches.iter().any(|w| w.node == watch.node && w.sees_station), "{watch:?}");
        s.number(n::TWO_INSIDE, 1.0);
        let state = start(TargetRef::Unit(0), s.slot, &s.cx(0), &mut Rng::new(1));
        assert!(matches!(state, State::Going { .. }), "{state:?}");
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

    /// A unit whose stands are all under zones on all match (`Ground::Priced`) is offered to no bot until its capture is a
    /// zone errand, with `plan` 0 too (the plan leaves it out itself); one under a zone that switches is.
    #[test]
    fn a_unit_with_priced_stands_only_is_not_offered() {
        let damage = mapdata::Damage { max_hit: 0.5, interval_ms: 1000, parts: 2, ..mapdata::Damage::default() };
        let mut s = with_units(zone_over_b(Some(damage)), NEUTRAL);
        s.number(n::PLAN, 0.0);
        s.bot(0, 0, Vec3::new(40.0, 0.0, 10.0));
        assert!(!capture_targets(&s).contains(&TargetRef::Unit(1)));
        assert!(capture_targets(&s).contains(&TargetRef::Unit(0)));
    }
}

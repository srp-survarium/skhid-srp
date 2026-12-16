//! Research (mode 5) only: guard one of our units (the Research bots' design 5.4). The bots know what a player sees: the
//! unit's owner, its ring, and the HUD's "!" over it and the timer under it (`know::units`).
//!
//! - **Who:** the team's posts (`unit_guards.rs`, the commander's, `TeamOrders::guards`): the bots the plan and the
//!   answers leave, at most `per_unit` a unit, the middle unit first. A bot on it keeps it.
//! - **Where:** the most covered watch spot of the unit it may use (a line into the unit is not needed: humans at 3-10 m
//!   see the station 24 % of the time, the "!" is their watch), crouched, looking the way an enemy comes.
//! - **Restores** the unit when it is below full and no enemy is known near (onto a stand, crouched while our ring runs,
//!   leashed to the unit, as a capturer); back to its watch spot when full.
//! - **Defends** it in an attack as an answerer does (`plays::contest`): from its watch spot looking at the station, onto a
//!   stand when the timer shows `step_in_s` or less.
//! - **Ends** when the unit is no longer ours, its spot's zone comes on, or after `give_up_s`.

use super::capture::{self, Floor};
use super::contest;
use super::{Candidate, Ctx, Family, Intent, Look, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, considerations};
use crate::v026g::bots::curve::Input;
use crate::v026g::bots::know::{Advancer, Seen};
use crate::v026g::bots::unit_guards::GuardTuning;

super::num::numbers! { UnitGuard {
    /// [bench switch, design 5.4] 1: the team guards its units with the bots its plan leaves; 0: it does not (the bench's
    /// OFF arm). The bench decides; the switch goes.
    GUARD = 1.0,
    /// At most this many guards a unit (humans: under one player by a guarded unit on average).
    PER_UNIT = 1.0,
    /// In an attack, with this little left on the timer, a guard steps inside the unit, s.
    STEP_IN_S = 8.0,
    GIVE_UP_S = 120.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(200.0),
            considerations::health_above(0.3),
            considerations::modifier(Input::ObjectiveUrgency, 0.4),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::UnitGuard,
    family: Family::None,
    seeks_fight: true,
    holds_angle: true,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    tuning,
    numbers: NUMBERS,
};

/// What the team's posts (`unit_guards.rs`) read of this play's tuning; none with `guard` off.
pub(crate) fn guard_tuning(tuning: &crate::v026g::bots::tuning::Tuning) -> Option<GuardTuning> {
    (tuning.number(n::GUARD) >= 0.5).then(|| GuardTuning { per_unit: tuning.number(n::PER_UNIT).max(0.0) as usize })
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let Some(shown) = cx.view.research.as_ref() else {
        return;
    };
    for index in 0..shown.units.len() {
        let target = TargetRef::Unit(index as u8);
        let mine_now = matches!(cx.bot.current, Some((PlayKind::UnitGuard, running, _)) if running == target);
        if mine_now || cx.team.orders.guards.posts(index as u8, cx.me.place) {
            out.extend(cx.candidate(PlayKind::UnitGuard, target, None));
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// To its watch spot, and on it.
    Watching { watch: Floor },
    /// On a stand inside the unit, restoring it or holding it in an attack; back to `watch` after.
    Inside { stand: Floor, watch: Floor },
    /// No watch spot it may use reaches it: the first step gives up.
    Unplaced,
}

/// Why a guard is inside its unit now, if it is to be.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Inside {
    /// Ours below full, no attack and no enemy known near.
    Restore,
    /// An attack whose timer shows `step_in_s` or less, or the swords.
    Defend,
}

pub(super) fn start(target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    let Some((_, _, spot)) = capture::unit(cx, target) else {
        return State::Unplaced;
    };
    // The most covered first (a stable sort keeps the spots' own order within a cover).
    let mut watches: Vec<_> = spot.watches.iter().collect();
    watches.sort_by_key(|watch| std::cmp::Reverse(watch.cover));
    capture::nearest_usable(cx, watches.into_iter().map(|w| (w.node, w.at, w.ground)))
        .map_or(State::Unplaced, |(node, at, ground)| State::Watching { watch: Floor { node, at, ground } })
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some((index, unit, spot)) = capture::unit(cx, target) else {
        return Step::Failed("no such unit");
    };
    let Some(belief) = cx.team.units.units().get(index) else {
        return Step::Failed("no such unit");
    };
    if unit.owner != Some(cx.me.team) {
        return Step::Done("the unit is no longer ours");
    }
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Done("held long enough");
    }
    let wanted = match (belief.attack, belief.seen) {
        (Some(_), Seen::Advancing { by: Advancer::Theirs { .. }, left_s }) => {
            (f32::from(left_s.get()) <= cx.num(n::STEP_IN_S)).then_some(Inside::Defend)
        }
        (Some(_), _) => Some(Inside::Defend),
        (None, _) => (capture::ours_below_full(unit, cx.me.team) && !capture::enemies_near(cx, spot.station)).then_some(Inside::Restore),
    };
    // Inside by its team's HUD: the unit's index, for the leash.
    let inside = (unit.own_inside(cx.me.team) >> cx.me.place & 1 != 0).then_some(index as u8);
    match *state {
        State::Unplaced => Step::Failed("no watch spot it may use"),
        State::Watching { watch } => {
            if !capture::usable(cx, watch.node, watch.ground) {
                return Step::Done("its watch spot's zone comes on");
            }
            if let Some(why) = wanted
                && let Some(stand) = contest::stand(cx, spot)
            {
                *state = State::Inside { stand, watch };
                return hold(why, stand, unit, inside, spot.station, cx);
            }
            let look = if belief.attack.is_some() { Look::At(spot.station) } else { Look::At(capture::watch_point(cx, spot.station, watch.at)) };
            if cx.me.feet.distance_xz(watch.at) >= 1.0 {
                return Step::Continue(Intent::to(watch.at, cx.pace_toward(watch.at)).within(0.8).looking(look));
            }
            Step::Continue(Intent::stay().crouched().looking(look))
        }
        State::Inside { stand, watch } => {
            if !capture::usable(cx, stand.node, stand.ground) {
                return Step::Done("its stand's zone comes on");
            }
            let Some(why) = wanted else {
                *state = State::Watching { watch };
                return Step::Continue(Intent::to(watch.at, cx.pace_toward(watch.at)).within(0.8));
            };
            hold(why, stand, unit, inside, spot.station, cx)
        }
    }
}

/// On its stand (`inside`: the unit's index once its team's HUD has it inside): restoring, as a capturer holds
/// (`capture::hold`: crouched while our ring runs, leashed inside); defending, as an answerer (`contest::inside`: leashed
/// once inside).
fn hold(why: Inside, stand: Floor, unit: &crate::v026g::bots::view::UnitShown, inside: Option<u8>, station: mapdata::Vec3, cx: &Ctx) -> Step {
    match why {
        Inside::Restore => capture::hold(stand, unit, inside, station, cx),
        Inside::Defend => contest::inside(stand, inside, station, cx),
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::Vec3;
    use crate::v026g::bots::unit_guards::{self, GuardInput, Homes};
    use crate::v026g::bots::unit_spots::tests::field_units;
    use crate::v026g::bots::unit_spots::{Ground, UnitSpots};
    use crate::v026g::bots::view::{Mode, UnitsShown};
    use research_rule::{self as rr, Team};

    /// The field's three units (`unit_spots`' A, B and C at x 25, 40 and 55, z 20): A ours at `permille` of full, with one
    /// of theirs (place 5) inside it with `enemy`; `lost`: A nobody's.
    fn hud(permille: u32, enemy: bool, lost: bool) -> UnitsShown {
        let params = field_units();
        let mut state = rr::State::ZERO;
        rr::reset(&mut state, &params);
        let a = &mut state.zones[0];
        if !lost {
            a.owner = Some(Team::Zero);
            a.capturing = Some(Team::Zero);
            a.progress = rr::FULL / 1000 * permille;
        }
        if enemy {
            a.count[1] = 1;
            a.present[1] = rr::Roster(1 << 5);
        }
        UnitsShown::of_state(&state, &params)
    }

    /// The HUD shows `shown` now: the view's and the team's belief.
    fn show(s: &mut Scenario, shown: UnitsShown) {
        s.team.units.read(0, &shown, s.view.clock);
        s.view.research = Some(shown);
    }

    /// Team 0's bot at place 0 west of A, A ours and full.
    fn field() -> Scenario {
        let mut s = Scenario::field(Mode::Research);
        s.memo.keep_unit_spots(UnitSpots::build(&s.tactics, &field_units()));
        show(&mut s, hud(1000, false, false));
        s.bot(0, 0, Vec3::new(15.0, 0.0, 20.0));
        s
    }

    fn in_a(s: &Scenario) -> bool {
        rr::inside(&field_units(), 0, &s.view.places[0].feet.to_array(), 0.55)
    }

    /// The team posts the bot, the one spare bot, on A: its UnitGuard; posted on none, none; with `guard` off, no posts.
    #[test]
    fn the_team_posts_its_spare_bot_on_our_unit() {
        let mut s = field();
        let guards = |s: &Scenario| s.candidates(0).iter().filter(|c| c.kind == PlayKind::UnitGuard).map(|c| c.target).collect::<Vec<_>>();
        assert!(guards(&s).is_empty());
        let stations: Vec<Vec3> = s.memo.unit_spots().unwrap().units().iter().map(|unit| unit.station).collect();
        let free = [(0, s.view.places[0].feet)];
        s.team.orders.guards = unit_guards::guards(&GuardInput {
            units: s.team.units.units(),
            stations: &stations,
            homes: Homes { ours: Vec3::new(0.0, 0.0, 20.0), theirs: Vec3::new(80.0, 0.0, 20.0) },
            free: &free,
            guarding: &[],
            spare: 1,
            tuning: guard_tuning(&s.tuning).unwrap(),
        });
        assert_eq!(guards(&s), [TargetRef::Unit(0)]);
        s.number(n::GUARD, 0.0);
        assert_eq!(guard_tuning(&s.tuning), None);
    }

    /// A guard waits crouched on a watch spot outside its unit while A is ours and full; below full with no enemy known
    /// near it restores it from a stand inside, and goes back to its spot when A is full again.
    #[test]
    fn a_guard_watches_and_restores_its_unit() {
        let mut s = field();
        let steps = s.run(0, PlayKind::UnitGuard, TargetRef::Unit(0), 60, 250, 5.0);
        assert!(matches!(steps.last(), Some(Step::Continue(Intent { go: Go::Stay, crouch: true, .. }))), "{:?}", steps.last());
        assert!(!in_a(&s), "{:?}", s.view.places[0].feet);
        show(&mut s, hud(500, false, false));
        let steps = s.run(0, PlayKind::UnitGuard, TargetRef::Unit(0), 60, 250, 5.0);
        assert!(in_a(&s), "{:?}", s.view.places[0].feet);
        assert!(matches!(steps.last(), Some(Step::Continue(Intent { go: Go::Stay, .. }))), "{:?}", steps.last());
        // Full again: back to its watch spot (its step starts the walk out).
        show(&mut s, hud(1000, false, false));
        let floor = |at: Vec3| Floor { node: 0, at, ground: Ground::Clear };
        let mut state = State::Inside { stand: floor(s.view.places[0].feet), watch: floor(Vec3::new(10.0, 0.0, 20.0)) };
        let mut rng = crate::v026g::bots::rng::Rng::new(1);
        s.current = Some((PlayKind::UnitGuard, TargetRef::Unit(0), s.view.clock));
        let step = step(&mut state, TargetRef::Unit(0), &s.cx(0), &mut rng);
        assert!(matches!(state, State::Watching { .. }), "{state:?}");
        assert!(matches!(step, Step::Continue(Intent { go: Go::To { .. }, .. })), "{step:?}");
    }

    /// In an attack a guard watches the station from its spot while the timer has time and steps inside when it shows
    /// `step_in_s` or less; when A is no longer ours, it is done.
    #[test]
    fn a_guard_defends_its_unit_and_ends_when_it_is_lost() {
        let mut s = field();
        show(&mut s, hud(1000, true, false));
        s.run(0, PlayKind::UnitGuard, TargetRef::Unit(0), 60, 250, 5.0);
        assert!(!in_a(&s), "20 s on the timer: {:?}", s.view.places[0].feet);
        show(&mut s, hud(350, true, false));
        s.run(0, PlayKind::UnitGuard, TargetRef::Unit(0), 60, 250, 5.0);
        assert!(in_a(&s), "7 s on the timer: {:?}", s.view.places[0].feet);
        show(&mut s, hud(0, true, true));
        let steps = s.run(0, PlayKind::UnitGuard, TargetRef::Unit(0), 3, 250, 5.0);
        assert_eq!(steps.last(), Some(&Step::Done("the unit is no longer ours")));
    }
}

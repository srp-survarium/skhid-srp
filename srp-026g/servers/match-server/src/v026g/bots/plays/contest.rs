//! Research (mode 5) only: answer an attack on one of our units (the Research bots' design 5.3, N1). The bots know what a
//! player sees: the HUD's "!" over a unit of ours and the timer under it (`know::units`, the team's [`Attack`]).
//!
//! - **Who:** the team's answers (`unit_answers.rs`, the commander's, `TeamOrders::answers`): one draw an attack, a notice
//!   delay a bot, the nearest that can be there before the unit falls. A bot on it keeps it.
//! - **Where:** a watch spot with a line into the unit (`unit_spots`' `sees_station`): owners stop attacks from nearby more
//!   than from inside (with the warning, an attack that starts beside an owner wins 16 %); with none it may use, a stand.
//! - **Inside** only when the timer shows less than the fight there is likely to take (`step_in_s`): both teams inside
//!   freeze the drain (the swords). On its stand it is leashed to the unit as a capturer is (`Intent::leash`).
//! - **Ends** when the HUD shows the enemies off the unit (the attack's end): a unit of ours below full is then Capture's
//!   restore; or when the unit is lost (no longer ours: Capture's and the plan's).
//!
//! [`Attack`]: crate::v026g::bots::know::Attack

use super::capture::{self, Floor, ON_STAND_M, OFF_STAND_M};
use super::{Candidate, Ctx, Family, Intent, Look, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, considerations};
use crate::v026g::bots::curve::Input;
use crate::v026g::bots::know::{Advancer, Seen};
use crate::v026g::bots::unit_answers::AnswerTuning;

super::num::numbers! { Contest {
    /// [bench switch, design 5.3] 1: the team answers attacks on its units; 0: it does not (R6's baseline, the bench's
    /// OFF arm). The bench decides; the switch goes.
    CONTEST = 1.0,
    /// The chance a team answers an attack on one of its units: one draw an attack (fitted to the humans' table).
    ANSWER_CHANCE = 0.55,
    /// A bot notices an attack this long after the HUD first shows it, at least, s.
    NOTICE_MIN_S = 1.5,
    /// And at most, s.
    NOTICE_MAX_S = 6.0,
    /// How many bots answer an attack.
    ANSWERERS = 2.0,
    /// With this little left on the timer, an answerer steps inside the unit, s.
    STEP_IN_S = 8.0,
    GIVE_UP_S = 60.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(200.0),
            considerations::health_above(0.3),
            considerations::modifier(Input::ObjectiveUrgency, 0.6),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Contest,
    family: Family::None,
    seeks_fight: true,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    tuning,
    numbers: NUMBERS,
};

/// What the team's answers (`unit_answers.rs`) read of this play's tuning; none with `contest` off.
pub(crate) fn answer_tuning(tuning: &crate::v026g::bots::tuning::Tuning) -> Option<AnswerTuning> {
    let ms = |s: f32| (s.max(0.0) * 1000.0) as u32;
    (tuning.number(n::CONTEST) >= 0.5).then(|| AnswerTuning {
        chance: tuning.number(n::ANSWER_CHANCE),
        notice_ms: (ms(tuning.number(n::NOTICE_MIN_S)), ms(tuning.number(n::NOTICE_MAX_S))),
        answerers: tuning.number(n::ANSWERERS).max(0.0) as usize,
    })
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let Some(shown) = cx.view.research.as_ref() else {
        return;
    };
    for index in 0..shown.units.len() {
        let target = TargetRef::Unit(index as u8);
        let mine_now = matches!(cx.bot.current, Some((PlayKind::Contest, running, _)) if running == target);
        if mine_now || cx.team.orders.answers.sends(index as u8, cx.me.place, cx.now) {
            out.extend(cx.candidate(PlayKind::Contest, target, None));
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// To its watch spot over the unit, and on it.
    Watching { watch: Floor },
    /// To a stand inside the unit, and on it: with the enemies inside, the swords.
    Inside { stand: Floor },
    /// No watch spot nor stand it may use reaches it: the first step gives up.
    Unplaced,
}

/// Of the unit's stands of no price, the nearest usable now.
pub(super) fn stand(cx: &Ctx, spot: &crate::v026g::bots::unit_spots::UnitSpot) -> Option<Floor> {
    capture::nearest_usable(cx, spot.stands.iter().map(|s| (s.node, s.at, s.ground))).map(|(node, at, ground)| Floor { node, at, ground })
}

pub(super) fn start(target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    let Some((_, _, spot)) = capture::unit(cx, target) else {
        return State::Unplaced;
    };
    let watches = spot.watches.iter().filter(|w| w.sees_station).map(|w| (w.node, w.at, w.ground));
    match capture::nearest_usable(cx, watches) {
        Some((node, at, ground)) => State::Watching { watch: Floor { node, at, ground } },
        None => stand(cx, spot).map_or(State::Unplaced, |stand| State::Inside { stand }),
    }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some((index, unit, spot)) = capture::unit(cx, target) else {
        return Step::Failed("no such unit");
    };
    let Some(belief) = cx.team.units.units().get(index) else {
        return Step::Failed("no such unit");
    };
    if belief.attack.is_none() {
        return Step::Done("the attack is over");
    }
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (cx.num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Done("held long enough");
    }
    // The seconds the timer shows before the unit falls; none with the swords.
    let left_s = match belief.seen {
        Seen::Advancing { by: Advancer::Theirs { .. }, left_s } => Some(f32::from(left_s.get())),
        _ => None,
    };
    match *state {
        State::Unplaced => Step::Failed("no watch spot nor stand it may use"),
        State::Watching { watch } => {
            if !capture::usable(cx, watch.node, watch.ground) {
                return Step::Done("its watch spot's zone comes on");
            }
            if left_s.is_some_and(|left_s| left_s <= cx.num(n::STEP_IN_S))
                && let Some(stand) = stand(cx, spot)
            {
                *state = State::Inside { stand };
                return inside(stand, None, spot.station, cx);
            }
            let look = Look::At(spot.station);
            if cx.me.feet.distance_xz(watch.at) >= 1.0 {
                return Step::Continue(Intent::to(watch.at, cx.pace_toward(watch.at)).within(0.8).looking(look));
            }
            Step::Continue(Intent::stay().crouched().looking(look))
        }
        State::Inside { stand } => {
            if !capture::usable(cx, stand.node, stand.ground) {
                return Step::Done("its stand's zone comes on");
            }
            let inside_now = unit.own_inside(cx.me.team) >> cx.me.place & 1 != 0;
            inside(stand, inside_now.then_some(index as u8), spot.station, cx)
        }
    }
}

/// To its stand and on it, looking the way an enemy comes; inside the unit (`inside`: its index, by its team's HUD), leashed
/// to it as a capturer is.
pub(super) fn inside(stand: Floor, inside: Option<u8>, station: mapdata::Vec3, cx: &Ctx) -> Step {
    let look = Look::At(capture::watch_point(cx, station, stand.at));
    let intent = if cx.me.feet.distance_xz(stand.at) > OFF_STAND_M {
        Intent::to(stand.at, cx.pace_toward(stand.at)).within(ON_STAND_M * 0.8).looking(look)
    } else {
        Intent::stay().looking(look)
    };
    Step::Continue(match inside {
        Some(index) => intent.leashed(index),
        None => intent,
    })
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::Vec3;
    use crate::v026g::bots::unit_answers::{self, AnswerInput};
    use crate::v026g::bots::unit_spots::UnitSpots;
    use crate::v026g::bots::unit_spots::tests::field_units;
    use crate::v026g::bots::view::{Mode, UnitsShown};
    use research_rule::{self as rr, Team};

    /// The field's three units (`unit_spots`' A, B and C at x 25, 40 and 55, z 20): A ours at `permille` of full, one of
    /// theirs (place 5) inside it with `enemy`.
    fn attacked(permille: u32, enemy: bool) -> UnitsShown {
        let params = field_units();
        let mut state = rr::State::ZERO;
        rr::reset(&mut state, &params);
        let a = &mut state.zones[0];
        a.owner = Some(Team::Zero);
        a.capturing = Some(Team::Zero);
        a.progress = rr::FULL / 1000 * permille;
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

    /// Team 0's bot at place 0 west of A, A attacked.
    fn field() -> Scenario {
        let mut s = Scenario::field(Mode::Research);
        s.memo.keep_unit_spots(UnitSpots::build(&s.tactics, &field_units()));
        show(&mut s, attacked(1000, true));
        s.bot(0, 0, Vec3::new(15.0, 0.0, 20.0));
        s
    }

    /// The team's answers with the bot the one free bot, answering surely, each notice a second.
    fn answer(s: &mut Scenario) {
        let stations: Vec<Vec3> = s.memo.unit_spots().unwrap().units().iter().map(|unit| unit.station).collect();
        let free = [(0, s.view.places[0].feet)];
        let tuning = AnswerTuning { chance: 1.0, notice_ms: (1_000, 1_000), answerers: 2 };
        s.team.orders.answers = unit_answers::answers(&AnswerInput {
            team: 0,
            units: s.team.units.units(),
            stations: &stations,
            free: &free,
            answering: &[],
            now: s.view.clock,
            tuning,
        });
    }

    fn contests(s: &Scenario) -> Vec<TargetRef> {
        s.candidates(0).iter().filter(|c| c.kind == PlayKind::Contest).map(|c| c.target).collect()
    }

    /// An attack on our unit is a Contest of the bot the team sends, once it has noticed it; none before the team's answers,
    /// and with `contest` off the commander makes none.
    #[test]
    fn the_team_sends_its_answerer_once_it_notices() {
        let mut s = field();
        assert!(contests(&s).is_empty());
        answer(&mut s);
        assert!(contests(&s).is_empty(), "not noticed yet");
        s.view.clock += 1_000;
        assert_eq!(contests(&s), [TargetRef::Unit(0)]);
        assert!(answer_tuning(&s.tuning).is_some());
        s.number(n::CONTEST, 0.0);
        assert_eq!(answer_tuning(&s.tuning), None);
    }

    /// An answerer watches the unit from a watch spot outside it, crouched, while the timer has time; with less than
    /// `step_in_s` left it steps onto a stand inside, leashed to the unit once the HUD has it inside; when the HUD shows
    /// the enemies off the unit, it is done.
    #[test]
    fn an_answerer_watches_then_steps_in_as_the_timer_runs_out() {
        let mut s = field();
        let steps = s.run(0, PlayKind::Contest, TargetRef::Unit(0), 60, 250, 5.0);
        assert!(matches!(steps.last(), Some(Step::Continue(Intent { go: Go::Stay, crouch: true, .. }))), "{:?}", steps.last());
        let feet = s.view.places[0].feet;
        assert!(!rr::inside(&field_units(), 0, &feet.to_array(), 0.55), "{feet:?}");
        // A third left: 7 s on the timer.
        show(&mut s, attacked(350, true));
        let steps = s.run(0, PlayKind::Contest, TargetRef::Unit(0), 60, 250, 5.0);
        let feet = s.view.places[0].feet;
        assert!(rr::inside(&field_units(), 0, &feet.to_array(), 0.55), "{feet:?}");
        assert!(matches!(steps.last(), Some(Step::Continue(Intent { go: Go::Stay, .. }))), "{:?}", steps.last());
        // The enemy is gone: the attack is over.
        show(&mut s, attacked(350, false));
        let steps = s.run(0, PlayKind::Contest, TargetRef::Unit(0), 3, 250, 5.0);
        assert_eq!(steps.last(), Some(&Step::Done("the attack is over")));
    }

    /// On its stand inside the unit by its team's HUD, an answerer is leashed to it; not inside by the HUD, it is not.
    #[test]
    fn an_answerer_inside_is_leashed_to_the_unit() {
        let s = field();
        let a = &s.memo.unit_spots().unwrap().units()[0];
        let stand = Floor { node: a.stands[0].node, at: a.stands[0].at, ground: a.stands[0].ground };
        let mut s2 = Scenario::field(Mode::Research);
        s2.memo.keep_unit_spots(UnitSpots::build(&s2.tactics, &field_units()));
        s2.bot(0, 0, stand.at);
        let cx = s2.cx(0);
        let intent = |step: Step| match step {
            Step::Continue(intent) => intent,
            other => panic!("{other:?}"),
        };
        assert_eq!(intent(inside(stand, Some(0), a.station, &cx)).leash, Some(super::super::Leash { unit: 0 }));
        assert_eq!(intent(inside(stand, None, a.station, &cx)).leash, None);
    }
}

//! The team plan's tests (a file of its own: they take Capture's tuned numbers, `plays::capture::plan_numbers`, a
//! layer above the plan; test files sit outside the layers, `tests/layer_table.rs`).

use super::*;

/// A plan that offers every slot of every unit: the plays' tests of what a unit's Capture is, whatever the plan.
pub(crate) fn every_slot() -> ResearchPlan {
    ResearchPlan { offers: [[true; SLOTS]; MAX_ZONES], value: 0.0 }
}
use crate::v026g::bots::view::research::tests::params;
use research_rule::{self as rr, Team};

/// What the HUD shows of the three units owned by `owners` (each full).
fn shown(owners: [Option<Team>; 3], scores: [u16; 2]) -> UnitsShown {
    let p = params();
    let mut state = rr::State::ZERO;
    rr::reset(&mut state, &p);
    for (zone, owner) in state.zones.iter_mut().zip(owners) {
        zone.owner = owner;
        zone.capturing = owner;
        zone.progress = if owner.is_some() { rr::FULL } else { 0 };
    }
    state.score = scores;
    state.points = scores.map(|s| u32::from(s) * MICRO);
    UnitsShown::of_state(&state, &p)
}

/// Three stations in a row, 40 m apart: A at home, then B, then C.
const STATIONS: [Vec3; 3] = [Vec3::new(20.0, 0.0, 0.0), Vec3::new(60.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0)];
const OPEN: [Station; 3] = [Station::Open(STATIONS[0]), Station::Open(STATIONS[1]), Station::Open(STATIONS[2])];
const HOME: Vec3 = Vec3::new(0.0, 0.0, 0.0);

fn plan_with(stations: &[Station], shown: &UnitsShown, bots: &[Vec3], enemies: &[Vec3], time_left_s: f32) -> ResearchPlan {
    plan_with_humans(stations, shown, bots, enemies, time_left_s, &[])
}

fn plan_with_humans(
    stations: &[Station],
    shown: &UnitsShown,
    bots: &[Vec3],
    enemies: &[Vec3],
    time_left_s: f32,
    humans_inside: &[u8],
) -> ResearchPlan {
    let p = params();
    let input = PlanInput {
        params: &p,
        shown,
        team: crate::v026g::bots::side::Team::First,
        stations,
        bots,
        enemies,
        home: HOME,
        time_left_s,
        numbers: crate::v026g::bots::plays::capture::plan_numbers(&Default::default()),
        humans_inside,
    };
    plan(&input)
}

/// Which slots of each unit the plan offers.
fn offered(plan: &ResearchPlan) -> Vec<[bool; SLOTS]> {
    (0..3).map(|u| [plan.offers(u, 0), plan.offers(u, 1)]).collect()
}

fn plan_of(shown: &UnitsShown, bots: &[Vec3], enemies: &[Vec3], time_left_s: f32) -> ResearchPlan {
    plan_with(&OPEN, shown, bots, enemies, time_left_s)
}

fn planned(plan: &ResearchPlan) -> Vec<u32> {
    (0..3).map(|u| plan.slots(u)).collect()
}

/// Every unit neutral and the team at home: with one bot, the home unit; with three, every unit, for the pair and the
/// three are worth more than their parts; with five, the two left over cover.
#[test]
fn neutral_units_home_first_and_all_three_with_bots_enough() {
    let neutral = shown([None; 3], [0, 0]);
    assert_eq!(planned(&plan_of(&neutral, &[HOME], &[], 900.0)), [1, 0, 0]);
    let three = [HOME; 3];
    assert_eq!(planned(&plan_of(&neutral, &three, &[], 900.0)), [1, 1, 1]);
    assert_eq!(planned(&plan_of(&neutral, &[HOME; 5], &[], 900.0)), [2, 2, 1]);
}

/// The enemy owns two and we one: their units are the plan (their neutralisation pays at once); one with an enemy known
/// near it gets two bots inside.
#[test]
fn their_units_are_denied_and_a_guarded_one_gets_two_inside() {
    let theirs = shown([Some(Team::Zero), Some(Team::One), Some(Team::One)], [10, 30]);
    let plan = plan_of(&theirs, &[HOME; 3], &[], 900.0);
    assert_eq!(plan.slots(0), 0, "ours is no target");
    assert!(plan.slots(1) > 0 && plan.slots(2) > 0, "{plan:?}");
    let plan = plan_of(&theirs, &[HOME; 3], &[STATIONS[1]], 900.0);
    assert_eq!(plan.slots(1), 2, "{plan:?}");
}

/// Ahead with two units, though they could not reach the goal before us even owning the third at the rates of now, the
/// plan still goes for the third: owned units fall. With little time left the value is what the steps earn by the end:
/// a unit 40 m off is still worth taking with 60 s left, none with 5 s.
#[test]
fn ahead_the_plan_goes_for_the_third_and_nothing_without_the_time() {
    let ahead = shown([Some(Team::Zero), Some(Team::Zero), None], [60, 10]);
    let plan = plan_of(&ahead, &[HOME; 3], &[], 900.0);
    assert!(plan.slots(2) > 0, "{plan:?}");
    assert_eq!((plan.slots(0), plan.slots(1)), (0, 0), "ours are no target: {plan:?}");
    let level = shown([None; 3], [40, 40]);
    assert!(plan_of(&level, &[HOME], &[], 60.0).slots(0) > 0);
    assert_eq!(plan_of(&level, &[HOME], &[], 5.0), ResearchPlan::default());
}

/// A unit whose stands are all under zones on all match is no target, though its owner counts: with three bots and
/// the far unit shut, the two others.
#[test]
fn a_shut_unit_is_no_target() {
    let neutral = shown([None; 3], [0, 0]);
    let shut = [OPEN[0], OPEN[1], Station::Shut(STATIONS[2])];
    assert_eq!(planned(&plan_with(&shut, &neutral, &[HOME; 3], &[], 900.0)), [2, 1, 0]);
}

/// [design 5.6] A human of ours inside the home unit is our capture: the bots leave it to him and plan the others around
/// his (one bot: B; two: B and C); a bot left over covers him from a watch spot (his unit's second slot alone).
#[test]
fn a_human_inside_is_our_capture_and_the_bots_plan_around_him() {
    let neutral = shown([None; 3], [0, 0]);
    let him = [1, 0, 0];
    let (none, first, second) = ([false, false], [true, false], [false, true]);
    let plan = |bots: &[Vec3]| offered(&plan_with_humans(&OPEN, &neutral, bots, &[], 900.0, &him));
    assert_eq!(plan(&[HOME]), [none, first, none]);
    assert_eq!(plan(&[HOME; 2]), [none, first, first]);
    assert_eq!(plan(&[HOME; 3]), [second, first, first]);
    // Without him the bots take the home unit first.
    assert_eq!(offered(&plan_of(&neutral, &[HOME], &[], 900.0)), [first, none, none]);
}

/// [design 5.6] A human of ours inside an enemy's unit with an enemy known near it: two are planned inside, so a bot
/// joins him; into a unit the bots may not enter (shut) none goes.
#[test]
fn a_bot_joins_a_human_where_two_go_inside() {
    let theirs = shown([Some(Team::Zero), Some(Team::One), Some(Team::One)], [10, 30]);
    let plan = plan_with_humans(&OPEN, &theirs, &[HOME], &[STATIONS[1]], 900.0, &[0, 1, 0]);
    assert_eq!(offered(&plan)[1], [true, false], "{plan:?}");
    let shut = [OPEN[0], Station::Shut(STATIONS[1]), OPEN[2]];
    let plan = plan_with_humans(&shut, &theirs, &[HOME], &[STATIONS[1]], 900.0, &[0, 1, 0]);
    assert!(!plan.offers(1, 0), "{plan:?}");
}

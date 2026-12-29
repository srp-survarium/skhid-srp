//! Which stand a bot goes to, and when it gives one up.

use super::*;
use crate::v026g::bots::objective::{LoneMode, Mode, TeamMode};
use crate::v026g::bots::plays::Vec3;
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::view::TakeRule;

/// Where the artefact lies in these tests: dropped on the floor (`Params::dropped_at`).
const AT: Vec3 = Vec3::new(30.0, 0.13, 30.0);

/// The open field with the bot, 16 m from [`AT`].
fn scene() -> Scenario {
    let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
    s.bot(0, 0, Vec3::new(14.0, 0.0, 30.0));
    s
}

/// On open ground the first stand is on the bot's side of it, standing. One that failed gives way to one elsewhere, those that are not sure
/// last. Once each had its turn each has another, and then there is none.
#[test]
fn a_stand_that_failed_waits_till_the_others_had_their_turn() {
    let s = scene();
    let (cx, rule) = (s.cx(0), TakeRule::for_test());
    let (mut failed, mut tried) = (Failed::default(), Vec::<Stand>::new());
    while let Some(next) = next_stand(&cx, PressFor::Take { at: AT, rule }, &mut failed) {
        tried.push(next);
        failed.stands.push(next);
    }
    let (first, second) = tried.split_at(tried.len() / 2);
    assert!(first == second && first.len() > 3, "{tried:?}");
    assert!(!first[0].crouch && first[0].feet.x < AT.x && first.windows(2).all(|pair| pair[0].sure || !pair[1].sure), "{first:?}");
    assert!((0..first.len()).all(|k| !first[..k].iter().any(|other| other.is_by(&first[k]))), "{first:?}");
}

/// A stand is given up a moment after the bot is at it without a press, and sooner or later where it gets no nearer to it; not
/// while it walks up to it, nor far off.
#[test]
fn a_stand_is_given_up_without_headway() {
    let mut s = scene();
    // By the metres left at each think, 500 ms apart: the thinks till it is given up.
    let mut thinks = |walk: &dyn Fn(usize) -> f32| {
        let mut headway = Headway::new(s.view.clock);
        (0..40).find(|&k| {
            s.view.clock += 500;
            headway.given_up(&s.cx(0), walk(k))
        })
    };
    let at_it = thinks(&|_| 0.2).expect("at the stand");
    let held_up = thinks(&|_| 2.0).expect("held up on the way");
    assert!((3..=5).contains(&at_it) && (10..=12).contains(&held_up), "{at_it} {held_up}");
    assert_eq!(thinks(&|_| 20.0), None);
    assert!(thinks(&|k| (4.0 - k as f32 * 0.4).max(0.2)).expect("then at it") > 9);
}

/// An artefact that is brought home is left where it lies in a pocket, unless a standing jump leads out: its carrier neither sprints nor gets up a
/// steep climb.
#[test]
fn one_in_a_pocket_that_its_carrier_does_not_leave_is_left() {
    let feet = Vec3::new(32.0, -3.0, 20.0);
    let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
    s.play_on(crate::v026g::bots::plays::collect::tests::pit_world(3.0));
    s.bot(0, 0, Vec3::new(14.0, 0.0, 30.0));
    let grid = &s.tactics.world.grid;
    let pocket = grid.locate(feet, 0.3).and_then(|floor| grid.pocket_of(floor)).expect("a pocket");
    let stand = Stand { feet, crouch: false, part: feet, sure: true, through_zones: false };
    let shuts = |standing: bool| {
        s.tactics.escapes.set_jump_exits_for_test(pocket, standing, true);
        shuts_home(&s.cx(0), PressFor::Take { at: feet, rule: TakeRule::for_test() }, &stand, &mut None)
    };
    assert_eq!([false, true].map(shuts), [Some(Closed::Pocket), None]);
}

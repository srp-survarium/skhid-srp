//! [Research, design 5.5] The invader's worth, on the plays' field (`plays::tests::Scenario`) with its three units.

use super::*;
use crate::v026g::bots::Vec3;
use crate::v026g::bots::objective::Mode;
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::unit_spots::tests::field_units;
use crate::v026g::bots::view::UnitsShown;
use research_rule::{self as rr, Team};

/// A teammate's callout's delay, ms.
const TOLD: u32 = 400;

/// An enemy standing inside a unit not his team's is an invader: worth `invader_m` more, for that reason
/// first; inside his own team's unit, or outside every unit, he is not. With no units (another mode) none is.
#[test]
fn an_enemy_inside_a_unit_not_his_is_an_invader() {
    let params = field_units();
    let mut s = Scenario::field(Mode::Research);
    let spots = UnitSpots::build(&s.tactics, &params);
    // A (x 25) ours, B (x 40) theirs, C (x 55) nobody's; enemies of team 1: 1 in A, 2 in B, 3 in C, 4 in none.
    let mut state = rr::State::ZERO;
    rr::reset(&mut state, &params);
    for (zone, owner) in state.zones.iter_mut().zip([Some(Team::Zero), Some(Team::One), None]) {
        zone.owner = owner;
        zone.capturing = owner;
        zone.progress = if owner.is_some() { rr::FULL } else { 0 };
    }
    s.view.research = Some(UnitsShown::of_state(&state, &params));
    s.bot(0, 0, Vec3::new(10.0, 0.0, 20.0));
    for (place, x) in [(1, 25.0), (2, 40.0), (3, 55.0), (4, 70.0)] {
        s.bot(place, 1, Vec3::new(x, 0.0, 20.0));
    }
    let known = Known::of_enemies(&s.view, None, Some(&spots), (0, 0), s.view.clock, TOLD);
    let invaders: Vec<Place> = known.iter().filter(|k| k.invader).map(|k| k.who).collect();
    assert_eq!(invaders, [1, 3]);
    let worth = Worth { view: &s.view, known: &known, hurt_m: 20.0, invader_m: 15.0 };
    assert_eq!((worth.of(1), worth.why(1)), (15.0, Some(Why::Invader)));
    assert_eq!((worth.of(2), worth.why(2)), (0.0, None));
    assert_eq!((worth.of(4), worth.why(4)), (0.0, None));
    // Off (0 m): no worth and no reason; with no units, no invader.
    let off = Worth { invader_m: 0.0, ..worth };
    assert_eq!((off.of(1), off.why(1)), (0.0, None));
    assert!(Known::of_enemies(&s.view, None, None, (0, 0), s.view.clock, TOLD).iter().all(|k| !k.invader));
}

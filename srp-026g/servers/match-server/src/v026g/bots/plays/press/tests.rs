//! The press for the artefact by the mode's rule, and the stands it is done from.

use std::sync::Arc;

use super::*;
use crate::v026g::bots::body::tests::wall_x;
use crate::v026g::bots::tactics::tests::{field, field_with_level};

/// Where the artefact lies in these tests: dropped on the floor (`Params::dropped_at`).
const AT: Vec3 = Vec3::new(30.0, 0.13, 30.0);

/// The take is the rule's own test with the level the view meets: at the reach's edge, behind a wall, past it.
#[test]
fn a_view_takes_by_the_rule() {
    let rule = TakeRule::for_test();
    let takes = |tactics: &Tactics, eye: Vec3, to: Vec3| {
        let way = to - eye;
        PressFor::Take { at: AT, rule }.done_by(&tactics.world.grid, eye, way * (1.0 / way.length()))
    };
    let open = Tactics::new(field(), 1.0);
    let eye = |away: f32| AT + Vec3::new(-away, 0.5, 0.0);
    assert!(takes(&open, eye(1.9), AT));
    assert!(!takes(&open, eye(2.4), AT), "out of the key's reach");
    assert!(!takes(&open, eye(1.0), AT + Vec3::new(0.0, 0.0, 0.8)), "the view passes it by");
    let walled = Tactics::new(field_with_level(&wall_x(29.5, 25.0, 35.0), |_| {}), 1.0);
    assert!(!takes(&walled, eye(1.5), AT), "a wall before it");
    // The game asks the walkers' level alone: a bush that stops bullets and sight is none of it.
    let field = Arc::try_unwrap(field_with_level(&[], |_| {})).ok().expect("a new world");
    let bush = mapdata::RayTree::build(&wall_x(29.5, 25.0, 35.0));
    let bushy = Tactics::new(mapdata::World::assemble(field.map, field.grid, bush.into()).into(), 1.0);
    assert!(!bushy.world.sight.visible(eye(1.5), AT) && takes(&bushy, eye(1.5), AT), "a bush before it");
}

/// With a margin the press waits: not at the reach's edge, nor with the view on the artefact's rim, where a body a little off its
/// reckoned place would miss.
#[test]
fn on_the_way_the_press_waits_for_a_margin() {
    let (rule, open) = (TakeRule::for_test(), Tactics::new(field(), 1.0));
    let takes = |away: f32, aim_off: f32, margin_m: f32| {
        let eye = AT + Vec3::new(-away, 0.5, 0.0);
        let way = AT + Vec3::new(0.0, 0.0, aim_off) - eye;
        PressFor::Take { at: AT, rule }.done_within(&open.world.grid, eye, way * (1.0 / way.length()), margin_m)
    };
    let edge = (0..100).map(|k| 1.5 + k as f32 * 0.01).take_while(|&away| takes(away, 0.0, 0.0)).last().expect("within reach");
    assert!(!takes(edge, 0.0, 0.2) && takes(edge - 0.25, 0.0, 0.2), "{edge}");
    assert!(takes(1.5, 0.25, 0.0) && !takes(1.5, 0.25, 0.2), "on its rim");
}

/// From every stand on open ground the rule takes it by the view on its middle, whatever other part would do; by a sure one a step
/// farther off too, the farthest are not sure. One right over it is a stand though a view goes no lower than to its rim. None for one that
/// lies too high.
#[test]
fn the_rule_takes_it_from_every_stand() {
    let (rule, open) = (TakeRule::for_test(), Tactics::new(field(), 1.0));
    let press = PressFor::Take { at: AT, rule };
    let all = stands_for(&open, press);
    let (lowest, mut over_it) = (Pitch::limits().0, 0);
    for stand in &all {
        let eye = still_eye(stand.feet, stand.crouch);
        let view = view_on(eye, stand.part);
        let takes = |back_m: f32| press.done_by(&open.world.grid, eye - view * back_m, view);
        assert!(stand.part == AT && takes(0.0) && takes(AT_STAND_M) == stand.sure && view.y.asin() > lowest - 1e-3, "{stand:?}");
        over_it += u32::from((AT.y - eye.y).atan2(AT.distance_xz(eye)) < lowest);
    }
    assert!(over_it > 0);
    let away = |stand: &&Stand| (stand.feet.distance_xz(AT) * 1000.0) as u32;
    assert!(!all.iter().max_by_key(away).expect("open ground").sure && all.iter().filter(|stand| stand.sure).count() > all.len() / 2);
    assert!(stands_for(&open, PressFor::Take { at: AT + Vec3::new(0.0, 5.0, 0.0), rule }).is_empty());
}

/// Behind four walls it has no stand: none inside, for nobody walks there, and none outside, for the walls stop the view.
#[test]
fn no_floor_takes_it_through_a_wall() {
    use crate::v026g::bots::hunt_spots::tests::walls_round;
    let walled = Vec3::new(12.0, 0.13, 15.0);
    let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field_with_level(&walls_round(walled, 0.6), |_| {}), 1.0);
    let stands = stands_for(&tactics, PressFor::Take { at: walled, rule: TakeRule::for_test() });
    assert!(stands.is_empty(), "{} stands: {:?}", stands.len(), stands.first());
}

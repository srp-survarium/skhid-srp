//! A bot and a fallen foe in a passage too narrow to keep far from him. The world holds two foes' bodies apart
//! ([`PAIR_APART_M`]): a bot that walks on into him is put back for ever, so it has to go by the side that he leaves free.

use super::*;

use crate::v026g::bots::body::PAIR_APART_M;
use crate::v026g::bots::body::tests::wall_x;

/// The passage: from x [`FROM_X`] to [`TO_X`], 1.5 m wide in z.
const FROM_X: f32 = 20.0;
const TO_X: f32 = 30.0;
const NEAR_Z: f32 = 10.0;
const FAR_Z: f32 = 11.5;

/// The field with a wall across it but for the mouth of the passage, so that the only way east is through it.
fn passage_world() -> Arc<World> {
    let wall_z = |z: f32| {
        let corner = |x, y| Vec3::new(x, y, z);
        let triangle = |v| mapdata::Triangle { v, walker: mapdata::WalkerBehaviour::BySlope };
        [
            triangle([corner(FROM_X, 0.0), corner(TO_X, 0.0), corner(TO_X, 3.0)]),
            triangle([corner(FROM_X, 0.0), corner(TO_X, 3.0), corner(FROM_X, 3.0)]),
        ]
    };
    let mut solids = wall_x(FROM_X, 0.0, NEAR_Z).to_vec();
    solids.extend(wall_x(FROM_X, FAR_Z, 40.0));
    solids.extend(wall_z(NEAR_Z));
    solids.extend(wall_z(FAR_Z));
    super::tactics::tests::field_with_solids(&solids, |map| {
        let container = |team: i32, at: Vec3| Container { position: at, team, id: team, use_shapes: vec![super::standin::use_box(at)] };
        map.containers = vec![container(0, Vec3::new(7.0, 0.0, 32.5)), container(1, Vec3::new(68.0, 0.0, 30.0))];
    })
}

#[test]
fn a_bot_gets_by_a_fallen_foe_in_a_narrow_passage() {
    let middle = (NEAR_Z + FAR_Z) / 2.0;
    let fallen = Vec3::new(25.0, 0.0, NEAR_Z + 0.15);
    let goal = Vec3::new(35.0, 0.0, middle);
    let (mut nearest, mut furthest) = (f32::INFINITY, 0.0f32);
    walkway::walk_in(
        passage_world(),
        Vec3::new(15.0, 0.0, middle),
        |bots| bots.lies(1, Some(fallen)),
        4_000,
        20_000,
        |_| goal,
        |clock, _, body, _| {
            eprintln!("trace clock={clock} body=({:.2},{:.2})", body.feet.x, body.feet.z);
            nearest = nearest.min(body.feet.distance_xz(fallen));
            furthest = furthest.max(body.feet.x);
        },
    );
    assert!(nearest >= PAIR_APART_M, "it walked into him: {nearest} m");
    assert!(furthest > TO_X, "it came no further than x {furthest}");
}

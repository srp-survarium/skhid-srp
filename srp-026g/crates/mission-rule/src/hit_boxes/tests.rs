use core::f32::consts::FRAC_PI_2;

use super::*;

const EAST: [f32; 3] = [1.0, 0.0, 0.0];

/// A box 0.8 across, 1.15 high and 0.6 along its heading, at 10 0 0.
fn standing(yaw: f32) -> StandingBox {
    StandingBox::at([10.0, 0.0, 0.0], yaw, HitBox { half_width: 0.4, height: 1.15, half_depth: 0.3 })
}

fn way(origin: [f32; 3], direction: [f32; 3], length: f32) -> BulletWay {
    BulletWay { origin, direction, length, struck: None }
}

#[test]
fn a_way_counts_where_it_enters_the_box_from_outside_and_nowhere_else() {
    let level = |x: f32| [x, 0.5, 0.0];
    let counts = |from, direction, length| standing(0.0).bullet_points(&way(from, direction, length), 0.4) > 0;
    assert!(counts(level(0.0), EAST, 50.0));
    // It ends at the body, 5 cm inside the box.
    assert!(counts(level(0.0), EAST, 9.65));
    // It ends before the box: something stood in the way.
    assert!(!counts(level(0.0), EAST, 9.5));
    // It begins inside: a ricochet off the body, or the way through it.
    assert!(!counts(level(9.65), [-1.0, 0.0, 0.0], 50.0));
    assert!(!counts(level(10.0), EAST, 50.0));
    // It goes away from it, or past it.
    assert!(!counts(level(12.0), EAST, 50.0));
    assert!(!counts([0.0, 1.3, 0.0], EAST, 50.0));
}

#[test]
fn the_box_is_turned_by_the_points_heading() {
    // 0.35 off the point towards +z: within half the width, beyond half the depth. A box of yaw 0 has its depth along z.
    let beside = way([0.0, 0.5, 0.35], EAST, 50.0);
    assert_eq!(standing(0.0).bullet_points(&beside, 0.4), 0);
    assert_eq!(standing(FRAC_PI_2).bullet_points(&beside, 0.4), 40);
}

#[test]
fn a_bullet_counts_in_the_points_of_which_a_man_has_a_hundred_and_one_at_the_least() {
    let through = way([0.0, 0.5, 0.0], EAST, 50.0);
    let counted = [0.4, 0.375, 0.001, 0.0, f32::NAN].map(|damage| standing(0.0).bullet_points(&through, damage));
    assert_eq!(counted, [40, 38, 1, 0, 0]);
}

#[test]
fn a_way_reaches_what_it_struck_and_no_farther_than_its_length() {
    let mut way = way([0.0; 3], EAST, 20.0);
    assert_eq!(way.reached(), 20.0);
    way.struck = Some([9.0, 0.0, 0.0]);
    assert_eq!(way.reached(), 9.0);
}

#[test]
fn a_blast_counts_by_the_distance_to_the_boxs_nearest_point() {
    let at = |x: f32| standing(0.0).blast_points([x, 0.5, 0.0], (0.5, 2.5), 10.0);
    let (near, points) = at(13.0).expect("in reach");
    assert!((near[0] - 10.4).abs() < 1e-5 && (near[1] - 0.5).abs() < 1e-5 && near[2].abs() < 1e-5);
    // 2.6 m from the box: 2.5 at the centre down to 0.5 at 10 m.
    assert_eq!(points, 198);
    assert_eq!([10.0, 20.4, 20.5].map(|x| at(x).map(|(_, points)| points)), [Some(250), Some(50), None]);
}

use core::f32::consts::FRAC_PI_2;

use super::*;

/// A box 0.8 across, 1.15 high and 0.6 along its heading, at 10 0 0.
fn body(yaw: f32) -> Body {
    Body::at([10.0, 0.0, 0.0], yaw, HitBox { half_width: 0.4, height: 1.15, half_depth: 0.3 })
}

#[test]
fn a_way_counts_where_it_enters_the_box_from_outside_and_nowhere_else() {
    let east = [1.0, 0.0, 0.0];
    let level = |x: f32| [x, 0.5, 0.0];
    assert!(body(0.0).is_entered(level(0.0), east, 50.0));
    // It ends at the body, 5 cm inside the box.
    assert!(body(0.0).is_entered(level(0.0), east, 9.65));
    // It ends before the box: something stood in the way.
    assert!(!body(0.0).is_entered(level(0.0), east, 9.5));
    // It begins inside: a ricochet off the body, or the way through it.
    assert!(!body(0.0).is_entered(level(9.65), [-1.0, 0.0, 0.0], 50.0));
    assert!(!body(0.0).is_entered(level(10.0), east, 50.0));
    // It goes away from it, or past it.
    assert!(!body(0.0).is_entered(level(12.0), east, 50.0));
    assert!(!body(0.0).is_entered([0.0, 1.3, 0.0], east, 50.0));
}

#[test]
fn the_box_is_turned_by_the_points_heading() {
    let east = [1.0, 0.0, 0.0];
    // 0.35 off the point towards +z: within half the width, beyond half the depth. A box of yaw 0 has its depth along z.
    let beside = [0.0, 0.5, 0.35];
    assert!(!body(0.0).is_entered(beside, east, 50.0));
    assert!(body(FRAC_PI_2).is_entered(beside, east, 50.0));
}

#[test]
fn a_blast_counts_by_the_distance_to_the_boxs_nearest_point() {
    let near = body(0.0).nearest([13.0, 0.5, 0.0]);
    assert!((near[0] - 10.4).abs() < 1e-5 && (near[1] - 0.5).abs() < 1e-5 && near[2].abs() < 1e-5);
    assert_eq!(blast_points((0.5, 2.5), 10.0, 0.0), 250);
    assert_eq!(blast_points((0.5, 2.5), 10.0, 5.0), 150);
    assert_eq!(blast_points((0.5, 2.5), 10.0, 10.0), 50);
    assert_eq!(blast_points((0.5, 2.5), 10.0, 10.5), 0);
}

#[test]
fn a_bullet_counts_in_the_points_of_which_a_man_has_a_hundred_and_one_at_the_least() {
    assert_eq!([0.4, 0.375, 0.001, 0.0, f32::NAN].map(bullet_points), [40, 38, 1, 0, 0]);
}

#[test]
fn a_way_reaches_what_it_struck_and_no_farther_than_its_length() {
    let east = [1.0, 0.0, 0.0];
    assert_eq!(reached([0.0; 3], east, 20.0, None), 20.0);
    assert_eq!(reached([0.0; 3], east, 20.0, Some([9.0, 0.0, 0.0])), 9.0);
}

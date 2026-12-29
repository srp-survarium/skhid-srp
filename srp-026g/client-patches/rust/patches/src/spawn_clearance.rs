//! Patch 414: a respawn point is not given while a body stands on it or a
//! point given at the same select is within a body's reach of it (the
//! owner, 2026-12-17: "teammates can sometimes spawn one inside another";
//! docs/notes/rules_and_score.md, "The respawn").
//!
//! select_respawn_points (0x3171D0) of teams 0 and 1 keeps a point whose
//! zone checkers count nobody and that its clear test (0x2F4800) passes: no
//! body of the tick's living vector nearer, in 3D, than the point's
//! `ally_check_radius` (a mate) or `enemy_check_radius` (an enemy). The kept
//! points are shuffled and sorted by priority, and the due players take the
//! first ones. That lets a point be given with a body on it where a radius
//! is under a body's width (London v0.42: 0.349 m; London v0.32's team 1:
//! 0.5 m; the radius-less v0.11 points rely on their zones alone), where
//! the body stands above or below the point (outside the radius's sphere,
//! inside the capsule's height), and twice at one select where two points
//! are one (Artifact Hunt's level_05 and level_08, team 1).
//!
//! Here, in the game's own loop:
//! - `on_test` (`respawn.point_test`): a point with a body of the living
//!   vector within [`within_reach`] goes the way of the clear test's
//!   refusals, to the next point;
//! - `on_take` (`respawn.point_take`): a candidate within reach of a point
//!   already taken at this select is left; the due player it was for waits
//!   for the next tick (50 ms), as one does when no point is free, and is
//!   then measured against the body that came there.
//!
//! When every point is taken nobody is placed: each due player waits a tick
//! and tries again, the game's own rule for no free point. The rule's
//! random draw and order are the game's. No state of ours: nothing a world
//! saves changes.

#![forbid(unsafe_code)]

use crate::vostok::respawn::{PointTake, PointTest};
use crate::vostok::{Context, Flow, SpawnClearanceOnTakeExit, SpawnClearanceOnTestExit};

/// A body's reach across, m: two bodies of 0.38 m radius touch at 0.76 m;
/// 0.24 m more keeps a body that is just stepping off the point out of the
/// new one.
pub(crate) const ACROSS: f32 = 1.0;
/// A body's reach in height, m: the body is 1.8 m tall (0.52 m half height
/// and its 0.38 m ends); 0.2 m more.
pub(crate) const HEIGHT: f32 = 2.0;

/// Whether a body whose feet are at `body` is within a body's reach of a
/// body standing at `at`: nearer than [`ACROSS`] on the ground and than
/// [`HEIGHT`] up or down. Single precision, in this order, no square root:
/// every game of a match computes the same.
pub fn within_reach(at: [f32; 3], body: [f32; 3]) -> bool {
    let dx = body[0] - at[0];
    let dz = body[2] - at[2];
    let dy = body[1] - at[1];
    dx * dx + dz * dz < ACROSS * ACROSS && dy.abs() < HEIGHT
}

/// A point of teams 0 and 1 before the game's clear test: refused with a
/// body within reach.
pub fn on_test(ctx: &mut Context<'_>) -> Flow<SpawnClearanceOnTestExit> {
    let Some(test) = PointTest::at(ctx) else { return Flow::Continue };
    let at = test.position();
    if test.bodies().any(|body| within_reach(at, body)) {
        Flow::Exit(SpawnClearanceOnTestExit::Taken)
    } else {
        Flow::Continue
    }
}

/// A shuffled candidate about to be taken: left when a point taken before
/// at this select is within reach.
pub fn on_take(ctx: &mut Context<'_>) -> Flow<SpawnClearanceOnTakeExit> {
    let Some(take) = PointTake::at(ctx) else { return Flow::Continue };
    let at = take.position();
    if take.chosen().any(|point| within_reach(at, point)) {
        Flow::Exit(SpawnClearanceOnTakeExit::Skip)
    } else {
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::within_reach;

    /// The 3D distance the game's clear test compares with a point's radius.
    fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    #[test]
    fn a_mate_half_a_metre_off_a_london_point_takes_it() {
        // v044a_level_09/day_4, team 1's point 14 (ally_check_radius 0.349): a mate 0.5 m off it passes the game's
        // test; the two bodies would be 0.5 m apart (2026-12-11 TDM: two players 0.15 m apart on it, 0.75 s after the
        // second's spawn, 0.7 s after the first's).
        let point = [59.753, 9.564, -42.234];
        let mate = [59.753 + 0.5, 9.564, -42.234];
        assert!(distance(point, mate) > 0.349);
        assert!(within_reach(point, mate));
    }

    #[test]
    fn a_body_above_the_points_sphere_takes_it() {
        // level_02/day_4, team 1's point 15 (radius 0.8): a body 0.47 m across and 0.65 m up is 0.8 m away in 3D,
        // outside the game's sphere, and inside the new body's height.
        let point = [26.829, 18.846, 15.449];
        let body = [26.829 + 0.47, 18.846 + 0.65, 15.449];
        assert!(distance(point, body) >= 0.8);
        assert!(within_reach(point, body));
    }

    #[test]
    fn a_point_given_twice_at_one_select_is_left_the_second_time() {
        // level_08/day_ah, team 1's points 38 and 45: one place.
        let p38 = [82.410, 35.148, 44.349];
        let p45 = [82.410, 35.148, 44.349];
        assert!(within_reach(p38, p45));
    }

    #[test]
    fn neighbouring_points_stay_apart() {
        // level_06/day_4, team 1's points 3 and 9, the nearest of any live team group (1.15 m): a body on one
        // leaves the other free, and both can be taken at one select.
        let p3 = [108.058, 30.133, 138.163];
        let p9 = [109.046, 30.085, 138.753];
        assert!(!within_reach(p3, p9));
        assert!(!within_reach(p9, p3));
    }

    #[test]
    fn a_body_a_floor_above_or_below_does_not_take_the_point() {
        let point = [0.0, 10.0, 0.0];
        assert!(!within_reach(point, [0.0, 12.5, 0.0]));
        assert!(!within_reach(point, [0.0, 7.5, 0.0]));
        assert!(within_reach(point, [0.0, 11.9, 0.0]));
    }

    #[test]
    fn an_unread_position_takes_nothing() {
        assert!(!within_reach([0.0; 3], [f32::NAN; 3]));
    }
}

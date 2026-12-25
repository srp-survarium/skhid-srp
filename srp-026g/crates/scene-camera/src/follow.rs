//! A man as a camera that goes with him takes him: the body's steps and a simulation's small corrections are
//! smoothed out, and a man who walks on is not lagged behind.

use ragdoll::math::{Vec3, exp_neg};

use crate::pose::Man;

/// So long the camera holds a man rigidly when it first takes him, and measures his speed by it.
const SETTLE_MS: u32 = 200;
/// The spring's rate along the ground, in radians a second.
const SPRING: f32 = 3.5;
/// The spring is stepped at most so far at a time, seconds.
const STEP_S: f32 = 0.005;
/// How long the camera takes to come two thirds of the way after his height, his heading and his eyes.
const HEIGHT_MS: f32 = 500.0;
const TURN_MS: f32 = 400.0;
const EYES_MS: f32 = 300.0;
/// One who is this far from where he was expected has been set elsewhere: he is taken where he is.
const SET_ELSEWHERE_M: f32 = 6.0;
/// No man runs faster, metres a second.
const FASTEST: f32 = 6.0;

/// A man as the camera has him now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Followed {
    pub man: Man,
    velocity: Vec3,
    /// How long he has been held, up to [`SETTLE_MS`], and where his feet were then.
    held_ms: u32,
    from: Vec3,
}

/// `ms` after the camera took him as `before`, one who now `is` there. One who is not there stays where he was
/// seen last.
pub(crate) fn follow(before: Option<Followed>, is: Option<Man>, ms: u32) -> Option<Followed> {
    let Some(is) = is else { return before };
    let fresh = Followed { man: is, velocity: Vec3::ZERO, held_ms: 0, from: is.feet };
    let Some(before) = before else { return Some(fresh) };
    let seconds = ms.min(1_000) as f32 * 0.001;
    let expected = before.man.feet + before.velocity * seconds;
    if (is.feet - expected).length() > SET_ELSEWHERE_M {
        return Some(fresh);
    }
    let near = |rate_ms: f32| 1.0 - exp_neg(ms as f32 / rate_ms);
    let ahead = before.man.ahead.lerp(is.ahead, near(TURN_MS)).direction_or(is.ahead);
    let eyes = before.man.eyes + (is.eyes - before.man.eyes) * near(EYES_MS);
    if before.held_ms < SETTLE_MS {
        let held_ms = before.held_ms + ms;
        let way = is.feet - before.from;
        let pace = Vec3::new(way.x, 0.0, way.z) * (1_000.0 / held_ms.max(1) as f32);
        let velocity = if held_ms < SETTLE_MS || pace.length() <= FASTEST { pace } else { Vec3::ZERO };
        return Some(Followed { man: Man { ahead, eyes, ..is }, velocity, held_ms, from: before.from });
    }
    let (mut feet, mut velocity) = (before.man.feet, before.velocity);
    let mut left = seconds;
    while left > 0.0 {
        let dt = left.min(STEP_S);
        left -= dt;
        // where he is taken to be goes on at his pace and is drawn to where he is
        let off = Vec3::new(is.feet.x - feet.x, 0.0, is.feet.z - feet.z);
        feet = feet + (velocity + off * (2.0 * SPRING)) * dt;
        velocity = velocity + off * (SPRING * SPRING * dt);
    }
    feet.y = before.man.feet.y + (is.feet.y - before.man.feet.y) * near(HEIGHT_MS);
    Some(Followed { man: Man { feet, ahead, eyes }, velocity, ..before })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn man(x: f32, y: f32) -> Man {
        Man::new([x, y, 0.0], 1.0, 0.0)
    }

    /// A man who walks east at 1.4 m/s with a step that shakes him 3 cm and 4 cm up and down.
    fn walking(ms: u32) -> Man {
        let t = ms as f32 * 0.001;
        let (sin, cos) = ragdoll::math::sin_cos(t * 12.0);
        man(1.4 * t + 0.03 * sin, 0.04 * cos)
    }

    #[test]
    fn a_walking_man_is_neither_shaken_nor_lagged_behind_at_any_frame_rate() {
        for frame in [7_u32, 17, 33, 50] {
            let mut followed = None;
            let (mut now, mut last, mut worst_step, mut worst_lag) = (0, None::<Vec3>, 0.0_f32, 0.0_f32);
            while now < 6_000 {
                followed = follow(followed, Some(walking(now)), frame);
                let at = followed.unwrap().man.feet;
                if now > 3_000 {
                    let pace = (at - last.unwrap()).length() / (frame as f32 * 0.001);
                    worst_step = worst_step.max((pace - 1.4).abs());
                    worst_lag = worst_lag.max((at.x - 1.4 * now as f32 * 0.001).abs());
                }
                (last, now) = (Some(at), now + frame);
            }
            assert!(worst_step < 0.2, "{frame} ms: {worst_step} m/s off his pace");
            assert!(worst_lag < 0.1, "{frame} ms: {worst_lag} m behind");
        }
    }

    #[test]
    fn one_set_far_away_is_taken_at_once_and_one_who_is_gone_stays() {
        let held = follow(None, Some(man(0.0, 0.0)), 0);
        let far = follow(held, Some(man(40.0, 0.0)), 20).unwrap();
        assert_eq!(far.man.feet, man(40.0, 0.0).feet);
        assert_eq!(follow(Some(far), None, 20), Some(far));
    }
}

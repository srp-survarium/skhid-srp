//! Which leg of his route a man is on, by where the world has him.
//!
//! A man's way is moved on from leg to leg by where he is reckoned to be, between two words of the world, and never
//! back. When the world then has him short of a corner that the reckoning took him past (the doorpost held him),
//! he would steer from where he is straight at the next leg's end, into the wall that the corner goes round.
//! [`walked_by`] takes the way back to the legs that the man himself has walked.

use ragdoll::math::sqrt;

/// This near his leg a man is on it: the body's radius, what a corner may be cut by.
const ON_LEG_M: f32 = 0.5;

/// The leg that a man at `feet` (x, z) is on, no later than `leg`. `point` gives the route's points over the
/// ground: leg `k` goes from point `k` to point `k + 1`. `walk` says whether leg `k` is a plain walk: nobody goes
/// back up a jump or a drop.
pub fn walked_by(leg: usize, feet: [f32; 2], point: impl Fn(usize) -> [f32; 2], walk: impl Fn(usize) -> bool) -> usize {
    let off = |k: usize| off_m(feet, point(k), point(k + 1));
    let mut on = leg;
    while on > 0 && walk(on - 1) && off(on) > ON_LEG_M && off(on - 1) <= off(on) {
        on -= 1;
    }
    on
}

/// How far `at` is from the stretch between `from` and `to`.
fn off_m(at: [f32; 2], from: [f32; 2], to: [f32; 2]) -> f32 {
    let way = [to[0] - from[0], to[1] - from[1]];
    let out = [at[0] - from[0], at[1] - from[1]];
    let long = way[0] * way[0] + way[1] * way[1];
    let along = if long > 0.0 { ((out[0] * way[0] + out[1] * way[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
    let (x, z) = (out[0] - way[0] * along, out[1] - way[1] * along);
    sqrt(x * x + z * z)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The church's porch of the missions' Rudnya (26 December): into the doorway from the yard and on inside.
    const PORCH: [[f32; 2]; 5] = [[-39.0, 7.0], [-40.6, 11.1], [-40.3, 11.4], [-40.1, 12.4], [-47.3, 18.1]];

    fn porch(leg: usize, feet: [f32; 2]) -> usize {
        walked_by(leg, feet, |k| PORCH[k], |_| true)
    }

    #[test]
    fn a_man_whom_the_world_has_short_of_the_doorway_goes_back_to_the_leg_that_leads_through_it() {
        // Where the man stood while his way had gone on to the leg from inside the doorway: he is on the leg to it.
        assert_eq!(porch(3, [-40.8, 10.8]), 1);
        // And from there the next leg goes into the doorway, not at the wall beside it.
        assert_eq!(porch(3, [-40.3, 11.5]), 2);
    }

    #[test]
    fn a_man_on_his_leg_or_cutting_its_corner_keeps_it() {
        assert_eq!(porch(3, [-43.7, 15.3]), 3);
        assert_eq!(porch(3, [-40.4, 12.5]), 3, "0.3 m past the corner, on its far side");
        assert_eq!(porch(1, [-40.4, 11.2]), 1);
        assert_eq!(porch(0, [-30.0, 0.0]), 0, "there is no leg before the first");
    }

    #[test]
    fn nobody_goes_back_over_a_jump() {
        assert_eq!(walked_by(3, [-40.8, 10.8], |k| PORCH[k], |k| k != 1), 2);
    }
}

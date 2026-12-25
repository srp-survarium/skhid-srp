//! The way of a camera through its points: one smooth curve, soft at both ends.

use mission_rule::Way;
use ragdoll::math::Vec3;

/// A share of a whole, soft at both ends: it starts and stops at rest.
pub(crate) fn soft(share: f32) -> f32 {
    let t = share.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a camera is that has made `share` of its way through `points`, one at least. It goes through each, by the
/// length of the straight lines between them, without a bend in its speed or its direction.
pub(crate) fn along(points: &[Vec3], share: f32) -> Vec3 {
    let count = points.len().min(Way::MOST);
    // how far along the way each point is
    let mut far = [0.0_f32; Way::MOST];
    for at in 1..count {
        far[at] = far[at - 1] + (points[at] - points[at - 1]).length();
    }
    let gone = soft(share) * far[count.saturating_sub(1)];
    let Some(to) = (1..count).find(|&at| far[at] >= gone && far[at] > far[at - 1]) else {
        return points[0];
    };
    let from = to - 1;
    // the speed through a point: from the one before it to the one after it, and at an end from or to itself
    let speed = |at: usize| {
        let (before, after) = (at.saturating_sub(1), (at + 1).min(count - 1));
        let length = far[after] - far[before];
        if length > 0.0 { (points[after] - points[before]) * (1.0 / length) } else { Vec3::ZERO }
    };
    let step = far[to] - far[from];
    let t = (gone - far[from]) / step;
    let (t2, t3) = (t * t, t * t * t);
    points[from] * (2.0 * t3 - 3.0 * t2 + 1.0)
        + speed(from) * (step * (t3 - 2.0 * t2 + t))
        + points[to] * (3.0 * t2 - 2.0 * t3)
        + speed(to) * (step * (t3 - t2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 2.0, z)
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn it_begins_and_ends_at_its_ends_and_goes_through_the_points_between() {
        let points = [v(0.0, 0.0), v(4.0, 0.0), v(4.0, 12.0)];
        assert!(near(along(&points, 0.0), points[0]) && near(along(&points, 1.0), points[2]));
        assert!(near(along(&points, -1.0), points[0]) && near(along(&points, 2.0), points[2]));
        // the middle point lies a quarter of the way along, which the soft start reaches at 0.3264 of the time
        assert!(near(along(&points, 0.326_352), points[1]), "{:?}", along(&points, 0.326_352));
    }

    #[test]
    fn it_neither_jumps_nor_bends_sharply() {
        let points = [v(0.0, 0.0), v(2.0, 1.0), v(10.0, 1.0), v(11.0, 6.0)];
        let steps: Vec<Vec3> = (0..=300).map(|n| along(&points, n as f32 / 300.0)).collect();
        let moved: Vec<Vec3> = steps.windows(2).map(|two| two[1] - two[0]).collect();
        assert!(moved.iter().all(|step| step.length() < 0.15));
        assert!(moved.windows(2).all(|two| (two[1] - two[0]).length() < 0.01));
        assert!(moved[0].length() < 0.005 && moved[299].length() < 0.005, "at rest at both ends");
    }

    #[test]
    fn a_way_of_one_point_stands_and_one_of_two_is_straight() {
        assert_eq!(along(&[v(3.0, 3.0)], 0.7), v(3.0, 3.0));
        assert!(near(along(&[v(0.0, 0.0), v(8.0, 4.0)], 0.5), v(4.0, 2.0)));
        assert_eq!(along(&[v(1.0, 1.0), v(1.0, 1.0)], 0.5), v(1.0, 1.0));
    }
}

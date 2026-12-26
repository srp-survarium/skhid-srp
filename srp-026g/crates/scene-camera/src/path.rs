//! The way of a camera through its points: one smooth curve, at an even speed from point to point, soft where the
//! shot says so.

use mission_rule::{Ease, Way};
use ragdoll::math::Vec3;

/// The pieces that each step between two points is measured by, for the even speed.
const PIECES: usize = 24;

/// A share of a whole, soft at both ends: it starts and stops at rest.
pub(crate) fn soft(share: f32) -> f32 {
    eased(share, Ease::Both)
}

/// A share of a whole that starts from rest, comes to rest, both or neither.
pub(crate) fn eased(share: f32, ease: Ease) -> f32 {
    let t = share.clamp(0.0, 1.0);
    match ease {
        Ease::Both => t * t * (3.0 - 2.0 * t),
        // at rest at 0, at the even speed at 1
        Ease::In => t * t * (2.0 - t),
        Ease::Out => t * (1.0 + t * (1.0 - t)),
        Ease::Running => t,
    }
}

/// The curve through the points: through a point it goes as from the one before it to the one after it, by the
/// length of the straight lines between them.
struct Curve<'a> {
    points: &'a [Vec3],
    /// How far along the straight lines each point is.
    far: [f32; Way::MOST],
}

impl Curve<'_> {
    fn speed(&self, at: usize) -> Vec3 {
        let (before, after) = (at.saturating_sub(1), (at + 1).min(self.points.len() - 1));
        let length = self.far[after] - self.far[before];
        if length > 0.0 { (self.points[after] - self.points[before]) * (1.0 / length) } else { Vec3::ZERO }
    }

    /// The place at `t` of the step from the point `from` to the next.
    fn at(&self, from: usize, t: f32) -> Vec3 {
        let to = from + 1;
        let step = self.far[to] - self.far[from];
        let (t2, t3) = (t * t, t * t * t);
        self.points[from] * (2.0 * t3 - 3.0 * t2 + 1.0)
            + self.speed(from) * (step * (t3 - 2.0 * t2 + t))
            + self.points[to] * (3.0 * t2 - 2.0 * t3)
            + self.speed(to) * (step * (t3 - t2))
    }
}

/// Where a camera is that has made `share` of its way through `points`, one at least. It goes through each, and
/// the share is of the curve's own length: the speed does not change where the points stand unevenly.
pub(crate) fn along(points: &[Vec3], share: f32, ease: Ease) -> Vec3 {
    let count = points.len().min(Way::MOST);
    let Some(points) = points.get(..count).filter(|points| !points.is_empty()) else { return Vec3::ZERO };
    let mut curve = Curve { points, far: [0.0; Way::MOST] };
    for at in 1..count {
        curve.far[at] = curve.far[at - 1] + (points[at] - points[at - 1]).length();
    }
    // the curve's own length, step by step
    let mut long = [0.0_f32; Way::MOST];
    for from in 0..count - 1 {
        let mut last = points[from];
        let mut length = long[from];
        if curve.far[from + 1] > curve.far[from] {
            for piece in 1..=PIECES {
                let next = curve.at(from, piece as f32 / PIECES as f32);
                length += (next - last).length();
                last = next;
            }
        }
        long[from + 1] = length;
    }
    let gone = eased(share, ease) * long[count - 1];
    let Some(to) = (1..count).find(|&at| long[at] >= gone && long[at] > long[at - 1]) else {
        return points[0];
    };
    let from = to - 1;
    // the piece that holds the place, and how far into it
    let mut last = points[from];
    let mut length = long[from];
    for piece in 1..=PIECES {
        let next = curve.at(from, piece as f32 / PIECES as f32);
        let more = (next - last).length();
        if length + more >= gone || piece == PIECES {
            let into = if more > 0.0 { ((gone - length) / more).clamp(0.0, 1.0) } else { 0.0 };
            return curve.at(from, (piece as f32 - 1.0 + into) / PIECES as f32);
        }
        (last, length) = (next, length + more);
    }
    points[to]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 2.0, z)
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-2
    }

    fn moves(points: &[Vec3], ease: Ease) -> Vec<f32> {
        let steps: Vec<Vec3> = (0..=300).map(|n| along(points, n as f32 / 300.0, ease)).collect();
        steps.windows(2).map(|two| (two[1] - two[0]).length()).collect()
    }

    const UNEVEN: [[f32; 2]; 4] = [[0.0, 0.0], [2.0, 1.0], [10.0, 1.0], [11.0, 6.0]];

    #[test]
    fn it_begins_and_ends_at_its_ends_and_goes_through_the_points_between() {
        let points = [v(0.0, 0.0), v(4.0, 0.0), v(4.0, 12.0)];
        assert!(near(along(&points, 0.0, Ease::Both), points[0]) && near(along(&points, 1.0, Ease::Both), points[2]));
        assert!(near(along(&points, -1.0, Ease::Both), points[0]) && near(along(&points, 2.0, Ease::Both), points[2]));
        let nearest = (0..=1000)
            .map(|n| (along(&points, n as f32 / 1000.0, Ease::Running) - points[1]).length())
            .fold(f32::MAX, f32::min);
        assert!(nearest < 0.02, "{nearest}");
    }

    #[test]
    fn its_speed_is_even_though_the_points_are_not() {
        let points = UNEVEN.map(|[x, z]| v(x, z));
        let moved = moves(&points, Ease::Running);
        let mean = moved.iter().sum::<f32>() / moved.len() as f32;
        assert!(moved.iter().all(|step| (step - mean).abs() < mean * 0.04), "{moved:?}");
    }

    #[test]
    fn it_is_at_rest_only_at_the_ends_that_are_soft() {
        let points = UNEVEN.map(|[x, z]| v(x, z));
        let mean = moves(&points, Ease::Running)[150];
        for (ease, from_rest, to_rest) in
            [(Ease::Both, true, true), (Ease::In, true, false), (Ease::Out, false, true), (Ease::Running, false, false)]
        {
            let moved = moves(&points, ease);
            assert_eq!(moved[0] < mean * 0.1, from_rest, "{ease:?}");
            assert_eq!(moved[299] < mean * 0.1, to_rest, "{ease:?}");
        }
    }

    #[test]
    fn a_way_of_one_point_stands_and_one_of_two_is_straight() {
        assert_eq!(along(&[v(3.0, 3.0)], 0.7, Ease::Both), v(3.0, 3.0));
        assert!(near(along(&[v(0.0, 0.0), v(8.0, 4.0)], 0.5, Ease::Both), v(4.0, 2.0)));
        assert_eq!(along(&[v(1.0, 1.0), v(1.0, 1.0)], 0.5, Ease::Both), v(1.0, 1.0));
    }
}

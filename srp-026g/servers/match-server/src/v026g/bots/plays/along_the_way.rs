//! How far along his way a place is, for a man who goes before the players ([`Way`]).

use super::super::Vec3;
use super::round::Stop;

/// A straight piece of a way, and how far along it from the man it begins, metres: less than nothing behind him.
struct Stretch {
    from: Vec3,
    to: Vec3,
    begins_m: f32,
}

impl Stretch {
    /// The flat distance of `at` from the nearest place of it, and how far along the way that place is.
    fn nearest(&self, at: Vec3) -> (f32, f32) {
        let (dx, dz) = (self.to.x - self.from.x, self.to.z - self.from.z);
        let length2 = dx * dx + dz * dz;
        let share = if length2 > 0.0 { (((at.x - self.from.x) * dx + (at.z - self.from.z) * dz) / length2).clamp(0.0, 1.0) } else { 0.0 };
        let off_m = (at.x - self.from.x - share * dx).hypot(at.z - self.from.z - share * dz);
        (off_m, self.begins_m + share * length2.sqrt())
    }
}

/// The way that a man has walked and the one that he has still to go, as he stands on it.
pub(super) struct Way(Vec<Stretch>);

impl Way {
    /// Of a man at `me` who has left these places behind, the latest last, and has these stops to come: one list of ways for each leg,
    /// more than one where the way forks. Of what is to come he counts the stretches that begin within `far_m` of him.
    pub(super) fn of<'a>(walked: &[Vec3], me: Vec3, to_come: impl Iterator<Item = Vec<&'a [Stop]>>, far_m: f32) -> Self {
        let mut stretches = Vec::new();
        let (mut to, mut begins_m) = (me, 0.0);
        for &from in walked.iter().rev() {
            begins_m -= from.distance_xz(to);
            stretches.push(Stretch { from, to, begins_m });
            to = from;
        }
        let mut ends = vec![(me, 0.0_f32)];
        for ways in to_come {
            let mut next_ends = Vec::new();
            for &(end, gone_m) in &ends {
                for way in &ways {
                    let (mut from, mut begins_m) = (end, gone_m);
                    for stop in way.iter() {
                        let ends_m = begins_m + from.distance_xz(stop.at);
                        // A long stretch that begins near him counts though it ends far off.
                        if begins_m <= far_m {
                            stretches.push(Stretch { from, to: stop.at, begins_m });
                        }
                        (from, begins_m) = (stop.at, ends_m);
                    }
                    next_ends.push((from, begins_m));
                }
            }
            ends = next_ends;
        }
        Self(stretches)
    }

    /// How far along the way from the man the place of it nearest to `at` is, metres; less than nothing behind him. Where the way comes
    /// back, so that two places of it are as near, the one further back.
    pub(super) fn along_m(&self, at: Vec3) -> f32 {
        let places = self.0.iter().map(|stretch| stretch.nearest(at));
        places.min_by(|one, other| one.0.total_cmp(&other.0).then(one.1.total_cmp(&other.1))).map_or(0.0, |(_, along_m)| along_m)
    }
}

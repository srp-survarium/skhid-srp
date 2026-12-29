//! One take on the free camera's millisecond clock. Positions are linear,
//! rotations follow the shorter arc. Recording and playback may run at
//! different frame rates. No engine objects are kept between frames.

use ragdoll::math::Pose;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Time(pub(super) u32);

impl Time {
    pub(super) fn since(self, start: Self) -> u32 {
        self.0.wrapping_sub(start.0)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sample {
    ms: u32,
    pose: Pose,
}

impl Default for Sample {
    fn default() -> Self {
        Self { ms: 0, pose: Pose::IDENTITY }
    }
}

pub(super) struct Path<B> {
    frames: B,
    start: Time,
    len: usize,
    spacing: u32,
}

impl<B: AsMut<[Sample]>> Path<B> {
    pub(super) fn new(mut frames: B, start: Time, pose: Pose) -> Self {
        frames.as_mut()[0] = Sample { ms: 0, pose };
        Self { frames, start, len: 1, spacing: 1 }
    }

    pub(super) fn playable(&self) -> bool {
        self.len > 1
    }

    pub(super) fn into_frames(self) -> B {
        self.frames
    }

    pub(super) fn record(&mut self, now: Time, pose: Pose) {
        let ms = now.since(self.start);
        let frames = self.frames.as_mut();
        let last = frames[self.len - 1];
        if ms < last.ms {
            return;
        }
        // Keep both ends of a pause. A later update in the same frame
        // replaces its predecessor so interpolation never divides by zero.
        if ms == last.ms || (self.len > 1 && {
            let before = frames[self.len - 2];
            last.ms - before.ms < self.spacing || (before.pose == last.pose && last.pose == pose)
        }) {
            frames[self.len - 1] = Sample { ms, pose };
            return;
        }
        // A long flight thins older samples, keeping the whole route and
        // its timing. Do not silently drop the start or stop recording.
        if self.len == frames.len() {
            for i in 1..self.len / 2 {
                frames[i] = frames[2 * i];
            }
            self.len /= 2;
            self.spacing *= 2;
        }
        frames[self.len] = Sample { ms, pose };
        self.len += 1;
    }

    /// Also report the end so the caller can draw the final frame before
    /// releasing the camera on the following tick.
    pub(super) fn at(&mut self, ms: u32) -> (Pose, bool) {
        let frames = &self.frames.as_mut()[..self.len];
        let right = frames.partition_point(|sample| sample.ms <= ms);
        let a = frames[right - 1]; // the first sample is always at zero
        let Some(b) = frames.get(right) else { return (a.pose, true) };
        let t = (ms - a.ms) as f32 / (b.ms - a.ms) as f32;
        (Pose::new(a.pose.rotation.nlerp(b.pose.rotation, t), a.pose.position.lerp(b.pose.position, t)), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ragdoll::math::{Quat, Vec3};

    fn pose(x: f32, yaw: f32) -> Pose {
        Pose::new(Quat::from_axis_angle(Vec3::Y, yaw), Vec3::new(x, 2.0, 3.0))
    }

    #[test]
    fn retimed_across_clock_wrap_and_yaw_seam() {
        let mut path = Path::new([Sample::default(); 8], Time(u32::MAX - 9), pose(0.0, 3.0));
        assert!(!path.playable());
        path.record(Time(10), pose(1.0, -3.0));
        path.record(Time(10), pose(2.0, -3.0));
        let (middle, done) = path.at(10);
        assert!(!done && path.playable());
        assert_eq!(middle.position.x, 1.0);
        assert!(middle.rotation.rotate(Vec3::Z).z < -0.999);
        assert_eq!(path.at(20), (pose(2.0, -3.0), true));
        assert_eq!(path.at(50), path.at(20));
    }

    #[test]
    fn holds_a_pause_and_retains_both_ends_of_a_long_flight() {
        let mut path = Path::new([Sample::default(); 8], Time(0), Pose::IDENTITY);
        for ms in 1..=100 {
            path.record(Time(ms), Pose::IDENTITY);
        }
        assert_eq!(path.len, 2);
        path.record(Time(110), pose(10.0, 0.0));
        assert_eq!(path.at(99).0, Pose::IDENTITY);
        for ms in 111..=5000 {
            path.record(Time(ms), pose(ms as f32, 0.0));
        }
        assert_eq!(path.at(0), (Pose::IDENTITY, false));
        assert_eq!(path.at(5000), (pose(5000.0, 0.0), true));
        assert!(path.frames[..path.len].windows(2).all(|pair| pair[0].ms < pair[1].ms));
    }
}

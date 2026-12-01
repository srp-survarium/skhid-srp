//! Two boot targets in the native end-heading frame. Inputs can interrupt a
//! transfer at any time. Evaluation has no render- or simulation-frame state.
#![forbid(unsafe_code)]

use crate::vostok::types::GameTime;
use ::ragdoll::math::{sin_cos, sqrt};
use srp_validate::world::turn::{FOOT_MS, FootStart};

#[derive(Clone, Copy)]
pub struct Transfer {
    pub time: GameTime,
    pub start: FootStart,
}

fn smooth(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

// Follow continuous winding during an extreme flick. Only the portion a
// stationary torso can absorb is held for an ordinary planted step.
fn held_angle(a: f32) -> f32 {
    let d = a.abs().to_degrees();
    let excess = (d - 94.0).max(0.0);
    (d.min(94.0) + 18.0 * excess / (18.0 + excess))
        .to_radians()
        .copysign(a)
}

impl Transfer {
    pub fn input(previous: Option<Self>, time: GameTime, delta: f32) -> Self {
        let mut start = previous.map_or_else(FootStart::default, |p| p.at(time));
        let (s, c) = sin_cos(crate::observer_turn::phase(delta));
        for (angle, offset) in start.yaw.iter_mut().zip(&mut start.offset) {
            *angle += delta;
            let limit = 32.0 * core::f32::consts::TAU;
            if angle.abs() > limit {
                *angle = limit.copysign(*angle) + crate::observer_turn::phase(*angle);
            }
            let [x, y] = *offset;
            *offset = [c * x - s * y, s * x + c * y];
        }
        Self { time, start }
    }

    pub fn at(self, time: GameTime) -> FootStart {
        let age = time.since(self.time);
        if age >= FOOT_MS {
            return FootStart::default();
        }
        let age = age as f32;
        let [left, right] = self.start.yaw;
        let extent = left.abs().max(right.abs()).to_degrees();
        let large = smooth((extent - 94.0) / 86.0);
        let delay = 270.0 - 200.0 * large;
        let duration = 600.0 + 100.0 * large;
        let leading = usize::from(left + right < 0.0);
        let fast = crate::observer_turn::remaining_turn(age / (1.0 + 0.20 * large));
        let mut result = FootStart::default();
        for i in 0..2 {
            let first = i == leading;
            // In the stock staggered rifle stance the right boot has the
            // longer arc. Give it more time on both left and right transfers.
            let split = if leading == 0 { 0.40 } else { 0.60 };
            let (begin, width) = if first {
                (0.0, split)
            } else {
                (split, 1.0 - split)
            };
            let u = smooth(((age - delay) / duration - begin) / width);
            let d = self.start.yaw[i];
            let held = held_angle(d);
            result.yaw[i] = held * (1.0 - u) + (d - held) * fast;
            // Rotate the legs around a point halfway from the root to the
            // midpoint between the boots. Move this pivot along its chord.
            // Rebase the carried offset on each input so a reversal is continuous.
            let fraction = if d.abs() > 1e-6 {
                result.yaw[i] / d
            } else {
                1.0 - smooth(age / 270.0)
            };
            let mut off = self.start.offset[i].map(|c| c * fraction);
            if large > 0.0 {
                let (s0, c0) = sin_cos(crate::observer_turn::phase(d));
                let (st, ct) = sin_cos(crate::observer_turn::phase(result.yaw[i]));
                off[0] += 0.5 * large * (1.0 + (c0 - 1.0) * fraction - ct);
                off[1] += 0.5 * large * (s0 * fraction - st);
            }
            let scale = 1.0 / sqrt(off[0] * off[0] + off[1] * off[1]).max(1.0);
            result.offset[i] = off.map(|c| c * scale);
            let lift = 4.0 * u * (1.0 - u) * smooth(d.abs().to_degrees() / 45.0);
            let initial = self.start.lift[i] * (1.0 - smooth(age / 90.0));
            result.lift[i] = initial + (1.0 - initial) * lift;
        }
        result
    }
}

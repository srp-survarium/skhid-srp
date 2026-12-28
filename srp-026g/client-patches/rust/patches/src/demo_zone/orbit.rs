//! Three orbiting negative lights. Their common depth cube belongs to the engine.
//! Only one fixed lamp is needed. The dark wake is transported in a local 3D grid.
//! See docs/notes/anomaly-optics.md for the orbit and the light transport model.

use super::{Own, Shown, level, own};
use crate::vostok::Thread;
use crate::vostok::demo_zone::{Layer, Onto, Painting, Program, Seen, View};

const HALF4: u32 = 10;
const PERIOD: f32 = 8.4;

/// First quarter of the Chenciner-Montgomery choreography, every 1/24 of its period.
/// Positions and derivatives per interval, obtained by velocity Verlet, 24576 steps
/// per orbit of 6.32591398, starting with Heggie (2000), figure 1, body 3.
/// End conditions use exact symmetries so the motion is smooth across the joins.
const QUARTER: [[f32; 4]; 7] = [
    [0.0, 0.0, 0.2457637, 0.2279257],
    [0.25480813, 0.21481678, 0.27099424, 0.18764209],
    [0.5405085, 0.34526333, 0.2891792, 0.06157351],
    [0.8007236, 0.337937, 0.21849754, -0.06480021],
    [0.9700044, 0.24308762, 0.12288187, -0.11396282],
    [1.0555317, 0.12312027, 0.05249674, -0.12284181],
    [1.0810171, 0.0, 0.0, -0.12314696],
];

fn path(phase: f32) -> [f32; 2] {
    let (x, t) = if phase >= 12.0 { (-1.0, phase - 12.0) } else { (1.0, phase) };
    let (y, t) = if t > 6.0 { (-1.0, 12.0 - t) } else { (1.0, t) };
    let i = (t as usize).min(5);
    let (a, b) = (QUARTER[i], QUARTER[i + 1]);
    let u = t - i as f32;
    let v = 1.0 - u;
    let cubic = |k: usize| {
        a[k] * v * v * (1.0 + 2.0 * u) + b[k] * u * u * (1.0 + 2.0 * v) + u * v * (v * a[k + 2] - u * b[k + 2])
    };
    [x * cubic(0), y * cubic(1)]
}

/// The orbital plane stays where it was when the zone was placed.
struct Plane {
    centre: [f32; 3],
    radius: f32,
    forward: [f32; 3],
    start: f32,
}

impl Plane {
    fn positions(&self, now: f32) -> [[f32; 4]; 3] {
        let turns = (now - self.start).max(0.0) / PERIOD;
        let phase = (turns - turns as u32 as f32) * 24.0;
        let [fx, _, fz] = self.forward;
        core::array::from_fn(|i| {
            let at = phase + 8.0 * i as f32;
            let [x, y] = path(if at >= 24.0 { at - 24.0 } else { at });
            [0.38 * fz * x + 0.304 * fx * y, 0.228 * y - 0.038, -0.38 * fx * x + 0.304 * fz * y, 0.0]
        })
    }
}

pub(super) struct Orbit {
    scatter: Program,
    /// Draw the diffraction pattern once, then release its generator.
    prepare: Option<Program>,
    pattern: Layer,
    plane: Option<Plane>,
}

impl Orbit {
    pub(super) fn make(thread: &Thread) -> Option<Self> {
        Some(Self {
            scatter: Program::make(thread, include_bytes!("orbit_air.ps.dxbc"))?,
            prepare: Some(Program::make(thread, include_bytes!("orbit_spot.ps.dxbc"))?),
            pattern: Layer::make(thread, [256, 3 * 64], HALF4)?,
            plane: None,
        })
    }

    pub(super) fn own(&mut self, shown: &Shown, seen: &Seen) -> Own {
        let plane = self.plane.take().filter(|p| p.centre == shown.centre && p.radius == shown.radius && p.start <= seen.time);
        let plane = self.plane.insert(plane.unwrap_or_else(|| {
            let aim = level(seen.look());
            let forward = if aim[1] == 0.0 { aim } else { [0.0, 0.0, 1.0] };
            Plane { centre: shown.centre, radius: shown.radius, forward, start: seen.time }
        }));
        let [a, b, c] = plane.positions(seen.time);
        own(&[[0.0; 4], a, b, c])
    }

    pub(super) fn air(&mut self, painting: &Painting<'_>, field: View<'_>) {
        if let Some(prepare) = self.prepare.take() {
            painting.draw(&prepare, Onto::Layer(&self.pattern), &[]);
        }
        painting.draw(&self.scatter, Onto::Picture, &[field, self.pattern.view()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_is_periodic_weighted_about_its_centre_and_inside_the_grid() {
        let plane = Plane { centre: [0.0; 3], radius: 8.0, forward: [0.0, 0.0, 1.0], start: 0.0 };
        for i in 0..240 {
            let now = PERIOD * i as f32 / 240.0;
            let points = plane.positions(now);
            for (here, later) in points.iter().zip(plane.positions(now + PERIOD)) {
                let [x, y, z, _] = *here;
                assert!(x * x + y * y + z * z < 0.45);
                assert!(here.iter().zip(later).all(|(a, b)| (a - b).abs() < 0.00001));
            }
            for (k, centre) in [0.0, -0.038, 0.0].into_iter().enumerate() {
                let sum: f32 = points.iter().map(|p| p[k] - centre).sum();
                assert!(sum.abs() < 0.0005);
            }
        }
    }
}

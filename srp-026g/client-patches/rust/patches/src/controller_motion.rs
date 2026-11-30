//! Retail 0.69 movement rows are three columns across the map and three rows
//! from forward to backward. The selector supplies a clip index, not the row.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, movement};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ratios {
    pub desired: f32,
    pub minimum: f32,
}

#[derive(Clone, Copy)]
pub struct Speeds([[Option<Ratios>; 9]; 5]);

impl Speeds {
    pub fn from_rows(rows: [[[f32; 9]; 3]; 5]) -> Option<Self> {
        let mut gaits = [[None; 9]; 5];
        for (gait, [base, desired, minimum]) in gaits.iter_mut().zip(rows) {
            for (i, cell) in gait.iter_mut().enumerate() {
                let (b, d, m) = (base[i], desired[i], minimum[i]);
                if b == 0.0 && d == 0.0 && m == 0.0 { continue; }
                if !(b.is_finite() && d.is_finite() && m.is_finite() && b > 0.0 && d >= m && m >= 0.0) {
                    return None;
                }
                *cell = Some(Ratios { desired: d / b, minimum: m / b });
            }
        }
        Some(Self(gaits))
    }

    pub fn select(&self, posture: u32, motion: u32, clip: u32, aimed: bool) -> Option<Ratios> {
        if motion == 3 {
            // The three sprint base pairs are forward, forward-right, forward-left.
            let cell = match clip { 0 => 1, 2 => 2, 4 => 0, _ => return None };
            return self.0[4][cell];
        }
        let gait = match (posture, aimed) {
            (0, false) => 0, (0, true) => 1, (1, false) => 2, (1, true) => 3, _ => return None,
        };
        // Movement and its fire variant share a speed. Both builds' direction
        // order is clockwise from forward. 0.26 has six clips per direction.
        let cell = match clip {
            6 | 7 => 1, 12 | 13 => 2, 18 | 19 => 5, 24 | 25 => 8,
            30 | 31 => 7, 36 | 37 => 6, 42 | 43 => 3, 48 | 49 => 0, _ => return None,
        };
        self.0[gait][cell]
    }
}

pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movement::load_controller_speeds(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_and_firing_role_use_the_same_donor_cell() {
        let rows = core::array::from_fn(|gait| {
            [[1.0; 9], core::array::from_fn(|cell| (gait * 10 + cell + 1) as f32), [0.0; 9]]
        });
        let speeds = Speeds::from_rows(rows).unwrap();
        for (gait, posture, aimed) in [(0, 0, false), (1, 0, true), (2, 1, false), (3, 1, true)] {
            for (dir, cell) in [1, 2, 5, 8, 7, 6, 3, 0].into_iter().enumerate() {
                for role in [0, 1] {
                    assert_eq!(speeds.select(posture, 2, 6 * (dir as u32 + 1) + role, aimed).unwrap().desired,
                               (10 * gait + cell + 1) as f32);
                }
            }
        }
        for (clip, expected) in [(0, 42.0), (2, 43.0), (4, 41.0)] {
            assert_eq!(speeds.select(0, 3, clip, false).unwrap().desired, expected);
        }
        assert_eq!(speeds.select(0, 2, 0, false), None);
    }
}

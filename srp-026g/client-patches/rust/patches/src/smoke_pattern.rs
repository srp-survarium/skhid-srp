//! Patch 432. A stable layout for the 5 + 50 smoke grenade cards.
//! Work in local space. The native code still allocates the particles,
//! runs every initializer and applies the grenade's transform and timing.
#![forbid(unsafe_code)]

use core::f32::consts::TAU;

use crate::vostok::{Context, Flow, NoExit, smoke_card};

#[derive(Clone, Copy)]
pub(crate) enum Burst {
    Centre,
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Card {
    pub(crate) centre: [f32; 3],
    pub(crate) side: f32,
    pub(crate) radians: f32,
    pub(crate) turns_per_second: f32,
    pub(crate) seed: u32,
}

impl Burst {
    pub(crate) fn card(self, slot: u32) -> Option<Card> {
        let count = match self {
            Self::Centre => 5,
            Self::Body => 50,
        };
        if slot >= count {
            return None;
        }
        // Visit the inside and outside early even if the particle pool fills.
        // 17 is coprime to both counts. Take one midpoint per interval, with
        // different permutations for height, size, angle and spin.
        let i = (17 * slot) % count;
        let fraction = |bin: u32| ((bin % count) as f32 + 0.5) / count as f32;
        let u = fraction(i);
        let (radius, y, side) = match self {
            Self::Centre => {
                let v = fraction(3 * i);
                (0.75 * u, 0.15 + 0.9 * v, 3.06125 + 2.86136 * v)
            }
            Self::Body => {
                // Spread the outer rings slightly. The tallest cards sit
                // over the core, with more vertical variation at the edge.
                let radius = 8.0 * u * (1.0 + 0.25 * (1.0 - u));
                let y = 2.5 - 0.9 * u + (fraction(41 * i + 38) - 0.5) * u;
                (radius, y, 3.622333 + 2.951778 * fraction(49 * i + 15))
            }
        };
        // One golden angle per step, with at most 49 steps at birth.
        let (mut x, mut z) = (radius, 0.0);
        const COS: f32 = -0.737_368_9;
        const SIN: f32 = 0.675_490_3;
        for _ in 0..i {
            (x, z) = (x * COS - z * SIN, x * SIN + z * COS);
        }
        Some(Card {
            centre: [x, y, z],
            side,
            radians: TAU * fraction(31 * i + 1),
            turns_per_second: -0.051 + 0.110 * fraction(23 * i + 4),
            seed: count + i,
        })
    }
}

pub fn on_card_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    smoke_card::arrange(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_patterns_fit_their_authored_domains_and_size_ranges() {
        for (burst, count) in [(Burst::Centre, 5), (Burst::Body, 50)] {
            for i in 0..count {
                let c = burst.card(i).unwrap();
                let [x, y, z] = c.centre;
                let horizontal = x * x + z * z;
                match burst {
                    Burst::Centre => {
                        assert!(horizontal + (y - 0.5) * (y - 0.5) <= 1.0);
                        assert!((3.061..5.923).contains(&c.side));
                    }
                    Burst::Body => {
                        assert!(horizontal <= 64.0 && (0.5..=2.5).contains(&y));
                        assert!((3.622..6.575).contains(&c.side));
                    }
                }
                assert!((0.0..TAU).contains(&c.radians));
                assert!((-0.052..0.060).contains(&c.turns_per_second));
                for j in 0..i {
                    let other = burst.card(j).unwrap();
                    assert_ne!(other.centre, c.centre);
                    assert_ne!(other.seed, c.seed);
                }
                assert_eq!(burst.card(i), Some(c));
            }
            assert_eq!(burst.card(count), None);
            assert_eq!(burst.card(u32::MAX), None);
        }
    }
}

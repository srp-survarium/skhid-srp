//! Patch 432. A stable layout for the 5 + 50 smoke grenade cards.
//! Work in local space. The native code still allocates the particles,
//! runs every initializer and applies the grenade's transform and timing.
#![forbid(unsafe_code)]

use core::f32::consts::TAU;
use ragdoll::math::{Vec3, clamp};

use crate::vostok::{Context, Flow, NoExit, smoke_card};

#[derive(Clone, Copy)]
pub(crate) enum Burst {
    Centre,
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Card {
    index: usize,
    pub(crate) centre: [f32; 3],
    pub(crate) side: f32,
    pub(crate) radians: f32,
    pub(crate) turns_per_second: f32,
    pub(crate) seed: u32,
}

impl Burst {
    fn count(self) -> u32 {
        match self {
            Self::Centre => CENTRE as u32,
            Self::Body => BODY as u32,
        }
    }

    pub(crate) fn card(self, slot: u32) -> Option<Card> {
        let count = self.count();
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
        let index = slot as usize + match self {
            Self::Centre => 0,
            Self::Body => CENTRE,
        };
        Some(Card {
            index,
            centre: [x, y, z],
            side,
            radians: TAU * fraction(31 * i + 1),
            turns_per_second: -0.051 + 0.110 * fraction(23 * i + 4),
            seed: count + i,
        })
    }
}

/// A clear path keeps the precise original float3. A blocked one rounds
/// toward the start of the final segment with a resolution under 0.13 mm.
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    scale: [u16; CARDS],
    raised: u64,
}

const CENTRE: usize = 5;
const BODY: usize = 50;
const CARDS: usize = CENTRE + BODY;
const FULL: u16 = u16::MAX;
const CLEARANCE: f32 = 0.08;
// Let smoke climb out of a rut without moving the blast or the target.
const RISE: f32 = 0.5;

enum Path {
    Clear,
    Blocked { contact: f32, stop: f32 },
    Invalid,
}

fn trace_segment(start: Vec3, span: Vec3, hit: &mut impl FnMut([f32; 3], [f32; 3], f32) -> Option<[f32; 3]>) -> Path {
    let length = span.length();
    let Some(dir) = span.direction() else { return Path::Invalid };
    let Some([x, y, z]) = hit([start.x, start.y, start.z], [dir.x, dir.y, dir.z], length) else {
        return Path::Clear;
    };
    let distance = (Vec3::new(x, y, z) - start).dot(dir);
    if !(0.0..=length + 0.001).contains(&distance) {
        return Path::Invalid;
    }
    Path::Blocked { contact: distance / length, stop: clamp((distance - CLEARANCE) / length, 0.0, 1.0) }
}

impl Layout {
    /// Only the game's thread traces rays. Pass the particle thread a
    /// value, independent of the lifetimes of the player and the world.
    pub(crate) fn trace(origin: [f32; 3], mut hit: impl FnMut([f32; 3], [f32; 3], f32) -> Option<[f32; 3]>) -> Option<Self> {
        let vec = |[x, y, z]: [f32; 3]| Vec3::new(x, y, z);
        let from = vec(origin);
        if !from.is_finite() {
            return None;
        }
        let mut layout = Self { scale: [FULL; CARDS], raised: 0 };
        let mut headroom = None;
        let rise = Vec3::Y * RISE;
        for burst in [Burst::Centre, Burst::Body] {
            for i in 0..burst.count() {
                let card = burst.card(i)?;
                let target = vec(card.centre);
                let Path::Blocked { contact, mut stop } = trace_segment(from, target, &mut hit) else { continue };
                // Only low hits on the spreading burst need a second route.
                // Check the shared upward leg once, including head clearance.
                if matches!(burst, Burst::Body) && target.y * contact <= RISE
                    && *headroom.get_or_insert_with(|| hit(origin, [0., 1., 0.], RISE + CLEARANCE).is_none())
                {
                    // Both routes end at the same card. Their fractions measure
                    // the same horizontal progress. Keep the direct stop unless
                    // we can get past the first obstruction with clearance.
                    match trace_segment(from + rise, target - rise, &mut hit) {
                        Path::Clear => continue,
                        Path::Blocked { stop: farther, .. } if farther > contact => {
                            layout.raised |= 1 << card.index;
                            stop = farther;
                        }
                        _ => {}
                    }
                }
                layout.scale[card.index] = (stop * f32::from(FULL)) as u16;
            }
        }
        layout.scale.iter().any(|&v| v < FULL).then_some(layout)
    }

    fn apply(&self, card: &mut Card) {
        let scale = self.scale[card.index];
        if scale != FULL {
            let fraction = f32::from(scale) / f32::from(FULL);
            card.centre = card.centre.map(|v| v * fraction);
            if self.raised & (1 << card.index) != 0 {
                card.centre[1] += RISE * (1.0 - fraction);
            }
        }
    }
}

/// A grenade owns each playing system until destruction. Keep only the
/// obstructed layouts, replacing an instance at replay and forgetting it
/// on destruction. No engine call takes place under this table's lock.
pub(crate) struct Layouts<Key> {
    entries: [Option<(Key, Layout)>; 32],
    next: usize,
}

impl<Key: Eq + Copy> Layouts<Key> {
    pub(crate) const fn new() -> Self {
        Self { entries: [None; 32], next: 0 }
    }

    pub(crate) fn replace(&mut self, key: Key, layout: Option<Layout>) {
        if let Some(slot) = self.entries.iter_mut().find(|e| e.is_some_and(|(k, _)| k == key)) {
            *slot = layout.map(|l| (key, l));
        } else if let Some(layout) = layout {
            // Prefer a free slot. When full, rotate through the table.
            // A displaced instance falls back to its unmodified pattern.
            let index = self.entries.iter().position(Option::is_none).unwrap_or(self.next);
            self.entries[index] = Some((key, layout));
            self.next = (index + 1) % self.entries.len();
        }
    }

    pub(crate) fn apply(&self, key: Key, card: &mut Card) {
        if let Some((_, layout)) = self.entries.iter().flatten().find(|(k, _)| *k == key) {
            layout.apply(card);
        }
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

    #[test]
    fn a_shallow_rut_recovers_the_outer_ring_only_with_headroom() {
        // Two 20 cm high lips at x = ±35 cm, with an optional low overhang
        // directly above the grenade. All 16 affected body cards share one
        // headroom check. An invalid reply on the raised leg must fail closed.
        for (roof, bad_hit) in [(false, false), (true, false), (false, true)] {
            let mut up = 0;
            let mut retries = 0;
            let layout = Layout::trace([0.; 3], |start, dir, len| {
                if dir == [0., 1., 0.] {
                    up += 1;
                    return roof.then_some([0., 0.3, 0.]);
                }
                if start[1] > 0. {
                    retries += 1;
                    return bad_hit.then_some([f32::NAN; 3]);
                }
                let distance = 0.35 / dir[0].abs();
                (distance <= len && dir[1] * distance <= 0.2).then(|| dir.map(|x| x * distance))
            });
            assert_eq!(up, 1);
            assert_eq!(retries, if roof { 0 } else { 16 });
            let mut beyond_four = 0;
            for slot in 0..Burst::Body.count() {
                let mut card = Burst::Body.card(slot).unwrap();
                let original = card;
                if let Some(layout) = layout {
                    layout.apply(&mut card);
                }
                if !roof && !bad_hit {
                    assert_eq!(card, original);
                }
                let [x, _, z] = card.centre;
                beyond_four += usize::from(x * x + z * z > 16.0);
            }
            assert_eq!(beyond_four, if roof || bad_hit { 12 } else { 28 });
        }
    }

    #[test]
    fn clear_and_blocked_rays_and_reused_instances() {
        let mut layouts = Layouts::new();
        assert!(Layout::trace([0.; 3], |_, _, _| None).is_none());
        assert!(Layout::trace([f32::NAN; 3], |_, _, _| unreachable!()).is_none());
        let mut n = 0;
        let half = Layout::trace([0.; 3], |_, dir, len| {
            n += 1;
            Some(dir.map(|c| c * len * 0.5))
        });
        assert_eq!(n, CARDS);
        let close = Layout::trace([0.; 3], |_, _, _| Some([0.; 3]));
        let original = Burst::Body.card(6).unwrap();
        let card = |layouts: &Layouts<u8>, id| {
            let mut c = original;
            layouts.apply(id, &mut c);
            c
        };
        layouts.replace(1, half);
        layouts.replace(2, close);
        let short = card(&layouts, 1);
        assert!(short.centre[1] > 0.0 && short.centre[1] < original.centre[1] * 0.5);
        assert_eq!(short.side, original.side);
        assert_eq!(card(&layouts, 2).centre, [0.; 3]);
        assert_eq!(card(&layouts, 3), original);
        layouts.replace(1, close);
        assert_eq!(card(&layouts, 1), card(&layouts, 2));
        layouts.replace(1, None);
        assert_eq!(card(&layouts, 1), original);
        assert_eq!(card(&layouts, 2).centre, [0.; 3]);
        for id in 3..=100 {
            layouts.replace(id, half);
            assert_eq!(card(&layouts, id), short);
        }
        assert_eq!(card(&layouts, 2), original);
    }
}

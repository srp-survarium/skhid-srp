//! Where a battery appears: one of the map's points (its battery search
//! spawners, [`crate::Spawners`], else Free for all's points), drawn from the
//! match's seed among those nobody stands near.

use crate::time::Time;

/// A point a battery may appear at: a spawner ([`crate::Spawner::point`]),
/// or the respawn rule's team-2 point's position and its enemy radius (20 m
/// on every Free for all map).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub position: [f32; 3],
    pub radius: f32,
}

/// The squared distance, summed x, y, z in this order: single precision
/// subtractions, products and sums, rounded alike in every game.
fn distance_squared(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// A wrapping u32 mix (patch 142's): the seed, the time and the battery.
fn mix(seed: u32, now: Time, battery: u8) -> u32 {
    const BATTERY_MIX: u32 = 0x9e37 << 16 | 0x79b9;
    const MIX_A: u32 = 0x7feb << 16 | 0x352d;
    const MIX_B: u32 = 0x846c << 16 | 0xa68b;
    let mut mixed = seed ^ now.ms().wrapping_add(u32::from(battery).wrapping_add(1).wrapping_mul(BATTERY_MIX));
    mixed = (mixed ^ (mixed >> 16)).wrapping_mul(MIX_A);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(MIX_B);
    mixed ^ (mixed >> 16)
}

/// The point battery `battery` appears at `now`: among the points with
/// nothing of `near` (living players, the lying batteries, a returning one
/// where it lies) inside their radius, in map order, the seed's draw; any
/// point when none is clear; none without points.
pub fn choose(points: &[Point], near: &[[f32; 3]], seed: u32, now: Time, battery: u8) -> Option<usize> {
    let clear = |point: &Point| near.iter().all(|&at| distance_squared(point.position, at) >= point.radius * point.radius);
    let pool = points.iter().filter(|point| clear(point)).count();
    let draw = mix(seed, now, battery) as usize;
    if pool == 0 {
        return (!points.is_empty()).then(|| draw % points.len());
    }
    let nth = draw % pool;
    points.iter().enumerate().filter(|(_, point)| clear(point)).nth(nth).map(|(index, _)| index)
}

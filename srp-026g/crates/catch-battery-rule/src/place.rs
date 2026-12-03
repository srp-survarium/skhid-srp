//! Where an artefact appears: one of the map's places (`mode.catch_battery.spawners`), drawn from
//! the match's seed among those nobody stands near.

use artefact_hunt_rule::Position;

use crate::time::Time;

/// How near a living player or another lying artefact keeps a place from being drawn, mm: Free
/// for all's points' enemy radius on every map.
pub const CLEAR_MM: u32 = 20_000;

/// A wrapping u32 mix (patch 142's): the seed, the time and the artefact.
fn mix(seed: u32, now: Time, artefact: u8) -> u32 {
    const ARTEFACT_MIX: u32 = 0x9e37 << 16 | 0x79b9;
    const MIX_A: u32 = 0x7feb << 16 | 0x352d;
    const MIX_B: u32 = 0x846c << 16 | 0xa68b;
    let mut mixed = seed ^ now.ms().wrapping_add(u32::from(artefact).wrapping_add(1).wrapping_mul(ARTEFACT_MIX));
    mixed = (mixed ^ (mixed >> 16)).wrapping_mul(MIX_A);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(MIX_B);
    mixed ^ (mixed >> 16)
}

/// The place artefact `artefact` appears at `now`: among the places with nothing of `near` (living
/// players, the lying artefacts, a returning one where it lies) within [`CLEAR_MM`], in the map's
/// order, the seed's draw; any place when none is clear; none without places.
pub fn choose(points: &[Position], near: &[Position], seed: u32, now: Time, artefact: u8) -> Option<usize> {
    let clear = |point: &Position| near.iter().all(|&at| point.distance(at) >= CLEAR_MM);
    let pool = points.iter().filter(|point| clear(point)).count();
    let draw = mix(seed, now, artefact) as usize;
    if pool == 0 {
        return (!points.is_empty()).then(|| draw % points.len());
    }
    let nth = draw % pool;
    points.iter().enumerate().filter(|(_, point)| clear(point)).nth(nth).map(|(index, _)| index)
}

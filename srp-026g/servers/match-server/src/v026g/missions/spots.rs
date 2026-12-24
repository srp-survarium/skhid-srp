//! Where a man stands when others have the same point: each has a spot of his own.

use mapdata::{Vec3, World};

use super::unseen::walks;

/// In metres from the point. A man stands still a metre before his spot, and from the nearer ring he holds up nobody who
/// comes in at the point ([`super::entries::APART`]).
const RINGS: [f32; 2] = [3.0, 5.0];
/// So many spots lie evenly on a ring.
const ROUND: u8 = 8;

/// The spots round a point to which a man can walk straight from it, the nearer ones first.
pub(crate) fn round(map: &World, point: Vec3) -> Vec<Vec3> {
    let ways = RINGS.iter().flat_map(|&metres| (0..ROUND).map(move |way| (metres, way)));
    let spots = ways.filter_map(|(metres, way)| {
        let (z, x) = (std::f32::consts::TAU * f32::from(way) / f32::from(ROUND)).sin_cos();
        walks(map, point, Vec3::new(x, 0.0, z), metres)
    });
    spots.collect()
}

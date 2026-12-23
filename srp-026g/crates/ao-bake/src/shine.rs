//! The map's own light, as the faces a ray meets have it: the lamps and the sun by `lights.rs`, and the sky's for the rays
//! that leave the map. It is what bounces; a surface's direct light is the game's, drawn for each pixel.

use crate::bvh::Bvh;
use crate::lights::{Kind, Light, Lights, Rgb, Source, Sum, Surface};
use crate::look::{ENDLESS, OFF};
use crate::math::Vec3;
use crate::sky::Sky;

/// What a face mirrors seen straight on, as most materials have it: not sent back as diffuse light.
pub const MIRRORS: f32 = 0.04;

/// The sky's light by the direction it is seen in: a square of `side` texels, the upper half's directions in its middle
/// diamond and the lower half's folded out to its corners.
#[derive(Clone, Debug)]
pub struct SkyMap {
    side: usize,
    texels: Vec<Vec3>,
}

impl SkyMap {
    /// Of what `of` says of the directions in each texel, the mean of `PLACES` by `PLACES` places in it.
    pub fn new(side: usize, of: impl Fn(Vec3) -> Rgb) -> Self {
        const PLACES: usize = 4;
        let place = |at: usize, part: usize| {
            (at as f32 + (part as f32 + 0.5) / PLACES as f32) / side as f32 * 2.0 - 1.0
        };
        let along = |x: f32, z: f32| {
            let y = 1.0 - x.abs() - z.abs();
            let [x, z] = if y < 0.0 { folded([x, z]) } else { [x, z] };
            let away = Vec3::new(x, y, z);
            Vec3::from_array(of(away * (1.0 / away.dot(away).sqrt())))
        };
        let texel = |index: usize| {
            (0..PLACES * PLACES).fold(Vec3::default(), |sum, part| {
                let x = place(index % side, part % PLACES);
                let z = place(index / side, part / PLACES);
                sum + along(x, z) * (1.0 / (PLACES * PLACES) as f32)
            })
        };
        Self {
            side,
            texels: (0..side * side).map(texel).collect(),
        }
    }

    pub fn side(&self) -> usize {
        self.side
    }

    pub fn texels(&self) -> &[Vec3] {
        &self.texels
    }

    /// The light that comes against `direction`.
    pub fn along(&self, direction: Vec3) -> Vec3 {
        let size = direction.x.abs() + direction.y.abs() + direction.z.abs();
        let at = [direction.x / size, direction.z / size];
        let at = if direction.y < 0.0 { folded(at) } else { at };
        let texel = |at: f32| (((at * 0.5 + 0.5) * self.side as f32) as usize).min(self.side - 1);
        self.texels[texel(at[1]) * self.side + texel(at[0])]
    }
}

/// The place of the lower half's direction over the diamond's edge, and back.
fn folded([x, z]: [f32; 2]) -> [f32; 2] {
    let side = |of: f32| if of < 0.0 { -1.0 } else { 1.0 };
    [(1.0 - z.abs()) * side(x), (1.0 - x.abs()) * side(z)]
}

/// What shines in a map.
#[derive(Clone, Debug)]
pub struct Shine {
    /// Its lamps and its sun.
    pub lamps: Vec<Source>,
    pub sum: Sum,
    pub sky: SkyMap,
}

impl Shine {
    /// A map's. Its lamps that break shine too, as in a new game.
    pub fn of(lights: &Lights, sky: &Sky) -> Self {
        let lamp =
            |source: &&Source| matches!(source.kind, Kind::Point(_) | Kind::Spot(_) | Kind::Sun(_));
        Self {
            lamps: lights.sources.iter().filter(lamp).cloned().collect(),
            sum: lights.sum,
            // A texel is some 1.5 degrees wide: 256 directions a point are 10 apart.
            sky: SkyMap::new(128, |direction| sky.at(direction)),
        }
    }

    /// A map with no light of its own.
    pub fn none() -> Self {
        Self {
            lamps: Vec::new(),
            sum: Sum::Plain,
            sky: SkyMap::new(1, |_| [0.0; 3]),
        }
    }

    /// The light of the lamps and the sun on a face at `at`, on the side of `normal`.
    pub fn on(&self, bvh: &Bvh, at: Vec3, normal: Vec3) -> Vec3 {
        let surface = Surface {
            point: at,
            normal,
            f0: MIRRORS,
        };
        let (mut rest, mut sun) = (Vec3::default(), Vec3::default());
        for lamp in &self.lamps {
            let Light::Adds(light) = lamp.at(&surface) else {
                continue;
            };
            let shadow = lamp.shadow(at).filter(|shadow| {
                bvh.any(at + normal * OFF, shadow.toward, shadow.reach.min(ENDLESS))
            });
            let light = Vec3::from_array(light) * shadow.map_or(1.0, |shadow| shadow.passes);
            if matches!(lamp.kind, Kind::Sun(_)) {
                sun = sun + light;
            } else {
                rest = rest + light;
            }
        }
        Vec3::from_array(self.sum.of(rest.array(), sun.array(), 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_is_read_where_it_was_written() {
        let sky = SkyMap::new(64, |direction| direction.array());
        for at in 0..500 {
            let turn = at as f32 * 2.4;
            let y = (at as f32 + 0.5) / 250.0 - 1.0;
            let across = (1.0 - y * y).sqrt();
            let direction = Vec3::new(across * turn.cos(), y, across * turn.sin());
            let read = sky.along(direction);
            // A mean of directions is shorter than they are.
            let cosine = read.dot(direction) / read.dot(read).sqrt();
            assert!(cosine > 0.998, "{direction:?} {read:?}");
        }
    }
}

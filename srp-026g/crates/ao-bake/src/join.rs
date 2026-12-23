//! What a coarse texel holds of the map's own light: what the ambient light the game draws there is multiplied by, beside
//! the received share.
//!
//! The probes' pictures already have the lamps and the sun in them, at a level the map's authors chose for each probe, so
//! the traced light is never added to theirs.

use crate::lights::{AmbientAt, Lights, Surface};
use crate::look::{Point, View};
use crate::math::Vec3;
use crate::shine::MIRRORS;

/// How the map's own light is joined to the game's.
#[derive(Clone, Copy, Debug)]
pub enum Join<'a> {
    /// The probes' light spread anew: times the traced light over its mean on what the probe lights. A probe gives a floor
    /// another light than a ceiling, and so does the traced light: the mean is of the surfaces that face the same way. A
    /// room lit evenly stays as it was.
    Spread(&'a Means),
    /// The traced light in place of the game's: over what the game draws there.
    Alone,
}

impl Join<'_> {
    /// What the texel at `at`, with this normal, holds of the light `there` is; `None`: nothing to compare it with.
    pub fn holds(&self, lights: &Lights, at: Vec3, normal: Vec3, there: Vec3) -> Option<Vec3> {
        let ambient = lights.ambient(&surface(at, normal));
        let over = match self {
            Self::Spread(means) => means.at(&shares(&ambient, lights), normal)?,
            Self::Alone => Vec3::from_array(ambient.light) * (1.0 / (1.0 - MIRRORS)),
        };
        let (there, over) = (there.array(), over.array());
        over.iter()
            .all(|&over| over > 0.0)
            .then(|| Vec3::from_array(std::array::from_fn(|i| there[i] / over[i])))
    }
}

/// The part of a point's light that is each probe's, by its place in the list, and after them the part that is none's.
fn shares(ambient: &AmbientAt, lights: &Lights) -> Vec<(usize, f32)> {
    let mut shares = ambient.probes.clone();
    if ambient.rest > 0.0 {
        shares.push((lights.probes.len(), ambient.rest));
    }
    shares
}

fn surface(point: Vec3, normal: Vec3) -> Surface {
    Surface {
        point,
        normal,
        f0: MIRRORS,
    }
}

/// The traced light's means on what each probe lights, by the six ways a surface can face.
#[derive(Clone, Debug)]
pub struct Means(Vec<[Mean; 6]>);

/// Of the light a surface gets, by the share it receives of an even one.
#[derive(Clone, Copy, Debug, Default)]
struct Mean {
    light: Vec3,
    received: f32,
}

/// The three of the six ways (+x, -x, +y, -y, +z, -z) a unit normal is made of, with its shares.
fn ways(normal: Vec3) -> [(usize, f32); 3] {
    let normal = normal.array();
    std::array::from_fn(|axis| {
        let part = normal[axis];
        (2 * axis + usize::from(part < 0.0), part * part)
    })
}

impl Means {
    /// Of what the points see.
    pub fn of(lights: &Lights, points: &[Point], views: &[View]) -> Self {
        let mut means = Self::new(lights.probes.len());
        for (point, view) in points.iter().zip(views) {
            let ambient = lights.ambient(&surface(point.at, point.normal));
            means.add(&shares(&ambient, lights), point.normal, view);
        }
        means
    }

    /// For the shares of a map with `probes` of them.
    fn new(probes: usize) -> Self {
        Self(vec![Default::default(); probes + 1])
    }

    /// Counts what a point of a surface sees.
    fn add(&mut self, shares: &[(usize, f32)], normal: Vec3, view: &View) {
        for &(probe, share) in shares {
            for (way, part) in ways(normal) {
                let mean = &mut self.0[probe][way];
                mean.light = mean.light + view.shine * (share * part);
                mean.received += view.light * share * part;
            }
        }
    }

    /// The mean light of a surface of this normal, of the probes that light it by their shares; `None` where no point was
    /// counted.
    fn at(&self, shares: &[(usize, f32)], normal: Vec3) -> Option<Vec3> {
        let (mut sum, mut whole) = (Vec3::default(), 0.0);
        for &(probe, share) in shares {
            for (way, part) in ways(normal) {
                let mean = self.0[probe][way];
                if mean.received > 0.0 {
                    let share = share * part;
                    sum = sum + mean.light * (share / mean.received);
                    whole += share;
                }
            }
        }
        (whole > 0.0).then(|| sum * (1.0 / whole))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::Rgb;

    fn view(light: f32, shine: Rgb) -> View {
        View {
            light,
            shine: Vec3::from_array(shine),
            ..View::default()
        }
    }

    const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

    #[test]
    fn a_room_lit_evenly_has_the_light_of_each_of_its_points() {
        let mut means = Means::new(1);
        for light in [1.0, 0.5, 0.1] {
            // The floor's light is twice the ceiling's.
            means.add(
                &[(0, 1.0)],
                UP,
                &view(light, [2.0 * light, light, 0.5 * light]),
            );
            means.add(
                &[(0, 1.0)],
                UP * -1.0,
                &view(light, [light, 0.5 * light, 0.25 * light]),
            );
        }
        assert_eq!(means.at(&[(0, 1.0)], UP), Some(Vec3::new(2.0, 1.0, 0.5)));
        assert_eq!(
            means.at(&[(0, 1.0)], UP * -1.0),
            Some(Vec3::new(1.0, 0.5, 0.25))
        );
        // No wall was seen, and nothing outside the probe.
        assert_eq!(means.at(&[(0, 1.0)], Vec3::new(1.0, 0.0, 0.0)), None);
        assert_eq!(means.at(&[(1, 1.0)], UP), None);
    }

    #[test]
    fn between_two_probes_the_mean_goes_over_from_one_to_the_other() {
        let mut means = Means::new(2);
        means.add(&[(0, 1.0)], UP, &view(1.0, [1.0; 3]));
        means.add(&[(1, 1.0)], UP, &view(1.0, [3.0; 3]));
        let mut before = 1.0;
        for step in 0..=10 {
            let part = step as f32 / 10.0;
            let mean = means.at(&[(0, 1.0 - part), (1, part)], UP).unwrap().x;
            assert!((mean - (1.0 + 2.0 * part)).abs() < 1e-5, "{part}: {mean}");
            assert!(mean - before < 0.21);
            before = mean;
        }
    }
}

//! What a coarse texel holds of the map's own light: what the ambient light the game draws there is multiplied by, beside
//! the received share.
//!
//! The probes' pictures already have the lamps and the sun in them, at a level the map's authors chose for each probe, so
//! the traced light is never added to theirs.

use std::collections::HashMap;

use crate::lights::{Lights, Part, Rgb, Surface};
use crate::look::{Point, View};
use crate::math::Vec3;
use crate::paint::brightness;
use crate::shine::MIRRORS;

/// How the map's own light is joined to the game's.
#[derive(Clone, Copy, Debug)]
pub enum Join<'a> {
    /// The game's light spread anew: each of its sources' times the traced light over its mean on what that source lights.
    /// A source gives as much as before in all, and a room lit evenly stays as it was.
    Spread(&'a Means),
    /// The traced light in place of the game's: over what the game draws there.
    Alone,
}

impl Join<'_> {
    /// What the texel at `at`, with this normal, holds of the light `there` is; `None`: the game draws no light there that
    /// could be multiplied to it.
    pub fn holds(&self, lights: &Lights, at: Vec3, normal: Vec3, there: Vec3) -> Option<Vec3> {
        let ambient = lights.ambient(&surface(at, normal));
        match self {
            Self::Spread(means) => Some(means.spread(&ambient.parts, normal, there)),
            Self::Alone => {
                let over = ambient.light.map(|light| light / (1.0 - MIRRORS));
                let there = there.array();
                (over.iter().all(|&over| over > 0.0))
                    .then(|| Vec3::from_array(std::array::from_fn(|i| there[i] / over[i])))
            }
        }
    }
}

fn surface(point: Vec3, normal: Vec3) -> Surface {
    Surface {
        point,
        normal,
        f0: MIRRORS,
    }
}

/// The traced light's means on what each source of the ambient light lights, by the six ways a surface can face: a source
/// gives a floor another light than a ceiling, and so does the traced light.
#[derive(Clone, Debug, Default)]
pub struct Means(HashMap<Part, [Mean; 6]>);

/// Of the traced light, by what a surface receives of an even one.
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
        let mut means = Self::default();
        for (point, view) in points.iter().zip(views) {
            let ambient = lights.ambient(&surface(point.at, point.normal));
            means.add(&ambient.parts, point.normal, view);
        }
        means
    }

    /// Counts what a point of a surface sees, for each source as much as it lights the point.
    fn add(&mut self, parts: &[(Part, Rgb)], normal: Vec3, view: &View) {
        for &(part, light) in parts {
            let means = self.0.entry(part).or_default();
            for (way, share) in ways(normal) {
                let share = share * brightness(light);
                means[way].light = means[way].light + view.shine * share;
                means[way].received += view.light * share;
            }
        }
    }

    /// The mean on the surfaces of this normal that a source lights; black where no point of them was counted.
    fn at(&self, part: Part, normal: Vec3) -> Vec3 {
        let Some(means) = self.0.get(&part) else {
            return Vec3::default();
        };
        let (mut sum, mut whole) = (Vec3::default(), 0.0);
        for (way, share) in ways(normal) {
            let mean = means[way];
            if mean.received > 0.0 {
                sum = sum + mean.light * (share / mean.received);
                whole += share;
            }
        }
        if whole > 0.0 {
            sum * (1.0 / whole)
        } else {
            sum
        }
    }

    /// What the parts together are multiplied by where the traced light is `there`. A source whose mean is black has nothing
    /// to be spread by and stays as it is.
    fn spread(&self, parts: &[(Part, Rgb)], normal: Vec3, there: Vec3) -> Vec3 {
        let there = there.array();
        let (mut before, mut after) = ([0.0; 3], [0.0; 3]);
        for &(part, light) in parts {
            let mean = self.at(part, normal).array();
            for i in 0..3 {
                let times = if mean[i] > 0.0 {
                    there[i] / mean[i]
                } else {
                    1.0
                };
                before[i] += light[i];
                after[i] += light[i] * times;
            }
        }
        // A colour the game's light has nothing of has nothing to multiply.
        Vec3::from_array(std::array::from_fn(|i| {
            if before[i] > 0.0 {
                after[i] / before[i]
            } else {
                1.0
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const DOWN: Vec3 = Vec3::new(0.0, -1.0, 0.0);
    const DIM: Part = Part::Probe(0);
    const BRIGHT: Part = Part::Probe(1);

    fn view(light: f32, shine: Rgb) -> View {
        View {
            light,
            shine: Vec3::from_array(shine),
            ..View::default()
        }
    }

    /// A floor through two probes, one ten times as bright as the other, which go over into each other in its middle third,
    /// and an ambient light that adds a little blue at the far end.
    fn floor() -> impl Iterator<Item = (f32, Vec<(Part, Rgb)>)> {
        (0..=300).map(|step| {
            let along = step as f32 / 300.0;
            let share = (along * 3.0 - 1.0).clamp(0.0, 1.0);
            let parts = vec![
                (
                    DIM,
                    [
                        0.1 * (1.0 - share),
                        0.08 * (1.0 - share),
                        0.06 * (1.0 - share),
                    ],
                ),
                (BRIGHT, [share, share, 0.5 * share]),
                (Part::Added(4), [0.0, 0.0, 0.3 * along]),
            ];
            (along, parts)
        })
    }

    #[test]
    fn a_floor_lit_evenly_keeps_the_games_light_where_two_probes_overlap() {
        let mut means = Means::default();
        for (along, parts) in floor() {
            // What stands near closes a part of the light, not of the same share of it everywhere.
            let received = 0.3 + 0.7 * along;
            means.add(
                &parts,
                UP,
                &view(received, [2.0 * received, received, 0.5 * received]),
            );
            // The ceiling's light is another.
            means.add(&parts, DOWN, &view(received, [received; 3]));
        }
        for (along, parts) in floor() {
            for (normal, there) in [(UP, [2.0, 1.0, 0.5]), (DOWN, [1.0; 3])] {
                let times = means
                    .spread(&parts, normal, Vec3::from_array(there))
                    .array();
                assert!(
                    times.iter().all(|times| (times - 1.0).abs() < 1e-4),
                    "{along}: {times:?}"
                );
            }
        }
    }

    #[test]
    fn each_source_gives_as_much_as_before_and_nothing_jumps() {
        let traced = |along: f32| [0.1 + 3.0 * along * along, 1.0 + along, 0.2];
        let mut means = Means::default();
        for (along, parts) in floor() {
            means.add(&parts, UP, &view(1.0, traced(along)));
        }
        let (mut before, mut after) = ([0.0f32; 3], [0.0f32; 3]);
        let mut last: Option<[f32; 3]> = None;
        for (along, parts) in floor() {
            let times = means
                .spread(&parts, UP, Vec3::from_array(traced(along)))
                .array();
            for i in 0..3 {
                let light: f32 = parts.iter().map(|part| part.1[i]).sum();
                before[i] += light;
                after[i] += light * times[i];
                assert!(
                    last.is_none_or(|last| (times[i] / last[i] - 1.0).abs() < 0.07),
                    "{along}: {times:?} after {last:?}"
                );
            }
            last = Some(times);
        }
        for i in 0..3 {
            assert!(
                (after[i] / before[i] - 1.0).abs() < 1e-3,
                "{before:?} {after:?}"
            );
        }
    }

    #[test]
    fn a_source_the_trace_says_nothing_of_stays_as_it_is() {
        let mut means = Means::default();
        means.add(&[(DIM, [1.0; 3])], UP, &view(1.0, [0.0; 3]));
        let there = Vec3::new(5.0, 5.0, 5.0);
        // The first was counted and is black; the second and the first one's walls were not.
        for (part, normal) in [(DIM, UP), (BRIGHT, UP), (DIM, Vec3::new(1.0, 0.0, 0.0))] {
            assert_eq!(
                means.spread(&[(part, [1.0; 3])], normal, there),
                Vec3::new(1.0, 1.0, 1.0)
            );
        }
    }
}

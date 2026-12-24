// SPDX-License-Identifier: GPL-3.0-or-later
//! The colours of air and haze along each direction: how the sun's light is scattered once on its way through them
//! (`make_mie_rayleigh_texture.ps`).
//!
//! The game has them in two pictures, by the angle down and by the angle around. The second changes next to nothing, as
//! the eye stands 1 m above a ground that is a ball of 6357 km: here is the row at a right angle to the sun.

use shaders::weather::{AIR_ROWS, AirRow, Look};

/// What one project sets of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub look: Look,
    /// How much of the sun's light air and haze send on.
    pub air_sends: f32,
    pub haze_sends: f32,
    /// How much of it they take on its way.
    pub air_takes: f32,
    pub haze_takes: f32,
    /// The sine of the sun's height.
    pub sun_up: f32,
}

/// What the two builds have different.
struct Recipe {
    /// From the eye to the end of the air.
    steps: u32,
    /// From each of them to the sun, and back to the eye.
    ways: u32,
    /// Of the air's and the haze's density: by how many times 2 it falls in a kilometre.
    falls: [f64; 2],
    /// Of red, green and blue.
    air_takes: [f64; 3],
    air_sends: [f64; 3],
}

const V026G: Recipe = Recipe {
    steps: 10,
    ways: 16,
    falls: [0.302_606_3, 1.513_031_6],
    air_takes: [0.858_635_6, 1.847_331_5, 3.085_641_4],
    air_sends: [0.820_018_6, 1.764_248, 2.946_865],
};

const V011: Recipe = Recipe {
    steps: 20,
    ways: 50,
    falls: [0.151_303_16, 1.513_031_6],
    air_takes: [0.858_635_6, 1.488_06, 3.085_641_4],
    air_sends: [0.820_018_6, 1.421_134_7, 2.946_865],
};

const HAZE_TAKES: f64 = 0.125_663_71;
const HAZE_SENDS: [f64; 3] = [0.028_719_89, 0.032_069_717, 0.037_377_253];

/// From the middle of the ground, in kilometres.
const GROUND: f64 = 6_356.752_4;
const EYE: [f64; 2] = [0.0, 6_356.753_4];
/// The end of the air, squared.
const TOP: f64 = 40_659_220.0;
/// Of a way in kilometres, in the unit of the numbers above.
const UNIT: f64 = 0.010_487_536;
/// From one row to the next, in radians down from straight up.
const STEP: f64 = 0.006_844_428_4;

pub fn table(settings: &Settings) -> Box<[AirRow]> {
    let recipe = match settings.look {
        Look::V026g => &V026G,
        Look::V011 => &V011,
    };
    let row = |row| recipe.row(settings, row as f64 * STEP);
    (0..AIR_ROWS).map(row).collect()
}

/// A place or a direction by how far it is to the side and how far up. The sun's way to the third side has its own
/// number where it matters.
type Flat = [f64; 2];

impl Recipe {
    /// `out` is how far a place is out of the plane of the eye's look.
    fn densities(&self, [side, up]: Flat, out: f64) -> [f64; 2] {
        let height = (side * side + up * up + out * out).sqrt() - GROUND;
        self.falls.map(|falls| (-height * falls).exp2())
    }

    /// Of air and haze on a way of `length`, which goes `out` of the plane by so much a kilometre.
    fn between(&self, from: Flat, way: Flat, out: f64, length: f64) -> [f64; 2] {
        let step = length / f64::from(self.ways);
        let mut sums = [0.0; 2];
        for number in 0..self.ways {
            let at = (f64::from(number) + 0.5) * step;
            let place = std::array::from_fn(|axis| from[axis] + way[axis] * at);
            let here = self.densities(place, out * at);
            sums = std::array::from_fn(|kind| sums[kind] + here[kind] * step * UNIT);
        }
        sums
    }

    fn row(&self, settings: &Settings, down: f64) -> AirRow {
        let look: Flat = [down.sin(), down.cos()];
        let up = f64::from(settings.sun_up);
        // At a right angle to the look, so all that is not up is out of the plane.
        let (to_sun, out): (Flat, f64) = ([0.0, up], (1.0 - up * up).max(0.0).sqrt());
        let step = to_the_end(EYE, look) / f64::from(self.steps);
        let (mut air, mut haze) = ([0.0; 3], [0.0; 3]);
        for number in 0..self.steps {
            let away = (f64::from(number) + 0.5) * step;
            let place = std::array::from_fn(|axis| EYE[axis] + look[axis] * away);
            let here = self.densities(place, 0.0);
            let from_sun = self.between(place, to_sun, out, to_the_end(place, to_sun));
            let to_eye = self.between(place, look.map(|way| -way), 0.0, away);
            for colour in 0..3 {
                let taken = self.air_takes[colour]
                    * f64::from(settings.air_takes)
                    * (from_sun[0] + to_eye[0])
                    + HAZE_TAKES * f64::from(settings.haze_takes) * (from_sun[1] + to_eye[1]);
                let through = (-taken).exp() * step * UNIT;
                air[colour] += here[0] * through;
                haze[colour] += here[1] * through;
            }
        }
        let sent = |sums: [f64; 3], by: [f64; 3], times: f32| {
            std::array::from_fn(|colour| (sums[colour] * by[colour] * f64::from(times)) as f32)
        };
        AirRow {
            air: sent(air, self.air_sends, settings.air_sends),
            unused: Default::default(),
            haze: sent(haze, HAZE_SENDS, settings.haze_sends),
            unused_too: Default::default(),
        }
    }
}

/// How far it is from a place to the end of the air. A part of `way` that is out of the plane is not in it: the place has
/// none, so it changes nothing.
fn to_the_end(from: Flat, way: Flat) -> f64 {
    let along = -(from[0] * way[0] + from[1] * way[1]);
    let square = from[0] * from[0] + from[1] * from[1];
    along + (TOP - (square - along * along)).sqrt()
}

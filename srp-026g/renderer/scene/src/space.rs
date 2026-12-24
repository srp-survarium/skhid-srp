// SPDX-License-Identifier: GPL-3.0-or-later
//! Places. The map's frame is the project's: metres, y up, left-handed (x right, z ahead).

use game_files::space::{self as file, Corners, Map, Placement};

use crate::TooMany;
use crate::ids::{Column, Id};

/// A place in the map's frame, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World(pub [f32; 3]);

/// A place in a model's own frame, in metres before its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own(pub [f32; 3]);

/// From a model's own frame into the map's: coordinate `i` of the place is `rows[i] · (x, y, z, 1)`.
///
/// Its left 3x3 part has an inverse, so a normal has a direction in the map too.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct WorldFromOwn {
    rows: [[f32; 4]; 3],
}

const _: () = assert!(size_of::<WorldFromOwn>() == 48);

/// Which way round a placed triangle's corners run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Facing {
    AsMade,
    /// An odd number of negative scales turns them round.
    Mirrored,
}

impl WorldFromOwn {
    /// Scaled, turned about x, then y, then z, and moved (`create_rotation` 0x725E0, 0x2F8770), rounded once from
    /// `f64`. `None` for a scale of 0.
    pub fn of(place: &Placement<Map>) -> Option<Self> {
        let world = Self::scaled(place, place.scale.0);
        (world.determinant() != 0.0).then_some(world)
    }

    /// The same without the scale. Its three axes have the length 1 and are square to one another.
    pub(crate) fn turned(place: &Placement<Map>) -> Self {
        Self::scaled(place, [1.0; 3])
    }

    fn scaled(place: &Placement<Map>, scale: [f32; 3]) -> Self {
        let [(xs, xc), (ys, yc), (zs, zc)] =
            place.rotation.0.map(|angle| f64::from(angle).sin_cos());
        // Where the model's own axes point.
        let axes = [
            [yc * zc, -yc * zs, ys],
            [xs * ys * zc + xc * zs, xc * zc - xs * ys * zs, -xs * yc],
            [xs * zs - xc * ys * zc, xc * ys * zs + xs * zc, xc * yc],
        ];
        let rows = std::array::from_fn(|row| {
            let of = |axis: usize| (axes[axis][row] * f64::from(scale[axis])) as f32;
            [of(0), of(1), of(2), place.position.xyz[row]]
        });
        Self { rows }
    }

    /// The place whose numbers something else has worked out, as a flying piece's. `None` where it flattens the model or
    /// is no number.
    pub fn new(rows: [[f32; 4]; 3]) -> Option<Self> {
        let world = Self { rows };
        let whole = rows.as_flattened().iter().all(|number| number.is_finite());
        (whole && world.determinant() != 0.0).then_some(world)
    }

    pub fn rows(&self) -> &[[f32; 4]; 3] {
        &self.rows
    }

    fn determinant(&self) -> f64 {
        let [[a, b, c, _], [d, e, f, _], [g, h, i, _]] = self.rows.map(|row| row.map(f64::from));
        a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    }

    pub fn facing(&self) -> Facing {
        if self.determinant() < 0.0 {
            Facing::Mirrored
        } else {
            Facing::AsMade
        }
    }

    pub fn place(&self, Own([x, y, z]): Own) -> World {
        World(
            self.rows
                .map(|[of_x, of_y, of_z, at]| of_x * x + of_y * y + of_z * z + at),
        )
    }

    /// The box of a turned box. It holds [`Self::place`] of every place in `own`.
    pub(crate) fn enclose(&self, own: &OwnBox) -> WorldBox {
        // `place` rounds three products, three sums and nothing else; the middle, the half and a test against them
        // round once each. That is less than eight halves of the last bit of the largest number in it.
        const ROUNDING: f64 = 8.0 / (1u32 << 24) as f64;
        let mut world = WorldBox {
            middle: [0.0; 3],
            half: [0.0; 3],
        };
        for (axis, row) in self.rows.iter().enumerate() {
            let [mut middle, mut half, mut largest] =
                [f64::from(row[3]), 0.0, f64::from(row[3]).abs()];
            for (entry, (least, most)) in row.iter().zip(own.least.iter().zip(own.most)) {
                let (entry, least, most) = (f64::from(*entry), f64::from(*least), f64::from(most));
                middle += entry * (least + most) / 2.0;
                half += entry.abs() * (most - least) / 2.0;
                largest += entry.abs() * least.abs().max(most.abs());
            }
            world.middle[axis] = middle as f32;
            world.half[axis] = (half + largest * ROUNDING) as f32;
        }
        world
    }
}

/// A box in a model's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OwnBox {
    pub least: [f32; 3],
    pub most: [f32; 3],
}

impl OwnBox {
    pub fn of(corners: &Corners<file::Own>) -> Self {
        Self {
            least: corners.min.xyz,
            most: corners.max.xyz,
        }
    }

    pub fn join(&mut self, other: &Self) {
        for axis in 0..3 {
            self.least[axis] = self.least[axis].min(other.least[axis]);
            self.most[axis] = self.most[axis].max(other.most[axis]);
        }
    }
}

/// The places within `half` of `middle` along each axis of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldBox {
    pub middle: [f32; 3],
    pub half: [f32; 3],
}

/// The box of each thing of a table, a list a number, so that several are tested in one step.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldBoxes<I> {
    pub middle: [Column<I, f32>; 3],
    pub half: [Column<I, f32>; 3],
}

impl<I> Default for WorldBoxes<I> {
    fn default() -> Self {
        Self {
            middle: Default::default(),
            half: Default::default(),
        }
    }
}

impl<I: Id> WorldBoxes<I> {
    pub(crate) fn push(&mut self, world: &WorldBox) -> Result<(), TooMany> {
        for axis in 0..3 {
            self.middle[axis].push(world.middle[axis])?;
            self.half[axis].push(world.half[axis])?;
        }
        Ok(())
    }

    /// The box around all of them. `None` where there are none.
    pub(crate) fn around(&self) -> Option<WorldBox> {
        let mut around = WorldBox {
            middle: [0.0; 3],
            half: [0.0; 3],
        };
        for axis in 0..3 {
            let sides = self.middle[axis].rows().iter().zip(self.half[axis].rows());
            let sides = sides.map(|(middle, half)| (middle - half, middle + half));
            let (least, most) = sides.reduce(|(least, most), (other_least, other_most)| {
                (least.min(other_least), most.max(other_most))
            })?;
            around.middle[axis] = (least + most) / 2.0;
            around.half[axis] = (most - least) / 2.0;
        }
        Some(around)
    }

    pub fn of(&self, thing: I) -> WorldBox {
        WorldBox {
            middle: std::array::from_fn(|axis| self.middle[axis][thing]),
            half: std::array::from_fn(|axis| self.half[axis][thing]),
        }
    }
}

//! What a frame's movers give `baked_ao_resolve.ps` (docs/notes/baked-ao.md, 7): each one's capsules and boxes at
//! their places in the world, the ball past which it closes nothing the target can hold, and which 64-pixel tiles of
//! the frame a point inside that ball can be drawn in. `baked_ao_shapes.h` says how the list lies in its texture.
//!
//! A mover is left out only when no point in front of the camera and on the screen is in its ball; whether it is
//! itself drawn, hidden or behind the camera is never asked.

use crate::movers::{Box3, Capsule};
use crate::surface::PEOPLE;

/// The list's texture is this wide.
pub const ROW: usize = 512;
/// A tile's side in pixels.
pub const TILE: u32 = 64;
/// The least share worth casting is half a step of the 8-bit target: 1 / this.
const LEAST: f32 = 512.0;

/// Rows of a 3 x 4 matrix: `row . (point, 1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [[f32; 4]; 3]);

impl Affine {
    /// Of a row-vector 4 x 4 (`(point, 1) * matrix`), as the game keeps a model's world matrix and the view's.
    pub fn of_rows(m: &[f32; 16]) -> Self {
        Affine(core::array::from_fn(|axis| {
            [m[axis], m[4 + axis], m[8 + axis], m[12 + axis]]
        }))
    }

    pub fn point(&self, p: [f32; 3]) -> [f32; 3] {
        self.0
            .map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3])
    }

    /// This, then `next`.
    pub fn then(&self, next: &Affine) -> Affine {
        Affine(next.0.map(|n| {
            core::array::from_fn(|column| {
                (0..3).map(|k| n[k] * self.0[k][column]).sum::<f32>()
                    + if column == 3 { n[3] } else { 0.0 }
            })
        }))
    }

    fn column(&self, axis: usize) -> [f32; 3] {
        self.0.map(|row| row[axis])
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `core` has none: two Newton steps past a first guess by the exponent, and one more.
fn sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let guess = f32::from_bits((x.to_bits() >> 1) + 0x1FBD_1DF5);
    (0..3).fold(guess, |y, _| 0.5 * (y + x / y))
}

/// The camera a frame is drawn with, as the resolve finds a pixel's place by it.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// The world's to the view's: x right, y up, z ahead.
    pub to_view: Affine,
    /// The projection's first two diagonal numbers.
    pub scale: [f32; 2],
    /// The frame's pixels.
    pub size: [u32; 2],
}

/// Where on the screen a point inside a ball can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Screen {
    #[default]
    Nowhere,
    /// The camera is in the ball or next to it.
    Everywhere,
    /// From the first tile to the last, both with it.
    Tiles { from: [u16; 2], till: [u16; 2] },
}

impl View {
    pub fn tiles(&self) -> [u32; 2] {
        self.size.map(|size| size.div_ceil(TILE))
    }

    /// Never less than where a point of the ball is drawn.
    pub fn screen(&self, centre: [f32; 3], radius: f32) -> Screen {
        let [x, y, z] = self.to_view.point(centre);
        let past =
            |along: f32, scale: f32| along.abs() * scale - z > radius * sqrt(scale * scale + 1.0);
        if z <= -radius || past(x, self.scale[0]) || past(y, self.scale[1]) {
            return Screen::Nowhere;
        }
        if z <= 1.01 * radius {
            return Screen::Everywhere;
        }
        // The two planes through the eye that touch the ball, on each axis.
        let slopes = |along: f32| {
            let reach = sqrt(along * along + z * z - radius * radius);
            [-radius, radius].map(|side| (along * reach + side * z) / (z * reach - side * along))
        };
        let ([left, right], [low, high]) = (slopes(x), slopes(y));
        let span = |axis: usize, first: f32, last: f32| {
            let size = self.size[axis] as f32;
            let tile = |at: f32| {
                ((at.max(0.0) as u32) / TILE).min(self.tiles()[axis].saturating_sub(1)) as u16
            };
            (
                tile((0.5 + 0.5 * self.scale[axis] * first) * size - 1.0),
                tile((0.5 + 0.5 * self.scale[axis] * last) * size + 1.0),
            )
        };
        let (from_x, till_x) = span(0, left, right);
        let (from_y, till_y) = span(1, -high, -low);
        Screen::Tiles {
            from: [from_x, from_y],
            till: [till_x, till_y],
        }
    }
}

/// The numbers of the scene's persons, 1 to [`PEOPLE`]: one keeps its own while it is in the scene, since what was
/// drawn with it is kept by the draws' table.
pub struct Bodies {
    /// By number, less one: the model instance's address (0: nobody yet) and the last list it was in.
    bodies: [(u32, u32); PEOPLE as usize],
    lists: u32,
}

/// A person's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbered {
    pub number: u32,
    /// It was another's, who left the scene: whatever was kept by the number is that one's.
    pub taken_over: bool,
}

impl Bodies {
    pub const NONE: Self = Self {
        bodies: [(0, 0); PEOPLE as usize],
        lists: 0,
    };

    /// A frame's list begins: every person of the scene is asked for in it.
    pub fn next_list(&mut self) {
        self.lists = self.lists.wrapping_add(1);
    }

    /// The number of the person `instance`, which is in the scene; none while [`PEOPLE`] others hold them all.
    pub fn of(&mut self, instance: u32) -> Option<Numbered> {
        let lists = self.lists;
        let held = self.bodies.iter().position(|body| body.0 == instance);
        // Not in the list before this one: it left.
        let free = || {
            self.bodies
                .iter()
                .position(|&(held, list)| held == 0 || lists.wrapping_sub(list) > 1)
        };
        let at = held.or_else(free)?;
        let taken_over = held.is_none() && self.bodies[at].0 != 0;
        self.bodies[at] = (instance, lists);
        Some(Numbered {
            number: at as u32 + 1,
            taken_over,
        })
    }
}

/// A mover of the list and where its shade can be.
#[derive(Clone, Copy, Debug, Default)]
pub struct Listed {
    place: u32,
    screen: Screen,
}

/// The list or its movers do not fit in what was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

/// A frame's list being written.
pub struct List<'a> {
    texels: &'a mut [[f32; 4]],
    used: usize,
    listed: &'a mut [Listed],
    count: usize,
    view: View,
    /// How far from a face the bake's rule of distance leaves its direction open.
    reach: f32,
}

impl<'a> List<'a> {
    pub fn new(
        texels: &'a mut [[f32; 4]],
        listed: &'a mut [Listed],
        view: View,
        reach: f32,
    ) -> Self {
        Self {
            texels,
            used: 1,
            listed,
            count: 0,
            view,
            reach,
        }
    }

    fn push(&mut self, texel: [f32; 4]) -> Result<(), Full> {
        *self.texels.get_mut(self.used).ok_or(Full)? = texel;
        self.used += 1;
        Ok(())
    }

    /// A mover of these parts, each with the matrix that takes it to the world, and the number of the person it is (0:
    /// none). One no shown point can be in reach of is not kept.
    pub fn mover(
        &mut self,
        person: u32,
        capsules: impl Iterator<Item = (Capsule, Affine)>,
        boxes: impl Iterator<Item = (Box3, Affine)>,
    ) -> Result<(), Full> {
        let place = self.used;
        self.push([0.0; 4])?;
        self.push([0.0; 4])?;
        self.push([person as f32, 0.0, 0.0, 0.0])?;
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut around = |at: [f32; 3], radius: f32| {
            for axis in 0..3 {
                low[axis] = low[axis].min(at[axis] - radius);
                high[axis] = high[axis].max(at[axis] + radius);
            }
        };
        let first_capsule = self.used;
        for (capsule, to_world) in capsules {
            for (end, radius) in [(capsule.a, capsule.a_radius), (capsule.b, capsule.b_radius)] {
                let [x, y, z] = to_world.point(end);
                around([x, y, z], radius);
                self.push([x, y, z, radius])?;
            }
        }
        let first_box = self.used;
        for (shape, to_world) in boxes {
            let [x, y, z] = to_world.point(shape.centre);
            let sides: [[f32; 3]; 3] =
                core::array::from_fn(|axis| to_world.column(axis).map(|v| v * shape.half[axis]));
            let squares = sides.map(|side| dot(side, side));
            // A thing the game hides by drawing it at no size has no sides.
            if squares.iter().any(|&square| square < 1e-10) {
                continue;
            }
            around([x, y, z], sqrt(squares.iter().sum()));
            self.push([x, y, z, shape.solid])?;
            for (side, square) in sides.into_iter().zip(squares) {
                self.push([side[0], side[1], side[2], 1.0 / square])?;
            }
        }
        let (capsules, boxes) = ((first_box - first_capsule) / 2, (self.used - first_box) / 4);
        let centre: [f32; 3] = core::array::from_fn(|axis| 0.5 * (low[axis] + high[axis]));
        let half: [f32; 3] = core::array::from_fn(|axis| 0.5 * (high[axis] - low[axis]));
        let radius = sqrt(dot(half, half));
        // A part in a ball of radius r closes at most (r / d)^2 of a point at d, all the parts that many times it.
        let least = radius * sqrt(LEAST * (capsules + boxes) as f32);
        let closes = (radius + self.reach).min(least);
        let screen = match capsules + boxes {
            0 => Screen::Nowhere,
            _ if !closes.is_finite() => Screen::Nowhere,
            _ => self.view.screen(centre, closes),
        };
        if screen == Screen::Nowhere {
            self.used = place;
            return Ok(());
        }
        self.texels[place] = [centre[0], centre[1], centre[2], closes];
        self.texels[place + 1] = [
            first_capsule as f32,
            capsules as f32,
            first_box as f32,
            boxes as f32,
        ];
        *self.listed.get_mut(self.count).ok_or(Full)? = Listed {
            place: place as u32,
            screen,
        };
        self.count += 1;
        Ok(())
    }

    /// The tiles' runs of movers' numbers, and the head: how many texels are used, none when nothing casts.
    pub fn finish(self) -> Result<Option<usize>, Full> {
        let listed = &self.listed[..self.count];
        if listed.is_empty() {
            return Ok(None);
        }
        let across = self.view.tiles()[0] as usize;
        let tiles = across * self.view.tiles()[1] as usize;
        let of = |screen: Screen| {
            let (from, till) = match screen {
                Screen::Tiles { from, till } => (from, till),
                Screen::Nowhere | Screen::Everywhere => ([1, 1], [0, 0]),
            };
            (usize::from(from[1])..=usize::from(till[1])).flat_map(move |y| {
                (usize::from(from[0])..=usize::from(till[0])).map(move |x| y * across + x)
            })
        };
        let (_, rest) = self.texels.split_at_mut(self.used);
        if rest.len() < tiles {
            return Err(Full);
        }
        let (table, numbers) = rest.split_at_mut(tiles);
        table.fill([0.0; 4]);
        for mover in listed {
            for tile in of(mover.screen) {
                table[tile][1] += 1.0;
            }
        }
        let first = 4 * (self.used + tiles);
        let mut next = 0;
        let mut put = |at: usize, place: u32| {
            numbers.get_mut(at / 4).ok_or(Full)?[at % 4] = place as f32;
            Ok::<_, Full>(())
        };
        let everywhere = listed
            .iter()
            .filter(|mover| mover.screen == Screen::Everywhere);
        for mover in everywhere {
            put(next, mover.place)?;
            next += 1;
        }
        let whole = next;
        for run in table.iter_mut() {
            run[0] = (first + next) as f32;
            next += run[1] as usize;
            run[1] = 0.0;
        }
        for mover in listed {
            for tile in of(mover.screen) {
                let run = &mut table[tile];
                put(run[0] as usize + run[1] as usize - first, mover.place)?;
                run[1] += 1.0;
            }
        }
        self.texels[0] = [self.used as f32, whole as f32, first as f32, 0.0];
        Ok(Some(first / 4 + next.div_ceil(4)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_keeps_its_number_while_it_is_in_the_scene() {
        let mut bodies = Bodies::NONE;
        let most = PEOPLE;
        let number =
            |bodies: &mut Bodies, instance| bodies.of(instance).map(|n| (n.number, n.taken_over));
        for _ in 0..3 {
            bodies.next_list();
            for person in 1..=most {
                assert_eq!(number(&mut bodies, person * 16), Some((person, false)));
            }
            assert_eq!(number(&mut bodies, 7), None);
        }
        // The third leaves. In the next list it may only be yet to come; after that its number is free.
        let others = |bodies: &mut Bodies| {
            bodies.next_list();
            assert_eq!(number(bodies, 7), None);
            for person in (1..=most).filter(|&person| person != 3) {
                assert_eq!(number(bodies, person * 16), Some((person, false)));
            }
        };
        others(&mut bodies);
        bodies.next_list();
        assert_eq!(number(&mut bodies, 7), Some((3, true)));
        assert_eq!(number(&mut bodies, 7), Some((3, false)));
        assert_eq!(number(&mut bodies, 3 * 16), None);
        assert_eq!(number(&mut bodies, 16), Some((1, false)));
    }

    /// Over balls all around a camera, every point of one that is on the screen is in the ball's tiles.
    #[test]
    fn a_balls_tiles_hold_all_of_it() {
        let view = View {
            to_view: Affine([
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ]),
            scale: [0.9, 1.6],
            size: [2560, 1440],
        };
        let mut seed = 1u32;
        let mut random = |low: f32, high: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            low + (high - low) * ((seed >> 8) as f32 / 16_777_216.0)
        };
        let (mut shown, mut tiled) = (0, 0);
        for _ in 0..4000 {
            let centre = [random(-20.0, 20.0), random(-10.0, 10.0), random(-5.0, 30.0)];
            let radius = random(0.05, 4.0);
            let screen = view.screen(centre, radius);
            tiled += u32::from(matches!(screen, Screen::Tiles { .. }));
            for _ in 0..200 {
                let off: [f32; 3] = core::array::from_fn(|_| random(-1.0, 1.0));
                let long = sqrt(dot(off, off));
                let point: [f32; 3] =
                    core::array::from_fn(|axis| centre[axis] + 0.9999 * radius * off[axis] / long);
                let place = [
                    (0.5 + 0.5 * view.scale[0] * point[0] / point[2]) * 2560.0,
                    (0.5 - 0.5 * view.scale[1] * point[1] / point[2]) * 1440.0,
                ];
                if point[2] <= 0.0
                    || !(0.0..2560.0).contains(&place[0])
                    || !(0.0..1440.0).contains(&place[1])
                {
                    continue;
                }
                shown += 1;
                match screen {
                    Screen::Nowhere => panic!("{centre:?} {radius}: a point on the screen"),
                    Screen::Everywhere => {}
                    Screen::Tiles { from, till } => {
                        for axis in 0..2 {
                            let tile = (place[axis] / TILE as f32) as u16;
                            assert!(
                                (from[axis]..=till[axis]).contains(&tile),
                                "{centre:?} {radius}"
                            );
                        }
                    }
                }
            }
        }
        assert!(shown > 10_000 && tiled > 500);
    }
}

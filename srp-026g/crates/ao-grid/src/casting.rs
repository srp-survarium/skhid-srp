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

/// Around a mover: a point outside it is closed by less than the target can hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    centre: [f32; 3],
    radius: f32,
}

/// The ball of a thing without bones as it was last listed. The ball is a function of the thing's boxes, which its key
/// names, and of its matrix: with both the same it is the same, whichever thing they are of.
#[derive(Clone, Copy, Debug, Default)]
#[repr(u32)]
pub enum Still {
    #[default]
    Unlisted,
    Listed {
        key: u64,
        world: Affine,
        ball: Option<Ball>,
    },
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
    /// none). One no shown point can be in reach of is not kept. Its ball, none when it closes nothing anywhere.
    pub fn mover(
        &mut self,
        person: u32,
        capsules: impl Iterator<Item = (Capsule, Affine)>,
        boxes: impl Iterator<Item = (Box3, Affine)>,
    ) -> Result<Option<Ball>, Full> {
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
        let ball = (capsules + boxes > 0 && closes.is_finite()).then_some(Ball {
            centre,
            radius: closes,
        });
        let screen = self.screen(ball);
        if screen == Screen::Nowhere {
            self.used = place;
            return Ok(ball);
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
        Ok(ball)
    }

    fn screen(&self, ball: Option<Ball>) -> Screen {
        ball.map_or(Screen::Nowhere, |ball| {
            self.view.screen(ball.centre, ball.radius)
        })
    }

    /// [`List::mover`] of a thing without bones: the boxes `key` names, at `world`. `still` is what an earlier list of
    /// the same `reach` left there, of this thing or any other: with it a thing that did not move and is nowhere on
    /// the screen is left out by its ball alone.
    pub fn still<B: Iterator<Item = (Box3, Affine)>>(
        &mut self,
        still: &mut Still,
        key: u64,
        world: Affine,
        boxes: impl FnOnce() -> B,
    ) -> Result<(), Full> {
        if let Still::Listed {
            key: its_key,
            world: its_world,
            ball,
        } = *still
            && its_key == key
            && its_world == world
            && self.screen(ball) == Screen::Nowhere
        {
            return Ok(());
        }
        let ball = self.mover(0, core::iter::empty(), boxes())?;
        *still = Still::Listed { key, world, ball };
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
    extern crate std;
    use super::*;
    use std::{vec, vec::Vec};

    #[test]
    fn a_person_keeps_its_number_while_it_is_in_the_scene() {
        let mut bodies = Bodies::NONE;
        let most = PEOPLE;
        let number = |bodies: &mut Bodies, instance| bodies.of(instance).map(|n| (n.number, n.taken_over));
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

    /// Two lists of the same frames, one that keeps the things' balls and one that does not, while the camera turns and
    /// things move, turn into others, shrink to nothing, leave and come: what the resolve reads is the same bits.
    #[test]
    fn a_still_thing_is_listed_as_if_it_were_new() {
        const ROOM: usize = 1 << 16;
        let mut seed = 5u32;
        let mut random = |low: f32, high: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            low + (high - low) * ((seed >> 8) as f32 / 16_777_216.0)
        };
        let boxes = |key: u64| {
            (0..key % 5).map(move |at| Box3 {
                bone: 0,
                centre: [0.1 * at as f32, 0.2 * key as f32, 0.0],
                half: [0.1 + 0.05 * at as f32, 0.3, 0.02 * (key + 1) as f32],
                solid: 0.8,
            })
        };
        let turned = |angle: f32, size: f32, at: [f32; 3]| {
            let (sin, cos) = (size * angle.sin(), size * angle.cos());
            Affine([[cos, 0.0, sin, at[0]], [0.0, size, 0.0, at[1]], [-sin, 0.0, cos, at[2]]])
        };
        let mut things = Vec::new();
        let thing = |random: &mut dyn FnMut(f32, f32) -> f32| {
            let size = match random(0.0, 12.0) as u32 {
                0 => 0.0,
                1 => f32::NAN,
                _ => 1.0,
            };
            let at = [random(-40.0, 40.0), random(-2.0, 4.0), random(-40.0, 40.0)];
            (random(0.0, 9.0) as u64, turned(random(0.0, 6.0), size, at))
        };
        for _ in 0..300 {
            things.push(thing(&mut random));
        }
        // Fewer places than things: those past them are new each frame.
        let mut stills = vec![Still::default(); 250];
        let (mut kept, mut shown) = (0, 0);
        for frame in 0..400 {
            match frame % 8 {
                0 => {
                    let at = random(0.0, things.len() as f32) as usize;
                    things.remove(at);
                }
                3 => things.push(thing(&mut random)),
                5 => {
                    let at = random(0.0, things.len() as f32) as usize;
                    things[at] = thing(&mut random);
                }
                _ => {}
            }
            let view = View {
                to_view: turned(0.05 * frame as f32, 1.0, [random(-1.0, 1.0), -1.7, 0.0]),
                scale: [0.9, 1.6],
                size: [2560, 1440],
            };
            let mut list = |keep: bool| {
                let mut texels = vec![[0.0; 4]; ROOM];
                let mut listed = vec![Listed::default(); 512];
                let mut list = List::new(&mut texels, &mut listed, view, 1.5);
                for (at, &(key, world)) in things.iter().enumerate() {
                    let parts = || boxes(key).map(|part| (part, world));
                    if keep {
                        let mut new = Still::default();
                        let mut built = false;
                        let still = stills.get_mut(at).unwrap_or(&mut new);
                        let counted = || {
                            built = true;
                            parts()
                        };
                        list.still(still, key, world, counted).unwrap();
                        kept += u32::from(!built);
                    } else {
                        list.mover(0, core::iter::empty(), parts()).unwrap();
                    }
                }
                let count = list.count;
                if list.finish().unwrap().is_none() {
                    return (0, Vec::new());
                }
                // The numbers' last texel can hold what was there before past the last of them.
                let numbers = texels[0][2] as usize;
                let tiles = view.tiles()[0] as usize * view.tiles()[1] as usize;
                let runs = &texels[numbers / 4 - tiles..numbers / 4];
                let used = texels[0][1] as usize + runs.iter().map(|run| run[1] as usize).sum::<usize>();
                let read = texels.as_flattened()[..numbers + used].iter().map(|v| v.to_bits());
                (count, read.collect())
            };
            let (with, without) = (list(true), list(false));
            assert!(with == without, "frame {frame}");
            shown += with.0;
        }
        assert!(kept > 50_000 && shown > 5_000, "{kept} {shown}");
    }

    /// A thing beside the view, none of it on the screen, with its ball kept from the frame before.
    struct Beside {
        still: Still,
        room: Vec<[f32; 4]>,
        listed: Vec<Listed>,
    }

    impl Beside {
        const VIEW: View = View {
            to_view: Affine([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]),
            scale: [1.0, 1.0],
            size: [1024, 1024],
        };
        const REACH: f32 = 2.0;

        fn new() -> Self {
            Beside { still: Still::default(), room: vec![[0.0; 4]; 4096], listed: vec![Listed::default(); 4] }
        }

        /// Whether this frame's list has the thing `key`, a box of a metre, `past` metres beyond the screen's right
        /// edge at 10 m; None: it is not in the scene.
        fn casts(&mut self, thing: Option<(u64, f32)>) -> bool {
            let mut list = List::new(&mut self.room, &mut self.listed, Self::VIEW, Self::REACH);
            if let Some((key, past)) = thing {
                let half = if key == 1 { 0.5 } else { 0.05 };
                let shape = Box3 { bone: 0, centre: [0.0; 3], half: [half; 3], solid: 1.0 };
                let world = Affine([[1.0, 0.0, 0.0, 10.5 + past], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 10.0]]);
                list.still(&mut self.still, key, world, || core::iter::once((shape, world))).unwrap();
            }
            list.finish().unwrap().is_some()
        }
    }

    /// What is tested is where the thing's shade can fall, not where the thing is.
    #[test]
    fn a_thing_off_the_screen_casts_on_what_is_on_it() {
        // The box's nearest face is that far off the edge: within the 2 m of the bake's rule it casts, each frame.
        for past in [0.01, 0.5, 1.0, 1.4] {
            let mut beside = Beside::new();
            for _ in 0..3 {
                assert!(beside.casts(Some((1, past))), "{past}");
            }
        }
        let mut beside = Beside::new();
        for _ in 0..3 {
            assert!(!beside.casts(Some((1, 8.0))));
        }
    }

    /// What happens to a thing nobody sees is in the list of that same frame.
    #[test]
    fn a_thing_changed_off_the_screen_is_as_it_is_now() {
        let mut beside = Beside::new();
        let far = Some((1, 8.0));
        let near = Some((1, 0.5));
        // Moved near while it was left out, and away again.
        assert!(!beside.casts(far) && !beside.casts(far));
        assert!(beside.casts(near));
        assert!(!beside.casts(far));
        // Broken where it stands: another model at the same matrix, too small to reach the screen, and whole again.
        assert!(beside.casts(near));
        assert!(!beside.casts(Some((2, 3.0))) && !beside.casts(Some((2, 3.0))));
        assert!(beside.casts(Some((1, 0.5))));
        assert!(!beside.casts(Some((2, 3.0))));
        // Gone from the scene, and back.
        assert!(beside.casts(near));
        assert!(!beside.casts(None));
        assert!(beside.casts(near));
        // The same place turned into another thing while both were left out.
        assert!(!beside.casts(Some((2, 0.9 + 8.0))));
        assert!(beside.casts(near));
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

//! What a point sees: the bake's rule, for one point, ray by ray.
//!
//! The bake asks the graphics card, millions of points at a time (`card.rs`; its program `look.comp` is this rule once
//! more). This is the rule said plainly, and what the tests hold the card to.
//!
//! Each direction of a point is closed by the nearest face along it. The game draws a face to the eyes on its front
//! (`two_sided` materials: on either side), so that need not be what is seen. A pillar's top that lies a centimetre
//! under a ceiling is drawn to no one below: they see the ceiling through it, and there it is not in the way of the
//! ceiling's light either. A room's wall faces the floor beside it in the same way and does stop its light. What tells
//! the two apart is the eyes: those that see the ceiling look through the pillar's top, those that see the floor cannot
//! look through the wall.
//!
//! So where the first face along one of a point's directions is one that an eye looks through somewhere, the point is
//! looked at for the eyes that see it. To an eye a face is there but where the eye looks through it: at a place on its
//! undrawn side with nothing drawn between the two. The point's values are then the means over its eyes. A point that no
//! eye sees keeps what the nearest faces say.
//!
//! A closed direction is not a black one: the face that closes it is in the same even light and gives a part of it back.
//! How much falls on that face is asked of it in turn, by one direction for each of the point's, spread by the cosine
//! about its normal; and of the face that closes that one, a few times over ([`Way::bounces`]). The mean over the point's
//! hundreds of directions is what counts, and each face takes away most of what is left.
//!
//! The even light stands for one that is not known. Where a way asks for it ([`Way::lamps`]) the map's own light is followed
//! too, from any distance: each face a direction meets, one after another, gives back what the lamps and the sun put on it,
//! each hidden from it by what stands between, and a ray that leaves the map brings the sky's (`shine.rs`).

use bytemuck::{Pod, Zeroable};

use crate::bvh::{Bvh, Crossing};
use crate::eyes::Eyes;
use crate::math::Vec3;
use crate::paint::Gives;
use crate::shine::Shine;

/// How a point looks around itself.
#[derive(Clone, Debug)]
pub struct Way {
    /// Unit directions, in the point's frame: z is its normal.
    pub directions: Vec<Vec3>,
    /// Only those whose cosine to the point's face is over this: under the face's own plane the surface itself is in the
    /// way.
    pub over: f32,
    /// A face nearer than this closes its direction in full, metres.
    pub full: f32,
    /// A face from here on leaves it open, metres.
    pub reach: f32,
    /// Whether the point is looked at for its eyes.
    pub eyes: bool,
    /// How many faces after one another the light that reaches the point by a closed direction may come from, at most
    /// [`BOUNCES`]. 0: none, a closed direction is black.
    pub bounces: u32,
    /// How many faces after one another the map's own light is followed over, at most [`BOUNCES`]. 0: it is not asked for.
    pub lamps: u32,
}

/// A point, as the card reads it.
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
pub struct Point {
    pub at: Vec3,
    /// The backs of faces nearer than this are passed through, metres.
    pub skip: f32,
    pub normal: Vec3,
    /// Which of the scene's ways it looks.
    pub way: u32,
    /// The normal of the face it is on.
    pub face: Vec3,
    /// The model whose own faces it meets beside the scene's; 0: none.
    pub model: u32,
}

/// What a point sees, as the card writes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct View {
    /// The open share of its directions.
    pub open: f32,
    /// The share of an even light it receives: what is open, and what the faces that close the rest give back.
    pub light: f32,
    /// The red, green and blue of that light; an open direction's is white.
    pub colour: Vec3,
    /// The mean of its directions, each as much as light comes by it.
    pub lit: Vec3,
    /// The mean of its directions, each as much as it is closed.
    pub blocked: Vec3,
    /// The map's own light that comes by its directions, their mean: what an albedo of 1 would send back of it.
    pub shine: Vec3,
    /// The share of its directions that reach the sky, asked for with that light.
    pub sky: f32,
    /// How far the nearest face within reach is; the reach when there is none.
    pub near: f32,
    /// How many directions meet a face within reach, and how many of those meet its back.
    pub met: u32,
    pub inside: u32,
    /// How many eyes it is the mean over; 0: what the nearest faces say.
    pub eyes: u32,
}

/// The most faces after one another light is followed over.
pub const BOUNCES: u32 = 4;
/// The fractions of the first primes' square roots: the steps of a sequence that fills a square evenly, a pair for
/// each face after another.
const STEPS: [u32; 2 * BOUNCES as usize] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];
/// The colour of the even light.
const WHITE: Vec3 = Vec3::new(1.0, 1.0, 1.0);

/// The light that comes from a face: its brightness, and its red, green and blue. A path's brightness is the product of its
/// faces', so the colour's own is a little over it where a light goes over two faces of one colour.
#[derive(Clone, Copy, Default)]
struct Leaving {
    light: f32,
    colour: Vec3,
}

/// How far off its face the light is followed on from, metres.
pub const OFF: f32 = 0.002;
/// How far a ray of the map's own light goes, metres: past everything.
pub const ENDLESS: f32 = 4096.0;

/// The most eyes a point is looked at for.
pub const EYES: usize = 16;
/// The step through a point's directions in search of them: a prime over how many there are takes each once, those one
/// after another far apart.
pub const STRIDE: usize = 7919;
/// How far a point looks for an eye, metres.
pub const FAR: f32 = 40.0;

/// Two unit vectors square to the unit `normal` and to each other, the same for the same normal (Duff et al.,
/// "Building an orthonormal basis, revisited").
fn frame(normal: Vec3) -> (Vec3, Vec3) {
    let sign = 1f32.copysign(normal.z);
    let a = -1.0 / (sign + normal.z);
    let b = normal.x * normal.y * a;
    (
        Vec3::new(
            1.0 + sign * normal.x * normal.x * a,
            sign * b,
            -sign * normal.x,
        ),
        Vec3::new(b, sign + normal.y * normal.y * a, -normal.y),
    )
}

/// A scene as the rule sees it.
pub struct Plain<'a> {
    pub bvh: &'a Bvh,
    /// Whether an eye looks through each of its faces somewhere.
    pub through: &'a [bool],
    pub eyes: &'a Eyes,
    /// What each face gives back of the light on it.
    pub gives: &'a [Gives],
    pub shine: &'a Shine,
}

impl Plain<'_> {
    pub fn look(&self, point: &Point, way: &Way) -> View {
        let directions = directions(point, way);
        let far = if way.lamps > 0 { ENDLESS } else { way.reach };
        let crossed: Vec<(u32, Vec3, Vec<Crossing>)> = (0..)
            .zip(&directions)
            .filter_map(|(index, &direction)| {
                let crossings = self.crossings(point, direction?, far);
                Some((index, direction?, crossings))
            })
            .collect();
        let through = |crossed: &[Crossing]| {
            (crossed.first()).is_some_and(|crossing| self.through[crossing.face as usize])
        };
        let eyes = if way.eyes
            && point.model == 0
            && crossed.iter().any(|(_, _, crossed)| through(crossed))
        {
            self.eyes_of(point, way)
        } else {
            Vec::new()
        };
        let mut view = View {
            near: way.reach,
            eyes: eyes.len() as u32,
            ..View::default()
        };
        for (index, direction, crossed) in &crossed {
            // For each eye, the face that closes the direction.
            let closing: Vec<Option<&Crossing>> = if eyes.is_empty() {
                vec![crossed.first()]
            } else {
                let closes = |crossing: &&Crossing, eye| {
                    !self.looks_through(crossing, point.at + *direction * crossing.distance, eye)
                };
                eyes.iter()
                    .map(|&eye| crossed.iter().find(|crossing| closes(crossing, eye)))
                    .collect()
            };
            let each = 1.0 / closing.len() as f32;
            let (mut open, mut light, mut colour) = (0.0, 0.0, Vec3::default());
            let (mut shine, mut sky) = (Vec3::default(), 0.0);
            for closing in closing {
                if way.lamps > 0 {
                    let shines = self.shines(closing, point.at, *direction, *index, way);
                    shine = shine + shines * each;
                    sky += if closing.is_none() { each } else { 0.0 };
                }
                let share = closing.map_or(1.0, |crossing| way.share(crossing.distance));
                open += each * share;
                light += each * share;
                colour = colour + WHITE * (each * share);
                if let Some(crossing) = closing {
                    let leaving = self.leaving(crossing, point.at, *direction, *index, way);
                    light += each * (1.0 - share) * leaving.light;
                    colour = colour + leaving.colour * (each * (1.0 - share));
                }
            }
            view.open += open;
            view.light += light;
            view.colour = view.colour + colour;
            view.lit = view.lit + *direction * light;
            view.blocked = view.blocked + *direction * (1.0 - open);
            view.shine = view.shine + shine;
            view.sky += sky;
            if let Some(first) = crossed.first().filter(|first| first.distance < way.reach) {
                view.near = view.near.min(first.distance);
                view.met += 1;
                view.inside += u32::from(direction.dot(first.normal) > 0.0);
            }
        }
        let scale = 1.0 / crossed.len().max(1) as f32;
        view.open *= scale;
        view.light *= scale;
        view.colour = view.colour * scale;
        view.lit = view.lit * scale;
        view.blocked = view.blocked * scale;
        view.shine = view.shine * scale;
        view.sky *= scale;
        view
    }

    /// How much of an even light of 1 comes from the face that a ray from `at` along `direction` meets; `index` is the
    /// direction's number, by which the light on the face is asked for.
    fn leaving(&self, met: &Crossing, at: Vec3, direction: Vec3, index: u32, way: &Way) -> Leaving {
        let (mut met, mut at, mut direction) = (*met, at, direction);
        // `left` is a brightness, and `tint` its colour by the faces so far.
        let (mut sum, mut left, mut tint) = (Leaving::default(), 1.0, WHITE);
        let mut add = |much: f32, tint: Vec3| {
            sum.light += much;
            sum.colour = sum.colour + tint * much;
        };
        for bounce in 0..way.bounces.min(BOUNCES) {
            let gives = self.gives[met.face as usize];
            left *= gives.back + gives.through;
            tint = tint.times(gives.tint);
            at = at + direction * met.distance;
            let normal;
            (direction, normal) = onward(&gives, facing(&met, direction), index, bounce);
            at = at + normal * OFF;
            let Some(next) = self.first(at, direction, way.reach) else {
                add(left, tint);
                return sum;
            };
            let share = way.share(next.distance);
            add(left * share, tint);
            left *= 1.0 - share;
            met = next;
        }
        sum
    }

    /// The map's own light that comes to `at` along `direction`, which meets the face `met` or none.
    fn shines(
        &self,
        met: Option<&Crossing>,
        at: Vec3,
        direction: Vec3,
        index: u32,
        way: &Way,
    ) -> Vec3 {
        let (mut met, mut at, mut direction) = (met.copied(), at, direction);
        let (mut light, mut left) = (Vec3::default(), WHITE);
        let mut bounce = 0;
        while let Some(face) = met {
            if bounce == way.lamps.min(BOUNCES) {
                return light;
            }
            let gives = self.gives[face.face as usize];
            let normal = facing(&face, direction);
            let back = face.normal.dot(direction) > 0.0;
            at = at + direction * face.distance;
            left = left.times(gives.tint);
            let mut add = |share: f32, back: bool, normal: Vec3| {
                let on = (self.shine).on(self.bvh, face.face as usize, back, at, normal);
                light = light + left.times(on) * share;
            };
            add(gives.back, back, normal);
            if gives.through > 0.0 {
                add(gives.through, !back, normal * -1.0);
            }
            left = left * (gives.back + gives.through);
            let normal;
            (direction, normal) = onward(&gives, facing(&face, direction), index, bounce);
            at = at + normal * OFF;
            met = self.first(at, direction, ENDLESS);
            bounce += 1;
        }
        light + left.times(self.shine.sky.along(direction))
    }

    /// The first face of a ray.
    fn first(&self, at: Vec3, direction: Vec3, reach: f32) -> Option<Crossing> {
        let mut crossings = Vec::new();
        self.bvh.crossings(at, direction, reach, &mut crossings);
        crossings.first().copied()
    }

    /// Whether an eye sees the point.
    pub fn seen(&self, point: &Point, way: &Way) -> bool {
        self.places(point, way).next().is_some()
    }

    /// Up to [`EYES`] of the eyes that see the point, as spread over its directions as those are.
    pub fn eyes_of(&self, point: &Point, way: &Way) -> Vec<Vec3> {
        self.places(point, way).take(EYES).collect()
    }

    fn places<'s>(&'s self, point: &Point, way: &Way) -> impl Iterator<Item = Vec3> + use<'s> {
        let (point, directions) = (*point, directions(point, way));
        let count = directions.len();
        (0..count)
            .filter_map(move |index| directions[index * STRIDE % count])
            .filter_map(move |direction| {
                let end = self.bvh.hidden_from(point.at, direction, FAR, point.skip);
                let distance = self.eyes.along(point.at, direction, end)?;
                Some(point.at + direction * distance)
            })
    }

    /// The faces a ray of the point crosses within `reach`, the nearest first, without the backs it passes.
    fn crossings(&self, point: &Point, direction: Vec3, reach: f32) -> Vec<Crossing> {
        let mut crossings = Vec::new();
        self.bvh
            .crossings(point.at, direction, reach, &mut crossings);
        crossings.retain(|crossing| {
            crossing.distance >= point.skip || direction.dot(crossing.normal) < 0.0
        });
        crossings
    }

    /// Whether `eye` sees the place `at` of a face from the face's undrawn side.
    fn looks_through(&self, crossing: &Crossing, at: Vec3, eye: Vec3) -> bool {
        self.through[crossing.face as usize] && !crossing.drawn_to(eye) && {
            let away = eye - at;
            let far = away.dot(away).sqrt();
            self.bvh.hidden_from(at, away * (1.0 / far), far, 0.0) >= far
        }
    }
}

/// A face's unit normal on the side a ray along `direction` meets.
fn facing(met: &Crossing, direction: Vec3) -> Vec3 {
    let normal = met.normal * (1.0 / met.normal.dot(met.normal).sqrt());
    if normal.dot(direction) > 0.0 {
        normal * -1.0
    } else {
        normal
    }
}

/// The direction by which the light on a face is asked for, the face being the one of number `bounce` that a ray of the
/// point's direction of number `index` meets on the side of `normal`; and the side it is asked for on: of the light that
/// leaves it on this side a part fell on the other.
fn onward(gives: &Gives, mut normal: Vec3, index: u32, bounce: u32) -> (Vec3, Vec3) {
    let [mut u, v] = [0, 1].map(|k| {
        let place = (index + 1).wrapping_mul(STEPS[2 * bounce as usize + k]);
        (place >> 8) as f32 / (1 << 24) as f32
    });
    u *= gives.back + gives.through;
    if u < gives.through {
        u /= gives.through;
        normal = normal * -1.0;
    } else {
        u = (u - gives.through) / gives.back.max(1e-6);
    }
    let (tangent, bitangent) = frame(normal);
    let (sin, cos) = (std::f32::consts::TAU * v).sin_cos();
    let across = u.min(1.0).sqrt();
    let direction =
        tangent * (across * cos) + bitangent * (across * sin) + normal * (1.0 - u).max(0.0).sqrt();
    (direction, normal)
}

/// The way's directions about a point; `None` for one under its face.
fn directions(point: &Point, way: &Way) -> Vec<Option<Vec3>> {
    let (tangent, bitangent) = frame(point.normal);
    way.directions
        .iter()
        .map(|local| {
            let direction = tangent * local.x + bitangent * local.y + point.normal * local.z;
            (direction.dot(point.face) > way.over).then_some(direction)
        })
        .collect()
}

impl Way {
    /// How open a face at `distance` leaves a direction.
    fn share(&self, distance: f32) -> f32 {
        let t = ((distance - self.full) / (self.reach - self.full)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

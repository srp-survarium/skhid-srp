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

use crate::bvh::{Bvh, Crossing, Ray};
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
    /// The directions, in the point's frame too, by which the eyes that see the point are looked for, in this order
    /// ([`seeking`]); none: it is not looked at for its eyes.
    pub eyes: Vec<Vec3>,
    /// Where it looks for more eyes when those found fewer than [`EYES`]: places of a disc of radius 1, which lies with
    /// [`NEAR`] of its size about each direction that found one ([`about`]). The directions' own x and y are places of a disc
    /// over which they are spread evenly, so that these are too. None: it does not look for more.
    pub about: Vec<Vec3>,
    /// How many faces after one another the light that reaches the point by a closed direction may come from, at most
    /// [`BOUNCES`]. 0: none, a closed direction is black.
    pub bounces: u32,
    /// How many faces after one another the map's own light is followed over, at most [`BOUNCES`]. 0: it is not asked for.
    pub lamps: u32,
    /// How far off a face still darkens the point by its nearness alone, metres; 0: none does. The contact shade: the point
    /// has less than its true light by the mean over its directions of how near each is closed, 1 at a touch and 0 from
    /// here on. It is no light's work. It is there for the eye, to hold together what meets in a corner.
    pub contact: f32,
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
    /// The share of an even light it receives: what is open, and what the faces that close the rest give back; less the
    /// contact shade ([`Way::contact`]), and so is its colour.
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

/// The most eyes a point is looked at for. By a gap of centimetres each sees something else beside the point: the mean over
/// 16 of them was off by 0.1.
pub const EYES: usize = 64;
/// How many of them each of its directions is asked for, the next ones in turn: all of them come to as many directions.
pub const EACH: usize = 16;
/// How many directions more than its own a point looks for them by.
pub const MANY: usize = 1 << 13;
/// And how many more about those that found some, when they are fewer than [`EYES`].
const ABOUT: usize = 1 << 12;
/// How far about them, on the disc of [`Way::about`]: four times as far as those before are from one another. Of a slit's
/// that found an eye each is about so far from the next.
pub const NEAR: f32 = 0.08;
/// How far a point looks for an eye, metres.
pub const FAR: f32 = 40.0;

/// The directions by which a point's eyes are looked for ([`Way::eyes`]): its `own`, and then `many` of the same kind, for
/// one that eyes see by a narrow gap. The search ends when it has enough of them, so the first of either, however many,
/// are spread evenly: each comes the golden section of them all after the one before.
pub fn seeking(own: &[Vec3], many: &[Vec3]) -> Vec<Vec3> {
    let in_turn = |directions: &[Vec3]| {
        let count = directions.len();
        let step = step(count);
        let turn = |index: usize| directions[index * step % count];
        (0..count).map(turn).collect::<Vec<_>>()
    };
    [in_turn(own), in_turn(many)].concat()
}

/// The places of [`Way::about`]: the middle, and then each far from those before it, however many are taken.
pub fn about() -> Vec<Vec3> {
    let place = |index: usize| {
        // The two fractions' steps of a sequence that fills a square evenly.
        let [share, turn] = [0.754_877_666_246_693, 0.569_840_290_998_053]
            .map(|step: f64| (index as f64 * step).fract());
        let (sin, cos) = (std::f64::consts::TAU * turn).sin_cos();
        Vec3::new(
            (share.sqrt() * cos) as f32,
            (share.sqrt() * sin) as f32,
            0.0,
        )
    };
    (0..ABOUT).map(place).collect()
}

/// The first number from the golden section of `count` on that shares no divisor with it: steps of it take each of so many
/// once.
fn step(count: usize) -> usize {
    let shared = |mut a: usize, mut b: usize| {
        while b > 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let golden = (count as f64 * 0.618_033_988_749_895).round() as usize;
    (golden.max(1)..)
        .find(|&step| shared(step, count) <= 1)
        .expect("1 more than any multiple of it does")
}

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
        let directions = directions(point, way, &way.directions);
        let far = if way.lamps > 0 { ENDLESS } else { way.reach };
        let crossed: Vec<(u32, Vec3, Vec<Crossing>)> = (0..)
            .zip(&directions)
            .filter_map(|(index, &direction)| {
                let crossings = self.crossings(point, direction?, far, index);
                Some((index, direction?, crossings))
            })
            .collect();
        let through = |crossed: &[Crossing]| {
            (crossed.first()).is_some_and(|crossing| self.through[crossing.face as usize])
        };
        let eyes = if !way.eyes.is_empty()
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
        let mut touched = 0.0;
        for (index, direction, crossed) in &crossed {
            // For each eye, the face that closes the direction.
            let closing: Vec<Option<&Crossing>> = if eyes.is_empty() {
                vec![crossed.first()]
            } else {
                let closes = |crossing: &&Crossing, eye| {
                    !self.looks_through(crossing, point.at + *direction * crossing.distance, eye)
                };
                let each = eyes.len().min(EACH);
                (0..each)
                    .map(|turn| eyes[(*index as usize * each + turn) % eyes.len()])
                    .map(|eye| crossed.iter().find(|crossing| closes(crossing, eye)))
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
                touched += each * closing.map_or(0.0, |crossing| way.touch(crossing.distance));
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
        let left = 1.0 - touched * scale;
        view.light *= scale * left;
        view.colour = view.colour * (scale * left);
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
            let Some(next) = self.first(at, direction, way.reach, index) else {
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
                let on = (self.shine).on(self.bvh, face.face as usize, back, at, normal, index);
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
            met = self.first(at, direction, ENDLESS, index);
            bounce += 1;
        }
        light + left.times(self.shine.sky.along(direction))
    }

    /// The first face in the way of the light by a point's direction of number `index`, from `at` on.
    fn first(&self, at: Vec3, direction: Vec3, reach: f32, index: u32) -> Option<Crossing> {
        let mut crossings = Vec::new();
        let ray = Ray::Light(index);
        self.bvh
            .crossings(at, direction, reach, ray, &mut crossings);
        crossings.first().copied()
    }

    /// Whether an eye sees the point.
    pub fn seen(&self, point: &Point, way: &Way) -> bool {
        (way.eyes.iter()).any(|&local| self.eye(point, way, local).is_some())
    }

    /// Up to [`EYES`] of the eyes that see the point, as spread over its directions as those are.
    pub fn eyes_of(&self, point: &Point, way: &Way) -> Vec<Vec3> {
        let eyes = |directions: &mut dyn Iterator<Item = Vec3>| -> Vec<(Vec3, Vec3)> {
            directions
                .filter_map(|local| Some((local, self.eye(point, way, local)?)))
                .take(EYES)
                .collect()
        };
        let mut found = eyes(&mut way.eyes.iter().copied());
        if !found.is_empty() && found.len() < EYES {
            let spots: Vec<Vec3> = found.iter().map(|&(local, _)| local).collect();
            // Each spot in turn, so that wherever it ends all have been looked about alike. What is near two of them is the
            // first one's.
            let mut more = (0..way.about.len() / spots.len()).flat_map(|turn| {
                let (off, spots) = (way.about[turn] * NEAR, &spots);
                (0..spots.len()).filter_map(move |at| {
                    let [x, y] = [spots[at].x + off.x, spots[at].y + off.y];
                    let near =
                        |spot: &Vec3| (x - spot.x).powi(2) + (y - spot.y).powi(2) < NEAR * NEAR;
                    let up = 1.0 - x * x - y * y;
                    (up > 0.0 && !spots[..at].iter().any(near)).then(|| Vec3::new(x, y, up.sqrt()))
                })
            });
            let more = eyes(&mut more);
            if !more.is_empty() {
                found = more;
            }
        }
        found.into_iter().map(|(_, eye)| eye).collect()
    }

    /// The eye that a direction in the point's frame leads to.
    fn eye(&self, point: &Point, way: &Way, local: Vec3) -> Option<Vec3> {
        let direction = directions(point, way, &[local])[0]?;
        let end = self.bvh.hidden_from(point.at, direction, FAR, point.skip);
        let distance = self.eyes.along(point.at, direction, end)?;
        Some(point.at + direction * distance)
    }

    /// The faces in the way of the light by a point's direction of number `index` within `reach`, the nearest first, without
    /// the backs it passes.
    fn crossings(&self, point: &Point, direction: Vec3, reach: f32, index: u32) -> Vec<Crossing> {
        let mut crossings = Vec::new();
        self.bvh.crossings(
            point.at,
            direction,
            reach,
            Ray::Light(index),
            &mut crossings,
        );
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

/// `directions` of the way about a point; `None` for one under its face.
fn directions(point: &Point, way: &Way, directions: &[Vec3]) -> Vec<Option<Vec3>> {
    let (tangent, bitangent) = frame(point.normal);
    directions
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

    /// How much a face at `distance` darkens a direction by its nearness ([`Way::contact`]).
    fn touch(&self, distance: f32) -> f32 {
        if distance < self.contact {
            1.0 - distance / self.contact
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bvh::{Face, Holes, Sides, Skin};
    use crate::texels::hemisphere;
    use crate::volume::Box3;

    #[test]
    fn what_is_near_darkens_by_its_nearness_and_what_is_not_does_not() {
        const CONTACT: f32 = 0.25;
        for height in [0.01, 0.05, 0.1, 0.2, 0.3] {
            // A wide ceiling so high over the point.
            let corner = |x: f32, z: f32| Vec3::new(x * 50.0, height, z * 50.0);
            let faces = [
                [corner(-1.0, -1.0), corner(3.0, -1.0), corner(-1.0, 3.0)],
                [corner(3.0, 3.0), corner(-1.0, 3.0), corner(3.0, -1.0)],
            ]
            .map(|corners| Face {
                corners,
                skin: Skin::Solid,
                sides: Sides::Both,
            });
            let low = Vec3::new(-1.0, -1.0, -1.0);
            let volume = Box3 {
                min: low,
                max: low * -1.0,
            };
            let plain = Plain {
                bvh: &Bvh::build(&faces, Holes::default()),
                through: &[false; 2],
                eyes: &Eyes::of(&faces, &Holes::default(), &[], &volume),
                gives: &[Gives {
                    back: 0.5,
                    through: 0.0,
                    tint: WHITE,
                }; 2],
                shine: &Shine::none(),
            };
            let up = Vec3::new(0.0, 1.0, 0.0);
            let point = Point {
                at: Vec3::default(),
                skip: 0.0,
                normal: up,
                way: 0,
                face: up,
                model: 0,
            };
            let [truth, shaded] = [0.0, CONTACT].map(|contact| {
                let way = Way {
                    directions: hemisphere(1024),
                    over: 0.0,
                    full: 0.25,
                    reach: 1.0,
                    eyes: Vec::new(),
                    about: Vec::new(),
                    bounces: 2,
                    lamps: 0,
                    contact,
                };
                plain.look(&point, &way)
            });
            assert_eq!(truth.open, shaded.open, "it closes nothing");
            // The mean over the cosine of 1 - height / cosine / CONTACT, where that is over 0.
            let near = (1.0 - height / CONTACT).max(0.0).powi(2);
            for (truth, shaded) in [
                (truth.light, shaded.light),
                (truth.colour.y, shaded.colour.y),
            ] {
                let left = shaded / truth;
                assert!(
                    (left - (1.0 - near)).abs() < 0.005,
                    "{height}: {left} left, not {}",
                    1.0 - near
                );
            }
        }
    }
}

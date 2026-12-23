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

use bytemuck::{Pod, Zeroable};

use crate::bvh::{Bvh, Crossing};
use crate::eyes::Eyes;
use crate::math::Vec3;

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
    /// How far a direction above the horizon looks for a face before it is the sky's, metres.
    pub sky: Option<f32>,
    /// Whether the point is looked at for its eyes.
    pub eyes: bool,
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
    /// The mean of its directions, each as much as it is closed.
    pub blocked: Vec3,
    /// The share of its directions above the horizon that meet no face; 1 when it has none, or did not look.
    pub sky: f32,
    /// How far the nearest face within reach is; the reach when there is none.
    pub near: f32,
    /// How many directions meet a face within reach, and how many of those meet its back.
    pub met: u32,
    pub inside: u32,
    /// How many eyes it is the mean over; 0: what the nearest faces say.
    pub eyes: u32,
}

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
}

impl Plain<'_> {
    pub fn look(&self, point: &Point, way: &Way) -> View {
        let directions = directions(point, way);
        let crossed: Vec<(Vec3, Vec<Crossing>)> = directions
            .iter()
            .flatten()
            .map(|&direction| (direction, self.crossings(point, direction, way.reach)))
            .collect();
        let through = |crossed: &[Crossing]| {
            crossed
                .first()
                .is_some_and(|crossing| self.through[crossing.face as usize])
        };
        let eyes = if way.eyes
            && point.model == 0
            && crossed.iter().any(|(_, crossed)| through(crossed))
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
        let (mut up, mut clear) = (0.0, 0.0);
        for (direction, crossed) in &crossed {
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
            let (mut open, mut unmet) = (0.0, 0.0);
            for closing in closing {
                open += each * closing.map_or(1.0, |crossing| way.share(crossing.distance));
                unmet += each * f32::from(u8::from(closing.is_none()));
            }
            view.open += open;
            view.blocked = view.blocked + *direction * (1.0 - open);
            if let Some(sky) = way.sky
                && direction.y > 0.0
            {
                up += 1.0;
                let from = point.at + *direction * way.reach;
                if unmet > 0.0 && !self.bvh.any(from, *direction, sky - way.reach) {
                    clear += unmet;
                }
            }
            if let Some(first) = crossed.first() {
                view.near = view.near.min(first.distance);
                view.met += 1;
                view.inside += u32::from(direction.dot(first.normal) > 0.0);
            }
        }
        let scale = 1.0 / crossed.len().max(1) as f32;
        view.open *= scale;
        view.blocked = view.blocked * scale;
        view.sky = if up > 0.0 { clear / up } else { 1.0 };
        view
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

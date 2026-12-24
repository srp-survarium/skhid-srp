//! Patch 475: what the match asks its physics world, answered by `crates/physics` (docs/PLAN-RUST-ENGINE.md, part 1e):
//! what a ray meets first, all that it meets, who is within a blast's reach, how a trap gets out of what it stands in,
//! and whether somebody is in a sensor. bullet_physics_world::ray_test 0x75E20, ray_query 0x77560,
//! get_all_objects_in_radius 0x760C0 and recover_from_penetrations 0x763D0 whole, and the test inside
//! ghost_object_contact_test 0x357C20.

#![forbid(unsafe_code)]

use core::cmp::Ordering;

use physics::motion::IDENTITY;
use physics::overlap::{Held, Reach};
use physics::pair_detector::{Transform, Vec3, WorldShape};
use physics::ray::{ConvexShape, RayFlags};

use crate::frame::flip;
use crate::parts::{self, Whole};
use crate::ray_cast::Way;
use crate::vostok::questions::{
    Answered, AskedWorld, FoundList, GamePlace, GamePoint, HeldShape, HitList, PlaceAnswer, RayAnswer, RayHit, Requester,
    SensorQuestion,
};
use crate::vostok::ray_cast::TakesRay;
use crate::vostok::shapes::{Candidate, QueriedObject, QueriedWorld, Spot};
use crate::vostok::{
    Context, Flow, OrigObjectQueryForWorldQuestionsOnReach as OriginalReach,
    OrigRayQueryForWorldQuestionsOnRayThrough as OriginalThrough, OrigRayTestForWorldQuestionsOnRay as OriginalRay,
    OrigRecoverForWorldQuestionsOnPushOut as OriginalPushOut, WorldQuestionsOnSensorExit,
};

/// A mesh's normal is its triangle's own, whichever side of it was hit (kF_KeepUnflippedNormal).
pub const OWN_NORMALS: RayFlags = RayFlags(2);
const TURNED_NORMALS: RayFlags = RayFlags(0);

/// The first thing a ray meets.
#[allow(clippy::too_many_arguments)]
pub fn on_ray(
    _original: &OriginalRay,
    world: &mut AskedWorld<'_>,
    answer: &mut RayAnswer<'_>,
    origin: &GamePoint,
    direction: &GamePoint,
    length: f32,
    group: u32,
    mask: u32,
    requester: Requester,
    own_normals: u32,
) -> Answered {
    let line = Line::of(origin.there(), direction.there(), length);
    // of the last argument the game reads the low byte
    let normals = if own_normals as u8 != 0 { OWN_NORMALS } else { TURNED_NORMALS };
    answer.give(first(&world.everything(), line, normals, Asker { group: group as u16, mask: mask as u16, requester }))
}

/// Who asks for a ray, and for what.
#[derive(Clone, Copy)]
pub struct Asker {
    pub group: u16,
    pub mask: u16,
    pub requester: Requester,
}

/// The first thing on a line that its asker meets.
pub fn first(world: &QueriedWorld<'_>, line: Line, normals: RayFlags, by: Asker) -> Option<RayHit> {
    let mut first = First { line, normals, hit: None };
    line.way().through(world, |_, found| found.is_shot_at(by.group, by.mask, by.requester), &mut first);
    first.hit
}

/// The first of what was `hit` and what a line meets of one object, were it at `place`.
pub fn first_with(
    hit: Option<RayHit>,
    line: Line,
    normals: RayFlags,
    by: Asker,
    found: &Candidate<'_>,
    place: impl FnOnce(Transform) -> Transform,
) -> Option<RayHit> {
    let mut first = First { line, normals, hit };
    if found.is_shot_at(by.group, by.mask, by.requester) {
        let mut object = found.object();
        let (shape, place) = (object.shape(), place(object.place()));
        line.way().try_at(&mut object, &shape, &place, None, &mut first);
    }
    first.hit
}

/// Everything a ray meets, the nearest first.
#[allow(clippy::too_many_arguments)]
pub fn on_ray_through(
    _original: &OriginalThrough,
    world: &mut AskedWorld<'_>,
    origin: &GamePoint,
    direction: &GamePoint,
    length: f32,
    hits: &mut HitList<'_>,
    group: u32,
    mask: u32,
) {
    let line = Line::of(origin.there(), direction.there(), length);
    let (group, mask) = (group as u16, mask as u16);
    let mut all = Every { line, hits };
    line.way().through(&world.everything(), |_, found| found.meets(group, mask), &mut all);
    let start = flip(line.from);
    hits.as_mut_slice().sort_unstable_by(|a, b| {
        distance_squared(a.point, start)
            .total_cmp(&distance_squared(b.point, start))
            // of two as near, always the same one: the order they were found in is not the same in every game
            .then(a.part.cmp(&b.part))
            .then(in_order(a.normal, b.normal))
    });
}

/// The objects a ball touches, the nearest first.
pub fn on_reach(
    _original: &OriginalReach,
    world: &mut AskedWorld<'_>,
    centre: &GamePoint,
    radius: f32,
    group: u32,
    mask: u32,
    found: &mut FoundList<'_>,
) {
    let (group, mask) = (group as u16, mask as u16);
    let place = Transform { origin: centre.there(), ..IDENTITY };
    let ball = Held { shape: &WorldShape::Sphere, margin: radius, place: &place };
    let reach = Reach::of(ConvexShape::Sphere { margin: radius }, place);
    let (near, whole) = (reach.in_world(), Whole::alone(&place));
    world.everything().walk(|bounds| near.meets(bounds), |candidate| {
        let object = candidate.object();
        if candidate.meets(group, mask)
            && parts::deepest(ball, whole, &reach, &object.shape(), &object.place()).is_some()
        {
            found.push(object.found());
        }
    });
    found.as_mut_slice().sort_unstable_by(|a, b| {
        let (a, b) = (a.at(), b.at());
        distance_squared(a, place.origin).total_cmp(&distance_squared(b, place.origin)).then(in_order(a, b))
    });
}

/// How often a shape is pushed.
const PUSHES: u32 = 3;

/// Pushes a shape out of what it stands in. Whether it stands in nothing then, but for the last push, which is not looked
/// at again.
pub fn on_push_out(
    _original: &OriginalPushOut,
    world: &mut AskedWorld<'_>,
    shape: &mut HeldShape<'_>,
    from: &GamePlace,
    to: &mut PlaceAnswer<'_>,
    group: u32,
    mask: u32,
) -> bool {
    let (group, mask) = (group as u16, mask as u16);
    let (everything, shape) = (world.everything(), shape.read());
    let mut place = from.there();
    let mut is_free = false;
    for _ in 0..PUSHES {
        let ways = parts::ways_out(&everything, &shape, &place, |found| found.meets(group, mask));
        is_free = ways.is_empty();
        if is_free {
            break;
        }
        place.origin = ways.push(place.origin);
    }
    to.give(&place);
    is_free
}

/// Whether an object that a sensor's box met is in the sensor.
pub fn on_sensor(ctx: &mut Context<'_>) -> Flow<WorldQuestionsOnSensorExit> {
    let asked = SensorQuestion::at(ctx);
    let touched = are_in_each_other(&asked.other, &asked.sensor);
    asked.answer(touched);
    Flow::Exit(WorldQuestionsOnSensorExit::Answered)
}

/// Two objects of any shapes; two meshes never are, as in the original, which has no test for them.
fn are_in_each_other(one: &QueriedObject<'_>, other: &QueriedObject<'_>) -> bool {
    let (one, other) = ((one.shape(), one.place()), (other.shape(), other.place()));
    parts::way_out(&one.0, &one.1, &other.0, &other.1).is_some()
        || parts::way_out(&other.0, &other.1, &one.0, &one.1).is_some()
}

/// A ray's two ends, in the physics world's space.
#[derive(Clone, Copy)]
pub struct Line {
    from: Vec3,
    to: Vec3,
}

impl Line {
    pub fn of(from: Vec3, along: Vec3, length: f32) -> Line {
        Line { from, to: core::array::from_fn(|axis| from[axis] + along[axis] * length) }
    }

    fn way(&self) -> Way {
        Way::between(self.from, self.to)
    }

    /// Where on it a hit is.
    fn point(&self, fraction: f32) -> Vec3 {
        core::array::from_fn(|axis| self.from[axis] * (1.0 - fraction) + self.to[axis] * fraction)
    }
}

/// Keeps the first hit (closest_ray_result_callback::addSingleResult 0x75C40).
struct First {
    line: Line,
    normals: RayFlags,
    hit: Option<RayHit>,
}

impl TakesRay for First {
    fn closest(&self) -> f32 {
        self.hit.map_or(1.0, |hit| hit.fraction)
    }

    fn flags(&self) -> RayFlags {
        self.normals
    }

    fn number_of(&self, child: u32) -> u32 {
        child
    }

    fn add(&mut self, object: &mut QueriedObject<'_>, spot: &Spot<'_>, normal: Vec3, fraction: f32) -> f32 {
        // the ball around a hit model's targets is not hit
        if spot.child.is_none_or(|child| !child.shape().is_bound()) {
            // an object that is one primitive has the number of a first child
            let part = spot.number().or(Some((0, true)));
            self.hit = Some(RayHit::on(object, part, self.line.point(fraction), normal, fraction));
        }
        self.closest()
    }
}

/// Keeps every hit (AllHitsRayResultCallback::addSingleResult 0x73630).
struct Every<'a, 't> {
    line: Line,
    hits: &'a mut HitList<'t>,
}

impl TakesRay for Every<'_, '_> {
    fn closest(&self) -> f32 {
        1.0
    }

    fn flags(&self) -> RayFlags {
        OWN_NORMALS
    }

    fn number_of(&self, child: u32) -> u32 {
        child
    }

    fn add(&mut self, object: &mut QueriedObject<'_>, spot: &Spot<'_>, normal: Vec3, fraction: f32) -> f32 {
        self.hits.push(RayHit::on(object, spot.number(), self.line.point(fraction), normal, fraction));
        self.closest()
    }
}

fn distance_squared(a: Vec3, b: Vec3) -> f32 {
    let [x, y, z] = core::array::from_fn(|axis| a[axis] - b[axis]);
    z * z + y * y + x * x
}

fn in_order(a: Vec3, b: Vec3) -> Ordering {
    a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])).then(a[2].total_cmp(&b[2]))
}

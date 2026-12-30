//! Things that are thrown or dropped and then fall, land, roll and lie: a grenade, a battery. Bullet's rigid bodies
//! (`btDiscreteDynamicsWorld::internalSingleStepSimulation` 0x9B390 with `btSequentialImpulseConstraintSolver`), as far
//! as these two use them: one body against what stands, or two bodies against each other.
//!
//! The flight is the original's to the bit until a thing touches something: the fall 0x8C690, the move 0x8B2D0 and the
//! swept ball that stops it at a surface 0x9C780. What it does then is the original's solver on contacts found another
//! way. The original keeps up to four contacts of a pair from step to step, which is in no saved world and in no
//! game's own history: after a rollback a game has the contacts of the future it left, and so its grenade lies
//! elsewhere than another game's. Here every step finds all of a thing's contacts where it is. So a step's result is
//! the body's, the world's and the time's alone, and those a world has.
//!
//! Derived from Bullet Continuous Collision Detection and Physics Library,
//! Copyright (c) 2003-2006 Erwin Coumans http://continuousphysics.com/Bullet/
//!
//! This software is provided 'as-is', without any express or implied warranty. In no event will the authors
//! be held liable for any damages arising from the use of this software. Permission is granted to anyone to
//! use this software for any purpose, including commercial applications, and to alter it and redistribute it
//! freely, subject to the following restrictions:
//!
//! 1. The origin of this software must not be misrepresented; you must not claim that you wrote the original
//!    software. If you use this software in a product, an acknowledgment in the product documentation would
//!    be appreciated but is not required.
//! 2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the
//!    original software.
//! 3. This notice may not be removed or altered from any source distribution.
//!
//! This file is an altered version.

use engine_math::Vec3;

use crate::body::inverse_inertia_there;
use crate::cast::Turning;
use crate::closest_points;
use crate::motion::{Motion, integrate};
use crate::overlap::{Held, Reach, nearest};
use crate::pair_detector::{Transform, Triangle, WorldShape};
use crate::ray::ConvexShape;
use crate::sqrt;

/// 0xA2DBB4: a sixtieth of a second, the step the original's numbers are given for.
const WHOLE_STEP_S: f32 = f32::from_bits(0x3C88_8889);
/// Steps a second, at least.
const STEPS_A_SECOND: u32 = 60;
/// 0x9DA944: half of pi, the most a body turns in a step.
const LARGEST_TURN: f32 = core::f32::consts::FRAC_PI_2;
/// 0xA2D7DC: how far into a surface a whole step has to lead before the swept ball stops at it, metres
/// (`m_allowedCcdPenetration`, the dispatcher's settings +1Ch).
const ALLOWED_PENETRATION_M: f32 = 0.04;
/// `gContactBreakingThreshold`: how near a thing is touched, as a share of how far the thing reaches (0x8E560).
const NEAR: f32 = 0.02;
/// `m_erp`: the share of a penetration a step pushes out.
const PUSHED_OUT: f32 = 0.2;
/// `m_numIterations` as the game sets it (0x74B20).
const ROUNDS: usize = 2;
/// The most a contact pushes in a step, newton seconds (`m_upperLimit`).
const STRONGEST: f32 = 1e10;
/// `SIMD_EPSILON`: the squared speed along a surface under which it has no direction.
const NO_SLIDE: f32 = f32::EPSILON;
/// `gDeactivationTime`: how long a thing has to be slow to fall asleep, seconds.
const SLOW_S: f32 = 2.0;
/// How near a contact's normal has to be to a triangle's own for the thing to lie on the triangle's face.
const FLAT: f32 = 0.999;
/// The most contacts a thing has in a step. A box in a corner of three walls has twelve.
const MOST: usize = 16;

/// What a thing is made of, and how it takes the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Make {
    pub shape: ConvexShape,
    /// One over its kilograms.
    pub inverse_mass: f32,
    /// One over its moment of inertia about each of its own axes.
    pub inverse_inertia: Vec3,
    pub friction: f32,
    /// The force that pulls it down, newtons.
    pub weight: Vec3,
    /// The ball about its centre that is swept along its way: its radius, metres.
    pub ball: f32,
    /// How far it moves in a whole step before the ball is swept, metres. What the ball stops goes on no faster.
    pub far: f32,
    /// How slow it is when it tires; a grenade never does.
    pub tires: Option<Slow>,
}

/// The speeds under which a thing is slow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slow {
    /// Metres a second.
    pub linear: f32,
    /// Radians a second.
    pub angular: f32,
}

/// Whether a thing moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Slow for this long now, seconds.
    Awake { slow_for: f32 },
    Asleep,
}

/// A thing in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub make: Make,
    pub place: Transform,
    pub motion: Motion,
    pub state: State,
}

/// Something that stands.
#[derive(Clone, Copy, Debug)]
pub struct Standing<M> {
    pub shape: WorldShape,
    pub margin: f32,
    pub place: Transform,
    pub friction: f32,
    /// What the scene knows it by.
    pub met: M,
}

/// What a thing touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Met<M> {
    Standing(M),
    /// Another of the scene's things.
    Thing(usize),
}

/// Where a thing touches another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch<M> {
    pub met: Met<M>,
    /// The place on the thing.
    pub at: Vec3,
    /// Out of what it touches.
    pub normal: Vec3,
}

/// The things and what stands around them.
pub trait Scene {
    type Stands: Copy;

    fn count(&self) -> usize;
    /// None when others move it.
    fn body(&self, which: usize) -> Option<Thing>;
    fn put(&mut self, which: usize, body: &Thing);

    /// Whether two of the things touch at all.
    fn touch_each_other(&self, one: usize, other: usize) -> bool;

    /// Whether these triangles share a mesh on the same object and compound child.
    fn same_mesh(one: Self::Stands, other: Self::Stands) -> bool;

    /// Goes through what stands within reach and stops this thing.
    fn standing(&self, which: usize, within: &Reach, visit: impl FnMut(&Standing<Self::Stands>));

    /// When a ball on its way from one place to another first meets what stops this thing, standing or another thing, as
    /// a share of the way: a hit counts when `takes` its normal. A mesh offers a triangle when the ball meets the
    /// triangle's box, which is without the mesh's margin.
    fn sweep(
        &self,
        which: usize,
        ball: f32,
        from: &Transform,
        to: &Transform,
        takes: impl Fn(Vec3) -> bool,
    ) -> Option<f32>;
}

/// How a time is cut into steps: as few as are no longer than a sixtieth of a second, all of one length. A tick of
/// 50 ms is the original's three.
fn steps(ms: u32) -> (u32, f32) {
    let count = (ms * STEPS_A_SECOND).div_ceil(1000);
    (count, ms as f32 / 1000.0 / count as f32)
}

/// Moves every thing of a scene on by `ms`.
pub fn step(scene: &mut impl Scene, ms: u32) {
    let (count, dt) = steps(ms);
    for _ in 0..count {
        for which in 0..scene.count() {
            if let Some(mut body) = awake(scene, which) {
                body.fall(dt);
                let contacts = contacts(scene, which, &body, ContactPass::Push);
                body.push_off(&contacts, dt);
                scene.put(which, &body);
            }
        }
        for one in 1..scene.count() {
            for other in 0..one {
                let (Some(mut a), Some(mut b)) = (scene.body(one), scene.body(other)) else { continue };
                if scene.touch_each_other(one, other) && push_apart(&mut a, &mut b, dt) {
                    scene.put(one, &a);
                    scene.put(other, &b);
                }
            }
        }
        for which in 0..scene.count() {
            if let Some(mut body) = awake(scene, which) {
                body.move_on(scene, which, dt);
                body.tire(dt);
                scene.put(which, &body);
            }
        }
    }
}

fn awake(scene: &impl Scene, which: usize) -> Option<Thing> {
    scene.body(which).filter(|body| body.state != State::Asleep)
}

/// Where a thing is deepest in what it touches; none when it is in nothing.
pub fn touch<S: Scene>(scene: &S, which: usize) -> Option<Touch<S::Stands>> {
    let body = scene.body(which)?;
    let mut contacts = contacts(scene, which, &body, ContactPass::Notice);
    for other in (0..scene.count()).filter(|&other| other != which && scene.touch_each_other(which, other)) {
        if let Some(thing) = scene.body(other) {
            contacts.between(&body, &thing, Met::Thing(other));
        }
    }
    contacts
        .iter()
        .filter(|contact| contact.distance < 0.0)
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .map(|contact| Touch { met: contact.met, at: contact.at, normal: contact.normal })
}

impl Thing {
    /// 0x8C690 `integrateVelocities`, of a body only its weight pulls and nothing damps.
    fn fall(&mut self, dt: f32) {
        let push = self.make.inverse_mass * dt;
        let (weight, linear) = (self.make.weight.to_array(), self.motion.linear);
        self.motion.linear = [0, 1, 2].map(|k| linear[k] + weight[k] * push);
        let [x, y, z] = self.motion.angular;
        let turn = sqrt((x * x + y * y) + z * z);
        if turn * dt > LARGEST_TURN {
            let kept = (LARGEST_TURN / dt) / turn;
            self.motion.angular = self.motion.angular.map(|w| w * kept);
        }
    }

    /// 0x9C780 `integrateTransforms` for one body.
    fn move_on(&mut self, scene: &impl Scene, which: usize, dt: f32) {
        let share = dt / WHOLE_STEP_S;
        let ahead = integrate(&self.place, &self.motion, dt);
        let way = [0, 1, 2].map(|k| ahead.origin[k] - self.place.origin[k]);
        let far = self.make.far * share;
        let stop = if (way[1] * way[1] + way[2] * way[2]) + way[0] * way[0] > far * far {
            let to = Transform { basis: self.place.basis, origin: ahead.origin };
            let into = -(ALLOWED_PENETRATION_M * share);
            let takes = |n: Vec3| (n.z * way[2] + n.y * way[1]) + n.x * way[0] < into;
            scene.sweep(which, self.make.ball, &self.place, &to, takes).filter(|&t| t < 1.0)
        } else {
            None
        };
        let Some(t) = stop else {
            self.place = ahead;
            return;
        };
        self.place = integrate(&self.place, &self.motion, t * dt);
        let most = far / dt;
        let [x, y, z] = self.motion.linear;
        let speed2 = (y * y + z * z) + x * x;
        if speed2 > most * most {
            let unit = 1.0 / sqrt(speed2);
            // The sweep arrests the whole motion. Leaving the full spin from an
            // off-centre hit lets the next contact fling a stopped grenade away.
            let limited = |v: f32| (v * unit) * most;
            self.motion.linear = self.motion.linear.map(limited);
            self.motion.angular = self.motion.angular.map(limited);
        }
    }

    /// `updateActivationState` 0x9B880.
    fn tire(&mut self, dt: f32) {
        let (Some(slow), State::Awake { slow_for }) = (self.make.tires, self.state) else { return };
        let under = |v: [f32; 3], most: f32| Vec3::from_array(v).dot(Vec3::from_array(v)) < most * most;
        self.state = if !(under(self.motion.linear, slow.linear) && under(self.motion.angular, slow.angular)) {
            State::Awake { slow_for: 0.0 }
        } else if slow_for + dt > SLOW_S {
            self.motion = Motion { linear: [0.0; 3], angular: [0.0; 3] };
            State::Asleep
        } else {
            State::Awake { slow_for: slow_for + dt }
        };
    }

    /// What its contacts with what stands make of its motion.
    fn push_off<M: Copy>(&mut self, contacts: &Contacts<M>, dt: f32) {
        let (mut moving, mut ground) = (Moving::of(self), Moving::FIXED);
        solve(contacts, &mut moving, &mut ground, dt);
        self.motion = moving.motion();
    }

    /// How near something has to be to touch it: `getContactBreakingThreshold` 0x8E560.
    fn near(&self) -> f32 {
        let (shape, margin) = self.make.shape.solid();
        shape.motion_disc(margin) * NEAR
    }

    fn reach(&self) -> Reach {
        Reach::of(self.make.shape, self.place)
    }
}

/// A place where a body touches something, or is about to.
#[derive(Clone, Copy, Debug)]
struct Contact<M> {
    /// Out of what it touches.
    normal: Vec3,
    /// The place on the body.
    at: Vec3,
    /// Between the two; under 0, how deep they are in each other.
    distance: f32,
    friction: f32,
    met: M,
}

/// A body's contacts in a step.
struct Contacts<M> {
    held: [Option<Contact<M>>; MOST],
    count: usize,
    /// How near two contacts are one.
    near: f32,
}

impl<M: Copy> Contacts<M> {
    fn new(near: f32) -> Self {
        Contacts { held: [None; MOST], count: 0, near }
    }

    fn iter(&self) -> impl Iterator<Item = &Contact<M>> {
        self.held.iter().flatten()
    }

    /// Takes a contact on. Of two at one place that push one way the deeper stays; when there is no room, the
    /// shallowest goes.
    fn offer(&mut self, contact: Contact<M>) {
        let near = self.near;
        let twin = |held: &Contact<M>| {
            let apart = held.at - contact.at;
            apart.dot(apart) < near * near && held.normal.dot(contact.normal) > FLAT
        };
        let slot = match self.held.iter().position(|held| held.as_ref().is_some_and(twin)) {
            Some(twin) => twin,
            None if self.count < MOST => {
                self.count += 1;
                self.held[self.count - 1] = Some(contact);
                return;
            }
            None => (1..MOST).fold(0, |far, at| if self.distance(at) > self.distance(far) { at } else { far }),
        };
        if contact.distance < self.distance(slot) {
            self.held[slot] = Some(contact);
        }
    }

    /// Adjacent triangles can both meet a rounded tip at the same point with different normals.
    /// Replace the nearest such point so the tip receives only one impulse there.
    fn offer_face(&mut self, contact: Contact<M>, on_mesh: impl Fn(M) -> bool) {
        let mut within = self.near * self.near;
        let mut closest = None;
        for held in self.held.iter_mut().flatten() {
            let apart = held.at - contact.at;
            let distance = apart.dot(apart);
            if distance < within && on_mesh(held.met) {
                within = distance;
                closest = Some(held);
            }
        }
        if let Some(old) = closest {
            *old = contact;
        } else {
            self.offer(contact);
        }
    }

    fn distance(&self, slot: usize) -> f32 {
        self.held[slot].as_ref().map_or(f32::MAX, |held| held.distance)
    }

    /// Takes on where a thing touches another thing.
    fn between(&mut self, thing: &Thing, other: &Thing, met: M) {
        let (shape, margin) = other.make.shape.solid();
        let friction = thing.make.friction * other.make.friction;
        meet(thing, &shape, margin, &other.place, self.near, Manifold::Support, |normal, at, distance| {
            self.offer(Contact { normal, at, distance, friction, met });
        });
    }
}

#[derive(Clone, Copy)]
enum ContactPass {
    Push,
    Notice,
}

/// The contacts of a body with what stands around it.
fn contacts<S: Scene>(scene: &S, which: usize, body: &Thing, purpose: ContactPass) -> Contacts<Met<S::Stands>> {
    let near = body.near();
    let mut contacts = Contacts::new(near);
    let manifold = Manifold::against_scenery(body, purpose);
    scene.standing(which, &body.reach(), |standing| {
        let friction = body.make.friction * standing.friction;
        meet(body, &standing.shape, standing.margin, &standing.place, near, manifold, |normal, at, distance| {
            let point = Contact { normal, at, distance, friction, met: Met::Standing(standing.met) };
            if matches!(purpose, ContactPass::Push)
                && matches!(body.make.shape, ConvexShape::Capsule { .. })
                && matches!(standing.shape, WorldShape::Triangle(_))
            {
                contacts.offer_face(point, |met| matches!(met, Met::Standing(other) if S::same_mesh(other, standing.met)));
            } else {
                contacts.offer(point);
            }
        });
    });
    contacts
}

/// Use one point per fixed shape for fast impacts and for a grenade sliding against a fence.
/// Pushing on its other tip too can snag it. Slow boxes need all their support points to settle.
/// Keep the full set between two moving bodies, irrespective of which one is visited first.
#[derive(Clone, Copy)]
enum Manifold {
    Single,
    Support,
}

impl Manifold {
    fn against_scenery(body: &Thing, purpose: ContactPass) -> Self {
        // Use the body's sweep threshold in metres per whole step, independent of how a tick was split.
        let speed = Vec3::from_array(body.motion.linear);
        let fast = speed.dot(speed) * (WHOLE_STEP_S * WHOLE_STEP_S) > body.make.far * body.make.far;
        if fast || matches!((purpose, body.make.shape), (ContactPass::Push, ConvexShape::Capsule { .. })) {
            Self::Single
        } else {
            Self::Support
        }
    }
}

/// Finds where a body touches a shape: `touched` gets each place's normal, the point on the body and the distance.
///
/// For support, add each end (a capsule's two, a box's eight corners) that is near enough to the nearest point.
fn meet(
    body: &Thing,
    shape: &WorldShape,
    margin: f32,
    place: &Transform,
    near: f32,
    manifold: Manifold,
    mut touched: impl FnMut(Vec3, Vec3, f32),
) {
    let (own, own_margin) = body.make.shape.solid();
    let other = Held { shape, margin, place };
    let Some(main) = nearest(Held { shape: &own, margin: own_margin, place: &body.place }, other, near) else { return };
    let (normal, on_other) = (Vec3::from_array(main.normal_on_b), Vec3::from_array(main.point_on_b));
    touched(normal, on_other + normal * main.distance, main.distance);
    if matches!(manifold, Manifold::Single) {
        return;
    }
    let WorldShape::Triangle(triangle) = shape else {
        for (end, round) in ends(&own, own_margin) {
            let at = Transform { basis: body.place.basis, origin: body.place.apply(end) };
            let end = nearest(Held { shape: &WorldShape::Sphere, margin: round, place: &at }, other, near);
            if let Some(closest_points::Contact { normal_on_b, point_on_b, distance }) = end {
                let normal = Vec3::from_array(normal_on_b);
                touched(normal, Vec3::from_array(point_on_b) + normal * distance, distance);
            }
        }
        return;
    };
    let Some(face) = Face::of(triangle, place, normal) else { return };
    for (end, round) in ends(&own, own_margin) {
        let end = Vec3::from_array(body.place.apply(end));
        if let Some(above) = face.over(end) {
            let distance = (above - round) - margin;
            if distance <= near {
                touched(face.normal, end - face.normal * round, distance);
            }
        }
    }
}

/// The balls a shape's ends are, in its own frame: each one's middle and its radius.
fn ends(shape: &WorldShape, margin: f32) -> impl Iterator<Item = ([f32; 3], f32)> {
    let (count, half, round) = match *shape {
        WorldShape::Capsule { radius, half_height, up, .. } => {
            let mut half = [0.0; 3];
            half[up.index()] = half_height;
            (2, half, radius)
        }
        WorldShape::Box { half_extents } => (8, half_extents, margin),
        WorldShape::Sphere | WorldShape::Cylinder { .. } | WorldShape::Triangle(_) => (0, [0.0; 3], 0.0),
    };
    (0..count).map(move |end: usize| {
        // a capsule's half is zero but along its axis, so its two ends are all minus and all plus
        let side = |k: usize| if count == 2 { end } else { end >> k & 1 };
        ([0, 1, 2].map(|k| if side(k) == 0 { -half[k] } else { half[k] }), round)
    })
}

/// A triangle a body lies on, in the world.
struct Face {
    corners: [Vec3; 3],
    /// Its normal, on the body's side.
    normal: Vec3,
}

impl Face {
    /// None when the body, which the triangle pushes along `push`, is at an edge or a corner of it.
    fn of(triangle: &Triangle, place: &Transform, push: Vec3) -> Option<Face> {
        let [a, b, c] = triangle.0.map(|corner| Vec3::from_array(place.apply(corner)));
        let across = (b - a).cross(c - a);
        let length = across.length();
        if length == 0.0 {
            return None;
        }
        let normal = across * (1.0 / length);
        if normal.dot(push) > FLAT {
            Some(Face { corners: [a, b, c], normal })
        } else if normal.dot(push) < -FLAT {
            Some(Face { corners: [a, c, b], normal: -normal })
        } else {
            None
        }
    }

    /// How high a point is over the face; none when it is beside it.
    fn over(&self, point: Vec3) -> Option<f32> {
        let [a, b, c] = self.corners;
        let inside = |from: Vec3, to: Vec3| (to - from).cross(point - from).dot(self.normal) >= 0.0;
        (inside(a, b) && inside(b, c) && inside(c, a)).then(|| (point - a).dot(self.normal))
    }
}

/// A body as the solver has it.
struct Moving {
    inverse_mass: f32,
    /// One over its moment of inertia in the world: how a torque turns it.
    inverse_inertia: [Vec3; 3],
    centre: Vec3,
    linear: Vec3,
    angular: Vec3,
    /// What the contacts have changed so far.
    linear_change: Vec3,
    angular_change: Vec3,
}

impl Moving {
    /// Nothing moves it.
    const FIXED: Moving = Moving {
        inverse_mass: 0.0,
        inverse_inertia: [Vec3::ZERO; 3],
        centre: Vec3::ZERO,
        linear: Vec3::ZERO,
        angular: Vec3::ZERO,
        linear_change: Vec3::ZERO,
        angular_change: Vec3::ZERO,
    };

    fn of(body: &Thing) -> Moving {
        Moving {
            inverse_mass: body.make.inverse_mass,
            inverse_inertia: body.inverse_inertia().map(Vec3::from_array),
            centre: Vec3::from_array(body.place.origin),
            linear: Vec3::from_array(body.motion.linear),
            angular: Vec3::from_array(body.motion.angular),
            ..Moving::FIXED
        }
    }

    fn turned_by(&self, torque: Vec3) -> Vec3 {
        let [x, y, z] = self.inverse_inertia;
        Vec3::new(x.dot(torque), y.dot(torque), z.dot(torque))
    }

    /// How fast the place `lever` from its centre moves.
    fn speed_at(&self, lever: Vec3) -> Vec3 {
        self.linear + self.angular.cross(lever)
    }

    fn motion(&self) -> Motion {
        Motion {
            linear: (self.linear + self.linear_change).to_array(),
            angular: (self.angular + self.angular_change).to_array(),
        }
    }
}

impl Thing {
    /// One over its moment of inertia about the world's axes.
    pub fn inverse_inertia(&self) -> [[f32; 3]; 3] {
        inverse_inertia_there(&self.place.basis, self.make.inverse_inertia.to_array())
    }
}

/// `btSolverConstraint`: the two bodies held from moving into each other (or along each other) in one direction.
#[derive(Clone, Copy)]
struct Row {
    normal: Vec3,
    /// How its push turns each body: the lever's torque, and what that does.
    torques: [Vec3; 2],
    turns: [Vec3; 2],
    /// What one unit of push takes off the speed, inverted.
    share: f32,
    /// The push that makes the speed the wanted one.
    wanted: f32,
    pushed: f32,
}

impl Row {
    const NONE: Row = Row {
        normal: Vec3::ZERO,
        torques: [Vec3::ZERO; 2],
        turns: [Vec3::ZERO; 2],
        share: 0.0,
        wanted: 0.0,
        pushed: 0.0,
    };

    /// The row that takes `speed` off how fast the bodies move along `normal`.
    fn new(normal: Vec3, levers: [Vec3; 2], a: &Moving, b: &Moving, speed: f32) -> Row {
        let torques = [levers[0].cross(normal), levers[1].cross(-normal)];
        let turns = [a.turned_by(torques[0]), b.turned_by(torques[1])];
        let gives = |body: &Moving, turn: Vec3, lever: Vec3| body.inverse_mass + normal.dot(turn.cross(lever));
        let share = 1.0 / (gives(a, turns[0], levers[0]) + gives(b, -turns[1], levers[1]));
        Row { normal, torques, turns, share, wanted: -speed * share, pushed: 0.0 }
    }

    /// 0x96130 `resolveSingleConstraintRowGenericSIMD`: pushes until the speed is the wanted one, all in all no less
    /// than `least` and no more than `most`.
    fn push(&mut self, a: &mut Moving, b: &mut Moving, least: f32, most: f32) {
        let moved = (self.normal.dot(a.linear_change) + self.torques[0].dot(a.angular_change))
            + (self.torques[1].dot(b.angular_change) - self.normal.dot(b.linear_change));
        let all = (self.pushed + (self.wanted - moved * self.share)).max(least).min(most);
        let by = all - self.pushed;
        self.pushed = all;
        a.linear_change = a.linear_change + self.normal * (a.inverse_mass * by);
        a.angular_change = a.angular_change + self.turns[0] * by;
        b.linear_change = b.linear_change - self.normal * (b.inverse_mass * by);
        b.angular_change = b.angular_change + self.turns[1] * by;
    }
}

/// The contacts of `a` with `b`, as `convertContact` 0x986B0 makes them rows and the rounds solve them: no bounce (both have a restitution of 0), one direction of
/// friction a contact, along the slide; nothing kept from the step before.
fn solve<M: Copy>(contacts: &Contacts<M>, a: &mut Moving, b: &mut Moving, dt: f32) {
    let mut rows = [(Row::NONE, Row::NONE, 0.0); MOST];
    for (row, contact) in rows.iter_mut().zip(contacts.iter()) {
        let normal = contact.normal;
        let levers = [contact.at - a.centre, (contact.at - normal * contact.distance) - b.centre];
        let speed = a.speed_at(levers[0]) - b.speed_at(levers[1]);
        let into = normal.dot(speed);
        // a gap may close in the step, a penetration is pushed out in several
        let out = contact.distance / dt * if contact.distance > 0.0 { 1.0 } else { PUSHED_OUT };
        let slide = speed - normal * into;
        let slides = slide.dot(slide);
        let along = if slides > NO_SLIDE { slide * (1.0 / sqrt(slides)) } else { beside(normal) };
        *row = (
            Row::new(normal, levers, a, b, into + out),
            Row::new(along, levers, a, b, along.dot(speed)),
            contact.friction,
        );
    }
    let rows = &mut rows[..contacts.count];
    for _ in 0..ROUNDS {
        for (push, _, _) in rows.iter_mut() {
            push.push(a, b, 0.0, STRONGEST);
        }
        for (push, rub, friction) in rows.iter_mut() {
            let most = *friction * push.pushed;
            if most > 0.0 {
                rub.push(a, b, -most, most);
            }
        }
    }
}

/// `btPlaneSpace1`: a direction in the plane of a normal.
fn beside(n: Vec3) -> Vec3 {
    if n.z.abs() > core::f32::consts::FRAC_1_SQRT_2 {
        let k = 1.0 / sqrt(n.y * n.y + n.z * n.z);
        Vec3::new(0.0, -n.z * k, n.y * k)
    } else {
        let k = 1.0 / sqrt(n.x * n.x + n.y * n.y);
        Vec3::new(-n.y * k, n.x * k, 0.0)
    }
}

/// Two things that touch each other: whether they do. One asleep is woken.
fn push_apart(a: &mut Thing, b: &mut Thing, dt: f32) -> bool {
    if a.state == State::Asleep && b.state == State::Asleep {
        return false;
    }
    let near = a.near().min(b.near());
    if !a.reach().in_world().meets(&b.reach().in_world()) {
        return false;
    }
    let mut contacts = Contacts::new(near);
    contacts.between(a, b, ());
    if contacts.count == 0 {
        return false;
    }
    let (mut one, mut other) = (Moving::of(a), Moving::of(b));
    solve(&contacts, &mut one, &mut other, dt);
    (a.motion, b.motion) = (one.motion(), other.motion());
    for body in [a, b] {
        if body.state == State::Asleep {
            body.state = State::Awake { slow_for: 0.0 };
        }
    }
    true
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec;
    use std::vec::Vec;

    use super::*;
    use crate::cast::{Cast, CastEnd, Sweep, cast_triangle};
    use crate::motion::IDENTITY;
    use crate::pair_detector::{Axis, CastShape};

    const MARGIN: f32 = 0.04;

    struct Yard {
        things: Vec<Thing>,
        triangles: Vec<Triangle>,
    }

    impl Scene for Yard {
        type Stands = usize;

        fn count(&self) -> usize {
            self.things.len()
        }

        fn body(&self, which: usize) -> Option<Thing> {
            Some(self.things[which])
        }

        fn put(&mut self, which: usize, body: &Thing) {
            self.things[which] = *body;
        }

        fn touch_each_other(&self, _: usize, _: usize) -> bool {
            true
        }

        fn same_mesh(one: usize, other: usize) -> bool {
            one / 2 == other / 2 // each square is two triangles
        }

        fn standing(&self, _: usize, _: &Reach, mut visit: impl FnMut(&Standing<usize>)) {
            for (met, triangle) in self.triangles.iter().enumerate() {
                let shape = WorldShape::Triangle(*triangle);
                visit(&Standing { shape, margin: MARGIN, place: IDENTITY, friction: 0.5, met });
            }
        }

        fn sweep(&self, _: usize, ball: f32, from: &Transform, to: &Transform, takes: impl Fn(Vec3) -> bool) -> Option<f32> {
            let cast = Cast { shape: CastShape::Sphere, margin: ball, sweep: Sweep::between(from, to) };
            let mut first = 1.0;
            for triangle in &self.triangles {
                if let CastEnd::Hit { fraction, normal, .. } = cast_triangle(&cast, triangle, MARGIN, &IDENTITY, 0.0, first)
                    && takes(Vec3::from_array(normal))
                {
                    first = fraction;
                }
            }
            (first < 1.0).then_some(first)
        }
    }

    fn square(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> [Triangle; 2] {
        [Triangle([a, b, c]), Triangle([a, c, d])]
    }

    /// A floor at 0 and a wall across x = 5.
    fn yard(things: Vec<Thing>) -> Yard {
        let floor = square([-50.0, 0.0, -50.0], [-50.0, 0.0, 50.0], [50.0, 0.0, 50.0], [50.0, 0.0, -50.0]);
        let wall = square([5.0, -1.0, -50.0], [5.0, -1.0, 50.0], [5.0, 9.0, 50.0], [5.0, 9.0, -50.0]);
        Yard { things, triangles: floor.into_iter().chain(wall).collect() }
    }

    fn grenade(at: [f32; 3], linear: [f32; 3]) -> Thing {
        let mass = 0.3;
        Thing {
            make: Make {
                shape: ConvexShape::Capsule { implicit: [0.05, 0.05, 0.05], scaling: [1.0; 3], margin: 0.05, up: Axis::Y },
                inverse_mass: 1.0 / mass,
                inverse_inertia: Vec3::new(700.0, 1000.0, 700.0),
                friction: 0.5,
                weight: Vec3::new(0.0, -10.0 * mass, 0.0),
                ball: 0.04,
                far: 0.03,
                tires: None,
            },
            place: Transform { basis: IDENTITY.basis, origin: at },
            motion: Motion { linear, angular: [0.0; 3] },
            state: State::Awake { slow_for: 0.0 },
        }
    }

    fn battery(at: [f32; 3]) -> Thing {
        let still = grenade(at, [0.0; 3]);
        Thing {
            make: Make {
                shape: ConvexShape::Box { implicit: [0.11, 0.06, 0.16], margin: 0.04 },
                inverse_mass: 1.0,
                inverse_inertia: Vec3::new(60.0, 45.0, 90.0),
                weight: Vec3::new(0.0, -10.0, 0.0),
                ball: 0.01,
                far: 0.01,
                tires: Some(Slow { linear: 0.8, angular: 1.0 }),
                ..still.make
            },
            ..still
        }
    }

    fn run(yard: &mut Yard, ticks: usize, mut seen: impl FnMut(&Yard)) {
        for _ in 0..ticks {
            step(yard, 50);
            seen(yard);
        }
    }

    #[test]
    fn a_tick_is_three_of_the_originals_steps() {
        let (count, dt) = steps(50);
        assert_eq!((count, dt.to_bits()), (3, WHOLE_STEP_S.to_bits()));
        for ms in 1..=200 {
            let (count, dt) = steps(ms);
            assert!(dt <= WHOLE_STEP_S * 1.000_001, "{ms} ms: {count} steps of {dt}");
            assert!((count as f32 * dt - ms as f32 / 1000.0).abs() < 1e-6, "{ms} ms are not all stepped");
        }
    }

    #[test]
    fn a_fast_impact_has_one_contact_per_face_and_a_slow_box_has_support() {
        // Clear of the diagonal that cuts the floor into two triangles.
        let mut box_on_floor = battery([2.0, 0.139, -2.0]);
        let yard = yard(vec![box_on_floor]);
        for velocity in [[0.0, -4.0, 0.0], [1.0, -0.1, 0.0]] {
            box_on_floor.motion.linear = velocity;
            let hit = contacts(&yard, 0, &box_on_floor, ContactPass::Push);
            assert_eq!(hit.count, 1);
            assert!(hit.iter().all(|c| c.normal.y > 0.99 && c.distance < 0.0));
        }
        for velocity in [[0.0; 3], [0.2, -0.1, 0.0]] {
            box_on_floor.motion.linear = velocity;
            assert!(contacts(&yard, 0, &box_on_floor, ContactPass::Push).count >= 4);
        }
    }

    #[test]
    fn the_nearest_point_on_one_mesh_is_replaced_across_a_seam() {
        let mut contacts = Contacts::new(0.004);
        let point = |x, normal, distance, met| Contact {
            normal, at: Vec3::new(x, 0.0, 0.0), distance, friction: 0.5, met,
        };
        let face = Vec3::Y;
        let edge = Vec3::new(0.6, 0.8, 0.0);
        let wall = Vec3::new(1.0, 0.0, 0.0);
        let mut offer = |contact: Contact<usize>| contacts.offer_face(contact, |met| met == contact.met);
        offer(point(0.000, face, -0.003, 1));
        offer(point(0.006, face, -0.002, 1));
        offer(point(0.003, wall, -0.002, 2));
        // Within 4 mm of all three, closest on mesh 1 to its second point.
        offer(point(0.0035, edge, -0.001, 1));
        assert_eq!(contacts.count, 3);
        assert_eq!(contacts.iter().map(|p| p.normal).collect::<Vec<_>>(), [face, edge, wall]);
    }

    #[test]
    fn a_slow_grenade_uses_one_point_against_a_wall_but_both_tips_against_a_body() {
        let upright = grenade([4.92, 1.5, 1.0], [0.2, 0.0, 0.0]);
        let scene = yard(vec![upright]);
        assert_eq!(contacts(&scene, 0, &upright, ContactPass::Push).count, 1);
        let other = battery([5.11, 1.5, 1.0]);
        let mut pair = Contacts::new(upright.near());
        pair.between(&upright, &other, ());
        let hits = |y: f32| pair.iter().any(|point| (point.at.y - y).abs() < 0.001);
        assert!(hits(1.45) && hits(1.55));
    }

    #[test]
    fn glancing_throws_keep_skidding_across_a_broadphase_cell_boundary() {
        // The old integer grid put these two starts in different cells. The surface is the same.
        for height in [0.246, 0.247] {
            let mut scene = yard(vec![grenade([0.0, height, 2.0], [-14.0, -6.5, 0.0])]);
            run(&mut scene, 1, |_| ());
            assert!(scene.things[0].motion.linear[0] < -7.0);
            run(&mut scene, 19, |scene| assert!(scene.things[0].place.origin[1] > 0.0));
            assert!(scene.things[0].place.origin[0] < -5.0);
        }
    }

    #[test]
    fn a_direct_hit_slows_the_spin_too() {
        let mut thrown = grenade([0.0, 0.246, 2.0], [0.0, -16.0, 0.0]);
        thrown.motion.angular[2] = 70.0;
        let mut scene = yard(vec![thrown]);
        run(&mut scene, 1, |_| ());
        let after = scene.things[0].motion;
        assert!(Vec3::from_array(after.linear).length() < 2.0);
        assert!(Vec3::from_array(after.angular).length() < 35.0);
        // A straight-down throw must not take off along the floor on the next step.
        run(&mut scene, 79, |scene| {
            let [x, y, z] = scene.things[0].place.origin;
            assert!(y > 0.0 && x.abs() < 1.0 && (z - 2.0).abs() < 1.0, "position {x} {y} {z}");
        });
    }

    #[test]
    fn a_thrown_grenade_stays_above_the_ground_and_stops() {
        for (up, along, across) in [(3.0, 12.0, 0.0), (-6.0, 14.0, 3.0), (8.0, 4.0, -2.0), (0.0, 1.0, 0.0), (-20.0, 0.5, 0.0)] {
            let mut yard = yard(vec![grenade([0.0, 1.6, 0.0], [along, up, across])]);
            run(&mut yard, 400, |yard| {
                let [x, y, _] = yard.things[0].place.origin;
                assert!(y > 0.04 && x < 4.96, "thrown {along} {up} {across}: at {x} {y}");
            });
            let end = yard.things[0];
            let speed = Vec3::from_array(end.motion.linear).length();
            std::println!("{along} {up} {across}: lies at {:?}, {speed} m/s", end.place.origin);
            assert!(end.place.origin[1] < 0.2, "it does not lie: {end:?}");
            assert!(speed < 0.3, "it never stops: {end:?}");
        }
    }

    #[test]
    fn a_landing_is_told() {
        let mut yard = yard(vec![grenade([0.0, 1.0, 0.0], [0.0; 3])]);
        assert_eq!(touch(&yard, 0), None);
        let mut told = None;
        run(&mut yard, 40, |yard| told = told.or(touch(yard, 0)));
        let told = told.expect("it landed");
        assert!(matches!(told.met, Met::Standing(0 | 1)) && told.normal.y > 0.99, "{told:?}");
    }

    #[test]
    fn a_dropped_battery_lies_flat_and_falls_asleep() {
        let mut yard = yard(vec![battery([0.0, 1.0, 0.0])]);
        run(&mut yard, 100, |_| ());
        let lies = yard.things[0];
        std::println!("{lies:?}");
        assert_eq!(lies.state, State::Asleep);
        assert_eq!(lies.motion, Motion { linear: [0.0; 3], angular: [0.0; 3] });
        assert!((lies.place.origin[1] - 0.14).abs() < 0.02 && lies.place.basis[1][1] > 0.99, "{lies:?}");
        run(&mut yard, 100, |yard| assert_eq!(yard.things[0], lies));
    }

    #[test]
    fn a_grenade_wakes_the_battery_it_hits() {
        let mut yard = yard(vec![battery([0.0, 1.0, 0.0])]);
        run(&mut yard, 100, |_| ());
        let lay = yard.things[0].place.origin[0];
        yard.things.push(grenade([-0.5, 0.15, 0.0], [1.7, 0.0, 0.0]));
        let mut woken = false;
        run(&mut yard, 60, |yard| woken |= yard.things[0].state != State::Asleep);
        assert!(woken && yard.things[0].place.origin[0] > lay, "{:?}", yard.things);
        assert!(yard.things[1].place.origin[0] < yard.things[0].place.origin[0], "it went through: {:?}", yard.things);
    }

    /// What a rollback needs: from one state there is one future, whatever a game had simulated before it.
    #[test]
    fn a_state_has_one_future() {
        let mut first = yard(vec![battery([0.3, 0.6, 0.0]), grenade([-1.0, 1.0, 0.1], [2.5, 1.0, 0.0])]);
        run(&mut first, 20, |_| ());
        let kept = first.things.clone();
        run(&mut first, 30, |_| ());
        let mut again = yard(kept);
        run(&mut again, 30, |_| ());
        assert_eq!(first.things, again.things);
    }
}

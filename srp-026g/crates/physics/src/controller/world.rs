//! What a body asks the world it walks in, and what it is told.
//!
//! A step casts five sweeps and two rays (the sweep testers of `bullet_character_controller`, +210h..). They differ in
//! their shape and in which contacts they take (each tester's callback), and in nothing else: so a sweep is a value
//! ([`Sweep`]), its filter with it ([`Taken`]), and a world answers any of them the same way. Two sweeps that are equal
//! have one answer.

// The exe's comparisons are ported as written: `!(a > b)` and `a > b` differ on NaN, as `comiss` branches do.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use engine_math::Vec3;

use super::{TINY, UP};
use crate::cast::Cast;
use crate::pair_detector::{Axis, CastShape};
use crate::ray::ConvexShape;
use crate::sqrt;

/// The world a body walks in.
///
/// The world owns the order it meets things in, and with it which of two contacts at one fraction is the closest.
pub trait World {
    /// Which way its z points.
    const FRAME: Frame;
    /// What a contact is on, as the world names it.
    type Met: Copy;

    /// The closest contact the sweep takes.
    fn closest(&self, sweep: &Sweep) -> Option<Hit<Self::Met>>;

    /// The ground under a sweep down: `judge` says how a contact carries the body.
    fn ground(&self, sweep: &Sweep, judge: impl Fn(&Hit<Self::Met>) -> Footing) -> Option<Landed<Self::Met>>;

    /// How the walking body treats what was met.
    fn surface(&self, met: Self::Met) -> Surface;

    /// The ray of a second look (`ray_pick` 0x898C0, the steep ground's 0x849BB) from one point to another: the normal
    /// of what it meets. The executable casts it (`rayTestSingle` 0xA02D0) at the one object the sweep hit, its whole
    /// shape under its transform, never at the world.
    fn look(&self, met: Self::Met, from: Vec3, to: Vec3) -> Option<Vec3>;

    /// Whether what was met is a sphere, a capsule or a multisphere as a whole object, whose contact normal needs no
    /// second look at a wall (0x89B9D..0x89BB2).
    fn is_ball(&self, met: Self::Met) -> bool;

    /// The contact to carry off an edge when a sideways slide hits a wall and finds no ground below it.
    fn slide_normal(&self, slope: Vec3, wall: Vec3) -> Vec3;

    /// The normal of the face that was met, if it was a face: read by [`super::WallNormal::FaceMadeHorizontal`] only.
    fn face_normal(&self, met: Self::Met) -> Option<Vec3>;
}

/// Which way a world's z points. A step is the same numbers in both but for its end rounding, which is not odd: a value at
/// an exact half goes up, whatever its sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// The physics engine's: the executable's own numbers.
    Physics,
    /// The map files': z negated.
    Map,
}

/// A shape swept without turning, its axis along up, by its own numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// The controller's capsule (+1D0h): the half height is its straight part's.
    Capsule { radius: f32, half_height: f32 },
    /// The move test's cylinder: its core (the half height and the radius) and the margin around it.
    Cylinder { half_height: f32, radius: f32, margin: f32 },
    /// The move test's top.
    Sphere { radius: f32 },
}

/// A shape moved from one place to another, and which contacts it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub shape: Shape,
    /// Its origin at the start and at the end. The way is the end less the start (0x72EB0), not the displacement the end
    /// was made with.
    pub from: Vec3,
    pub to: Vec3,
    pub taken: Taken,
}

/// Which contacts a sweep takes: its callback's `addSingleResult`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Taken {
    /// Every one: the jump's sweep across (0x87B40) and the slide down a slope (0x88C90, the stock closest callback).
    Any,
    /// 0x88380, the jump's sweeps up and down: none on the rim ([`rim`]).
    Upright,
    /// 0x895F0, the move: none at its very start that is not ahead of `start` along `ahead` (unit). The top check's
    /// (0x85F50) read the main sweep's start, not their own shape's.
    Ahead { start: Vec3, ahead: Vec3 },
    /// 0x84420, down onto the ground: none over `floor` (+90h, the swept capsule's lower sphere centre at the start,
    /// whatever the contact's fraction) and none on the rim ([`rim`]).
    Ground { floor: f32 },
    /// 0x869D0, up to a ceiling: none under `floor` (the top sphere's centre at the start), and only those inside the
    /// circle by more than 1e-5.
    Ceiling { floor: f32 },
}

/// A contact of a sweep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit<M> {
    /// The share of the way done before it, 0..=1.
    pub t: f32,
    /// Where, on what was met.
    pub point: Vec3,
    /// From what was met to the shape, unit.
    pub normal: Vec3,
    pub met: M,
}

/// How a contact under the body carries it: the normal to walk by, and whether it is ground to stand on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    pub normal: Vec3,
    pub firm: bool,
}

/// The ground a sweep down ended on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landed<M> {
    pub hit: Hit<M>,
    pub footing: Footing,
}

/// How a body treats what it stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub walker: WalkerBehaviour,
    /// Set for a small round primitive ([`SmallRound`]).
    pub round: Option<SmallRound>,
}

/// `physic.walker_behaviour` of a game material. In the client the cooked face keeps it in the top 2 bits of its u16
/// (`get_walker_behaviour`, 0x356d00), and the ground test (0x84420) reads it (PROVEN). The mapping from the cooker's
/// material to the value is LIKELY, not proven.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum WalkerBehaviour {
    /// Ground where the slope is at most 55° (PROVEN): the down sweep's callback 0x84420 takes such a face's normal against
    /// `cc_max_slope_angle_cos` ([`super::Settings::max_slope_cos`]; 0.57358 in the game's `startup.cfg`).
    #[default]
    BySlope = 0,
    /// Always ground (`walk` faces: stairs, steep paths).
    Walk = 1,
    /// Never ground: the body slides off (`dont_walk`).
    DontWalk = 2,
}

impl WalkerBehaviour {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Walk,
            2 => Self::DontWalk,
            _ => Self::BySlope,
        }
    }
}

/// A sphere, a capsule or a cylinder under `cc_round_shapes_max_radius` of radius (0xA7AB04, 0.8 m in the game's
/// `startup.cfg`; a sphere's radius times its scaling, a capsule's radius, a cylinder's with its margin, `getRadius`
/// 0xA9BC0), which the down sweep's second look at steep ground
/// (0x84810) treats on its own. `upright`: how far the shape's own y axis is along the world's up, the absolute value
/// of `up . (M up)` with `M` the shape's world rotation sent through a quaternion (0x84190, 0x848C7..0x8496C).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SmallRound {
    Sphere,
    Capsule { upright: f32 },
    Cylinder { upright: f32 },
}

impl SmallRound {
    /// What a primitive that was met is to the second look, `max_radius` the game's
    /// ([`super::Settings::round_shapes_max_radius`]) and `rotation` its own as 0x84190 and `setRotation` 0x72A50 make
    /// it: for a whole object [`crate::motion::through_quaternion`] of its basis, for a compound's child
    /// [`crate::motion::child_hit_rotation`].
    pub fn of(met: &ConvexShape, max_radius: f32, rotation: impl FnOnce() -> [[f32; 3]; 3]) -> Option<SmallRound> {
        let radius = match *met {
            ConvexShape::Box { .. } => return None,
            // 0x84875: the implicit x times the scaling's.
            ConvexShape::Sphere { margin } => margin,
            // 0x8485F.
            ConvexShape::Capsule { implicit, up, .. } => implicit[(up.index() + 2) % 3],
            // 0x8484C: `getRadius` (vtable +54h, 0xA9BC0), the half extent with the margin.
            ConvexShape::CylinderY { implicit, margin } => implicit[0] + margin,
        };
        // 0x8487F..0x8488A: `comiss [0xA7AB04], radius; jna`.
        let small = max_radius > radius;
        if !small {
            return None;
        }
        // 0x848C7..0x8496C with up = (0, 1, 0): up . (M up) is M's middle element.
        Some(match met {
            ConvexShape::Box { .. } => return None,
            ConvexShape::Sphere { .. } => SmallRound::Sphere,
            ConvexShape::Capsule { .. } => SmallRound::Capsule { upright: rotation()[1][1].abs() },
            ConvexShape::CylinderY { .. } => SmallRound::Cylinder { upright: rotation()[1][1].abs() },
        })
    }
}

/// The collision margin of the controller's capsule (+1E0h of the controller), Bullet's default.
pub const CAPSULE_MARGIN_M: f32 = 0.04;

impl Shape {
    /// The shape on a way through a world of Bullet's shapes.
    pub fn cast(&self, sweep: crate::cast::Sweep) -> Cast {
        let (shape, margin) = match *self {
            Shape::Capsule { radius, half_height } => {
                let implicit = [radius, half_height, radius];
                (CastShape::capsule(implicit, [1.0; 3], CAPSULE_MARGIN_M, Axis::Y), CAPSULE_MARGIN_M)
            }
            Shape::Cylinder { half_height, radius, margin } => {
                (CastShape::cylinder([radius, half_height, radius], Axis::Y), margin)
            }
            Shape::Sphere { radius } => (CastShape::Sphere, radius),
        };
        Cast { shape, margin, sweep }
    }

    /// The radius its rim is measured against.
    fn radius(&self) -> f32 {
        match *self {
            Shape::Capsule { radius, .. } | Shape::Cylinder { radius, .. } | Shape::Sphere { radius } => radius,
        }
    }
}

impl Sweep {
    /// Whether the sweep takes this contact.
    pub fn takes<M>(&self, hit: &Hit<M>) -> bool {
        let (p, n) = (hit.point, hit.normal);
        match self.taken {
            Taken::Any => true,
            Taken::Upright => !rim(p, n, self.from, self.shape.radius()),
            Taken::Ahead { start, ahead } => {
                // 0x896E1..0x8972A.
                let q = p - start;
                hit.t != 0.0 || (ahead.z * q.z + ahead.y * q.y) + q.x * ahead.x > 0.0
            }
            // 0x84451..0x84484: `up . point > +90h`.
            Taken::Ground { floor } => {
                !((UP.y * p.y + UP.z * p.z) + UP.x * p.x > floor) && !rim(p, n, self.from, self.shape.radius())
            }
            Taken::Ceiling { floor } => {
                if floor > p.y {
                    return false;
                }
                // The point less the start, less its part along up: (dz² + dy²) + dx² with dy a zero.
                let (x, z) = (p.x - self.from.x, p.z - self.from.z);
                let r = self.shape.radius();
                let s = sqrt(z * z + x * x);
                !(TINY > (s - r).abs() || !(r > s))
            }
        }
    }
}

/// 0x846E0 (and inline in 0x88380): a contact on the rim or on a wall's side, not under the shape: its point is not inside
/// the circle around the axis by 1e-5 of the square, and its normal lies across up.
fn rim(point: Vec3, normal: Vec3, axis: Vec3, radius: f32) -> bool {
    let (x, z) = (point.x - axis.x, point.z - axis.z);
    let (d, r) = (z * z + x * x, radius * radius);
    let inside = r > d && !(TINY > (d - r).abs());
    !inside && normal.y.abs() < ACROSS
}

/// 0x91A8F0: how far off level a normal may be and still lie across up.
const ACROSS: f32 = 0.001;

/// The two contacts a sweep down keeps in the executable's callback (0x84420), and which of them its caller takes
/// (0x84FE0).
///
/// Ground to stand on ends the sweep there. Steep ground does not: the shape goes on past it, in case there is firm ground
/// a little lower, and only then is the steep contact the answer, unless the firm one is nearer.
#[derive(Clone, Copy, Debug)]
pub struct GroundContacts<M> {
    firm: Option<Landed<M>>,
    steep: Option<Landed<M>>,
}

impl<M: Copy> GroundContacts<M> {
    pub fn new() -> Self {
        Self { firm: None, steep: None }
    }

    /// One contact the sweep takes, no farther than [`Self::closest`].
    pub fn offer(&mut self, hit: Hit<M>, judge: impl Fn(&Hit<M>) -> Footing) {
        // 0x8443F..0x8444B: a contact past the steep one is no contact.
        if self.steep.is_some_and(|steep| hit.t > steep.hit.t) {
            return;
        }
        let footing = judge(&hit);
        let kept = Some(Landed { hit, footing });
        if footing.firm {
            self.firm = kept;
        } else {
            self.steep = kept;
        }
    }

    /// The fraction the sweep need not go past (+4).
    pub fn closest(&self) -> f32 {
        self.firm.map_or(1.0, |firm| firm.hit.t)
    }

    /// 0x851FE..0x852AB: the steep contact wins a tie.
    pub fn answer(self) -> Option<Landed<M>> {
        match (self.firm, self.steep) {
            (Some(firm), Some(steep)) if firm.hit.t < steep.hit.t => Some(firm),
            (firm, None) => firm,
            (_, steep) => steep,
        }
    }
}

impl<M: Copy> Default for GroundContacts<M> {
    fn default() -> Self {
        Self::new()
    }
}

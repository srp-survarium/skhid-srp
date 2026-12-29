//! A collision object's shape with its sizes as they look, margin and all, for what draws or throws it (the collision view,
//! the ragdoll). [`super::shapes`] has it as what asks the physics world meets it. Every size is in the shape's own space,
//! Bullet's frame (z the game's -z).

use ::ragdoll::math::{Pose, Quat, Vec3};

use physics::bounds::Bounds;
use physics::pair_detector::Transform;
use physics::primitive::Kind;

use super::closest_points::transform;
use super::hook::Thread;
use super::shapes;
use crate::raw;

#[derive(Clone, Copy)]
pub enum Shape<'t> {
    Box { half: [f32; 3] },
    Sphere { radius: f32 },
    /// Its segment along `up` (0 to 2), `half_height` each way, swept by `radius`.
    Capsule { up: usize, radius: f32, half_height: f32 },
    /// Along y.
    Cylinder { radius: f32, half_height: f32 },
    Mesh(Mesh<'t>),
    Compound(Compound<'t>),
}

impl<'t> Shape<'t> {
    /// # Safety
    /// `shape` is a live shape of the world a hook on `thread` reads.
    pub(in crate::vostok) unsafe fn of(shape: raw::BtCollisionShape, _thread: &'t Thread) -> Shape<'t> {
        // SAFETY: the caller's.
        Shape::seen(unsafe { shapes::Shape::of(shape) })
    }

    fn seen(shape: shapes::Shape<'t>) -> Shape<'t> {
        let shape = match shape {
            shapes::Shape::Primitive(shape) => shape.read(),
            shapes::Shape::Mesh(mesh) => return Shape::Mesh(Mesh(mesh)),
            shapes::Shape::Compound(compound) => return Shape::Compound(Compound(compound)),
        };
        let half = shape.implicit.map(|part| part + shape.margin);
        match shape.kind {
            Kind::Box => Shape::Box { half },
            Kind::Ball => Shape::Sphere { radius: shape.implicit[0] * shape.scaling[0] },
            Kind::Cylinder => Shape::Cylinder { radius: half[0], half_height: half[1] },
            Kind::Capsule => Shape::Capsule { up: 1, radius: shape.implicit[0], half_height: shape.implicit[1] },
        }
    }
}

/// A btTransform as a pose.
///
/// # Safety
/// `transform` is a live btTransform.
pub(in crate::vostok) unsafe fn pose(at: raw::BtTransform) -> Pose {
    // SAFETY: the caller's.
    pose_of(&unsafe { transform(at) })
}

fn pose_of(at: &Transform) -> Pose {
    let column = |k: usize| Vec3::new(at.basis[0][k], at.basis[1][k], at.basis[2][k]);
    let [x, y, z] = at.origin;
    Pose::new(Quat::from_basis(column(0), column(1), column(2)), Vec3::new(x, y, z))
}

#[derive(Clone, Copy)]
pub struct Mesh<'t>(shapes::Mesh<'t>);

impl Mesh<'_> {
    /// Each triangle its tree finds in the box `low`..`high` (its own space), by its three corners in that space.
    pub fn triangles_in(&self, low: [f32; 3], high: [f32; 3], mut visit: impl FnMut([[f32; 3]; 3])) {
        self.0.within(&Bounds { min: low, max: high }, |triangle| visit(self.0.triangle(triangle).0));
    }
}

#[derive(Clone, Copy)]
pub struct Compound<'t>(shapes::Compound<'t>);

impl<'t> Compound<'t> {
    /// Each child: its pose in the compound and its shape.
    pub fn for_each_child(&self, mut visit: impl FnMut(Pose, Shape<'t>)) {
        for child in self.0.children() {
            visit(pose_of(&child.place), Shape::seen(child.shape()));
        }
    }
}

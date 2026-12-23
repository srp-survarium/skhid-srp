//! The game's own collision objects, for the exe's cast ([`super::Collision::build_exe`]).
//!
//! The 0.26g client does not sweep its capsule against a soup of placed triangles. Its Bullet world holds one object
//! for each placement ([`crate::bullet`]), and `btCollisionWorld::objectQuerySingle` (0xA14E0) casts against each by
//! its shape (PROVEN, `docs/notes/exactness_rig.md` section 3d):
//! - a mesh (type 21): each triangle in the mesh's own frame, the object's transform as the cast's transform B
//!   (`processTriangle` 0xB8670, [`cast::cast_triangle`]); so the cast's arithmetic runs on the mesh's local
//!   corners and the transform, not on placed corners, also for a mesh that is only moved;
//! - a box, a sphere, a cylinder or a capsule (type under 20): the convex shape itself with its own margin
//!   ([`cast::cast_convex`]), not its drawn triangles: a box is rounded by its margin, a round shape is round;
//! - a compound (type 31): each child as above under `object * child` ([`cast::compose`], 0xA2C30).
//!
//! Everything is kept in **Bullet's frame** (the map frame with z negated), as the game has it; a sweep comes in and
//! its contacts go out in the map frame (a sign flip of z, exact).
//!
//! What a sweep is cast against is every part whose box the swept shape's box meets; of a mesh, the triangles of the
//! tree's leaves that box meets, but for those wholly outside it by [`CLEAR_M`] (their casts are misses). The exe
//! narrows by Bullet's broadphase and each mesh's tree with the cast shape's box (a capsule's is wider than the
//! capsule by its margin, 0.04 m); a hit needs the shapes within 0.001 m, so both give the same hits. Their ORDER is
//! not the exe's (its broadphase's order is not portable): hits at equal fractions can be taken in another order. [L36]
//! Inside one mesh the exe keeps the LAST triangle its quantized tree offers at an equal fraction: each mesh triangle's
//! contact carries its place in that order ([`Contact::rank`], [`super::mesh_bvh`]), which the sweeps' keep rule reads
//! ([`Contact::replaces`]).
use std::collections::HashMap;

use physics::cast::{self, Cast, CastEnd};
use physics::motion;
use physics::pair_detector::{self, Axis, Transform, WorldShape};
use physics::ray::{self, ClosestRayCallback, ConvexRay, ConvexShape, NormalSpace, RayFlags, TriangleRay};
use super::{BULLET_TOLERANCE_M, Bound, Contact, Face, Place, Shape, SmallRound, SolidId, Surface, Way, exe_cast_of};
use crate::bullet::{self, ConvexKind};
use crate::math::Vec3;
use crate::{CollisionFilter, MapData, WalkerBehaviour};

/// 0xA7AB04: a round shape under this radius is a small one to the down sweep's second look (0x84887).
const SMALL_ROUND_M: f32 = f32::from_bits(0x3F4C_CCCD);
/// Parts or triangles a leaf of a tree holds at most.
const LEAF: usize = 4;
/// What a box worked out in `f32` is widened by, m.
const BOX_PAD_M: f32 = 1e-3;
/// A mesh's triangle wholly outside the swept shape's box grown by this much (m) is not cast: its cast is a miss.
///
/// The exe's cast ([`cast::time_of_impact`]) reports a hit only where its detector's distance is at most 0.001 m,
/// and goes on to the penetration solver only where the shapes' cores are under 0.01 m apart. The detector's distance
/// is never under the true one but by rounding: its closest vector is a point of its simplex, so of the difference of
/// the two shapes. The shape is inside the swept box at every point of the way, so a triangle outside the grown box
/// is over 0.02 m from it there, and every round of the cast leaves by a miss. (Rounding in the test and in the
/// transform the cast steps the mesh by is under a millimetre for a map's coordinates.)
const CLEAR_M: f32 = 0.02;

type V3 = [f32; 3];
type Box3 = (V3, V3);

/// A point of the map frame in Bullet's, or back.
fn flip(v: V3) -> V3 {
    [v[0], v[1], -v[2]]
}

fn overlaps(a: &Box3, b: &Box3) -> bool {
    (0..3).all(|i| a.0[i] <= b.1[i] && a.1[i] >= b.0[i])
}

fn union(a: &Box3, b: &Box3) -> Box3 {
    ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i])))
}

/// A box grown by `by` on every side.
fn grown(b: &Box3, by: f32) -> Box3 {
    ([0, 1, 2].map(|i| b.0[i] - by), [0, 1, 2].map(|i| b.1[i] + by))
}

/// Whether a triangle of finite corners is wholly outside a box (both in one frame): one of the box's three axes, the
/// triangle's normal or the nine cross products of a box axis and an edge separates them (Akenine-Moller's
/// triangle-box test).
fn clear_of(v: &[V3; 3], b: &Box3) -> bool {
    let centre = [0, 1, 2].map(|i| (b.0[i] + b.1[i]) * 0.5);
    let half = [0, 1, 2].map(|i| (b.1[i] - b.0[i]) * 0.5);
    let p = v.map(|p| [p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]]);
    for i in 0..3 {
        if p[0][i].min(p[1][i]).min(p[2][i]) > half[i] || p[0][i].max(p[1][i]).max(p[2][i]) < -half[i] {
            return true;
        }
    }
    let edge = |a: usize, b: usize| [p[b][0] - p[a][0], p[b][1] - p[a][1], p[b][2] - p[a][2]];
    let edges = [edge(0, 1), edge(1, 2), edge(2, 0)];
    let dot = |a: &V3, b: &V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let reach = |a: &V3| half[0] * a[0].abs() + half[1] * a[1].abs() + half[2] * a[2].abs();
    let (e, f) = (&edges[0], &edges[1]);
    let normal = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
    if dot(&normal, &p[0]).abs() > reach(&normal) {
        return true;
    }
    for f in &edges {
        // The box's x, y and z axis crossed with the edge.
        for axis in [[0.0, -f[2], f[1]], [f[2], 0.0, -f[0]], [-f[1], f[0], 0.0]] {
            let along = [dot(&axis, &p[0]), dot(&axis, &p[1]), dot(&axis, &p[2])];
            let r = reach(&axis);
            if along[0].min(along[1]).min(along[2]) > r || along[0].max(along[1]).max(along[2]) < -r {
                return true;
            }
        }
    }
    false
}

#[derive(Clone, Copy, Debug)]
struct Node {
    bounds: Box3,
    /// A leaf: `first..first + count` of the order; else `first` is the right child (the left is the next node).
    first: u32,
    count: u32,
}

/// A tree of boxes: `order` lists the boxes' indices, each leaf a run of it.
#[derive(Debug, Default)]
struct Tree {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

impl Tree {
    fn build(boxes: &[Box3]) -> Tree {
        let mut tree = Tree { nodes: Vec::with_capacity(2 * boxes.len() / LEAF + 1), order: (0..boxes.len() as u32).collect() };
        if !boxes.is_empty() {
            tree.split(boxes, 0, boxes.len());
        }
        tree
    }

    fn split(&mut self, boxes: &[Box3], first: usize, end: usize) -> usize {
        let bounds = self.order[first..end].iter().map(|&i| boxes[i as usize]).reduce(|a, b| union(&a, &b)).expect("a run of boxes");
        let me = self.nodes.len();
        self.nodes.push(Node { bounds, first: first as u32, count: (end - first) as u32 });
        if end - first <= LEAF {
            return me;
        }
        let size = [0, 1, 2].map(|i| bounds.1[i] - bounds.0[i]);
        let axis = if size[0] >= size[1] && size[0] >= size[2] { 0 } else if size[1] >= size[2] { 1 } else { 2 };
        let centre = |i: &u32| boxes[*i as usize].0[axis] + boxes[*i as usize].1[axis];
        self.order[first..end].sort_by(|a, b| centre(a).total_cmp(&centre(b)));
        let mid = first + (end - first) / 2;
        self.split(boxes, first, mid);
        let right = self.split(boxes, mid, end);
        self.nodes[me].first = right as u32;
        self.nodes[me].count = 0;
        me
    }

    /// Calls `each` with the index of every box in a leaf whose bounds meet `query`.
    fn each_in(&self, query: &Box3, mut each: impl FnMut(usize)) {
        if self.nodes.is_empty() {
            return;
        }
        // A node's two halves differ by one item at most, so the tree of 2^32 items is under 40 deep, and the walk
        // holds one node a level and one more.
        let mut stack = [0u32; 64];
        let mut held = 1;
        while held > 0 {
            held -= 1;
            let i = stack[held] as usize;
            let node = &self.nodes[i];
            if !overlaps(&node.bounds, query) {
                continue;
            }
            if node.count > 0 {
                for &item in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    each(item as usize);
                }
            } else {
                stack[held] = i as u32 + 1;
                stack[held + 1] = node.first;
                held += 2;
            }
        }
    }

    fn bytes(&self) -> usize {
        self.nodes.capacity() * std::mem::size_of::<Node>() + self.order.capacity() * std::mem::size_of::<u32>()
    }
}

/// A mesh's triangle in the mesh's own frame (Bullet's: the library's corner with z negated, the bits the game's
/// cast takes, [`crate::bullet`]). Its corners are finite numbers ([`MeshTriangle::new`]).
#[derive(Clone, Copy, Debug)]
struct MeshTriangle {
    v: [V3; 3],
    walker: WalkerBehaviour,
}

impl MeshTriangle {
    /// The triangle of these corners; none with a corner that is not a finite number.
    fn new(v: [V3; 3], walker: WalkerBehaviour) -> Option<MeshTriangle> {
        v.iter().flatten().all(|c| c.is_finite()).then_some(MeshTriangle { v, walker })
    }
}

/// A library's mesh, shared by its placements.
#[derive(Debug)]
struct Mesh {
    triangles: Vec<MeshTriangle>,
    tree: Tree,
    /// [L36] Each triangle's place in the order the game's tree of this mesh offers its triangles ([`super::mesh_bvh`]);
    /// none for a mesh with a corner that is not a finite number.
    rank: Option<Vec<u32>>,
}

/// A library's convex primitive, shared by its placements.
#[derive(Debug)]
struct Primitive {
    shape: WorldShape,
    /// The margin the detector takes for it (`getMargin`: a sphere's is its radius times its scaling).
    margin: f32,
    /// The half sides of a box around it in its own frame, margin in.
    half: V3,
    /// The shape as the ray's cast reads it (its class's own support and box); none for a cylinder that is not y-up
    /// (the game makes none: `create_bt_primitive` 0x7A1F0), which a ray does not meet here.
    ray: Option<ConvexShape>,
}

#[derive(Clone, Copy, Debug)]
enum Part {
    Mesh(u32),
    Primitive {
        shape: u32,
        /// What a contact with it is on ([`Surface::Primitive`]).
        on: Surface,
    },
}

/// One thing a sweep is cast against: a part under its world transform in Bullet's frame (the object's, or the
/// object's times a compound's child's).
#[derive(Clone, Copy, Debug)]
struct Leaf {
    transform: Transform,
    /// The same transform as the ray test composes it (`RayTester::Process` 0xA10B0 groups a child's origin x
    /// differently from the sweep's 0xA2C30).
    ray_transform: Transform,
    part: Part,
    /// The object it is a part of (an index into the objects).
    object: u32,
    /// [L36] A compound's child's place in the order the compound's tree offers its children; none for an object's whole
    /// shape or a compound the port has no order for.
    child: Option<u32>,
    /// [L36] With a place: the child's box in its compound's tree (the leaf's volume, in the compound's frame: a primitive's
    /// `getAabb` after the scaling, the mesh's as inserted), which the ray's walk of the tree tests ([`ray_crosses`]).
    tree_box: Option<Box3>,
}

/// The game's objects a walking body meets.
#[derive(Debug, Default)]
pub(super) struct Solids {
    leaves: Vec<Leaf>,
    /// Each leaf's box in the world (Bullet's frame).
    boxes: Vec<Box3>,
    tree: Tree,
    meshes: Vec<Mesh>,
    primitives: Vec<Primitive>,
    /// Each object's leaves (a run of the leaves, a compound's children in the compound's order).
    objects: Vec<std::ops::Range<u32>>,
    /// [L36] Each object's world transform (Bullet's frame): the ray's ends go into a compound's frame through it.
    object_transforms: Vec<Transform>,
    /// [incremental grids] Each leaf's digest and each mesh's ([`Self::leaf_digests`]), made once: by [`Self::build`], or at
    /// the first sweep or window of a world put together by hand.
    leaf_digests: std::sync::OnceLock<Vec<u128>>,
    mesh_digests: std::sync::OnceLock<Vec<u128>>,
    /// [content order] Each object's digest ([`Self::object_digests`]), made with the leaves'.
    object_digests: std::sync::OnceLock<Vec<u128>>,
    /// [content order] Each leaf's place among the leaves sorted by content ([`Self::content_ranks`]), made with the digests.
    content_ranks: std::sync::OnceLock<Vec<u32>>,
    /// [read-set keys] Each leaf's reach box and the most any reaches past its tree box ([`Self::reach_boxes`]).
    reach: std::sync::OnceLock<(Vec<Box3>, f32)>,
    /// [read-set keys] Each leaf's digest as a read set's world holds it ([`Self::part_digests`]).
    part_digests: std::sync::OnceLock<Vec<u128>>,
}

thread_local! {
    /// [content order] One sweep's parts while they are sorted ([`Solids::sweep_within`]): the buffer kept between sweeps.
    static SWEEP_PARTS: std::cell::Cell<Vec<usize>> = const { std::cell::Cell::new(Vec::new()) };
}

/// [content order] Gives back this thread's [`SWEEP_PARTS`] buffer (`crate::free_search_memory`).
pub(super) fn free_sweep_parts() {
    SWEEP_PARTS.set(Vec::new());
}

/// [content order] The bytes of this thread's [`SWEEP_PARTS`] buffer.
pub(super) fn sweep_parts_bytes() -> usize {
    let parts = SWEEP_PARTS.take();
    let bytes = parts.capacity() * std::mem::size_of::<usize>();
    SWEEP_PARTS.set(parts);
    bytes
}

/// The box of a box of half sides `half` about `centre` (in a part's frame) under `transform`.
fn world_box(transform: &Transform, centre: V3, half: V3) -> Box3 {
    let b = &transform.basis;
    let c = [0, 1, 2].map(|r| (b[r][0] * centre[0] + b[r][1] * centre[1]) + b[r][2] * centre[2] + transform.origin[r]);
    let e = [0, 1, 2].map(|r| (b[r][0].abs() * half[0] + b[r][1].abs() * half[1]) + b[r][2].abs() * half[2] + BOX_PAD_M);
    ([0, 1, 2].map(|i| c[i] - e[i]), [0, 1, 2].map(|i| c[i] + e[i]))
}

/// The box, in the frame of `transform`, of a box of the world.
fn local_box(transform: &Transform, world: &Box3) -> Box3 {
    let b = &transform.basis;
    let centre = [0, 1, 2].map(|i| (world.0[i] + world.1[i]) * 0.5 - transform.origin[i]);
    let half = [0, 1, 2].map(|i| (world.1[i] - world.0[i]) * 0.5);
    // The inverse of a rotation is its transpose.
    let c = [0, 1, 2].map(|k| (b[0][k] * centre[0] + b[1][k] * centre[1]) + b[2][k] * centre[2]);
    let e = [0, 1, 2].map(|k| (b[0][k].abs() * half[0] + b[1][k].abs() * half[1]) + b[2][k].abs() * half[2] + BOX_PAD_M);
    ([0, 1, 2].map(|i| c[i] - e[i]), [0, 1, 2].map(|i| c[i] + e[i]))
}

/// A mesh's triangle (`v`, in the mesh's frame) under `transform`, placed in the world, unless it is wholly outside the
/// box `near` of the world (none); `near_local` is a box of the mesh's frame that holds `near`.
fn in_reach(transform: &Transform, triangle: &MeshTriangle, near: &Box3, near_local: &Box3) -> Option<[V3; 3]> {
    let v = &triangle.v;
    if (0..3).any(|i| {
        v[0][i].min(v[1][i]).min(v[2][i]) > near_local.1[i] || v[0][i].max(v[1][i]).max(v[2][i]) < near_local.0[i]
    }) {
        return None;
    }
    let b = &transform.basis;
    let placed = v.map(|p| [0, 1, 2].map(|r| (b[r][0] * p[0] + b[r][1] * p[1]) + b[r][2] * p[2] + transform.origin[r]));
    (!clear_of(&placed, near)).then_some(placed)
}

/// [lip tris] The way a round shape sweeps (a capsule or a sphere), in Bullet's frame: the ends of its core segment at the
/// start and at the end of the way, and its radius (the core's distance to its surface). Its swept volume is the hull of
/// the four points grown by the radius (a capsule moved along a line is the hull of its start and its end).
#[derive(Clone, Copy, Debug)]
struct SweptRound {
    points: [[f64; 3]; 4],
    radius: f64,
}

impl SweptRound {
    /// The sweep of `shape` by `by` (the map frame); none for a cylinder (its core is no segment).
    fn of(shape: Shape, by: Vec3) -> Option<Self> {
        let (low, high, radius) = match shape {
            Shape::CapsuleAt { centre, radius, half_height } => {
                let up = Vec3::new(0.0, half_height, 0.0);
                (centre - up, centre + up, radius)
            }
            Shape::Capsule(c) => (c.low, c.high, c.radius),
            Shape::Sphere { centre, radius } => (centre, centre, radius),
            Shape::Cylinder { .. } => return None,
        };
        let point = |p: Vec3| flip(p.to_array()).map(f64::from);
        Some(Self { points: [point(low), point(high), point(low + by), point(high + by)], radius: f64::from(radius) })
    }

    /// Whether the swept volume is over [`CLEAR_M`] from the triangle `v` (placed, Bullet's frame) by one of its axes: the
    /// triangle's normal, an edge crossed with it (in its plane, across the edge), with the core's axis or with the way, or
    /// the core's axis crossed with the way (any axis bounds the distance from below). On an axis the volume reaches from
    /// its points' least projection less the radius to their greatest plus the radius; a gap between that and the
    /// triangle's own projection is a lower bound of the distance between the two. A cast whose shape stays over
    /// [`CLEAR_M`] from the triangle at every point of its way is a miss (as a triangle outside the grown box, [`CLEAR_M`]).
    fn clear_of(&self, v: &[V3; 3]) -> bool {
        let v = v.map(|p| p.map(f64::from));
        let sub = |a: &[f64; 3], b: &[f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let cross = |a: &[f64; 3], b: &[f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let dot = |a: &[f64; 3], b: &[f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let edges = [sub(&v[1], &v[0]), sub(&v[2], &v[1]), sub(&v[0], &v[2])];
        let normal = cross(&edges[0], &edges[1]);
        let gap = f64::from(CLEAR_M);
        let separates = |axis: [f64; 3]| {
            let length = dot(&axis, &axis).sqrt();
            // A degenerate axis (a triangle of no area, an edge of no length) separates nothing.
            if length <= 1e-9 {
                return false;
            }
            let axis = axis.map(|a| a / length);
            let (mut t_lo, mut t_hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in &v {
                let d = dot(p, &axis);
                (t_lo, t_hi) = (t_lo.min(d), t_hi.max(d));
            }
            let (mut s_lo, mut s_hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in &self.points {
                let d = dot(p, &axis);
                (s_lo, s_hi) = (s_lo.min(d), s_hi.max(d));
            }
            s_lo - self.radius > t_hi + gap || s_hi + self.radius < t_lo - gap
        };
        // Then the swept volume's own directions: its core's axis (up) and its way, each crossed with an edge, and the two
        // crossed (the plane the core sweeps).
        let up = [0.0, 1.0, 0.0];
        let way = sub(&self.points[2], &self.points[0]);
        separates(normal)
            || edges.iter().any(|e| separates(cross(e, &normal)))
            || edges.iter().any(|e| separates(cross(&up, e)) || separates(cross(&way, e)))
            || separates(cross(&up, &way))
    }
}

/// A triangle of a mesh placed in the map frame, as a face (its normal zero for a degenerate one).
fn placed(transform: &Transform, triangle: &MeshTriangle) -> Face {
    let b = &transform.basis;
    let v = triangle.v.map(|p| {
        let w = [0, 1, 2].map(|r| (b[r][0] * p[0] + b[r][1] * p[1]) + b[r][2] * p[2] + transform.origin[r]);
        Vec3::from_array(flip(w))
    });
    face_of(v, triangle.walker)
}

fn face_of(v: [Vec3; 3], walker: WalkerBehaviour) -> Face {
    let n = (v[1] - v[0]).cross(v[2] - v[0]);
    let l = n.length();
    Face { v, normal: if l > 1e-12 { n * (1.0 / l) } else { Vec3::ZERO }, walker }
}

/// The convex as the exe's virtual calls read it (`localGetSupportingVertex`, `getAabb`: [`ConvexShape`]); none for a
/// cylinder that is not y-up (the game makes none: `create_bt_primitive` 0x7A1F0).
fn class_shape(convex: &bullet::Convex) -> Option<ConvexShape> {
    let (dims, m) = (convex.dims, convex.margin);
    match convex.kind {
        ConvexKind::Box => Some(ConvexShape::Box { implicit: dims, margin: m }),
        ConvexKind::Sphere => Some(ConvexShape::sphere(dims[0], convex.scaling[0])),
        ConvexKind::Cylinder { up } => (up == Axis::Y).then_some(ConvexShape::CylinderY { implicit: dims, margin: m }),
        ConvexKind::Capsule { up } => Some(ConvexShape::Capsule { implicit: dims, scaling: convex.scaling, margin: m, up }),
    }
}

impl Primitive {
    fn new(convex: &bullet::Convex) -> Primitive {
        let (dims, m) = (convex.dims, convex.margin);
        let (shape, margin, half) = match convex.kind {
            ConvexKind::Box => (WorldShape::Box { half_extents: dims }, m, dims.map(|d| d + m)),
            ConvexKind::Sphere => {
                // `btSphereShape::getMargin`: the radius (+20h) times the scaling (+10h).
                let radius = dims[0] * convex.scaling[0];
                (WorldShape::Sphere, radius, [radius; 3])
            }
            ConvexKind::Cylinder { up } => (WorldShape::cylinder(dims, up), m, dims.map(|d| d + m)),
            ConvexKind::Capsule { up } => {
                // The support reaches the radius times the scaling from the axis' ends (0x8D9BB).
                let radius = dims[(up.index() + 2) % 3];
                let reach = radius * convex.scaling.iter().fold(1.0f32, |a, &s| a.max(s));
                let mut half = [reach; 3];
                half[up.index()] = dims[up.index()] + reach;
                (WorldShape::capsule(dims, convex.scaling, m, up), m, half)
            }
        };
        Primitive { shape, margin, half, ray: class_shape(convex) }
    }
}

/// [L36] A compound's children's places in the order its child tree offers them ([`super::compound_dbvt`]), from how each came
/// into the tree ([`bullet::Added`]) and its `getAabb` boxes: a primitive's under its transform before the compound's scaling
/// (its implicit dimensions then, scaling 1) and after it, the mesh's (`btTriangleMeshShape::getAabb`: its local box's centre
/// and half extents under the transform, here the identity, which every way of ordering that arithmetic gives the same bits
/// for). None where one is not known: a file older than version 8, a cylinder that is not y-up, a mesh with no local box or
/// under another transform.
/// [L36] A compound's children's places in its tree's order, and each child's box in the tree ([`Leaf::tree_box`]).
type CompoundOrder = (Vec<u32>, Vec<Box3>);

/// With each child's box in the tree (the leaf's volume after the scaling: [`Leaf::tree_box`]).
fn compound_ranks(library: &crate::Library, children: &[bullet::Child]) -> Option<CompoundOrder> {
    let boxes = children
        .iter()
        .map(|child| match (&child.part, child.added) {
            (bullet::Part::Convex(convex), bullet::Added::BeforeScaling { origin, dims }) => {
                let unscaled = bullet::Convex { scaling: [1.0; 3], dims, ..convex.clone() };
                let before = Transform { basis: child.transform.basis, origin };
                Some(super::compound_dbvt::ChildBox::BeforeScaling {
                    inserted: class_shape(&unscaled)?.aabb(&before),
                    scaled: class_shape(convex)?.aabb(&child.transform),
                })
            }
            (bullet::Part::Mesh(mesh), bullet::Added::AfterScaling) => {
                let identity = child.transform.origin.iter().all(|&o| o == 0.0)
                    && child.transform.basis.iter().flatten().all(|&b| b == 0.0 || b.abs() == 1.0);
                if !identity {
                    return None;
                }
                let corners: Vec<[V3; 3]> = library.faces[mesh.faces.start as usize..mesh.faces.end as usize]
                    .iter()
                    .map(|face| face.corners.map(|i| flip(library.vertices[i as usize].to_array())))
                    .collect();
                let (lo, hi) = super::mesh_bvh::local_box(&corners)?;
                // The local box's centre and half extents (the mesh's margin 0) under the transform: an identity up to the
                // signs of its rows, so the extents are the half extents and the centre the basis times the centre.
                let centre = [0, 1, 2].map(|k| 0.5 * (hi[k] + lo[k]));
                let half = [0, 1, 2].map(|k| 0.5 * (hi[k] - lo[k]));
                let b = &child.transform.basis;
                let c = [0, 1, 2].map(|r| (b[r][0] * centre[0] + b[r][1] * centre[1]) + b[r][2] * centre[2]);
                let e = [0, 1, 2].map(|r| (b[r][0].abs() * half[0] + b[r][1].abs() * half[1]) + b[r][2].abs() * half[2]);
                Some(super::compound_dbvt::ChildBox::AfterScaling((
                    [0, 1, 2].map(|k| c[k] - e[k]),
                    [0, 1, 2].map(|k| c[k] + e[k]),
                )))
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let leaf_boxes = boxes
        .iter()
        .map(|b| match *b {
            super::compound_dbvt::ChildBox::BeforeScaling { scaled, .. } => scaled,
            super::compound_dbvt::ChildBox::AfterScaling(inserted) => inserted,
        })
        .collect();
    Some((super::compound_dbvt::offering_ranks(&boxes), leaf_boxes))
}

/// [L36] Whether the ray from `from` to `to` (in a compound's frame) crosses `b`, as `btDbvt::rayTest` 0xA54A0 tests a node
/// (`btRayAabb2`, 0xA56A0..0xA57C1, with no padding): the direction made unit (`(y*y + z*z) + x*x`, the x87 1/sqrt at
/// 24-bit precision, 0xA54BD..0xA5544), each inverse component 1/d or 1e18 (0xA2D990) where d is 0 (0xA5570..0xA55B4),
/// the signs (0xA55B8..0xA55E4), the length along the direction `(y*dy + z*dz) + x*dx` (0xA55E8..0xA5612), then the slab
/// test against [0, that length), each comparison as the exe's `comiss` branches.
fn ray_crosses(from: V3, to: V3, b: &Box3) -> bool {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let inv_len = 1.0 / ((d[1] * d[1] + d[2] * d[2]) + d[0] * d[0]).sqrt();
    let dir = [d[0] * inv_len, d[1] * inv_len, d[2] * inv_len];
    let inv = dir.map(|v| if v == 0.0 { RAY_LARGE } else { 1.0 / v });
    let neg = inv.map(|v| 0.0 > v);
    let lambda_max = (d[1] * dir[1] + d[2] * dir[2]) + d[0] * dir[0];
    let near = |k: usize| if neg[k] { b.1[k] } else { b.0[k] };
    let far = |k: usize| if neg[k] { b.0[k] } else { b.1[k] };
    let mut tmin = (near(0) - from[0]) * inv[0];
    let mut tmax = (far(0) - from[0]) * inv[0];
    for k in [1, 2] {
        let lo = (near(k) - from[k]) * inv[k];
        let hi = (far(k) - from[k]) * inv[k];
        if tmin > hi || lo > tmax {
            return false;
        }
        if lo > tmin {
            tmin = lo;
        }
        if tmax > hi {
            tmax = hi;
        }
    }
    lambda_max > tmin && tmax > 0.0
}

/// [L36] The volume `objectQuerySingle` 0xA14E0's compound branch (0xA22EE..0xA29E3) hands the compound's child tree for a
/// cast, in the compound's frame: the cast's start and end origins taken in by the compound's inverse (0x72D20, then
/// `((i0*x + i1*y) + i2*z) + o`, 0xA2351..0xA2526), their least and greatest per axis (0xA2858..0xA2915), plus the cast
/// shape's `getAabb` (vtable +4, 0xA2856) under the compound's inverse rotation with origin 0 (0xA2616..0xA2850: the
/// product of the inverse basis and the cast's, which is the identity, so the inverse basis itself). `to` is the end's
/// origin as the caller gave it (0xA2421..0xA2507; Bullet's frame).
fn cast_volume(cast: &Cast, to: V3, object: &Transform) -> Box3 {
    let inv = ray::inverse(object);
    let i = &inv.basis;
    let o = inv.origin;
    let into = |p: V3| [0, 1, 2].map(|r| ((i[r][0] * p[0] + i[r][1] * p[1]) + i[r][2] * p[2]) + o[r]);
    let (a, b) = (into(cast.sweep.from.origin), into(to));
    // 0xA2858..0xA28C3: the start's, replaced by the end's where the start's is greater (min); 0xA28C9..0xA2902: the end's,
    // replaced by the start's unless the end's is greater (max).
    let least = [0, 1, 2].map(|k| if a[k] > b[k] { b[k] } else { a[k] });
    let most = [0, 1, 2].map(|k| if b[k] > a[k] { b[k] } else { a[k] });
    let (lo, hi) = cast_shape_box(cast).aabb(&Transform { basis: inv.basis, origin: [0.0; 3] });
    // 0xA2915..0xA2997: the shape's box plus the ends' (`addss` of the two).
    ([0, 1, 2].map(|k| lo[k] + least[k]), [0, 1, 2].map(|k| hi[k] + most[k]))
}

/// The cast's shape as its class's `getAabb` reads it: a sphere (type 8) its radius as margin, a capsule (type 10) and a
/// cylinder (type 13, `btTransformAabb` of its implicit dimensions plus its margin).
fn cast_shape_box(cast: &Cast) -> ConvexShape {
    match cast.shape {
        pair_detector::CastShape::Sphere => ConvexShape::Sphere { margin: cast.margin },
        pair_detector::CastShape::Capsule { radius, half_height, scaling, margin, up } => {
            let mut implicit = [radius; 3];
            implicit[up.index()] = half_height;
            ConvexShape::Capsule { implicit, scaling, margin, up }
        }
        // `btTransformAabb` 0xA97B0 of the half extents on each axis, whatever the up axis.
        pair_detector::CastShape::Cylinder { radius, half_height, up } => {
            let mut implicit = [radius; 3];
            implicit[up.index()] = half_height;
            ConvexShape::CylinderY { implicit, margin: cast.margin }
        }
    }
}

/// `collideTV` 0xA58F0's node test (0xA596A..0xA5990, `cmpltps`): a node is passed by when its max is under the volume's
/// min, or the volume's max under its min, on x, y or z.
fn tree_meets(node: &Box3, volume: &Box3) -> bool {
    // The `orps` of the two masks, then none of the three set.
    (0..3).all(|k| !(node.1[k] < volume.0[k] || volume.1[k] < node.0[k]))
}

/// [L36] 0xA2D990: the inverse direction's stand-in where a component is 0 (about 1e18).
const RAY_LARGE: f32 = f32::from_bits(0x5D5E_0B6B);

/// [L36] A point of the world in an object's frame as `rayTestSingle` 0xA02D0 puts the ray's ends for a compound
/// (`inverseTimes`, 0xA0C65..0xA0D95): `v = p - origin`, each component `(v.z*m[2][c] + v.y*m[1][c]) + v.x*m[0][c]`.
fn into_object(t: &Transform, p: V3) -> V3 {
    let v = [p[0] - t.origin[0], p[1] - t.origin[1], p[2] - t.origin[2]];
    let m = &t.basis;
    [0, 1, 2].map(|c| (v[2] * m[2][c] + v[1] * m[1][c]) + v[0] * m[0][c])
}

/// What 0x84810 reads of a round primitive under `rotation`, the matrix 0x84190 and `setRotation` 0x72A50 make of the
/// hit (for a whole shape [`motion::through_quaternion`] of the object's basis, for a compound's child
/// [`motion::child_hit_rotation`]): [`SmallRound`].
fn small_round(convex: &bullet::Convex, rotation: &[[f32; 3]; 3]) -> Option<SmallRound> {
    let radius = match convex.kind {
        ConvexKind::Box => return None,
        // 0x84875: the radius (+20h) times the scaling's x (+10h).
        ConvexKind::Sphere => convex.dims[0] * convex.scaling[0],
        // 0x8485F: the implicit dimension on (up + 2) % 3.
        ConvexKind::Capsule { up } => convex.dims[(up.index() + 2) % 3],
        // 0x8484C: `getRadius` (vtable +54h, 0xA9BC0): the half extents with the margin, x.
        ConvexKind::Cylinder { .. } => convex.dims[0] + convex.margin,
    };
    // 0x8487F..0x8488A (`comiss 0.8, radius; jna`: small only when 0.8 is over it).
    let small = SMALL_ROUND_M > radius;
    if !small {
        return None;
    }
    // 0x848C7..0x8496C with the tick's up (0, 1, 0): up . (M up) is M's middle element. For a compound's child M is
    // `R_child R_object` (0x84190), not the child's world rotation: on the eight maps the two decide a lying or
    // standing child differently for 317 of the 4,933 small round children the walker meets (312 on Mamayev Kurgan).
    let upright = || rotation[1][1].abs();
    Some(match convex.kind {
        ConvexKind::Box => return None,
        ConvexKind::Sphere => SmallRound::Sphere,
        ConvexKind::Capsule { .. } => SmallRound::Capsule { upright: upright() },
        ConvexKind::Cylinder { .. } => SmallRound::Cylinder { upright: upright() },
    })
}

/// The parts of a world as they are put together.
#[derive(Default)]
struct Builder {
    solids: Solids,
}

impl Builder {
    fn mesh(&mut self, triangles: Vec<MeshTriangle>, rank: Option<Vec<u32>>) -> u32 {
        let boxes: Vec<Box3> = triangles
            .iter()
            .map(|t| {
                let lo = [0, 1, 2].map(|i| t.v[0][i].min(t.v[1][i]).min(t.v[2][i]));
                let hi = [0, 1, 2].map(|i| t.v[0][i].max(t.v[1][i]).max(t.v[2][i]));
                (lo, hi)
            })
            .collect();
        self.solids.meshes.push(Mesh { tree: Tree::build(&boxes), triangles, rank });
        (self.solids.meshes.len() - 1) as u32
    }

    fn primitive(&mut self, convex: &bullet::Convex) -> u32 {
        self.solids.primitives.push(Primitive::new(convex));
        (self.solids.primitives.len() - 1) as u32
    }

    /// A new object: the parts placed until the next one are its (the tests', at the identity).
    #[cfg(test)]
    fn object(&mut self) {
        self.object_at(motion::IDENTITY);
    }

    /// [`Self::object`] under its world transform.
    fn object_at(&mut self, transform: Transform) {
        let at = self.solids.leaves.len() as u32;
        self.solids.objects.push(at..at);
        self.solids.object_transforms.push(transform);
    }

    /// [L36] The last part placed (when one was) gets its box in its compound's tree.
    fn tree_box(&mut self, placed_before: usize, tree_box: Option<Box3>) {
        if self.solids.leaves.len() > placed_before
            && let Some(leaf) = self.solids.leaves.last_mut()
        {
            leaf.tree_box = tree_box;
        }
    }

    fn leaf(&mut self, bounds: Box3, transform: Transform, ray_transform: Transform, part: Part, child: Option<u32>) {
        let object = self.solids.objects.last_mut().expect("an object begun before its parts");
        object.end += 1;
        let object = (self.solids.objects.len() - 1) as u32;
        self.solids.boxes.push(bounds);
        self.solids.leaves.push(Leaf { transform, ray_transform, part, object, child, tree_box: None });
    }

    /// A mesh under `transform` (the sweep's) and `ray_transform` (the ray test's: the same but for a compound's child).
    fn place_mesh(&mut self, transform: Transform, ray_transform: Transform, mesh: u32, child: Option<u32>) {
        let m = &self.solids.meshes[mesh as usize];
        let Some(root) = m.tree.nodes.first() else { return };
        let (lo, hi) = root.bounds;
        let centre = [0, 1, 2].map(|i| (lo[i] + hi[i]) * 0.5);
        let half = [0, 1, 2].map(|i| (hi[i] - lo[i]) * 0.5);
        self.leaf(world_box(&transform, centre, half), transform, ray_transform, Part::Mesh(mesh), child);
    }

    fn place_primitive(&mut self, transform: Transform, ray_transform: Transform, shape: u32, on: Surface, child: Option<u32>) {
        let half = self.solids.primitives[shape as usize].half;
        self.leaf(world_box(&transform, [0.0; 3], half), transform, ray_transform, Part::Primitive { shape, on }, child);
    }

    fn finish(mut self) -> Solids {
        self.solids.tree = Tree::build(&self.solids.boxes);
        self.solids
    }
}

impl Solids {
    /// The objects a walking body meets in `map` (its placements the walker's filter meets, each with the library
    /// [`MapData::libraries_met`] names); `None` for a map without the game's shapes.
    pub(super) fn build(map: &MapData) -> Option<Solids> {
        let world = map.bullet.as_ref()?;
        let filter = CollisionFilter::WALKER;
        let met = map.libraries_met(filter);
        let mut builder = Builder::default();
        // A library's parts, made once: (library, part) to the mesh or the primitive.
        let mut meshes: HashMap<(u32, usize), u32> = HashMap::new();
        let mut primitives: HashMap<(u32, usize), u32> = HashMap::new();
        // [L36] A compound library's children's places in its tree's order, made once.
        let mut compound_orders: HashMap<u32, Option<CompoundOrder>> = HashMap::new();
        for (index, placement) in map.placements.iter().enumerate() {
            if !filter.meets(placement.cgroup, placement.cmask) {
                continue;
            }
            let library_index = met[placement.library as usize];
            let library = &map.libraries[library_index as usize];
            let corner = |i: u32| library.vertices[i as usize];
            let mut mesh_of = |builder: &mut Builder, part: usize, mesh: &bullet::Mesh| {
                *meshes.entry((library_index, part)).or_insert_with(|| {
                    let faces = &library.faces[mesh.faces.start as usize..mesh.faces.end as usize];
                    // The game's buffer: the file's vertices under the mesh's scaling (sx, sy, -sz), which are the library's
                    // scaled vertices with z negated, exactly ([`bullet::mesh_scaling`]).
                    let corners: Vec<[V3; 3]> = faces.iter().map(|face| face.corners.map(|i| flip(corner(i).to_array()))).collect();
                    // [L36] The tree's order over the whole buffer, then kept for the triangles kept.
                    let order = super::mesh_bvh::offering_ranks(&corners);
                    let (triangles, kept): (Vec<MeshTriangle>, Vec<u32>) = corners
                        .iter()
                        .zip(faces)
                        .enumerate()
                        .filter_map(|(t, (&v, face))| {
                            MeshTriangle::new(v, face.surface.walker).map(|m| (m, order.as_ref().map_or(0, |r| r[t])))
                        })
                        .unzip();
                    builder.mesh(triangles, order.map(|_| kept))
                })
            };
            let mut primitive_of = |builder: &mut Builder, part: usize, convex: &bullet::Convex| {
                *primitives.entry((library_index, part)).or_insert_with(|| {
                    builder.primitive(convex)
                })
            };
            let object = *world.object(index);
            builder.object_at(object);
            match world.shape(library_index) {
                bullet::Shape::Empty => {}
                bullet::Shape::Mesh(mesh) => {
                    let id = mesh_of(&mut builder, 0, mesh);
                    builder.place_mesh(object, object, id, None);
                }
                // An object's whole shape: the callback gets no shape info and takes the walker behaviour 0.
                bullet::Shape::Convex(convex) => {
                    let id = primitive_of(&mut builder, 0, convex);
                    let on = Surface::Primitive { walker: WalkerBehaviour::BySlope, round: small_round(convex, &motion::through_quaternion(&object.basis)) };
                    builder.place_primitive(object, object, id, on, None);
                }
                bullet::Shape::Compound { children, .. } => {
                    let order = compound_orders.entry(library_index).or_insert_with(|| compound_ranks(library, children)).clone();
                    for (part, child) in children.iter().enumerate() {
                        let place = order.as_ref().map(|(o, _)| o[part]);
                        let tree_box = order.as_ref().map(|(_, b)| b[part]);
                        let placed_before = builder.solids.leaves.len();
                        let transform = cast::compose(&object, &child.transform);
                        let ray_transform = ray::compose_child(&object, &child.transform);
                        match &child.part {
                            bullet::Part::Mesh(mesh) => {
                                let id = mesh_of(&mut builder, part, mesh);
                                builder.place_mesh(transform, ray_transform, id, place);
                                builder.tree_box(placed_before, tree_box);
                            }
                            bullet::Part::Convex(convex) => {
                                let id = primitive_of(&mut builder, part, convex);
                                let on = Surface::Primitive { walker: convex.walker, round: small_round(convex, &motion::child_hit_rotation(&object.basis, &child.transform.basis)) };
                                builder.place_primitive(transform, ray_transform, id, on, place);
                                builder.tree_box(placed_before, tree_box);
                            }
                        }
                    }
                }
            }
        }
        let solids = builder.finish();
        // [content order] Made here, so that no sweep of a match's tick is the one that pays for it.
        let _ = solids.content_ranks();
        Some(solids)
    }

    pub(super) fn bytes(&self) -> usize {
        self.leaves.capacity() * std::mem::size_of::<Leaf>()
            + self.boxes.capacity() * std::mem::size_of::<Box3>()
            + self.content_ranks.get().map_or(0, |r| r.capacity() * std::mem::size_of::<u32>())
            + self.leaf_digests.get().map_or(0, |d| d.capacity() * std::mem::size_of::<u128>())
            + self.object_digests.get().map_or(0, |d| d.capacity() * std::mem::size_of::<u128>())
            + self.tree.bytes()
            + self.meshes.iter().map(|m| m.triangles.capacity() * std::mem::size_of::<MeshTriangle>() + m.tree.bytes()).sum::<usize>()
            + self.primitives.len() * std::mem::size_of::<Primitive>()
    }

    /// Every part's first contact with `shape` moved by `by` (both in the map frame), as `objectQuerySingle` 0xA14E0
    /// reports it to a callback that takes every hit (the sweep's allowed penetration 0, `convexSweepTest` 0xA34E8).
    ///
    /// [bot CPU] `each` answers each contact with the [`Bound`] past which no later contact matters to it (the closest one it
    /// keeps so far; [`Bound::ALL`] for every one), and the later casts give up there ([`cast::cast_triangle_within`]):
    /// the contacts at or under the bound are the full sweep's, in its order (inside one mesh, its triangles last-offered
    /// first); none over it is handed on, nor one at a kept 0 that could not replace the kept one ([`Bound::may_matter`]).
    ///
    /// [content order] The parts are offered in the order of their content ([`Self::content_ranks`]), not the world's tree's:
    /// across objects, and between children with no place in their compound, the first part offered keeps a tie
    /// ([`Contact::replaces`]), and the tree's order is a matter of the whole world (an object moved or added far away turns
    /// it over). By content the order of the parts a sweep meets is a matter of those parts alone. So is the set of them: a
    /// part is offered only where its own box in the world meets the swept box, whatever parts share its leaf of the tree.
    pub(super) fn sweep_within(&self, world: u64, shape: Shape, way: Way, mut each: impl FnMut(Contact) -> Bound) {
        let mut bound = Bound::ALL;
        let by = way.by(shape);
        let mut cast = exe_cast_of(shape, by);
        cast.sweep.from.origin = flip(cast.sweep.from.origin);
        cast.sweep.motion.linear = flip(cast.sweep.motion.linear);
        // [L36] The end's origin as the caller gave it, which a compound's query volume reads ([`cast_volume`]).
        let to = flip(way.to(shape).to_array());
        let (lo0, hi0) = shape.aabb();
        let (lo1, hi1) = shape.moved(by).aabb();
        let pad = Vec3::new(BULLET_TOLERANCE_M, BULLET_TOLERANCE_M, BULLET_TOLERANCE_M);
        let (lo, hi) = (lo0.min(lo1) - pad, hi0.max(hi1) + pad);
        // [incremental grids] A memo job's queries stay in its window's box.
        super::query_bound::check(world, lo, hi);
        let swept: Box3 = ([lo.x, lo.y, -hi.z], [hi.x, hi.y, -lo.z]);
        let near = grown(&swept, CLEAR_M);
        // [lip tris] The swept volume itself, for the triangles inside the grown box.
        let round = SweptRound::of(shape, by);
        // [L36] Each compound's query volume, made once per sweep ([`cast_volume`]).
        let mut volumes: Vec<(u32, Box3)> = Vec::new();
        let mut parts = SWEEP_PARTS.take();
        parts.clear();
        self.tree.each_in(&swept, |i| parts.push(i));
        // [tie-safe] The content order, or the order a play played again asks for; and whether the play is watched: then the
        // casts that could only tie the kept contact with no place rule between them are made ([`super::ties::play`]).
        let (order, watching) = super::ties::play();
        if parts.len() > 1 {
            let ranks = self.content_ranks();
            match order {
                // The content order: every sweep of a match's tick, and a play's first.
                0 => parts.sort_unstable_by_key(|&i| ranks[i]),
                _ => parts.sort_unstable_by_key(|&i| super::ties::sort_key(order, ranks[i], || self.leaf_digests()[i])),
            }
        }
        let mut visit = |i: usize| {
            let leaf = &self.leaves[i];
            // The world's tree hands over every part of a leaf whose bounds meet the swept box: this part's own box may not.
            let in_box = overlaps(&self.boxes[i], &swept);
            // [L36] A compound's child tree offers a child only where its box in the tree meets the cast's volume in the
            // compound's frame (`collideTV` 0xA58F0 from `objectQuerySingle`'s compound branch); a part with no such box, as
            // before, where its world box meets the swept box.
            //
            // [content order] And a child, too, only where its own world box meets the swept box. A child whose box in its
            // compound's tree meets the volume and whose world box is clear of the swept box used to be cast when a
            // neighbour in its leaf of the world's tree reached the swept box, and not otherwise: a matter of the tree's
            // shape, so of the whole world. Its cast is a miss either way: both boxes hold their shape with a millimetre to
            // spare ([`BOX_PAD_M`], the swept box's tolerance), and the cast reports a hit only within 0.001 m ([`CLEAR_M`]).
            let offered = match leaf.tree_box {
                Some(tree_box) => {
                    let volume = match volumes.iter().find(|(o, _)| *o == leaf.object) {
                        Some((_, v)) => *v,
                        None => {
                            let v = cast_volume(&cast, to, &self.object_transforms[leaf.object as usize]);
                            volumes.push((leaf.object, v));
                            v
                        }
                    };
                    let now = tree_meets(&tree_box, &volume);
                    if now != in_box {
                        super::count_cull_parting(now);
                    }
                    now && in_box
                }
                None => in_box,
            };
            if !offered {
                return;
            }
            let object = Some(SolidId(leaf.object));
            let out = |fraction: f32, normal: V3, point: V3, on: Surface, rank: Option<u32>| Contact {
                t: fraction,
                point: Vec3::from_array(flip(point)),
                normal: Vec3::from_array(flip(normal)),
                on,
                object,
                part: Some(i as u32),
                rank,
                child: leaf.child,
            };
            let place = |rank: Option<u32>| Place { object, part: Some(i as u32), rank, child: leaf.child };
            match leaf.part {
                Part::Primitive { shape: id, on } => {
                    // [bot CPU] Under a kept contact at 0 that this one could not replace, the cast cannot matter ([`Bound::may_matter`]).
                    if !bound.may_matter(&place(None)) && !(watching && bound.open_tie(&place(None))) {
                        super::count_zero_tie_skip(true);
                        return;
                    }
                    let primitive = &self.primitives[id as usize];
                    match cast::cast_convex_within(&cast, &primitive.shape, primitive.margin, &leaf.transform, 0.0, 1.0, bound.t()) {
                        CastEnd::Hit { fraction, normal, point } => bound = each(out(fraction, normal, point, on, None)),
                        CastEnd::Miss => {}
                    }
                }
                Part::Mesh(id) => {
                    let mesh = &self.meshes[id as usize];
                    let query = local_box(&leaf.transform, &swept);
                    let near_local = grown(&query, CLEAR_M);
                    let mut offered: Vec<usize> = Vec::new();
                    mesh.tree.each_in(&query, |k| {
                        let triangle = &mesh.triangles[k];
                        let Some(corners) = in_reach(&leaf.transform, triangle, &near, &near_local) else {
                            return;
                        };
                        // [lip tris] Over CLEAR_M from the swept volume: the cast is a miss (as outside the grown box).
                        if round.is_some_and(|round| round.clear_of(&corners)) {
                            return;
                        }
                        offered.push(k);
                    });
                    // [bot CPU] The mesh's triangles last-offered first (the exe's tree's order, backwards): of the contacts at one
                    // fraction the later offered is kept ([`Contact::replaces`]), so once one at 0 is kept no earlier one can replace
                    // it, and their casts do not run ([`Bound::may_matter`]). Inside one mesh the callbacks' answers do not depend on
                    // the order contacts come in: of two at different fractions the nearer is kept, at one fraction the later rank.
                    if let Some(rank) = &mesh.rank {
                        offered.sort_unstable_by_key(|&k| std::cmp::Reverse(rank[k]));
                    }
                    for k in offered {
                        let rank = mesh.rank.as_ref().map(|r| r[k]);
                        if !bound.may_matter(&place(rank)) && !(watching && bound.open_tie(&place(rank))) {
                            super::count_zero_tie_skip(false);
                            continue;
                        }
                        let triangle = &mesh.triangles[k];
                        // A mesh's margin is 0 (the game's `btBvhTriangleMeshShape`), the callback's fraction 1.
                        match cast::cast_triangle_within(&cast, &pair_detector::Triangle(triangle.v), 0.0, &leaf.transform, 0.0, 1.0, bound.t()) {
                            CastEnd::Hit { fraction, normal, point } => {
                                let face = placed(&leaf.transform, triangle);
                                bound = each(out(fraction, normal, point, Surface::Face { walker: face.walker, normal: face.normal }, rank));
                            }
                            CastEnd::Miss => {}
                        }
                    }
                }
            }
        };
        parts.iter().for_each(|&i| visit(i));
        SWEEP_PARTS.set(parts);
    }

    /// [incremental grids] Each part's digest: its transforms, its place in its compound, its shape (a mesh's triangles, ranks
    /// and tree, a primitive) and its object's transform. No index of this world is in it.
    fn leaf_digests(&self) -> &[u128] {
        use crate::digest::Digest128;
        self.leaf_digests.get_or_init(|| {
            let meshes = self.mesh_digests.get_or_init(|| {
                self.meshes
                    .iter()
                    .map(|m| {
                        let mut d = Digest128::default();
                        d.str(format!("{m:?}").as_bytes());
                        d.finish()
                    })
                    .collect()
            });
            self.leaves
                .iter()
                .map(|l| {
                    let mut d = Digest128::default();
                    d.str(format!("{:?} {:?} {:?} {:?}", l.transform, l.ray_transform, l.child, l.tree_box).as_bytes());
                    match l.part {
                        Part::Mesh(m) => {
                            d.u32(0);
                            d.u128(meshes[m as usize]);
                        }
                        Part::Primitive { shape, on } => {
                            d.u32(1);
                            d.str(format!("{:?} {on:?}", self.primitives[shape as usize]).as_bytes());
                        }
                    }
                    d.str(format!("{:?}", self.object_transforms[l.object as usize]).as_bytes());
                    d.finish()
                })
                .collect()
        })
    }

    /// [content order] Each object's digest: its transform and its parts' digests in the object's own order. Two parts of one
    /// digest in two objects that differ elsewhere (two compounds at one place with one child the same) are told apart by it:
    /// a contact carries its object, which the tie rule ([`super::Place::wins_tie`]) and the ray looks read.
    fn object_digests(&self) -> &[u128] {
        use crate::digest::Digest128;
        self.object_digests.get_or_init(|| {
            let leaves = self.leaf_digests();
            self.objects
                .iter()
                .zip(&self.object_transforms)
                .map(|(range, transform)| {
                    let mut d = Digest128::default();
                    d.str(format!("{transform:?}").as_bytes());
                    for i in range.clone() {
                        d.u128(leaves[i as usize]);
                    }
                    d.finish()
                })
                .collect()
        })
    }

    /// [content order] Each part's place among this world's parts sorted by its digest ([`Self::leaf_digests`]), then its
    /// object's ([`Self::object_digests`]), then its index: only two parts alike in every byte, in objects alike in every
    /// byte, are left to their indices (the same object placed twice at one spot), and nothing tells those apart. A sweep's
    /// parts sorted by it are in the order of their content, whatever else the world holds.
    fn content_ranks(&self) -> &[u32] {
        self.content_ranks.get_or_init(|| {
            let (leaves, objects) = (self.leaf_digests(), self.object_digests());
            let mut order: Vec<u32> = (0..leaves.len() as u32).collect();
            order.sort_unstable_by_key(|&i| (leaves[i as usize], objects[self.leaves[i as usize].object as usize], i));
            let mut ranks = vec![0u32; leaves.len()];
            for (rank, &i) in order.iter().enumerate() {
                ranks[i as usize] = rank as u32;
            }
            ranks
        })
    }

    /// [content order] How many of this world's parts have the digest of a part of another object, the two objects' digests
    /// different: the parts whose place in the order their object's digest decides ([`Self::content_ranks`]). With the count
    /// of parts, of parts with a box in their compound's tree, and of objects.
    pub(super) fn census(&self) -> (usize, usize, usize, usize) {
        let (leaves, objects) = (self.leaf_digests(), self.object_digests());
        let mut by_digest: HashMap<u128, Vec<u128>> = HashMap::new();
        for (i, leaf) in self.leaves.iter().enumerate() {
            by_digest.entry(leaves[i]).or_default().push(objects[leaf.object as usize]);
        }
        let told_by_object = by_digest.values().filter(|of| of.iter().any(|o| *o != of[0])).map(Vec::len).sum();
        (self.leaves.len(), self.leaves.iter().filter(|l| l.tree_box.is_some()).count(), self.objects.len(), told_by_object)
    }
}

impl Solids {
    /// [read-set keys] Each leaf's digest as a read set's world holds it: its digest ([`Self::leaf_digests`]), its place in its
    /// object (`look_ray` walks an unordered compound's leaf range in it), and whether every part of its object has a child order
    /// (`look_ray`'s sort reads the whole object's). Made once.
    fn part_digests(&self) -> &[u128] {
        use crate::digest::Digest128;
        self.part_digests.get_or_init(|| {
            let leaves = self.leaf_digests();
            self.leaves
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let range = self.objects[l.object as usize].clone();
                    let mut d = Digest128::default();
                    d.u128(leaves[i]);
                    d.u64(u64::from(i as u32 - range.start));
                    d.u32(u32::from(range.clone().all(|j| self.leaves[j as usize].child.is_some())));
                    d.finish()
                })
                .collect()
        })
    }

    /// [read-set keys] The digest of the parts a query inside the box `b` (x0, z0, x1, z1 of the map frame, every height) can
    /// meet, in no order: every leaf whose reach box meets it ([`Self::each_reaching`]), each with the sorted digests of its
    /// object's parts there ([`Self::part_digests`]: which parts are one object's, the keep rules read whether two parts are of
    /// one object, never its index), sorted. Sound because a sweep offers its parts in their content's order, not the tree's
    /// ([`Self::content_ranks`]): by leaf digest, then by object digest. So a part whose leaf digest a part of another object in
    /// the box has too is offered before or after it by the two objects' digests, which read the objects' parts out of the box:
    /// such a part has its object's digest ([`Self::object_digests`]) in this one (none on the 16 offered maps: `census`).
    pub(super) fn window_digest_set(&self, b: [f32; 4]) -> u128 {
        use crate::digest::Digest128;
        let (parts, leaves, objects_of) = (self.part_digests(), self.leaf_digests(), self.object_digests());
        let query: Box3 = ([b[0], f32::MIN, -b[3]], [b[2], f32::MAX, -b[1]]);
        let mut in_box: Vec<usize> = Vec::new();
        self.each_reaching(&query, |i| in_box.push(i));
        // Each leaf digest in the box and the first object it was seen in, and whether a second object has it.
        let mut shared: std::collections::HashMap<u128, (u32, bool)> = std::collections::HashMap::new();
        for &i in &in_box {
            let object = self.leaves[i].object;
            let seen = shared.entry(leaves[i]).or_insert((object, false));
            seen.1 |= seen.0 != object;
        }
        let mut by_object: std::collections::HashMap<u32, Vec<u128>> = std::collections::HashMap::new();
        for &i in &in_box {
            let object = self.leaves[i].object;
            let part = if shared[&leaves[i]].1 {
                let mut d = Digest128::default();
                d.u128(parts[i]);
                d.u128(objects_of[object as usize]);
                d.finish()
            } else {
                parts[i]
            };
            by_object.entry(object).or_default().push(part);
        }
        let mut objects: Vec<u128> = by_object
            .into_values()
            .map(|mut v| {
                v.sort_unstable();
                let mut d = Digest128::default();
                v.iter().for_each(|&l| d.u128(l));
                d.finish()
            })
            .collect();
        objects.sort_unstable();
        let mut d = Digest128::default();
        objects.iter().for_each(|&o| d.u128(o));
        d.finish()
    }

    /// [read-set keys] Each leaf's reach box: its box in the tree with the world box of its box in its compound's child tree
    /// (`tree_box`, which `look_ray` gates a child by) and 1 mm; and the most any reaches past its tree box.
    fn reach_boxes(&self) -> &(Vec<Box3>, f32) {
        self.reach.get_or_init(|| {
            let mut most = 0.0f32;
            let boxes: Vec<Box3> = self
                .leaves
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let own = self.boxes[i];
                    let out = match l.tree_box {
                        None => own,
                        Some((lo, hi)) => {
                            let t = &self.object_transforms[l.object as usize];
                            let m = &t.basis;
                            let mut b: Box3 = ([f32::MAX; 3], [f32::MIN; 3]);
                            for corner in 0..8 {
                                let c = [0, 1, 2].map(|k| if corner >> k & 1 == 1 { hi[k] } else { lo[k] });
                                let w = [0, 1, 2].map(|r| t.origin[r] + m[r][0] * c[0] + m[r][1] * c[1] + m[r][2] * c[2]);
                                b = ([0, 1, 2].map(|k| b.0[k].min(w[k])), [0, 1, 2].map(|k| b.1[k].max(w[k])));
                            }
                            union(&own, &grown(&b, 1e-3))
                        }
                    };
                    for k in 0..3 {
                        most = most.max(own.0[k] - out.0[k]).max(out.1[k] - own.1[k]);
                    }
                    out
                })
                .collect();
            (boxes, most)
        })
    }

    /// [read-set keys] The leaves whose reach box meets `query`, in the tree's order: the tree's walk of the query grown by the most
    /// any leaf reaches past its tree box, and 1 mm against that most's rounding (C3).
    fn each_reaching(&self, query: &Box3, mut each: impl FnMut(usize)) {
        let (reach, most) = self.reach_boxes();
        self.tree.each_in(&grown(query, *most + 1e-3), |i| {
            if overlaps(&reach[i], query) {
                each(i);
            }
        });
    }

    /// `btCollisionWorld::rayTestSingle` 0xA02D0 on one object, as the walk tick's second looks call it: a ray from `a`
    /// to `b` (the map frame; identity bases) against the object's whole shape under its transform, into a fresh
    /// closest-ray callback (0x83FD0, its flags 0). The normal the callback holds after, in the map frame.
    ///
    /// A compound's children and a mesh's triangles are offered where their boxes meet the ray's box: a hit needs the ray
    /// through the box, so the hits are the exe's. [L36] A mesh's triangles in its tree's leaf order (0xC39B0) and a
    /// compound's children in its child tree's order (0xA54A0), so of two at exactly one distance the exe's first is kept.
    pub(super) fn look_ray(&self, object: u32, a: Vec3, b: Vec3) -> Option<Vec3> {
        let end = |p: Vec3| Transform { basis: motion::IDENTITY.basis, origin: flip(p.to_array()) };
        let (from, to) = (end(a), end(b));
        let bounds: Box3 = (
            [0, 1, 2].map(|i| from.origin[i].min(to.origin[i]) - BOX_PAD_M),
            [0, 1, 2].map(|i| from.origin[i].max(to.origin[i]) + BOX_PAD_M),
        );
        let mut callback = ClosestRayCallback::new(from.origin, to.origin);
        // [L36] A compound's children in its child tree's order (`btDbvt::rayTest` 0xA54A0 walks it as `collideTV` does: it pops
        // the last node and pushes `childs[0]` then `childs[1]`, 0xA58A5..0xA58B2), so of two at exactly one fraction the
        // first is kept (the strict test); where the compound has no order, this world's.
        let mut parts: Vec<u32> = self.objects[object as usize].clone().collect();
        if parts.iter().all(|&i| self.leaves[i as usize].child.is_some()) {
            parts.sort_by_key(|&i| self.leaves[i as usize].child);
        }
        // [L36] The tree's walk offers a child only where the ray crosses its box in the tree ([`ray_crosses`]: the exe's
        // `btRayAabb2` on the leaf's volume, in the compound's frame); a part with no such box, as before, where the ray's
        // box meets its world box.
        let into = &self.object_transforms[object as usize];
        let local = (into_object(into, from.origin), into_object(into, to.origin));
        for i in parts {
            let offered = match self.leaves[i as usize].tree_box {
                Some(tree_box) => ray_crosses(local.0, local.1, &tree_box),
                None => overlaps(&self.boxes[i as usize], &bounds),
            };
            if !offered {
                continue;
            }
            let leaf = &self.leaves[i as usize];
            let world = &leaf.ray_transform;
            match leaf.part {
                Part::Primitive { shape, .. } => {
                    let Some(convex) = self.primitives[shape as usize].ray else { continue };
                    if let ConvexRay::Hit { fraction, normal } = ray::ray_convex(&from, &to, &convex, world, callback.closest).answer {
                        callback.add_single_result(object, normal, fraction, NormalSpace::World);
                    }
                }
                Part::Mesh(id) => {
                    let mesh = &self.meshes[id as usize];
                    let (local_from, local_to) = ray::mesh_ray(from.origin, to.origin, world);
                    let local: Box3 = (
                        [0, 1, 2].map(|k| local_from[k].min(local_to[k]) - BOX_PAD_M),
                        [0, 1, 2].map(|k| local_from[k].max(local_to[k]) + BOX_PAD_M),
                    );
                    // `rcb.m_hitFraction = resultCallback.m_closestHitFraction` (0xA09A4), then each report's answer.
                    let mut hit_fraction = callback.closest;
                    // [L36] In the mesh tree's leaf order (0xC39B0 walks it as the sweep's 0xC2FF0 does): the ray keeps the FIRST
                    // triangle at an equal distance (0xB81C8 strict), so the order picks among ties (the exe review of #1970).
                    let mut candidates: Vec<usize> = Vec::new();
                    mesh.tree.each_in(&local, |k| candidates.push(k));
                    if let Some(rank) = &mesh.rank {
                        candidates.sort_unstable_by_key(|&k| rank[k]);
                    }
                    for k in candidates {
                        let triangle = &mesh.triangles[k];
                        if let TriangleRay::Hit { normal, distance } = ray::ray_triangle(local_from, local_to, RayFlags(0), hit_fraction, &triangle.v) {
                            let n = ray::bridge_normal(&world.basis, normal);
                            hit_fraction = callback.add_single_result(object, n, distance, NormalSpace::World);
                        }
                    }
                }
            }
        }
        callback.hit.map(|hit| Vec3::from_array(flip(hit.normal)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physics::motion::IDENTITY;
    use crate::controller::{Caster, Collision, Sweeps};
    use crate::project::Triangle;

    fn world(solids: Solids) -> Collision {
        Collision { sweeps: Sweeps::Solids(Box::new(solids)), ..Collision::build(&[]) }
    }

    fn capsule(x: f32, y: f32, z: f32) -> Shape {
        Shape::CapsuleAt { centre: Vec3::new(x, y, z), radius: 0.38, half_height: 0.52 }
    }

    fn at(x: f32, y: f32, z: f32) -> Transform {
        Transform { basis: IDENTITY.basis, origin: [x, y, z] }
    }

    fn hits(world: &Collision, shape: Shape, by: Vec3) -> Vec<Contact> {
        let mut out = Vec::new();
        world.sweep_each(shape, by, |c| out.push(c));
        out.sort_by(|a, b| a.t.total_cmp(&b.t));
        out
    }

    /// A floor of two triangles in the map frame, off the axes so that a flipped z would show.
    fn floor() -> Vec<Triangle> {
        let p = |x: f32, z: f32| Vec3::new(x, 0.25, z);
        let tri = |a, b, c| Triangle { v: [a, b, c], walker: WalkerBehaviour::Walk };
        vec![tri(p(-4.0, 1.0), p(6.0, 1.0), p(6.0, 9.0)), tri(p(-4.0, 1.0), p(6.0, 9.0), p(-4.0, 9.0))]
    }

    fn mesh_of(triangles: &[Triangle]) -> Vec<MeshTriangle> {
        triangles.iter().map(|t| MeshTriangle::new(t.v.map(|p| flip(p.to_array())), t.walker).expect("finite corners")).collect()
    }

    /// A mesh under the identity is met with the numbers the same triangles get as placed faces by the exe's caster:
    /// the frames' sign flip is exact both ways.
    #[test]
    fn a_mesh_under_the_identity_is_met_as_its_placed_triangles_are() {
        let mut builder = Builder::default();
        let mesh = builder.mesh(mesh_of(&floor()), None);
        builder.object();
        builder.place_mesh(IDENTITY, IDENTITY, mesh, None);
        let shapes = world(builder.finish());
        let soup = Collision::build(&floor()).with_caster(Caster::Exe);
        for (shape, by) in [
            (capsule(1.0, 3.0, 4.0), Vec3::new(0.25, -3.0, 0.5)),
            (capsule(5.5, 2.0, 8.5), Vec3::new(0.0, -2.0, 0.0)),
            (Shape::Sphere { centre: Vec3::new(0.0, 1.0, 2.0), radius: 0.3 }, Vec3::new(1.0, -1.0, 1.0)),
        ] {
            let (a, b) = (hits(&shapes, shape, by), hits(&soup, shape, by));
            assert!(!a.is_empty(), "{shape:?}");
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(&b) {
                // Equal as numbers: a zero's sign is all the flip can change.
                assert_eq!(a.t.to_bits(), b.t.to_bits());
                assert_eq!(a.point.to_array(), b.point.to_array());
                assert_eq!(a.normal.to_array(), b.normal.to_array());
                assert_eq!(a.on.walker(), WalkerBehaviour::Walk);
            }
        }
    }

    /// The same floor as a mesh about its own origin, moved and turned a quarter about up by its object's transform,
    /// is met where the placed floor is (not to the bit: the cast runs on the local corners).
    #[test]
    fn a_moved_and_turned_mesh_is_met_where_it_stands() {
        // Local (Bullet's frame) to world: x' = z + 1, z' = -x - 5; the floor's corners worked back.
        let quarter = Transform { basis: [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]], origin: [1.0, 0.0, -5.0] };
        let local: Vec<MeshTriangle> = mesh_of(&floor())
            .iter()
            .map(|t| MeshTriangle::new(t.v.map(|w| [-(w[2] + 5.0), w[1], w[0] - 1.0]), t.walker).expect("finite corners"))
            .collect();
        let mut builder = Builder::default();
        let mesh = builder.mesh(local, None);
        builder.object();
        builder.place_mesh(quarter, quarter, mesh, None);
        let shapes = world(builder.finish());
        let soup = Collision::build(&floor()).with_caster(Caster::Exe);
        let (shape, by) = (capsule(1.0, 3.0, 4.0), Vec3::new(0.25, -3.0, 0.5));
        let (a, b) = (hits(&shapes, shape, by), hits(&soup, shape, by));
        assert!(!a.is_empty() && a.len() == b.len(), "{a:?} {b:?}");
        assert!((a[0].t - b[0].t).abs() < 1e-5, "{} {}", a[0].t, b[0].t);
        assert!((a[0].normal - b[0].normal).length() < 1e-4 && a[0].normal.y > 0.99, "{:?}", a[0].normal);
        // Outside the floor nothing is met.
        assert!(hits(&shapes, capsule(-8.0, 3.0, 4.0), Vec3::new(0.0, -3.0, 0.0)).is_empty());
    }

    fn block() -> bullet::Convex {
        bullet::Convex::create(1, Vec3::new(1.0, 0.5, 1.0), WalkerBehaviour::DontWalk, 0..0).expect("a box")
    }

    /// A box is met as the box: a capsule dropped on it stops the touching distance over its top, and one dropped
    /// past its edge by less than the box's margin still lands on its rounded edge lower down. What it is on is the
    /// primitive, with the walker behaviour its placement gives.
    #[test]
    fn a_box_is_met_as_a_rounded_box() {
        let mut builder = Builder::default();
        let id = builder.primitive(&block());
        let on = Surface::Primitive { walker: WalkerBehaviour::BySlope, round: None };
        // The box's centre at map (2, 0.5, 3): Bullet's z is -3.
        builder.object();
        builder.place_primitive(at(2.0, 0.5, -3.0), at(2.0, 0.5, -3.0), id, on, None);
        let shapes = world(builder.finish());
        let top = hits(&shapes, capsule(2.0, 3.0, 3.0), Vec3::new(0.0, -3.0, 0.0));
        assert_eq!(top.len(), 1);
        // The capsule's bottom is 0.9 under its centre: from 3 down to 1 + 0.9 is 1.1 of 3.
        assert!((top[0].t - 1.1 / 3.0).abs() < 1e-3, "{}", top[0].t);
        assert!(top[0].normal.y > 0.999 && (top[0].point.y - 1.0).abs() < 2e-3 && (top[0].point.z - 3.0).abs() < 1e-3, "{:?}", top[0]);
        assert_eq!(top[0].on, on);
        // The second looks' ray meets the box it names, with the face's normal: down onto the top, and from the side.
        let top_normal = shapes.look_ray(top[0].object, Vec3::new(2.0, 2.0, 3.0), Vec3::new(2.0, 0.5, 3.0)).expect("the top");
        assert!(top_normal.y > 0.999, "{top_normal:?}");
        let side = shapes.look_ray(top[0].object, Vec3::new(2.0, 0.5, 6.0), Vec3::new(2.0, 0.5, 3.0)).expect("the side");
        assert!(side.z > 0.999, "{side:?}");
        assert_eq!(shapes.look_ray(top[0].object, Vec3::new(9.0, 2.0, 3.0), Vec3::new(9.0, 0.0, 3.0)), None);
        // 0.37 m past the edge along z: the capsule's side (radius 0.38) still meets the edge, rounded by the margin.
        let edge = hits(&shapes, capsule(2.0, 3.0, 4.37), Vec3::new(0.0, -3.0, 0.0));
        assert_eq!(edge.len(), 1);
        assert!(edge[0].t > top[0].t + 0.05 && edge[0].normal.z > 0.9, "{:?}", edge[0]);
        // And 0.39 m past it nothing.
        assert!(hits(&shapes, capsule(2.0, 3.0, 4.39), Vec3::new(0.0, -3.0, 0.0)).is_empty());
    }

    /// What the down sweep's second look reads of a round shape: small ones only, with how upright they stand.
    #[test]
    fn small_round_shapes_are_told_from_the_rest() {
        let make = |kind: i32, dim: Vec3| bullet::Convex::create(kind, dim, WalkerBehaviour::BySlope, 0..0).expect("a primitive");
        let lying = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(small_round(&block(), &IDENTITY.basis), None);
        assert_eq!(small_round(&make(0, Vec3::new(0.5, 0.0, 0.0)), &IDENTITY.basis), Some(SmallRound::Sphere));
        assert_eq!(small_round(&make(0, Vec3::new(0.8, 0.0, 0.0)), &IDENTITY.basis), None);
        assert_eq!(small_round(&make(2, Vec3::new(0.3, 1.0, 0.3)), &IDENTITY.basis), Some(SmallRound::Cylinder { upright: 1.0 }));
        // A cylinder's radius is its half extent (the implicit dimension and the margin).
        assert_eq!(small_round(&make(2, Vec3::new(0.85, 1.0, 0.85)), &IDENTITY.basis), None);
        let Some(SmallRound::Capsule { upright }) = small_round(&make(3, Vec3::new(0.2, 1.0, 0.2)), &lying) else { panic!() };
        assert!(upright < 1e-6, "{upright}");
    }

    /// Numbers in [0, 1) that are the same every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        fn within(&mut self, lo: f32, hi: f32) -> f32 {
            lo + (hi - lo) * self.roll()
        }

        fn point(&mut self, reach: f32) -> V3 {
            [self.within(-reach, reach), self.within(-reach, reach), self.within(-reach, reach)]
        }
    }

    /// A triangle the test calls clear of a box has no point in it; and the test tells a triangle that passes a
    /// corner of the box from one that cuts it, though the boxes of both meet the box.
    #[test]
    fn a_triangle_clear_of_a_box_has_no_point_in_it() {
        let mut dice = Dice(7);
        let (mut clear, mut near) = (0, 0);
        for round in 0..4000 {
            let centre = dice.point(1.0);
            let half = [dice.within(0.05, 1.0), dice.within(0.05, 1.0), dice.within(0.05, 1.0)];
            let b: Box3 = ([0, 1, 2].map(|i| centre[i] - half[i]), [0, 1, 2].map(|i| centre[i] + half[i]));
            // Small triangles about the box, and large ones that pass it.
            let size = if round % 2 == 0 { 0.8 } else { 6.0 };
            let about = dice.point(1.2);
            let v = [0, 1, 2].map(|_| {
                let p = dice.point(size);
                [about[0] + p[0], about[1] + p[1], about[2] + p[2]]
            });
            if !clear_of(&v, &b) {
                near += 1;
                continue;
            }
            clear += 1;
            const N: usize = 48;
            for i in 0..=N {
                for j in 0..=N - i {
                    let (s, t) = (i as f32 / N as f32, j as f32 / N as f32);
                    let p = [0, 1, 2].map(|k| v[0][k] + (v[1][k] - v[0][k]) * s + (v[2][k] - v[0][k]) * t);
                    assert!(!(0..3).all(|k| p[k] >= b.0[k] && p[k] <= b.1[k]), "{v:?} is called clear of {b:?}, and {p:?} is in it");
                }
            }
        }
        assert!(clear > 500 && near > 500, "{clear} clear, {near} near");

        let cube: Box3 = ([-1.0; 3], [1.0; 3]);
        // The plane x + y + z = d cut to a triangle: the cube's corner (1, 1, 1) is at 3.
        let across = |d: f32| [[d, 0.0, 0.0], [0.0, d, 0.0], [0.0, 0.0, d]];
        assert!(clear_of(&across(3.5), &cube));
        assert!(!clear_of(&across(2.5), &cube));
        let far = [[5.0, 0.0, 0.0], [6.0, 0.0, 0.0], [5.0, 1.0, 0.0]];
        assert!(clear_of(&far, &cube));
        // A mesh holds no triangle with a corner that is not a finite number (the test would drop a NaN).
        assert!(MeshTriangle::new(far, WalkerBehaviour::Walk).is_some());
        for bad in [f32::NAN, f32::INFINITY] {
            assert!(MeshTriangle::new([[bad, 0.0, 0.0], far[1], far[2]], WalkerBehaviour::Walk).is_none());
            assert!(MeshTriangle::new([far[0], far[1], [5.0, 1.0, bad]], WalkerBehaviour::Walk).is_none());
        }
    }

    /// [lip tris] Every triangle the swept round's test calls clear is a miss of the exe's cast, over sweeps whose triangles
    /// lie about them (many hit); and the test tells a floor 0.03 m under a capsule's way (clear) from one 0.01 m under it.
    #[test]
    fn a_triangle_clear_of_a_swept_round_is_a_miss() {
        let mut dice = Dice(23);
        let (mut clear, mut hits) = (0, 0);
        for round in 0..20_000 {
            let centre = Vec3::from_array(dice.point(2.0));
            let by = Vec3::from_array(dice.point(if round % 3 == 0 { 2.5 } else { 0.4 }));
            let shape = match round % 3 {
                0 => Shape::Sphere { centre, radius: 0.3 },
                _ => Shape::CapsuleAt { centre, radius: 0.38, half_height: 0.52 },
            };
            let about = flip((centre + by * dice.roll()).to_array());
            let size = if round % 5 == 0 { 4.0 } else { 0.9 };
            let near = dice.point(1.4);
            let v = [0, 1, 2].map(|_| {
                let p = dice.point(size);
                [about[0] + near[0] + p[0], about[1] + near[1] + p[1], about[2] + near[2] + p[2]]
            });
            let swept = SweptRound::of(shape, by).expect("a round shape");
            let mut cast = exe_cast_of(shape, by);
            cast.sweep.from.origin = flip(cast.sweep.from.origin);
            cast.sweep.motion.linear = flip(cast.sweep.motion.linear);
            let end = cast::cast_triangle(&cast, &pair_detector::Triangle(v), 0.0, &IDENTITY, 0.0, 1.0);
            if let CastEnd::Hit { .. } = end {
                hits += 1;
            }
            if swept.clear_of(&v) {
                clear += 1;
                assert!(matches!(end, CastEnd::Miss), "{shape:?} by {by:?} {v:?}: {end:?}");
            }
        }
        assert!(clear > 10_000 && hits > 2_000, "{clear} clear, {hits} hits");

        // A capsule walking 1 m along x over a floor at y 0 (Bullet's frame is the map's with z negated).
        let walk = |gap: f32| {
            let shape = Shape::CapsuleAt { centre: Vec3::new(0.0, 0.38 + 0.52 + gap, 0.0), radius: 0.38, half_height: 0.52 };
            SweptRound::of(shape, Vec3::new(1.0, 0.0, 0.0)).expect("a capsule")
        };
        let floor = [[-2.0, 0.0, -2.0], [3.0, 0.0, -2.0], [0.0, 0.0, 3.0]];
        assert!(walk(0.03).clear_of(&floor));
        assert!(!walk(0.01).clear_of(&floor));
        // Beside the way, past its end on x: clear by the triangle's edge.
        assert!(walk(0.0).clear_of(&[[1.5, -1.0, -1.0], [1.5, 1.0, 1.0], [3.0, 0.0, 0.0]]));
        assert!(SweptRound::of(Shape::Cylinder { centre: Vec3::ZERO, half: 0.5, radius: 0.3, margin: 0.04 }, Vec3::ZERO).is_none());
    }

    /// A sweep over a turned and moved mesh reports the hits that casting every one of its triangles gives, to the
    /// bit: the triangles left out of a sweep's casts are misses.
    #[test]
    fn a_sweep_reports_the_hits_of_casting_every_triangle() {
        let mut dice = Dice(11);
        let triangles: Vec<MeshTriangle> = (0..400)
            .map(|k| {
                // Mostly small faces, every tenth a large one.
                let (about, size) = (dice.point(6.0), if k % 10 == 0 { 8.0 } else { 1.2 });
                let v = [0, 1, 2].map(|_| {
                    let p = dice.point(size);
                    [about[0] + p[0], about[1] + p[1], about[2] + p[2]]
                });
                MeshTriangle::new(v, WalkerBehaviour::Walk).expect("finite corners")
            })
            .collect();
        let (sin, cos) = 0.6f32.sin_cos();
        let transform = Transform { basis: [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]], origin: [1.5, -0.5, 2.0] };
        let mut builder = Builder::default();
        let mesh = builder.mesh(triangles.clone(), None);
        builder.object();
        builder.place_mesh(transform, transform, mesh, None);
        let shapes = world(builder.finish());

        let key = |t: f32, p: [f32; 3], n: [f32; 3]| (t.to_bits(), p.map(f32::to_bits), n.map(f32::to_bits));
        let (mut sweeps, mut found) = (0, 0);
        for round in 0..1500 {
            let centre = Vec3::from_array(dice.point(7.0));
            let by = Vec3::from_array(dice.point(if round % 3 == 0 { 2.5 } else { 0.4 }));
            let shape = match round % 4 {
                0 => Shape::Sphere { centre, radius: 0.3 },
                1 => Shape::Cylinder { centre, half: 0.5, radius: 0.3, margin: 0.04 },
                _ => Shape::CapsuleAt { centre, radius: 0.38, half_height: 0.52 },
            };
            let mut cast = exe_cast_of(shape, by);
            cast.sweep.from.origin = flip(cast.sweep.from.origin);
            cast.sweep.motion.linear = flip(cast.sweep.motion.linear);
            let ends: Vec<CastEnd> =
                triangles.iter().map(|t| cast::cast_triangle(&cast, &pair_detector::Triangle(t.v), 0.0, &transform, 0.0, 1.0)).collect();
            let mut every: Vec<_> = ends
                .iter()
                .filter_map(|end| match *end {
                    CastEnd::Hit { fraction, normal, point } => Some(key(fraction, flip(point), flip(normal))),
                    _ => None,
                })
                .collect();
            let mut swept = Vec::new();
            shapes.sweep_each(shape, by, |c| swept.push(key(c.t, c.point.to_array(), c.normal.to_array())));
            every.sort();
            swept.sort();
            assert_eq!(swept, every, "{shape:?} by {by:?}");
            sweeps += 1;
            found += every.len();
        }
        assert!(sweeps > 200 && found > 200, "{sweeps} sweeps, {found} hits");
    }

    /// [bot CPU] The closest accepted contact of a bounded sweep (its casts give up past the closest accepted so far) is the
    /// one the full sweep's contacts give, to the bit and the part, with and without a filter; and the bound leaves casts out.
    #[test]
    fn a_bounded_sweep_keeps_the_full_sweeps_closest_contact() {
        let mut dice = Dice(23);
        let triangles: Vec<MeshTriangle> = (0..400)
            .map(|k| {
                let (about, size) = (dice.point(6.0), if k % 10 == 0 { 8.0 } else { 1.2 });
                let v = [0, 1, 2].map(|_| {
                    let p = dice.point(size);
                    [about[0] + p[0], about[1] + p[1], about[2] + p[2]]
                });
                MeshTriangle::new(v, WalkerBehaviour::Walk).expect("finite corners")
            })
            .collect();
        let (sin, cos) = 0.6f32.sin_cos();
        let transform = Transform { basis: [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]], origin: [1.5, -0.5, 2.0] };
        let mut builder = Builder::default();
        let mesh = builder.mesh(triangles, None);
        builder.object();
        builder.place_mesh(transform, transform, mesh, None);
        let shapes = world(builder.finish());

        let key = |c: &Contact| (c.t.to_bits(), c.point.to_array().map(f32::to_bits), c.normal.to_array().map(f32::to_bits), c.part, c.rank);
        let (mut kept, mut full, mut bounded) = (0, 0usize, 0usize);
        for round in 0..1500 {
            let centre = Vec3::from_array(dice.point(7.0));
            let by = Vec3::from_array(dice.point(if round % 3 == 0 { 2.5 } else { 0.4 }));
            let shape = match round % 4 {
                0 => Shape::Sphere { centre, radius: 0.3 },
                1 => Shape::Cylinder { centre, half: 0.5, radius: 0.3, margin: 0.04 },
                _ => Shape::CapsuleAt { centre, radius: 0.38, half_height: 0.52 },
            };
            let to = crate::controller::cast_origin(shape) + by;
            let filters: [&dyn Fn(&Contact) -> bool; 2] = [&|_| true, &|c| c.normal.y > 0.0];
            for accept in filters {
                let mut every: Option<Contact> = None;
                shapes.sweep_each_to(shape, to, |c| {
                    full += 1;
                    if accept(&c) && every.is_none_or(|b| c.replaces(&b)) {
                        every = Some(c);
                    }
                });
                let mut handed = 0usize;
                let closest = shapes.sweep_closest_to(shape, to, |c| {
                    handed += 1;
                    accept(c)
                });
                bounded += handed;
                assert_eq!(closest.as_ref().map(key), every.as_ref().map(key), "{shape:?} to {to:?}");
                kept += usize::from(closest.is_some());
            }
        }
        assert!(kept > 200, "{kept} kept");
        assert!(bounded < full, "the bound left no cast out: {bounded} of {full}");
    }

    /// [bot CPU] Under a kept contact at fraction 0, the casts whose contact could not replace it do not run
    /// ([`Bound::may_matter`]), and the mesh's triangles come last-offered first: the closest accepted contact is still the
    /// one the full sweep's contacts give, to the bit and the rank, on a mesh with an offering order where the shape starts
    /// inside many triangles (the ties at 0 of a dense mesh). The same for the down sweep's way of keeping (every hit
    /// handed on at or under the nearest taken one, then the chain of `replaces` over them sorted by fraction).
    #[test]
    fn a_sweep_under_a_kept_contact_at_zero_keeps_the_full_sweeps_tie() {
        let mut dice = Dice(41);
        let triangles: Vec<MeshTriangle> = (0..600)
            .map(|_| {
                let about = dice.point(1.5);
                let v = [0, 1, 2].map(|_| {
                    let p = dice.point(0.6);
                    [about[0] + p[0], about[1] + p[1], about[2] + p[2]]
                });
                MeshTriangle::new(v, WalkerBehaviour::Walk).expect("finite corners")
            })
            .collect();
        // An offering order unlike the tree's: a fixed shuffle.
        let mut rank: Vec<u32> = (0..triangles.len() as u32).collect();
        for k in (1..rank.len()).rev() {
            let j = (dice.roll() * (k + 1) as f32) as usize % (k + 1);
            rank.swap(k, j);
        }
        let mut builder = Builder::default();
        let mesh = builder.mesh(triangles, Some(rank));
        builder.object();
        builder.place_mesh(IDENTITY, IDENTITY, mesh, None);
        let shapes = world(builder.finish());

        let key = |c: &Contact| (c.t.to_bits(), c.point.to_array().map(f32::to_bits), c.normal.to_array().map(f32::to_bits), c.part, c.rank);
        let (mut at_zero, mut ties_at_zero, mut cases) = (0usize, 0usize, 0usize);
        for round in 0..600 {
            let centre = Vec3::from_array(dice.point(1.8));
            let by = Vec3::from_array(dice.point(if round % 3 == 0 { 1.5 } else { 0.3 }));
            let shape = match round % 4 {
                0 => Shape::Sphere { centre, radius: 0.3 },
                1 => Shape::Cylinder { centre, half: 0.5, radius: 0.3, margin: 0.04 },
                _ => Shape::CapsuleAt { centre, radius: 0.38, half_height: 0.52 },
            };
            let to = crate::controller::cast_origin(shape) + by;
            let filters: [&dyn Fn(&Contact) -> bool; 3] = [&|_| true, &|c| c.normal.y > 0.0, &|c| c.rank.is_some_and(|r| r % 3 != 0)];
            for accept in filters {
                cases += 1;
                let mut every: Option<Contact> = None;
                let mut all: Vec<Contact> = Vec::new();
                shapes.sweep_each_to(shape, to, |c| {
                    all.push(c);
                    if accept(&c) && every.is_none_or(|b| c.replaces(&b)) {
                        every = Some(c);
                    }
                });
                // A tie at 0: two accepted contacts or more there, one of them kept by its rank.
                ties_at_zero += usize::from(all.iter().filter(|c| c.t == 0.0 && accept(c)).count() >= 2);
                // One mesh, one part: the rule in no order at all, the nearest and of those the last offered.
                let unordered = all.iter().filter(|c| accept(c)).min_by(|a, b| a.t.total_cmp(&b.t).then(b.rank.cmp(&a.rank)));
                assert_eq!(unordered.map(key), every.as_ref().map(key), "the full sweep's chain: {shape:?} to {to:?}");
                at_zero += usize::from(every.is_some_and(|c| c.t == 0.0));
                let closest = shapes.sweep_closest_to(shape, to, accept);
                assert_eq!(closest.as_ref().map(key), every.as_ref().map(key), "closest: {shape:?} to {to:?}");
                // The down sweep's way: the hits, the kept one handed back as the bound, then the chain over them sorted.
                let mut hits: Vec<Contact> = Vec::new();
                let mut best: Option<Contact> = None;
                shapes.sweep_each_to_within(shape, to, |c| {
                    if accept(&c) && best.is_none_or(|b| c.replaces(&b)) {
                        best = Some(c);
                    }
                    hits.push(c);
                    best.as_ref().map_or(Bound::ALL, Bound::kept)
                });
                hits.sort_by(|a, b| a.t.total_cmp(&b.t));
                let mut kept: Option<Contact> = None;
                for c in hits {
                    match kept {
                        Some(k) if c.t > k.t => break,
                        _ if !accept(&c) => {}
                        Some(k) if !c.replaces(&k) => {}
                        _ => kept = Some(c),
                    }
                }
                assert_eq!(kept.as_ref().map(key), every.as_ref().map(key), "down sweep's way: {shape:?} to {to:?}");
            }
        }
        assert!(at_zero > cases / 4, "{at_zero} of {cases} kept at 0");
        assert!(ties_at_zero > 100, "{ties_at_zero} sweeps with a tie at 0");
    }

    fn solids_of(world: &Collision) -> &Solids {
        match &world.sweeps {
            Sweeps::Solids(solids) => solids,
            Sweeps::Faces(_) => panic!("a world of the game's shapes"),
        }
    }

    /// [content order] A world put together in another order, with more objects far away, answers every sweep as the first
    /// does: the same contacts in the same order, each on the same part of the same object by their content, and the same
    /// closest one. The two worlds' trees give a sweep's parts in different orders, and sweeps tie across objects where the
    /// first tied part of one tree's order is not the other's: by the trees' order the two worlds would answer differently.
    /// Among the objects are pairs that differ and share one part to the byte, put in the two worlds in opposite orders: the
    /// shared part's two contacts always tie, and the one kept is of the same object in both worlds.
    #[test]
    fn a_world_put_together_in_another_order_answers_the_same() {
        // A floor of box tiles with level tops, a slab of two triangles on most of them (the slabs of two tiles share an
        // edge), objects of two tiles each beside it, two tiles placed twice, and twins: two objects with one tile at the
        // same spot and their other tile on opposite sides of it.
        #[derive(Clone, Copy)]
        enum Piece {
            Tile(f32, f32),
            Pair(f32, f32),
            Slab(f32, f32),
            Twin(f32, f32, f32),
        }
        let mut pieces: Vec<Piece> = Vec::new();
        for i in 0..6 {
            for k in 0..6 {
                let (x, z) = (2.0 * i as f32, 2.0 * k as f32);
                pieces.push(Piece::Tile(x, z));
                if k < 4 {
                    pieces.push(Piece::Slab(x, z));
                }
            }
        }
        for i in 6..10 {
            for k in [0, 2, 4] {
                pieces.push(Piece::Pair(2.0 * i as f32, 2.0 * k as f32));
            }
        }
        pieces.extend([Piece::Tile(0.0, 0.0), Piece::Tile(4.0, 6.0)]);
        for i in 0..3 {
            for k in 0..2 {
                let (x, z) = (24.0 + 6.0 * i as f32, 2.0 * k as f32);
                pieces.extend([Piece::Twin(x, z, 2.0), Piece::Twin(x, z, -2.0)]);
            }
        }
        let quad = || {
            let p = |x: f32, z: f32| [x, 0.0, z];
            let t = |a, b, c| MeshTriangle::new([a, b, c], WalkerBehaviour::Walk).expect("finite corners");
            vec![t(p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0)), t(p(-1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0))]
        };
        // `far` objects out of every sweep's way first (they take the first indices and split the tree elsewhere), then the
        // pieces in `order`; `turned`: an object's two tiles the other way round.
        let build = |order: &[usize], far: usize, turned: bool| {
            let mut builder = Builder::default();
            let on = Surface::Primitive { walker: WalkerBehaviour::BySlope, round: None };
            for n in 0..far {
                let id = builder.primitive(&block());
                builder.object();
                let t = at(300.0 + 7.0 * n as f32, 0.5, 40.0 - 11.0 * n as f32);
                builder.place_primitive(t, t, id, on, None);
            }
            let (tile, slab) = (builder.primitive(&block()), builder.mesh(quad(), None));
            for &n in order {
                builder.object();
                match pieces[n] {
                    Piece::Tile(x, z) => builder.place_primitive(at(x, 0.5, -z), at(x, 0.5, -z), tile, on, None),
                    Piece::Pair(x, z) => {
                        let ends = if turned { [z + 2.0, z] } else { [z, z + 2.0] };
                        for z in ends {
                            builder.place_primitive(at(x, 0.5, -z), at(x, 0.5, -z), tile, on, None);
                        }
                    }
                    Piece::Slab(x, z) => builder.place_mesh(at(x, 1.0, -z), at(x, 1.0, -z), slab, None),
                    Piece::Twin(x, z, side) => {
                        for x in [x, x + side] {
                            builder.place_primitive(at(x, 0.5, -z), at(x, 0.5, -z), tile, on, None);
                        }
                    }
                }
            }
            world(builder.finish())
        };
        let mut dice = Dice(97);
        let first: Vec<usize> = (0..pieces.len()).collect();
        let mut second = first.clone();
        for k in (1..second.len()).rev() {
            let j = (dice.roll() * (k + 1) as f32) as usize % (k + 1);
            second.swap(k, j);
        }
        // The twins' places settled, whatever the shuffle made of them: every other pair in the opposite order in the second
        // world, the rest in the first world's.
        let twins_from = pieces.len() - 12;
        for pair in 0..6 {
            let place = |n: usize| second.iter().position(|&m| m == n).expect("a piece");
            let (p, q) = (place(twins_from + 2 * pair), place(twins_from + 2 * pair + 1));
            if (p < q) == (pair % 2 == 0) {
                second.swap(p, q);
            }
        }
        let (a, b) = (build(&first, 0, false), build(&second, 23, true));

        // The twins' shared tiles: parts of one digest in objects of two, and in how many of them the two worlds hold the
        // two objects in opposite orders (by the index alone the kept contact's object would differ there).
        let shared = |world: &Collision| {
            let solids = solids_of(world);
            let mut of: HashMap<u128, Vec<u128>> = HashMap::new();
            for (i, leaf) in solids.leaves.iter().enumerate() {
                of.entry(solids.leaf_digests()[i]).or_default().push(solids.object_digests()[leaf.object as usize]);
            }
            of.retain(|_, objects| objects.iter().any(|o| *o != objects[0]));
            of
        };
        let (shared_a, shared_b) = (shared(&a), shared(&b));
        let opposite = shared_a.iter().filter(|(part, objects)| shared_b[*part] != **objects).count();
        assert_eq!((shared_a.len(), solids_of(&a).census().3), (6, 12), "six shared tiles, each of two objects");
        assert_eq!(opposite, 3, "the shared tiles in opposite orders");

        // A contact by its numbers and its part's and its object's content: no index of its world. The object by its parts
        // in no order (their digests' sum): the second world holds the two-tile objects' parts the other way round.
        let key = |world: &Collision, c: &Contact| {
            let solids = solids_of(world);
            let part = c.part.expect("a part") as usize;
            let of = solids.objects[solids.leaves[part].object as usize].clone();
            let object = of.fold(0u128, |sum, i| sum.wrapping_add(solids.leaf_digests()[i as usize]));
            let part = solids.leaf_digests()[part];
            (c.t.to_bits(), c.point.to_array().map(f32::to_bits), c.normal.to_array().map(f32::to_bits), c.on, c.rank, c.child, part, object)
        };
        let (mut met, mut turned, mut ties, mut parting, mut twins) = (0usize, 0usize, 0usize, 0usize, 0usize);
        // [tie-safe] The sweeps whose closest contact is another in the content order turned round, and in a shuffle of it.
        let mut picks = [0usize; 2];
        // The sweeps a watch marked, and those another order answers otherwise that it did not mark.
        let (mut flagged, mut missed) = (0usize, 0usize);
        for round in 0..4000 {
            let mut centre = Vec3::new(dice.within(-1.0, 19.0), dice.within(1.0, 3.0), dice.within(-1.0, 11.0));
            // Every fourth over the twins.
            if round % 4 == 3 {
                centre = Vec3::new(dice.within(21.0, 39.0), dice.within(1.0, 3.0), dice.within(-1.0, 3.0));
            }
            // Every third over a seam between two tiles, every second low enough to start in the floor (contacts at 0).
            if round % 3 == 0 {
                centre.x = (2 * (round % 5) + 1) as f32;
            }
            if round % 2 == 0 {
                centre.y = dice.within(1.0, 1.6);
            }
            let by = Vec3::new(dice.within(-0.6, 0.6), dice.within(-2.5, 0.3), dice.within(-0.6, 0.6));
            let shape = match round % 4 {
                0 => Shape::Sphere { centre, radius: 0.3 },
                1 => Shape::Cylinder { centre, half: 0.5, radius: 0.3, margin: 0.04 },
                _ => Shape::CapsuleAt { centre, radius: 0.38, half_height: 0.52 },
            };
            let to = crate::controller::cast_origin(shape) + by;
            let offered = |world: &Collision| {
                let mut out = Vec::new();
                world.sweep_each_to(shape, to, |c| out.push(key(world, &c)));
                out
            };
            let (ca, cb) = (offered(&a), offered(&b));
            assert_eq!(ca, cb, "the contacts in their order: {shape:?} to {to:?}");
            let closest = |world: &Collision| world.sweep_closest_to(shape, to, |_| true).map(|c| key(world, &c));
            let kept = closest(&a);
            assert_eq!(kept, closest(&b), "the closest: {shape:?} to {to:?}");
            // [tie-safe] A watched sweep answers as the unwatched one, and is marked wherever the turned order keeps another
            // contact (`settled_by` with no two answers the same calls `safer` exactly when the first play was marked).
            let mut marked = false;
            let watched = crate::controller::ties::settled_by(
                crate::controller::ties::Site::Other,
                2,
                || closest(&a),
                |_, _| false,
                |first, _| {
                    marked = true;
                    first
                },
            );
            assert_eq!(watched, kept, "the closest, watched: {shape:?} to {to:?}");
            flagged += usize::from(marked);
            // In the content order turned round and in a shuffle of it the two worlds answer alike too: each order is one of
            // the content. The turned order keeps another contact on some ties.
            for order in [1u8, 2] {
                let (oa, ob) = crate::controller::ties::with_order(order, || (offered(&a), offered(&b)));
                assert_eq!(oa, ob, "the contacts in the order {order}: {shape:?} to {to:?}");
                let (ka, kb) = crate::controller::ties::with_order(order, || (closest(&a), closest(&b)));
                assert_eq!(ka, kb, "the closest in the order {order}: {shape:?} to {to:?}");
                picks[usize::from(order) - 1] += usize::from(ka != kept);
                missed += usize::from(ka != kept && !marked);
            }
            met += usize::from(!ca.is_empty());
            twins += usize::from(kept.is_some_and(|k| shared_a.contains_key(&k.6)));

            // The sweep's parts as each world's tree gives them (the box of `sweep_within`).
            let (lo0, hi0) = shape.aabb();
            let (lo1, hi1) = shape.moved(by).aabb();
            let pad = Vec3::new(BULLET_TOLERANCE_M, BULLET_TOLERANCE_M, BULLET_TOLERANCE_M);
            let (lo, hi) = (lo0.min(lo1) - pad, hi0.max(hi1) + pad);
            let swept: Box3 = ([lo.x, lo.y, -hi.z], [hi.x, hi.y, -lo.z]);
            let by_tree = |world: &Collision| {
                let solids = solids_of(world);
                let mut out = Vec::new();
                solids.tree.each_in(&swept, |i| out.push(solids.leaf_digests()[i]));
                out
            };
            let (ta, tb) = (by_tree(&a), by_tree(&b));
            turned += usize::from(ta != tb);
            // A tie at the closest fraction between parts of different content, and whether the trees' first of them part.
            let least = ca.iter().map(|k| f32::from_bits(k.0)).fold(f32::INFINITY, f32::min);
            let mut tied: Vec<u128> = ca.iter().filter(|k| f32::from_bits(k.0) == least).map(|k| k.6).collect();
            tied.dedup();
            if tied.len() > 1 {
                ties += 1;
                let first_of = |order: &[u128]| order.iter().copied().find(|d| tied.contains(d));
                parting += usize::from(first_of(&ta) != first_of(&tb));
            }
        }
        eprintln!(
            "content order, solids: {met} sweeps met a part, {turned} with the trees' orders apart, {ties} ties, {parting} the trees part on; {twins} kept a twins' shared tile (3 of the 6 in opposite orders)"
        );
        assert!(met > 1000 && turned > 100 && ties > 50 && parting > 10, "{met} met, {turned} turned, {ties} ties, {parting} parting");
        assert!(twins > 50, "{twins} sweeps kept a twins' shared tile");
        eprintln!("tie orders, solids: {} sweeps keep another contact turned round, {} shuffled; {flagged} marked by the watch, {missed} missed", picks[0], picks[1]);
        assert_eq!(missed, 0, "a sweep another order answers otherwise is marked when watched");
        assert!(picks[0] > 10, "{picks:?} sweeps keep another contact in another order");
    }

    /// [content order] The real maps' parts counted (`Solids::census`): how many parts have the digest of a part of another
    /// object while the two objects differ, so that their place in the sweeps' order is their object's digest's to decide.
    /// Where the count is 0, the order by part digest and index alone is the same order. `SRP_MAPDATA_DIR`: every
    /// `.mapdata` file there.
    #[test]
    #[ignore = "needs SRP_MAPDATA_DIR (the map files with their shapes)"]
    fn real_maps_parts_census() {
        let Some(dir) = std::env::var_os("SRP_MAPDATA_DIR").map(std::path::PathBuf::from) else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "mapdata")).collect();
        files.sort();
        assert!(!files.is_empty(), "no map in {}", dir.display());
        for file in files {
            let map = crate::MapData::from_bytes(&std::fs::read(&file).unwrap()).unwrap();
            let Some(world) = Collision::build_exe(&map) else {
                eprintln!("census {}: no shapes", file.display());
                continue;
            };
            let solids = solids_of(&world);
            let (parts, in_compounds, objects, told_by_object) = solids.census();
            // The order with and without the objects' digests: the parts whose rank the object's digest moves.
            let by_part_alone = crate::controller::content_ranks(solids.leaf_digests());
            let moved = by_part_alone.iter().zip(solids.content_ranks()).filter(|(x, y)| x != y).count();
            eprintln!(
                "census {}: {parts} parts ({in_compounds} with a box in their compound's tree) of {objects} objects; {told_by_object} parts told apart by their object's digest; {moved} ranks moved by it",
                file.file_name().unwrap().to_string_lossy()
            );
            assert!(moved <= told_by_object, "only parts of one digest in differing objects can move");
        }
    }

    /// [read-set keys] A read box's world digest (`Collision::window_digest_set`) holds its parts as a set: the same parts put
    /// together in another order, with other objects far away, give it; a tile moved in the box changes it; one moved past the
    /// box and every reach does not.
    #[test]
    fn a_read_box_s_world_digest_is_its_parts_in_no_order() {
        let on = Surface::Primitive { walker: WalkerBehaviour::BySlope, round: None };
        // Tiles at (x, z) of the map (Bullet's z is the map's negated), each its own object, after `far` objects far away.
        let build = |tiles: &[(f32, f32)], far: usize| {
            let mut builder = Builder::default();
            for n in 0..far {
                let id = builder.primitive(&block());
                builder.object();
                let t = at(300.0 + 7.0 * n as f32, 0.5, 40.0);
                builder.place_primitive(t, t, id, on, None);
            }
            let tile = builder.primitive(&block());
            for &(x, z) in tiles {
                builder.object();
                builder.place_primitive(at(x, 0.5, -z), at(x, 0.5, -z), tile, on, None);
            }
            world(builder.finish())
        };
        let tiles = [(0.0, 0.0), (2.0, 0.0), (4.0, 0.0), (0.0, 2.0), (2.0, 2.0), (40.0, 0.0)];
        let area = [-1.5, -1.5, 3.5, 3.5];
        let base = build(&tiles, 0).window_digest_set(area);
        let mut other_order = tiles.to_vec();
        other_order.reverse();
        assert_eq!(build(&other_order, 5).window_digest_set(area), base, "another order, other objects far away");
        let mut moved = tiles.to_vec();
        moved[4].0 += 0.1;
        assert_ne!(build(&moved, 0).window_digest_set(area), base, "a tile in the box moved");
        let mut far = tiles.to_vec();
        far[5].0 += 0.1;
        assert_eq!(build(&far, 0).window_digest_set(area), base, "a tile past the box and its reach moved");
    }

    /// [read-set keys] Twins in a read box (two objects' parts of one leaf digest, offered by their objects' digests) carry their
    /// objects' digests in its world digest, so a part of one of them far out of the box, moved, changes it; with no twin it
    /// does not (the order of the box's parts does not read it then).
    #[test]
    fn a_read_box_s_twins_carry_their_objects_digests() {
        let on = Surface::Primitive { walker: WalkerBehaviour::BySlope, round: None };
        let build = |far: f32, twin: bool| {
            let mut builder = Builder::default();
            let tile = builder.primitive(&block());
            builder.object();
            for x in [0.0, far] {
                builder.place_primitive(at(x, 0.5, 0.0), at(x, 0.5, 0.0), tile, on, None);
            }
            if twin {
                builder.object();
                builder.place_primitive(at(0.0, 0.5, 0.0), at(0.0, 0.5, 0.0), tile, on, None);
            }
            for k in 0..10 {
                builder.object();
                let x = 1000.0 + 10.0 * k as f32;
                builder.place_primitive(at(x, 0.5, 0.0), at(x, 0.5, 0.0), tile, on, None);
            }
            world(builder.finish())
        };
        let digest = |far: f32, twin: bool| build(far, twin).window_digest_set([-5.0, -5.0, 5.0, 5.0]);
        assert_ne!(digest(5000.0, true), digest(6000.0, true), "twins: a far part of one moved");
        assert_eq!(digest(5000.0, false), digest(6000.0, false), "no twin: a far part moved");
    }

    /// [read-set keys] A compound child whose own box is out of a read box but whose box in its compound's tree reaches into it is
    /// in the box's world digest (`look_ray` gates a child by that box): moving it changes the digest; without the tree box it
    /// does not.
    #[test]
    fn a_child_reaching_a_read_box_by_its_tree_box_is_in_its_digest() {
        let on = Surface::Primitive { walker: WalkerBehaviour::BySlope, round: None };
        // One object at the origin: one child at map x `x`, its box in the compound's tree (when `tree`) from x -1 to 12.
        let build = |x: f32, tree: bool| {
            let mut builder = Builder::default();
            let id = builder.primitive(&block());
            builder.object();
            let before = builder.solids.leaves.len();
            builder.place_primitive(at(x, 0.5, 0.0), at(x, 0.5, 0.0), id, on, Some(0));
            builder.tree_box(before, tree.then_some(([-1.0, 0.0, -1.0], [12.0, 1.0, 1.0])));
            world(builder.finish())
        };
        // The box x 1 to 2: the child's own box (x 9 to 11) is out of it, its tree box in.
        let area = [1.0, -0.5, 2.0, 0.5];
        assert_ne!(build(10.0, true).window_digest_set(area), build(10.2, true).window_digest_set(area), "by its tree box");
        assert_eq!(build(10.0, false).window_digest_set(area), build(10.2, false).window_digest_set(area), "no tree box");
    }

    /// [read-set keys] (C1) A look covers its ray's box grown by a centimetre (`query_bound::recorded`): every part its gate can
    /// offer is in the box a memo job's read set holds.
    #[test]
    fn a_look_covers_its_ray_s_box_grown_by_a_centimetre() {
        let world = Collision::build(&[]);
        let (a, b) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.5, 0.0, 2.0));
        let (_, covered) = crate::controller::query_bound::recorded(world.id(), || world.look_ray(None, a, b));
        let got = covered.expect("the look queried");
        for (got, want) in got.iter().zip([1.0 - 0.01, 2.0 - 0.01, 1.5 + 0.01, 3.0 + 0.01]) {
            assert!((got - want).abs() < 1e-6, "{covered:?}");
        }
    }
}

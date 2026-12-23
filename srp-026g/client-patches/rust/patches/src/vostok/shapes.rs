//! The collision shapes of the game, as patches 471 (convex_cast) and 472 (ray_cast) read them, and the object they
//! belong to. Every kind the game makes: a box, a sphere, an upright cylinder and a capsule (create_bt_primitive,
//! 0.10b's collision_shapes.cpp), a mesh of one part (create_btBvhTriangleMeshShape 0x7A6E0) and a compound of any of
//! those: a model's primitives with its mesh as the last child (the collision cook, 0x832E5..0x834B1), a body's hit
//! targets (0x71080), a joint's elements (0x70F40). The executable has no other but Bullet's own triangle and hull, which
//! never stand in the world. Everything stays in Bullet's frame (z negated).

use core::marker::PhantomData;

use physics::pair_detector::{Axis, Transform, Triangle, Vec3};
use physics::ray::ConvexShape;
use physics::trees::{Bounds, ChildNode, ChildNodeKind, Grid, MeshNode, MeshNodeKind, walk_children, walk_mesh};

use super::closest_points::{Side, transform};
use super::hook::{Handle, Thread};
use super::world::{floats, read};
use crate::raw;

/// Handles of objects the hooked call was given, alive while it runs.
macro_rules! handles {
    ($($(#[$doc:meta])* $name:ident($raw:ident);)*) => {$(
        $(#[$doc])*
        pub struct $name<'t> {
            native: raw::$raw,
            _call: PhantomData<&'t Thread>,
        }

        impl<'t> Handle<'t> for $name<'t> {
            type Raw = raw::$raw;
            unsafe fn from_raw(_: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
                Some($name { native: native?, _call: PhantomData })
            }
        }

        impl $name<'_> {
            pub(in crate::vostok) fn raw(&self) -> raw::$raw {
                self.native
            }
        }
    )*};
}

pub(super) use handles;

handles! {
    /// The object a ray or a sweep is tried at (a btCollisionObject).
    QueriedObject(BtCollisionObject);
    /// A shape: the object's, or the one that moves (a btCollisionShape).
    QueriedShape(BtCollisionShape);
    /// A place (a btTransform).
    Place(BtTransform);
}

impl Place<'_> {
    pub fn read(&self) -> Transform {
        // SAFETY: a transform the game handed the call, alive while it runs.
        unsafe { transform(self.native) }
    }
}

/// What a shape is. It lives as long as the call that was given it.
pub enum Shape<'a> {
    Primitive(Primitive<'a>),
    Mesh(Mesh<'a>),
    Compound(Compound<'a>),
}

/// A box, a sphere, an upright cylinder or a capsule.
#[derive(Clone, Copy)]
pub struct Primitive<'a> {
    native: raw::BtCollisionShape,
    _shape: PhantomData<&'a ()>,
}

/// The triangles of one mesh (a btBvhTriangleMeshShape).
pub struct Mesh<'a> {
    native: raw::BtTriangleMeshShape,
    _shape: PhantomData<&'a ()>,
}

/// Shapes, each at a place of its own (a btCompoundShape).
pub struct Compound<'a> {
    native: raw::BtCompoundShape,
    _shape: PhantomData<&'a ()>,
}

/// One of a compound's shapes.
#[derive(Clone, Copy)]
pub struct Child<'a> {
    /// Its place in the compound's array; a ray's callback may be told another ([`Child::reported_as`]).
    pub number: u32,
    /// Where it stands in the compound.
    pub place: Transform,
    native: raw::BtCollisionShape,
    _shape: PhantomData<&'a ()>,
}

/// Where on an object a hit is.
#[derive(Clone, Copy)]
pub struct Spot<'a> {
    /// The child it is on, of an object that is a compound.
    pub child: Option<Child<'a>>,
    /// The triangle, of a mesh: its part and its number.
    pub triangle: Option<(u32, u32)>,
}

// BroadphaseNativeTypes
const BOX: u32 = 0;
const SPHERE: u32 = 8;
const CAPSULE: u32 = 10;
const CYLINDER: u32 = 13;
const MESH: u32 = 21;
const COMPOUND: u32 = 31;

impl<'a> Shape<'a> {
    /// # Safety
    /// `native` is a btCollisionShape that lives as long as `'a`.
    unsafe fn of(native: raw::BtCollisionShape) -> Shape<'a> {
        // SAFETY: alive (this function's contract); its type says its class.
        unsafe {
            match read(native.shape_type()) {
                BOX | SPHERE | CAPSULE | CYLINDER => Shape::Primitive(Primitive { native, _shape: PhantomData }),
                MESH => Shape::Mesh(Mesh { native: native.mesh(), _shape: PhantomData }),
                COMPOUND => Shape::Compound(Compound { native: native.compound(), _shape: PhantomData }),
                other => panic!("shapes: the game makes no shape of type {other}"),
            }
        }
    }
}

impl QueriedShape<'_> {
    pub fn read(&self) -> Shape<'_> {
        // SAFETY: a shape the game handed the call, alive while it runs.
        unsafe { Shape::of(self.native) }
    }
}

impl<'a> Child<'a> {
    pub fn shape(&self) -> Shape<'a> {
        // SAFETY: a compound's own shape, which lives as long as the compound (`Compound::child`).
        unsafe { Shape::of(self.native) }
    }

    /// The same child under the number its hits are reported with.
    pub fn reported_as(self, number: u32) -> Child<'a> {
        Child { number, ..self }
    }
}

impl Primitive<'_> {
    /// As the closest points take it.
    pub fn side(&self) -> Side {
        // SAFETY: alive as long as this value (its `PhantomData`).
        unsafe { Side::of(self.native) }.expect("shapes: a primitive the closest points know")
    }

    /// As its own localGetSupportingVertex and getAabb read it, for a ray and for the box around it.
    pub fn outline(&self) -> ConvexShape {
        // SAFETY: as in `side`. The types matched are the btConvexInternalShapes these fields belong to: +40h is a
        // capsule's and a cylinder's alone.
        unsafe {
            let convex = self.native.convex();
            let (implicit, margin) = (floats::<3>(convex.dimensions()), read(convex.margin()));
            match read(self.native.shape_type()) {
                BOX => ConvexShape::Box { implicit, margin },
                SPHERE => ConvexShape::sphere(implicit[0], floats::<3>(convex.scaling())[0]),
                CAPSULE => {
                    let up = Axis::from_index(read(convex.up_axis()) as i32).expect("shapes: a capsule along an axis");
                    ConvexShape::Capsule { implicit, scaling: floats(convex.scaling()), margin, up }
                }
                CYLINDER => ConvexShape::CylinderY { implicit, margin },
                other => unreachable!("shapes: a primitive of type {other}"),
            }
        }
    }
}

impl Mesh<'_> {
    pub fn margin(&self) -> f32 {
        // SAFETY: alive as long as this value.
        unsafe { read(self.native.margin()) }
    }

    /// Goes through the triangles on the way between two places, or on that of a box moved along it.
    pub fn walk(&self, way: (Vec3, Vec3), around: &Bounds, visit: impl FnMut(u32, u32)) {
        // SAFETY: the mesh and its tree, made whole before the shape is used and never changed after (0x7A831); the
        // tree has `count` nodes, and `walk_mesh` asks for those alone.
        unsafe {
            let tree = self.native.tree().expect("shapes: a mesh with its tree");
            let first = tree.nodes().expect("shapes: a tree with its nodes");
            let (count, grid) = (read(tree.node_count()), Grid {
                bounds: Bounds { min: floats(tree.lowest()), max: floats(tree.highest()) },
                scale: floats(tree.scale()),
            });
            let node = |at: u32| {
                assert!(at < count);
                let node = first.at(at as usize);
                MeshNode {
                    min: node.lowest().cast::<[u16; 3]>().read(),
                    max: node.highest().cast::<[u16; 3]>().read(),
                    kind: MeshNodeKind::from_number(read(node.number())),
                }
            };
            walk_mesh(&grid, way, around, count, node, visit);
        }
    }

    /// A triangle's corners in the mesh's frame, scaled (0xA83E0).
    pub fn triangle(&self, part: u32, triangle: u32) -> Triangle {
        // SAFETY: the mesh's own arrays, as 0x7A6E0 makes them (three u32 a triangle, three f32 a corner), each index
        // held against its array's count.
        unsafe {
            let source = self.native.triangles().expect("shapes: a mesh with its triangles");
            assert!(part < read(source.part_count()));
            let part = source.parts().expect("shapes: a mesh with its parts").at(part as usize);
            assert!(triangle < read(part.triangle_count()));
            let scale = floats::<3>(source.scaling());
            let corners = part.indices().add(3 * triangle as usize).cast::<[u32; 3]>().read();
            Triangle(corners.map(|corner| {
                assert!(corner < read(part.vertex_count()));
                let at = floats::<3>(part.vertices().add(3 * corner as usize));
                [at[0] * scale[0], at[1] * scale[1], at[2] * scale[2]]
            }))
        }
    }
}

/// A node of a compound's tree, alive as long as the walk.
#[derive(Clone, Copy, PartialEq)]
struct TreeNode<'a> {
    native: raw::BtDbvtNode,
    _tree: PhantomData<&'a ()>,
}

impl<'a> TreeNode<'a> {
    fn read(self) -> ChildNode<TreeNode<'a>> {
        let near = |native| TreeNode { native, _tree: PhantomData };
        // SAFETY: a node reached from the root of a living tree; nothing changes the tree while it is walked.
        unsafe {
            let volume = self.native.volume();
            ChildNode {
                bounds: Bounds { min: floats(volume.lowest()), max: floats(volume.highest()) },
                parent: self.native.parent().map(near),
                kind: match (self.native.first(), self.native.second()) {
                    (Some(first), Some(second)) => ChildNodeKind::Inner { first: near(first), second: near(second) },
                    _ => ChildNodeKind::Leaf(read(self.native.child())),
                },
            }
        }
    }
}

impl<'a> Compound<'a> {
    /// Goes through the children whose boxes meet what is asked for.
    pub fn walk(&self, meets: impl Fn(&Bounds) -> bool, mut visit: impl FnMut(Child<'a>)) {
        // SAFETY: a compound's tree, made with it (0x8A2C1); it has no root while the compound has no child.
        let root = unsafe { self.native.tree().expect("shapes: a compound with its tree").root() };
        let Some(native) = root else { return };
        walk_children(TreeNode { native, _tree: PhantomData }, TreeNode::read, meets, |number| {
            visit(self.child(number));
        });
    }

    fn child(&self, number: u32) -> Child<'a> {
        // SAFETY: the compound's own array of children, `number` held against its count; a child's shape lives as long as
        // the compound.
        unsafe {
            assert!(number < read(self.native.child_count()));
            let child = self.native.children().expect("shapes: a compound with its children").at(number as usize);
            Child {
                number,
                place: transform(child.transform()),
                native: child.shape().expect("shapes: a child's shape"),
                _shape: PhantomData,
            }
        }
    }
}

/// btCollisionWorld::LocalShapeInfo.
#[repr(C)]
struct SpotInfo {
    part: u32,
    number: u32,
    /// Whether the number is a child's, not a triangle's.
    is_child: u32,
}

impl QueriedObject<'_> {
    /// Hands a hit on this object to its callback: `give` gets the addresses of the object and of the hit's
    /// LocalShapeInfo (0: none), good while it runs. The info names the triangle where there is one, and only else the
    /// child (0xA1071, 0xA2BF1). The object's shape is the child that was hit meanwhile, as the callbacks find it in the
    /// original (0xA2FC2, 0xA142A).
    pub(super) fn hit<R>(&mut self, spot: &Spot<'_>, give: impl FnOnce(u32, u32) -> R) -> R {
        let info = match *spot {
            Spot { triangle: Some((part, number)), .. } => Some(SpotInfo { part, number, is_child: 0 }),
            Spot { child: Some(child), .. } => Some(SpotInfo { part: u32::MAX, number: child.number, is_child: 1 }),
            Spot { child: None, triangle: None } => None,
        };
        let at = info.as_ref().map_or(0, |info| (&raw const *info) as u32);
        let Some(child) = spot.child else { return give(self.native.address(), at) };
        // SAFETY: the object the game handed the call, alive while it runs, and a shape of its own compound's.
        unsafe {
            let whole = self.native.shape();
            self.native.set_shape(Some(child.native));
            let answer = give(self.native.address(), at);
            self.native.set_shape(whole);
            answer
        }
    }
}

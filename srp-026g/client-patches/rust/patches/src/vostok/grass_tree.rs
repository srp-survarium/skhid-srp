//! grass_world's patches tree, walked as the game walks it, but not into a
//! node or to an object whose box is beyond a reach its caller gives (patch
//! 307, `grass_culling`).
//!
//! The grass cook places a loose_oct_tree in the grass world's block and
//! builds it (0x12AF94); grass_world::grass_world keeps it at +1C0h
//! (0x15F95F) and every patch's collision object goes in at
//! grass_patch::init_collision (0x1CC459). Two callers ask it for the
//! objects in a frustum, both through its vtable's +18h: process_culling
//! (0x16052E), the camera's frustum, every frame, and grass_world::render's
//! shadow pass (0x160806), each sun cascade's. Each keeps only the patches
//! whose box center is within a distance of a point (process_culling's 100
//! m, the shadow pass's draw distance): a walk that leaves out what is
//! farther gives them the same patches in the same order.
//!
//! [`walk`] is cuboid_object::query (0x3C7E0) and add_objects (0x3C690) as
//! the game runs them for an objects query (no triangles, no callback): a
//! node's box is its center +- its half size (intersects_aabb 0x3C5E0), a
//! child's center its node's +- half of that by the octant's bits (bit 0 x,
//! bit 1 y, bit 2 z, + where set), its half size half the node's; a node
//! inside the frustum gives all its objects, children first, without a
//! test; one outside none; any other answer (0, 3) its children and then
//! its objects whose type bits share one with the mask, an object given
//! when test_inexact of its tested box (center +- extents of (min + max) *
//! 0.5, (max - min) * 0.5) is neither 0 nor 2 and its cuboid_test (+10h)
//! says so. The same floats, the same calls of the game's own tests in the
//! same order: an object the walk gives, it gives where the game's does.
//! The one difference is [`Prune`]: a node or object whose box it says is
//! beyond is left out, and with a node all under it.

use super::models_tree::{OctTree, TreeCuboid, TreeResults};
use super::project::NativeVtable;
use super::{Context, Thread};
use crate::raw;

/// A box as the walk tests it: min x, y, z, then max x, y, z.
pub type Box6 = [f32; 6];

/// What a walk leaves out.
pub trait Prune {
    /// True when nothing in `tested` (a node's box or an object's tested
    /// box) is wanted.
    fn beyond(&self, tested: &Box6) -> bool;

    /// Leaf-only exclusion (never called on octree nodes): returns true when
    /// an individual grass patch's box should be skipped (e.g. burned away by
    /// Patch 421's Flamethrower `CharredGround` circles).
    fn charred(&self, _tested: &Box6) -> bool {
        false
    }
}

/// `grass_world.tree_made`: the grass world's new tree, empty, gets our
/// methods (false when its vtable is not loose_oct_tree's).
pub fn adopt(ctx: &Context<'_>, methods: NativeVtable<raw::LooseOctTreeMethods>) -> bool {
    // SAFETY: at the site ECX is the tree loose_oct_tree's constructor just
    // built in the grass world's block (0x12AF94), alive while the world is;
    // nothing else has it yet (the world is being made on this thread). Its
    // vtable word is checked to be loose_oct_tree's, whose layout the copy has.
    unsafe {
        let Some(tree) = raw::site::grass_world_tree_made::tree(ctx) else { return false };
        let vtable = tree.vtable();
        if *vtable != raw::image::loose_oct_tree_methods().address() {
            return false;
        }
        *vtable = methods.address();
    }
    true
}

/// What process_culling asks the tree for, at `grass_culling.query`.
#[derive(Clone, Copy)]
pub struct CullingQuery {
    /// The frustum it is about to pass (its address: the query's to match).
    pub cuboid: u32,
    /// The eye it measures from (renderer context +54A4h).
    pub eye: [f32; 3],
}

impl CullingQuery {
    pub fn at(ctx: &Context<'_>) -> Option<CullingQuery> {
        // SAFETY: at the site ESI is the frustum process_culling built on its
        // frame (0x160515) and EBP its frame, whose +8 is its argument, the
        // frame's renderer context, alive for the frame; its eye three f32.
        unsafe {
            let cuboid = raw::site::grass_culling_query::cuboid(ctx)?;
            let context = raw::site::grass_culling_query::frame(ctx)?.context()?;
            Some(CullingQuery { cuboid: cuboid.address(), eye: context.eye().cast::<[f32; 3]>().read_unaligned() })
        }
    }
}

/// The squared distance process_culling keeps a patch's center within
/// (the detail setting's; +inf for Maximum's every patch).
pub fn culling_kept_squared(_: &Thread) -> f32 {
    // SAFETY: the detail patch's own function (detail_026g.asm), no
    // arguments, reading its state only.
    f32::from_bits(unsafe { raw::detail_grass_kept_squared() })
}

/// What the shadow pass asks the tree for, at `grass_shadow.query`.
#[derive(Clone, Copy)]
pub struct ShadowQuery {
    /// The cascade's frustum it is about to pass (its address).
    pub cuboid: u32,
    /// The viewer it sorts by and grass_patch::render measures from.
    pub viewer: [f32; 3],
    /// grass_patch::render's distance: a patch whose box center is farther
    /// is not drawn.
    pub draw_distance: f32,
}

impl ShadowQuery {
    pub fn at(ctx: &Context<'_>) -> Option<ShadowQuery> {
        // SAFETY: at the site ESI is the cascade's frustum grass_world::render
        // built on its frame (0x1607ED) and EBP its frame: +14h its viewer
        // argument (three f32 of its caller's, alive for the call), +20h its
        // draw distance.
        unsafe {
            let cuboid = raw::site::grass_shadow_query::cuboid(ctx)?;
            let frame = raw::site::grass_shadow_query::frame(ctx)?;
            let viewer = frame.viewer();
            if viewer.is_null() {
                return None;
            }
            Some(ShadowQuery {
                cuboid: cuboid.address(),
                viewer: viewer.cast::<[f32; 3]>().read_unaligned(),
                draw_distance: *frame.draw_distance(),
            })
        }
    }
}

/// The query's cuboid, as its address (to match an armed site's).
pub fn cuboid_address(cuboid: &TreeCuboid<'_>) -> u32 {
    cuboid.raw().address()
}

/// Where a query's vector ends now.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct End(u32);

pub fn end(results: &TreeResults<'_>) -> End {
    // SAFETY: the query's vector, its end word.
    End(unsafe { *results.raw().end() })
}

/// Takes back what was pushed since `to` (an end it had, not past its end now).
pub fn truncate(results: &mut TreeResults<'_>, to: End) {
    if to <= end(results) {
        // SAFETY: the query's vector, its end set back to an end it had: the
        // objects after it are only pointers, nothing to destroy.
        unsafe { *results.raw().end() = to.0 };
    }
}

/// An object the query gave, as its callers read it.
#[derive(Clone, Copy)]
pub struct Given {
    /// The object (its address: to compare).
    pub object: u32,
    /// Its own box (min xyz, max xyz).
    pub object_box: Box6,
    /// Its grass patch's box and origin; None for an object without a patch.
    pub patch: Option<(Box6, [f32; 3])>,
}

/// The `index`th object pushed after `from` (None past the vector's end).
pub fn given(results: &TreeResults<'_>, from: End, index: usize) -> Option<Given> {
    if index >= count_since(results, from) {
        return None;
    }
    let native = results.raw();
    // SAFETY: the query's vector, its first element's place.
    let begin = unsafe { native.begin() }?;
    let first = from.0.checked_sub(begin.address())? as usize / 4;
    // SAFETY: inside the vector's filled part (`from` was its end before the
    // pushes, `index` below their count), an object pointer, an object
    // linked in the tree; its box six f32, its patch's box six and origin
    // three (fields_026g.tsv).
    unsafe {
        let object = begin.at(first + index).object()?;
        let patch = object.grass_patch().map(|patch| {
            (patch.aabb().cast::<Box6>().read_unaligned(), patch.origin().cast::<[f32; 3]>().read_unaligned())
        });
        Some(Given { object: object.address(), object_box: object.aabb().cast::<Box6>().read_unaligned(), patch })
    }
}

/// The objects pushed since `from`.
pub fn count_since(results: &TreeResults<'_>, from: End) -> usize {
    (end(results).0.saturating_sub(from.0) / 4) as usize
}

/// The tree's root box (every object is inside it: the root grows to hold
/// each, loose_oct_tree::insert 0x39A50); None for a tree not made or empty.
pub fn root_box(tree: &OctTree<'_>) -> Option<Box6> {
    let native = tree.raw();
    // SAFETY: as walk's: the tree whose method runs, its initialized byte,
    // root, center and half size its own.
    let (initialized, root, center, extent) = unsafe {
        (*native.initialized(), native.root(), native.center().cast::<[f32; 3]>().read_unaligned(), *native.extent())
    };
    (initialized != 0 && root.is_some()).then(|| node_box(center, extent))
}

/// cuboid_query (0x3A360) as the game answers it for an objects vector, but
/// leaving out what `prune` says is beyond: true when it pushed any.
pub fn walk(tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>, results: &mut TreeResults<'_>,
            prune: &impl Prune) -> bool {
    let native = tree.raw();
    // SAFETY: the tree whose method runs, alive while it does; its
    // initialized byte, root, center (three f32) and half size its own.
    let (initialized, root, center, extent) = unsafe {
        (*native.initialized(), native.root(), native.center().cast::<[f32; 3]>().read_unaligned(), *native.extent())
    };
    if initialized == 0 {
        return false;
    }
    let before = end(results);
    if let Some(root) = root {
        let mut walk = Walk { mask, cuboid: cuboid.raw(), results: results.raw(), prune };
        walk.query(root, center, extent);
    }
    end(results) > before
}

struct Walk<'p, P> {
    mask: u32,
    cuboid: raw::Cuboid,
    results: raw::TreeResults,
    prune: &'p P,
}

/// intersects_aabb's box (0x3C5E0): center - extent, center + extent.
fn node_box(center: [f32; 3], extent: f32) -> Box6 {
    [center[0] - extent, center[1] - extent, center[2] - extent, center[0] + extent, center[1] + extent,
     center[2] + extent]
}

/// A child's center (0x3C867..0x3C8C9): the node's +- half of its half
/// size by the octant's bits, each sign times the half first (exact).
fn child_center(center: [f32; 3], half: f32, octant: usize) -> [f32; 3] {
    let sign = |bit: usize| if octant & bit != 0 { 1.0f32 } else { -1.0f32 };
    [center[0] + sign(1) * half, center[1] + sign(2) * half, center[2] + sign(4) * half]
}

/// cuboid_object::query's box of an object (0x3C92C): its center and
/// extents, then center - extents and center + extents.
fn object_box(aabb: Box6) -> Box6 {
    let center = |k: usize| (aabb[k] + aabb[k + 3]) * 0.5;
    let extent = |k: usize| (aabb[k + 3] - aabb[k]) * 0.5;
    [center(0) - extent(0), center(1) - extent(1), center(2) - extent(2), center(0) + extent(0),
     center(1) + extent(1), center(2) + extent(2)]
}

const INSIDE: u32 = 1;
const OUTSIDE: u32 = 2;
const NONE: u32 = 0;

impl<P: Prune> Walk<'_, P> {
    fn test(&self, tested: &Box6) -> u32 {
        // SAFETY: the query's cuboid (alive while it runs) and six f32 of ours.
        unsafe { raw::engine_cuboid_test_inexact(Some(self.cuboid), tested.as_ptr()) }
    }

    fn push(&mut self, object: raw::TreeObject) {
        let value = object.address();
        // SAFETY: the query's vector (push_back 0x3C4E0), as the game's walk
        // adds an object; its room is the caller's (every patch fits).
        unsafe { raw::engine_tree_results_push(Some(self.results), &value) }
    }

    /// cuboid_object::query (0x3C7E0).
    fn query(&mut self, node: raw::OctNode, center: [f32; 3], extent: f32) {
        let tested = node_box(center, extent);
        if self.prune.beyond(&tested) {
            return;
        }
        match self.test(&tested) {
            INSIDE => return self.add_objects(node, center, extent),
            OUTSIDE => return,
            _ => {}
        }
        let half = extent * 0.5;
        for octant in 0..8 {
            // SAFETY: a node of the tree, its eight child words.
            if let Some(child) = unsafe { node.octants().at(octant).node() } {
                self.query(child, child_center(center, half, octant), half);
            }
        }
        // SAFETY: the node's object list, each linked in the tree; an
        // object's type bits, box (six f32) and next its own.
        let mut next = unsafe { node.objects() };
        while let Some(object) = next {
            let (kinds, aabb) = unsafe { (*object.kinds(), object.aabb().cast::<Box6>().read_unaligned()) };
            if kinds & self.mask != 0 {
                let tested = object_box(aabb);
                if !self.prune.beyond(&tested) && !self.prune.charred(&tested)
                    && !matches!(self.test(&tested), NONE | OUTSIDE)
                    // SAFETY: the object's own cuboid_test (its vtable +10h),
                    // as the game's walk calls it (0x3CA1E), with the
                    // query's cuboid.
                    && unsafe { raw::engine_tree_object_cuboid_test(Some(object), Some(self.cuboid)) } != 0
                {
                    self.push(object);
                }
            }
            next = unsafe { object.next() };
        }
    }

    /// cuboid_object::add_objects (0x3C690): a node inside the frustum,
    /// children first, every object of the mask.
    fn add_objects(&mut self, node: raw::OctNode, center: [f32; 3], extent: f32) {
        let half = extent * 0.5;
        for octant in 0..8 {
            // SAFETY: as query's.
            if let Some(child) = unsafe { node.octants().at(octant).node() } {
                let child_center = child_center(center, half, octant);
                if !self.prune.beyond(&node_box(child_center, half)) {
                    self.add_objects(child, child_center, half);
                }
            }
        }
        // SAFETY: as query's.
        let mut next = unsafe { node.objects() };
        while let Some(object) = next {
            let (kinds, aabb) = unsafe { (*object.kinds(), object.aabb().cast::<Box6>().read_unaligned()) };
            if kinds & self.mask != 0 {
                let tested = object_box(aabb);
                if !self.prune.beyond(&tested) && !self.prune.charred(&tested) {
                    self.push(object);
                }
            }
            next = unsafe { object.next() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_childs_box_is_inside_its_nodes() {
        let (center, extent) = ([10.5f32, -3.25, 700.125], 64.0f32);
        let outer = node_box(center, extent);
        for octant in 0..8 {
            let inner = node_box(child_center(center, extent * 0.5, octant), extent * 0.5);
            assert!((0..3).all(|k| inner[k] >= outer[k] && inner[k + 3] <= outer[k + 3]));
        }
    }

    #[test]
    fn an_objects_tested_box_is_its_box_rounded() {
        let tested = object_box([1.0, 2.0, 3.0, 17.0, 6.0, 19.0]);
        assert_eq!(tested, [1.0, 2.0, 3.0, 17.0, 6.0, 19.0]);
    }
}

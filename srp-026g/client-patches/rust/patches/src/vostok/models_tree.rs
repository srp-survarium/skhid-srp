//! render::scene's model tree, its frusta answered four objects at a time
//! (patch 234, `model_culling`).
//!
//! The scene's constructor makes the tree (a loose_oct_tree of the models'
//! collision objects, model +118h) and keeps it at +9B7664h. select_models,
//! the sun's cascades and the other stages ask it for the objects in a
//! frustum through its vtable: cuboid_query walks the nodes, testing each
//! node's box and then each object's (cuboid::test_inexact, six
//! aabb_plane::test), every frame and every stage, the objects scattered in
//! memory.
//!
//! A copy of that vtable goes on the tree at its birth
//! (`scene.models_tree_made`, before any object is in it): its insert,
//! erase and move keep a [`Mirror`] of the tree's objects, their boxes four
//! to a block of flat arrays; its two object queries answer from the blocks;
//! its unmove_all clears the moved bytes from them; its destructor lets the
//! mirror go. Anything else stays the game's own (the triangle query, the
//! ray and box queries walk the nodes, which the game still keeps).
//!
//! An object is found when no plane has the far corner of its box behind it,
//! as cuboid_object::query (0x3C92C) tests it: the box center +- extents of
//! the object's (min + max, max - min, each * 0.5), the far corner's floats
//! by the plane's bits (the index triples at 0x9CC880), the distance
//! ((nx x + nz z) + ny y) + d summed as aabb_plane::test sums it, outside
//! when it is below 0. Each lane rounds as the scalar instruction does, so
//! each object gets the game's verdict. The octree also takes an object
//! without its own test when a node around it is inside; a box inside
//! another has no far corner farther out, so the found set is the same; the
//! order is the mirror's (the stages sort what they draw).
//!
//! The tree's own calls are on the render thread, which also makes the
//! scene; the mirrors sit behind one [`Lock`](super::Lock) all the same, and
//! no game code runs while it is held (a callback's objects are gathered
//! first and handed out after).

use core::arch::x86::{__m128, _mm_add_ps, _mm_cmplt_ps, _mm_load_ps, _mm_movemask_ps, _mm_mul_ps, _mm_or_ps, _mm_set1_ps,
                      _mm_setzero_ps};
use core::marker::PhantomData;

use super::log::{Piece::{Hex, Text}, line};
use super::memory_profile::{reserve, Room};
use super::project::NativeVtable;
use super::{Context, Handle, Thread};
use crate::raw;

/// The trees kept at once: a scene each (the game's world, the lobby's).
const TREES: usize = 4;
/// A new mirror's room, in objects (a map has some thousands); it doubles
/// when full.
const FIRST_ROOM: usize = 4096;
/// The objects a callback query hands out per lock.
const HANDED: usize = 256;
/// The blocks a group's box is around (32 objects).
const GROUP: usize = 8;
/// 2^32 / the golden ratio: the slots' hash of an address.
const FIBONACCI: u32 = 0x9E37 << 16 | 0x79B9;

/// The tree, as its vtable's methods get it.
pub struct OctTree<'t> {
    native: raw::LooseOctTree,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for OctTree<'t> {
    type Raw = raw::LooseOctTree;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::LooseOctTree>) -> Option<Self> {
        Some(OctTree { native: native?, thread })
    }
}

impl<'t> OctTree<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::LooseOctTree {
        self.native
    }

    /// The thread its method runs on.
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// `scene.models_tree_made`: the scene's new model tree, empty (None
    /// when its room could not be had).
    pub fn made(ctx: &'t Context<'_>) -> Option<OctTree<'t>> {
        // SAFETY: at the site EAX is the tree loose_oct_tree's constructor
        // just built (or 0), the scene's, alive while the scene is.
        unsafe { raw::site::scene_models_tree_made::tree(ctx) }.map(|native| OctTree { native, thread: ctx.thread() })
    }
}

/// An object the tree is given.
pub struct TreeObject<'t> {
    native: raw::TreeObject,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeObject<'t> {
    type Raw = raw::TreeObject;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::TreeObject>) -> Option<Self> {
        Some(TreeObject { native: native?, _thread: PhantomData })
    }
}

impl TreeObject<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::TreeObject {
        self.native
    }

    /// Its box as a query tests it, and its type bits; None when it is not a
    /// render model's (whose cuboid_test, 0x301CA0, is always true).
    fn tested(&self) -> Option<Tested> {
        // SAFETY: the object the tree's caller passed, alive while the
        // method runs; its vtable word, its box's six floats and its type
        // bits are its own.
        let (vtable, aabb, kinds) = unsafe {
            (*self.native.vtable(), self.native.aabb().cast::<[f32; 6]>().read_unaligned(), *self.native.kinds())
        };
        (vtable == raw::image::MODEL_OBJECT_VTABLE).then(|| Tested { corners: tested_box(aabb), kinds })
    }
}

/// A box as cuboid_object::query makes it from an object's (0x3C92C): its
/// center and extents, then center - extents and center + extents.
fn tested_box(aabb: [f32; 6]) -> [f32; 6] {
    let center = |k: usize| (aabb[k] + aabb[k + 3]) * 0.5;
    let extent = |k: usize| (aabb[k + 3] - aabb[k]) * 0.5;
    [
        center(0) - extent(0),
        center(1) - extent(1),
        center(2) - extent(2),
        center(0) + extent(0),
        center(1) + extent(1),
        center(2) + extent(2),
    ]
}

#[derive(Clone, Copy)]
struct Tested {
    corners: [f32; 6],
    kinds: u32,
}

/// The transform insert and move are given (passed on as it is).
pub struct TreeTransform<'t> {
    at: *const f32,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> TreeTransform<'t> {
    /// # Safety
    /// `at` is the method's transform argument, alive while it runs.
    pub(in crate::vostok) unsafe fn from_raw(_: &'t Thread, at: *const f32) -> TreeTransform<'t> {
        TreeTransform { at, _thread: PhantomData }
    }

    pub(in crate::vostok) fn raw(&self) -> *const f32 {
        self.at
    }
}

/// A query's frustum.
pub struct TreeCuboid<'t> {
    native: raw::Cuboid,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeCuboid<'t> {
    type Raw = raw::Cuboid;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::Cuboid>) -> Option<Self> {
        Some(TreeCuboid { native: native?, _thread: PhantomData })
    }
}

impl TreeCuboid<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::Cuboid {
        self.native
    }

    /// Its six planes, each with its far corner's floats; None for a far
    /// corner that is not one (the game's planes have none).
    fn planes(&self) -> Option<[Plane; 6]> {
        let mut read = [([0.0; 3], 0.0, [0; 3]); 6];
        for (index, (normal, d, far)) in read.iter_mut().enumerate() {
            // SAFETY: the query's cuboid, six planes of 14h bytes, alive
            // while it runs; the index triples are the image's (8 of them,
            // bits & 7 picks one).
            unsafe {
                let native = self.native.planes().at(index);
                let triple = raw::image::corner_indices().at((*native.bits() & 7) as usize);
                (*normal, *d) = (native.normal().cast::<[f32; 3]>().read_unaligned(), *native.d());
                *far = [*triple.x(), *triple.y(), *triple.z()].map(|k| k as usize);
            }
        }
        // each far coordinate the box's min or max on its axis, the max where
        // the normal is positive, the min where negative (as normalize
        // writes them): a box inside another then has its far corner no
        // farther out, which a group's box needs
        let far_side = |normal: &[f32; 3], far: &[usize; 3]| {
            (0..3).all(|axis| match far[axis] {
                k if k == axis => normal[axis].partial_cmp(&0.0) != Some(core::cmp::Ordering::Greater),
                k if k == axis + 3 => normal[axis].partial_cmp(&0.0) != Some(core::cmp::Ordering::Less),
                _ => false,
            })
        };
        if !read.iter().all(|(normal, _, far)| far_side(normal, far)) {
            return None;
        }
        // SAFETY: SSE, which the game's own code uses everywhere (the arena
        // is built for pentium4).
        Some(read.map(|(normal, d, far)| Plane { normal, d, far, lanes: unsafe { packed(normal, d) } }))
    }
}

#[derive(Clone, Copy)]
struct Plane {
    normal: [f32; 3],
    d: f32,
    /// The far corner's x, y and z: indices of a box's floats (min xyz, max
    /// xyz), each below 6.
    far: [usize; 3],
    /// The normal's x, y, z and d, each in all four lanes.
    lanes: [__m128; 4],
}

#[target_feature(enable = "sse")]
fn packed(normal: [f32; 3], d: f32) -> [__m128; 4] {
    [_mm_set1_ps(normal[0]), _mm_set1_ps(normal[1]), _mm_set1_ps(normal[2]), _mm_set1_ps(d)]
}

/// The objects a query fills.
pub struct TreeResults<'t> {
    native: raw::TreeResults,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeResults<'t> {
    type Raw = raw::TreeResults;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::TreeResults>) -> Option<Self> {
        Some(TreeResults { native: native?, _thread: PhantomData })
    }
}

impl TreeResults<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::TreeResults {
        self.native
    }

    fn push(&mut self, object: raw::TreeObject) {
        let value = object.address();
        // SAFETY: the query's vector (push_back 0x3C4E0: ESI the vector, the
        // value's place), as cuboid_object::query adds an object; the object
        // is linked in the tree.
        unsafe { raw::engine_tree_results_push(Some(self.native), &value) }
    }

    /// Where its end is now (an address, to compare).
    fn end(&self) -> u32 {
        // SAFETY: the query's vector, its end word.
        unsafe { *self.native.end() }
    }

    /// The objects from `from` to `to`, two ends it had (the check's).
    fn read(&self, from: u32, to: u32) -> Listed {
        let mut listed = Listed { objects: [0; LISTED], len: 0 };
        for at in (from..to).step_by(4).take(LISTED) {
            // SAFETY: inside the vector's filled part (`from` and `to` were
            // its end before and after pushes), a word each.
            listed.objects[listed.len] = unsafe { (at as usize as *const u32).read() };
            listed.len += 1;
        }
        listed
    }
}

/// The objects the check compares at most, of one answer.
const LISTED: usize = 8192;

/// An answer's objects (their addresses), for the check.
struct Listed {
    objects: [u32; LISTED],
    len: usize,
}

impl Listed {
    fn all(&mut self) -> &mut [u32] {
        &mut self.objects[..self.len]
    }
}

/// The function a callback query calls for each object.
pub struct TreeCallback<'t> {
    native: raw::TreeCallback,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> Handle<'t> for TreeCallback<'t> {
    type Raw = raw::TreeCallback;
    unsafe fn from_raw(_: &'t Thread, native: Option<raw::TreeCallback>) -> Option<Self> {
        Some(TreeCallback { native: native?, _thread: PhantomData })
    }
}

impl TreeCallback<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::TreeCallback {
        self.native
    }

    fn call(&mut self, object: raw::TreeObject) {
        // SAFETY: the query's boost::function (0x10E2A0: EAX it, the object),
        // as cuboid_object::query calls it; the object is linked in the tree.
        unsafe { raw::engine_tree_callback_call(Some(self.native), Some(object)) }
    }
}

/// Four objects: their tested boxes' floats lane by lane, their type bits
/// (0 for an empty lane: no mask takes it) and the objects.
#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct Block {
    corners: [[f32; 4]; 6],
    kinds: [u32; 4],
    objects: [Option<raw::TreeObject>; 4],
}

impl Block {
    /// The lanes no plane has outside, as bits: each lane's distance summed
    /// as aabb_plane::test sums it, packed (mulps, addps: each lane rounds as
    /// mulss, addss do), outside when below 0 (cmpltps: not for a NaN).
    #[target_feature(enable = "sse")]
    fn inside(&self, planes: &[Plane; 6]) -> u32 {
        let rows = &self.corners;
        let mut outside = _mm_setzero_ps();
        for plane in planes {
            let [kx, ky, kz] = plane.far;
            // SAFETY: rows of the block's floats (a plane's far indices are
            // below 6), each four floats 16-aligned (the block is).
            let (x, y, z) = unsafe {
                (_mm_load_ps(rows.get_unchecked(kx).as_ptr()), _mm_load_ps(rows.get_unchecked(ky).as_ptr()),
                 _mm_load_ps(rows.get_unchecked(kz).as_ptr()))
            };
            let [nx, ny, nz, d] = plane.lanes;
            let distance = _mm_add_ps(_mm_add_ps(_mm_add_ps(_mm_mul_ps(nx, x), _mm_mul_ps(nz, z)), _mm_mul_ps(ny, y)), d);
            outside = _mm_or_ps(outside, _mm_cmplt_ps(distance, _mm_setzero_ps()));
        }
        !(_mm_movemask_ps(outside) as u32) & 0xF
    }
}

/// A group's box: made again at the next query after one of its objects
/// came, went or moved.
#[derive(Clone, Copy, Default)]
enum Group {
    #[default]
    Stale,
    Bounded(Bounds),
}

/// The box around a group's objects' tested boxes (empty: lo above hi).
#[derive(Clone, Copy)]
struct Bounds {
    lo: [f32; 3],
    hi: [f32; 3],
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds { lo: [f32::INFINITY; 3], hi: [f32::NEG_INFINITY; 3] }
    }
}

impl Bounds {
    /// Every plane's far corner of the box in front of it (a box inside it
    /// has no far corner farther out: the products and sums of its floats
    /// are never more), or the box empty.
    fn outside(&self, planes: &[Plane; 6]) -> bool {
        let floats = [self.lo[0], self.lo[1], self.lo[2], self.hi[0], self.hi[1], self.hi[2]];
        self.lo[0] > self.hi[0]
            || planes.iter().any(|plane| {
                let [x, y, z] = plane.far.map(|k| floats[k]);
                ((plane.normal[0] * x + plane.normal[2] * z) + plane.normal[1] * y) + plane.d < 0.0
            })
    }
}

/// A tree's objects, four to a block, [`GROUP`] blocks to a group with the
/// box around them, and where each object is.
struct Mirror {
    tree: raw::LooseOctTree,
    blocks: Room<Block>,
    groups: Room<Group>,
    /// Open addressing by the object's address: its slot + 1, 0 empty.
    slots: Room<u32>,
    len: usize,
    /// The slots added since the objects were last put in space order.
    added: usize,
}

impl Mirror {
    fn new(tree: raw::LooseOctTree, thread: &Thread, room: usize) -> Option<Mirror> {
        Some(Mirror {
            tree,
            blocks: reserve(thread, room / 4)?,
            groups: reserve(thread, (room / 4).div_ceil(GROUP))?,
            slots: reserve(thread, (2 * room).next_power_of_two())?,
            len: 0,
            added: 0,
        })
    }

    /// Rebuild the group's box on its first visit after its contents changed.
    fn bounds(&mut self, group: usize) -> Bounds {
        if let Group::Bounded(bounds) = self.groups.items()[group] {
            return bounds;
        }
        let mut bounds = Bounds::default();
        let end = ((group + 1) * GROUP).min(self.len.div_ceil(4));
        let blocks = &self.blocks.items()[(group * GROUP).min(end)..end];
        for block in blocks {
            for lane in (0..4).filter(|&lane| block.objects[lane].is_some()) {
                if (0..6).any(|k| block.corners[k][lane].is_nan()) {
                    // a box no plane has outside: neither may the group's be
                    bounds.lo = [f32::NEG_INFINITY; 3];
                    bounds.hi = [f32::INFINITY; 3];
                }
                for axis in 0..3 {
                    bounds.lo[axis] = bounds.lo[axis].min(block.corners[axis][lane]);
                    bounds.hi[axis] = bounds.hi[axis].max(block.corners[axis + 3][lane]);
                }
            }
        }
        self.groups.items()[group] = Group::Bounded(bounds);
        bounds
    }

    /// The same objects in space order (by their boxes' centres on a 2^30
    /// cell grid's Morton curve), so a group's box is small; None when the
    /// room cannot be had.
    fn sorted(&mut self, thread: &Thread) -> Option<Mirror> {
        let mut keys: Room<(u32, u32)> = reserve(thread, self.len.max(1))?;
        let centre = |t: &Tested| [0, 1, 2].map(|k| (t.corners[k] + t.corners[k + 3]) * 0.5);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for slot in 0..self.len {
            let c = centre(&self.tested(slot));
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(c[k]), hi[k].max(c[k]));
            }
        }
        for slot in 0..self.len {
            let c = centre(&self.tested(slot));
            let cell = |k: usize| ((c[k] - lo[k]) / (hi[k] - lo[k]).max(f32::MIN_POSITIVE) * 1023.0) as u32;
            keys.items()[slot] = (morton(cell(0)) | morton(cell(1)) << 1 | morton(cell(2)) << 2, slot as u32);
        }
        keys.items()[..self.len].sort_unstable();
        let mut sorted = Mirror::new(self.tree, thread, self.room())?;
        for &(_, slot) in &keys.items()[..self.len] {
            let (tested, object) = (self.tested(slot as usize), self.object(slot as usize)?);
            sorted.insert(object, tested);
        }
        sorted.added = 0;
        Some(sorted)
    }

    fn room(&mut self) -> usize {
        self.blocks.items().len() * 4
    }

    fn object(&mut self, slot: usize) -> Option<raw::TreeObject> {
        self.blocks.items()[slot / 4].objects[slot % 4]
    }

    fn start(&mut self, object: raw::TreeObject) -> usize {
        let mask = self.slots.items().len() - 1;
        (object.address().wrapping_mul(FIBONACCI) >> 7) as usize & mask
    }

    /// Where in the slots the object is: (index, its slot).
    fn find(&mut self, object: raw::TreeObject) -> Option<(usize, usize)> {
        let mask = self.slots.items().len() - 1;
        let mut at = self.start(object);
        loop {
            let entry = self.slots.items()[at] as usize;
            if entry == 0 {
                return None;
            }
            if self.object(entry - 1) == Some(object) {
                return Some((at, entry - 1));
            }
            at = (at + 1) & mask;
        }
    }

    fn put(&mut self, slot: usize, tested: Tested, object: Option<raw::TreeObject>) {
        let block = &mut self.blocks.items()[slot / 4];
        for (k, corner) in tested.corners.iter().enumerate() {
            block.corners[k][slot % 4] = *corner;
        }
        block.kinds[slot % 4] = tested.kinds;
        block.objects[slot % 4] = object;
        self.groups.items()[slot / 4 / GROUP] = Group::Stale;
    }

    fn tested(&mut self, slot: usize) -> Tested {
        let block = &self.blocks.items()[slot / 4];
        Tested { corners: core::array::from_fn(|k| block.corners[k][slot % 4]), kinds: block.kinds[slot % 4] }
    }

    /// Adds the object (or gives it its new box); false when it is full.
    fn insert(&mut self, object: raw::TreeObject, tested: Tested) -> bool {
        if let Some((_, slot)) = self.find(object) {
            self.put(slot, tested, Some(object));
            return true;
        }
        if self.len == self.room() {
            return false;
        }
        let slot = self.len;
        self.len += 1;
        self.added += 1;
        self.put(slot, tested, Some(object));
        let mask = self.slots.items().len() - 1;
        let mut at = self.start(object);
        while self.slots.items()[at] != 0 {
            at = (at + 1) & mask;
        }
        self.slots.items()[at] = slot as u32 + 1;
        true
    }

    /// Takes the object out: the last slot's moves into its place.
    fn remove(&mut self, object: raw::TreeObject) {
        let Some((at, slot)) = self.find(object) else { return };
        self.unlink(at);
        let last = self.len - 1;
        if slot != last {
            let moved = self.object(last).expect("a slot below len holds an object");
            let tested = self.tested(last);
            self.put(slot, tested, Some(moved));
            let (moved_at, _) = self.find(moved).expect("every object is in the slots");
            self.slots.items()[moved_at] = slot as u32 + 1;
        }
        self.put(last, Tested { corners: [0.0; 6], kinds: 0 }, None);
        self.len = last;
    }

    /// Empties the slot index `at` (linear probing's deletion: the entries
    /// after it that belong before it move back).
    fn unlink(&mut self, mut at: usize) {
        let mask = self.slots.items().len() - 1;
        let mut next = (at + 1) & mask;
        loop {
            let entry = self.slots.items()[next] as usize;
            if entry == 0 {
                break;
            }
            let object = self.object(entry - 1).expect("an entry names a held slot");
            let home = self.start(object);
            if (next.wrapping_sub(home) & mask) >= (next.wrapping_sub(at) & mask) {
                self.slots.items()[at] = entry as u32;
                at = next;
            }
            next = (next + 1) & mask;
        }
        self.slots.items()[at] = 0;
    }

    /// The mirror with twice the room, the same objects; None when that
    /// room cannot be had.
    fn grown(&mut self, thread: &Thread) -> Option<Mirror> {
        let mut grown = Mirror::new(self.tree, thread, 2 * self.room())?;
        for slot in 0..self.len {
            let tested = self.tested(slot);
            let object = self.object(slot)?;
            grown.insert(object, tested);
        }
        Some(grown)
    }

    /// How far inside the frustum the object at `address` is by its far
    /// corners (below 0: outside), when it is in the mirror (the check's).
    fn margin(&mut self, address: u32, planes: &[Plane; 6]) -> Option<f32> {
        let slot = (0..self.len).find(|&slot| self.object(slot).is_some_and(|object| object.address() == address))?;
        let corners = self.tested(slot).corners;
        let far = |plane: &Plane| {
            let [x, y, z] = plane.far.map(|k| corners[k]);
            ((plane.normal[0] * x + plane.normal[2] * z) + plane.normal[1] * y) + plane.d
        };
        Some(planes.iter().map(far).fold(f32::INFINITY, f32::min))
    }

    /// Each object the frustum takes, from block `first` on, until `found`
    /// says no more; the block to go on from (None at the end). A group
    /// whose box is outside is passed over: every box in it is.
    fn visit(&mut self, mask: u32, planes: &[Plane; 6], first: usize, mut found: impl FnMut(raw::TreeObject) -> bool) -> Option<usize> {
        let blocks = self.len.div_ceil(4);
        // A callback can erase objects between batches and shrink the remaining range.
        if first >= blocks {
            return None;
        }
        for group in first / GROUP..blocks.div_ceil(GROUP) {
            if self.bounds(group).outside(planes) {
                continue;
            }
            let start = first.max(group * GROUP);
            let end = blocks.min((group + 1) * GROUP);
            for (offset, block) in self.blocks.items()[start..end].iter().enumerate() {
                // SAFETY: SSE, which the game's own code uses everywhere (the
                // arena is built for pentium4).
                let inside = unsafe { block.inside(planes) };
                let taken = inside & (0..4).filter(|&lane| block.kinds[lane] & mask != 0).fold(0, |bits, lane| bits | 1 << lane);
                let mut more = true;
                for lane in (0..4).filter(|lane| taken & 1 << lane != 0) {
                    if let Some(object) = block.objects[lane] {
                        more &= found(object);
                    }
                }
                if !more {
                    return Some(start + offset + 1).filter(|&next| next < blocks);
                }
            }
        }
        None
    }
}

/// The one line for a tree left to the game's own methods.
fn said(tree: &OctTree<'_>, why: &str) {
    line(&[Text("model_culling: the tree "), Hex(tree.native.address()), Text(" keeps the game's methods: "), Text(why)]);
}

/// A 10-bit cell index's bits three apart (a Morton key's axis).
fn morton(cell: u32) -> u32 {
    (0..10).fold(0, |key, bit| key | (cell >> bit & 1) << (3 * bit))
}

/// The trees mirrored.
pub struct Mirrors {
    trees: [Option<Mirror>; TREES],
}

// SAFETY: a mirror's rooms are its own pages; the objects and trees it names
// are the game's, used only by the thread that holds the Lock around this.
unsafe impl Send for Mirrors {}

impl Default for Mirrors {
    fn default() -> Self {
        Self::new()
    }
}

/// A query's answers compared ([`Mirrors::compare`]): how many objects the
/// game and the mirror found, how many only one of them did (the game's,
/// the mirror's), and the largest distance of such an object's far corner
/// from the plane that decides it (m; NaN for an object not in the mirror).
#[derive(Clone, Copy, Debug, Default)]
pub struct Compared {
    pub game: u32,
    pub mirror: u32,
    pub differ: [u32; 2],
    pub margin: f32,
}

/// What a query is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// From the mirror: whether it found any object.
    Mirrored(bool),
    /// The tree is not mirrored (or the frustum is not one it can test): the
    /// game's own query.
    Game,
}

impl Mirrors {
    pub const fn new() -> Mirrors {
        Mirrors { trees: [const { None }; TREES] }
    }

    fn mirror(&mut self, tree: &OctTree<'_>) -> Option<&mut Mirror> {
        self.trees.iter_mut().flatten().find(|mirror| mirror.tree == tree.native)
    }

    /// The tree's mirror for a query: put in space order first when a
    /// quarter of its objects (or 256) came since it last was.
    fn queried(&mut self, tree: &OctTree<'_>) -> Option<&mut Mirror> {
        let mirror = self.mirror(tree)?;
        if mirror.added >= (mirror.len / 4).max(256)
            && let Some(sorted) = mirror.sorted(tree.thread) {
            *mirror = sorted;
        }
        Some(mirror)
    }

    /// `scene.models_tree_made`: the tree's methods become `methods` and a
    /// mirror is kept for it, while there is room for one.
    pub fn adopt(&mut self, tree: &OctTree<'_>, methods: NativeVtable<raw::LooseOctTreeMethods>) {
        let Some(free) = self.trees.iter_mut().find(|mirror| mirror.is_none()) else {
            return said(tree, "four trees are mirrored already");
        };
        let Some(mirror) = Mirror::new(tree.native, tree.thread, FIRST_ROOM) else {
            return said(tree, "no room for its mirror");
        };
        // SAFETY: the tree its constructor just built, empty; its vtable
        // word is loose_oct_tree's (checked), the copy has its layout.
        unsafe {
            let vtable = tree.native.vtable();
            if *vtable != raw::image::loose_oct_tree_methods().address() {
                return said(tree, "its methods are not loose_oct_tree's");
            }
            *vtable = methods.address();
        }
        *free = Some(mirror);
    }

    /// The tree goes back to the game's methods and its mirror goes: an
    /// object it cannot keep came, or its room ran out.
    fn abandon(&mut self, tree: &OctTree<'_>, why: &str) {
        if let Some(slot) = self.trees.iter_mut().find(|mirror| mirror.as_ref().is_some_and(|m| m.tree == tree.native)) {
            *slot = None;
            // SAFETY: the tree our copy is on (the mirror was its), alive
            // while its method runs; loose_oct_tree's vtable is its own.
            unsafe { *tree.native.vtable() = raw::image::loose_oct_tree_methods().address() };
            said(tree, why);
        }
    }

    /// The objects the tree's mirror holds (the check's line).
    pub fn held(&mut self, tree: &OctTree<'_>) -> u32 {
        self.mirror(tree).map_or(0, |mirror| mirror.len as u32)
    }

    /// The tree's destructor: its mirror goes (the destructor puts
    /// loose_oct_tree's methods back itself, 0x39426).
    pub fn release(&mut self, tree: &OctTree<'_>) {
        for slot in self.trees.iter_mut().filter(|mirror| mirror.as_ref().is_some_and(|m| m.tree == tree.native)) {
            *slot = None;
        }
    }

    /// After insert or move: the object's box as the tree now has it.
    pub fn placed(&mut self, tree: &OctTree<'_>, object: &TreeObject<'_>) {
        let Some(tested) = object.tested() else { return self.abandon(tree, "an object not a render model's came") };
        let Some(mirror) = self.mirror(tree) else { return };
        if mirror.insert(object.native, tested) {
            return;
        }
        let kept = match mirror.grown(tree.thread) {
            Some(mut grown) => {
                grown.insert(object.native, tested);
                *mirror = grown;
                true
            }
            None => false,
        };
        if !kept {
            self.abandon(tree, "no room for more objects");
        }
    }

    /// Before erase: the object leaves.
    pub fn erased(&mut self, tree: &OctTree<'_>, object: &TreeObject<'_>) {
        if let Some(mirror) = self.mirror(tree) {
            mirror.remove(object.native);
        }
    }

    /// unmove_all: every object's moved byte 0 (the game's tree walk writes 0
    /// to each; here a byte already 0 is not written).
    /// False when the tree is not mirrored (the game's walk does it).
    pub fn unmove(&mut self, tree: &OctTree<'_>) -> bool {
        let Some(mirror) = self.mirror(tree) else { return false };
        for slot in 0..mirror.len {
            if let Some(object) = mirror.object(slot) {
                // SAFETY: an object linked in the tree (the mirror holds
                // exactly those), its moved byte its own.
                unsafe {
                    let moved = object.moved();
                    if *moved != 0 {
                        *moved = 0;
                    }
                }
            }
        }
        true
    }

    /// cuboid_query into `results`.
    pub fn fill(&mut self, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>, results: &mut TreeResults<'_>) -> Answer {
        let (Some(mirror), Some(planes)) = (self.queried(tree), cuboid.planes()) else { return Answer::Game };
        let before = results.end();
        mirror.visit(mask, &planes, 0, |object| {
            results.push(object);
            true
        });
        Answer::Mirrored(results.end() != before)
    }

    /// The check (SKHID_CULLING_CHECK): `game`, the game's own query, fills
    /// `results`; the mirror's answer, gathered in a list of ours, is
    /// compared with what it added.
    // Keep the diagnostic's large object lists out of the ordinary query's stack frame.
    #[cold]
    #[inline(never)]
    pub fn compare<'t>(&mut self, tree: &mut OctTree<'t>, mask: u32, cuboid: &TreeCuboid<'_>, results: &mut TreeResults<'_>,
                       game: impl FnOnce(&mut OctTree<'t>, &mut TreeResults<'_>) -> bool) -> (bool, Option<Compared>) {
        let before = results.end();
        let found = game(tree, results);
        let (Some(mirror), Some(planes)) = (self.queried(tree), cuboid.planes()) else { return (found, None) };
        let mut ours = Listed { objects: [0; LISTED], len: 0 };
        let mut mirrored = 0;
        mirror.visit(mask, &planes, 0, |object| {
            if ours.len < LISTED {
                ours.objects[ours.len] = object.address();
                ours.len += 1;
            }
            mirrored += 1;
            true
        });
        let mut lists = [results.read(before, results.end()), ours];
        for list in &mut lists {
            list.all().sort_unstable();
        }
        let mut compared = Compared { game: lists[0].len as u32, mirror: mirrored, ..Compared::default() };
        for index in 0..2 {
            for at in 0..lists[index].len {
                let object = lists[index].objects[at];
                if lists[1 - index].all().binary_search(&object).is_err() {
                    let margin = mirror.margin(object, &planes).unwrap_or(f32::NAN);
                    compared.differ[index] += 1;
                    compared.margin = compared.margin.max(margin.abs());
                }
            }
        }
        (found, Some(compared))
    }

    /// cuboid_query for a callback, up to [`HANDED`] objects from block
    /// `first`: the objects and the block to go on from. The game's code
    /// runs for each only after the lock is let go ([`hand_out`]).
    fn gather(&mut self, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>, first: usize,
              into: &mut [Option<raw::TreeObject>; HANDED]) -> Option<(usize, Option<usize>)> {
        let (mirror, planes) = (self.queried(tree)?, cuboid.planes()?);
        let mut count = 0;
        let next = mirror.visit(mask, &planes, first, |object| {
            into[count] = Some(object);
            count += 1;
            count + 4 <= HANDED
        });
        Some((count, next))
    }
}

/// cuboid_query for a callback: the objects gathered under `lock` a batch
/// at a time, each batch handed to the callback with the lock let go.
pub fn hand_out(lock: &super::Lock<Mirrors>, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>,
                callback: &mut TreeCallback<'_>) -> Answer {
    let thread = tree.thread;
    let mut batch = [None; HANDED];
    let mut first = Some(0);
    let mut mirrored = false;
    while let Some(from) = first {
        let Some((count, next)) = lock.with(thread, |mirrors| mirrors.gather(tree, mask, cuboid, from, &mut batch)) else {
            return if mirrored { Answer::Mirrored(false) } else { Answer::Game };
        };
        mirrored = true;
        for object in batch[..count].iter().flatten() {
            callback.call(*object);
        }
        first = next;
    }
    Answer::Mirrored(false)
}

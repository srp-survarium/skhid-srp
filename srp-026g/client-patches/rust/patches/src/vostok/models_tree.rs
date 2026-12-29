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
//! to a block of flat arrays. Its two object queries answer from the blocks.
//! A bit per object tracks movement for select_models and unmove_all. Its
//! destructor lets the mirror go. The game's own triangle, ray and box
//! queries still walk its nodes.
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

use core::arch::x86::{__m128, _mm_add_ps, _mm_cmplt_ps, _mm_cmpnle_ps, _mm_cvtss_f32, _mm_load_ps, _mm_max_ps,
                      _mm_min_ps, _mm_movehl_ps, _mm_movemask_ps, _mm_mul_ps, _mm_or_ps, _mm_set1_ps, _mm_setzero_ps,
                      _mm_shuffle_ps};
use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::num::NonZeroUsize;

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
const GROUP_SLOTS: usize = GROUP * 4;
const _: () = assert!(GROUP_SLOTS == u32::BITS as usize);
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
        // SAFETY: the object the tree's caller passed is live and polymorphic.
        if unsafe { *self.native.vtable() } != raw::image::MODEL_OBJECT_VTABLE {
            return None;
        }
        // SAFETY: the render model owns these fields. Insert or move has
        // finished, including any reinsertion.
        let (aabb, kinds, moved) = unsafe {
            (self.native.aabb().cast::<[f32; 6]>().read_unaligned(), *self.native.kinds(), *self.native.moved() != 0)
        };
        Some(Tested { corners: tested_box(aabb), kinds, moved })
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
    moved: bool,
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

    /// buffer_vector::push_back (0x3C4E0) only stores the pointer and
    /// advances the end when there is room. Fill the unused slots in
    /// mirror order and publish the new end once, after the last match.
    fn append(&mut self, mirror: &mut Mirror, mask: u32, planes: &[Plane; 6]) -> Answer {
        let start = self.end();
        // SAFETY: the query has exclusive use of the caller's fixed vector.
        let limit = unsafe { *self.native.capacity_end() };
        let Some(bytes) = limit.checked_sub(start) else { return Answer::Game };
        if start == 0 || !(start | bytes).is_multiple_of(4) || bytes > isize::MAX as u32 {
            return Answer::Game;
        }
        // SAFETY: end..capacity_end is the writable tail of this one
        // buffer. Both ends are word aligned and the byte length fits
        // isize. The visit runs no game code and reads only the mirror.
        let spare = unsafe {
            core::slice::from_raw_parts_mut(start as usize as *mut MaybeUninit<u32>, bytes as usize / 4)
        };
        let mut matched = 0;
        mirror.visit(mask, planes, Selection::All, 0, |object| {
            if let Some(slot) = spare.get_mut(matched) {
                slot.write(object.address());
            }
            matched += 1;
            matched <= spare.len()
        });
        if matched > spare.len() {
            // Leave the original end intact for the game's capacity check.
            return Answer::Game;
        }
        // SAFETY: the first matched slots now hold linked objects. The
        // new end is at most limit. The caller owns the preceding slots.
        unsafe { *self.native.end() = start + matched as u32 * 4 };
        Answer::Mirrored(matched != 0)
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

    /// Only select_models' bound check_object (0x150607, 0x150797) is a
    /// no-op on a stationary object. Other callbacks see the full query.
    fn selection(&self) -> Selection {
        // SAFETY: the live boost::function passed to this query.
        if unsafe { *self.native.manager() } != (raw::image::TREE_MEMBER_MANAGER | 1) {
            return Selection::All;
        }
        // SAFETY: this tagged manager from 0x1537B6 stores the member at +8.
        if unsafe { *self.native.member() } == raw::image::MOVED_OBJECT_CHECK {
            Selection::Moved
        } else {
            Selection::All
        }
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

#[derive(Clone, Copy)]
enum Selection {
    All,
    Moved,
}

/// A position in this mirror's dense array. Never handed out to the game
/// or kept across an erase or sort. Option<Slot> fits in one i686 word.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Slot(NonZeroUsize);

impl Slot {
    fn at(index: usize) -> Self {
        Self(NonZeroUsize::new(index + 1).expect("a slot is inside an allocated block array"))
    }

    fn occupied(len: usize) -> impl Iterator<Item = Self> {
        (0..len).map(Self::at)
    }

    fn index(self) -> usize {
        self.0.get() - 1
    }

    fn block(self) -> usize {
        self.index() / 4
    }

    fn lane(self) -> usize {
        self.index() % 4
    }

    fn group(self) -> usize {
        self.index() / GROUP_SLOTS
    }

    fn bit(self) -> u32 {
        1 << (self.index() % GROUP_SLOTS)
    }
}

/// One bit per lane, in mirror order. The bounds can go stale many times
/// between frame ends without losing which objects still need clearing.
#[derive(Clone, Copy, Default)]
struct Group {
    bounds: Option<Bounds>,
    moved: u32,
}

impl Group {
    fn place(&mut self, slot: Slot, moved: bool) {
        self.bounds = None;
        self.moved = if moved { self.moved | slot.bit() } else { self.moved & !slot.bit() };
    }
}

/// Only finite, ordered corners can prove that a plane takes or
/// rejects the entire group. An unbounded group still has per-lane tests.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bounds {
    Finite([f32; 6]),
    Unbounded,
}

enum Coverage {
    Whole,
    TestBlocks,
}

impl Bounds {
    /// Reduce the same four-lane rows used by the plane test. Empty lanes
    /// in the very last block have zero corners and type. Including the
    /// origin can only widen that group's bounds.
    #[target_feature(enable = "sse")]
    fn around(blocks: &[Block]) -> Self {
        let mut corners = [0.0; 6];
        for axis in 0..3 {
            let mut lo = _mm_set1_ps(f32::INFINITY);
            let mut hi = _mm_set1_ps(f32::NEG_INFINITY);
            let mut invalid = _mm_setzero_ps();
            for block in blocks {
                // SAFETY: Block is 16-aligned with its six rows of four
                // floats first. Each of these whole rows is in the block.
                let (min, max) = unsafe {
                    (_mm_load_ps(block.corners[axis].as_ptr()), _mm_load_ps(block.corners[axis + 3].as_ptr()))
                };
                invalid = _mm_or_ps(invalid, _mm_cmpnle_ps(min, max));
                lo = _mm_min_ps(lo, min);
                hi = _mm_max_ps(hi, max);
            }
            if _mm_movemask_ps(invalid) != 0 {
                return Self::Unbounded;
            }
            let lo = _mm_min_ps(lo, _mm_movehl_ps(lo, lo));
            let hi = _mm_max_ps(hi, _mm_movehl_ps(hi, hi));
            corners[axis] = _mm_cvtss_f32(_mm_min_ps(lo, _mm_shuffle_ps::<0x55>(lo, lo)));
            corners[axis + 3] = _mm_cvtss_f32(_mm_max_ps(hi, _mm_shuffle_ps::<0x55>(hi, hi)));
            // A zero normal component times an infinite coordinate is NaN.
            if !corners[axis].is_finite() || !corners[axis + 3].is_finite() {
                return Self::Unbounded;
            }
        }
        Self::Finite(corners)
    }

    /// On each plane, the group's near and far corners bound every
    /// object's far distance from below and above. Sum in the same order
    /// as Block::inside so rounding preserves those inequalities. If all
    /// six near distances are nonnegative, admit the whole group.
    fn coverage(&self, planes: &[Plane; 6]) -> Option<Coverage> {
        let Self::Finite(far) = self else { return Some(Coverage::TestBlocks) };
        let near = [far[3], far[4], far[5], far[0], far[1], far[2]];
        let mut whole = true;
        for plane in planes {
            let distance = |corner: &[f32; 6]| {
                let [x, y, z] = plane.far.map(|k| corner[k]);
                ((plane.normal[0] * x + plane.normal[2] * z) + plane.normal[1] * y) + plane.d
            };
            if distance(far) < 0.0 {
                return None;
            }
            whole = whole && distance(&near) >= 0.0;
        }
        Some(if whole { Coverage::Whole } else { Coverage::TestBlocks })
    }
}

/// A tree's objects, four to a block, [`GROUP`] blocks to a group with the
/// box around them, and where each object is.
struct Mirror {
    tree: raw::LooseOctTree,
    blocks: Room<Block>,
    groups: Room<Group>,
    /// Open addressing from a native object to its current dense slot.
    slots: Room<Option<Slot>>,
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
        if let Some(bounds) = self.groups.items()[group].bounds {
            return bounds;
        }
        let end = ((group + 1) * GROUP).min(self.len.div_ceil(4));
        let blocks = &self.blocks.items()[(group * GROUP).min(end)..end];
        // SAFETY: the i686 arena and the game's own plane test require SSE.
        let bounds = unsafe { Bounds::around(blocks) };
        self.groups.items()[group].bounds = Some(bounds);
        bounds
    }

    /// The same objects in space order (by their boxes' centres on a 2^30
    /// cell grid's Morton curve), so a group's box is small; None when the
    /// room cannot be had.
    fn sorted(&mut self, thread: &Thread) -> Option<Mirror> {
        let mut keys: Room<(u32, Option<Slot>)> = reserve(thread, self.len.max(1))?;
        let centre = |t: &Tested| [0, 1, 2].map(|k| (t.corners[k] + t.corners[k + 3]) * 0.5);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for slot in Slot::occupied(self.len) {
            let c = centre(&self.tested(slot));
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(c[k]), hi[k].max(c[k]));
            }
        }
        for slot in Slot::occupied(self.len) {
            let c = centre(&self.tested(slot));
            let cell = |k: usize| ((c[k] - lo[k]) / (hi[k] - lo[k]).max(f32::MIN_POSITIVE) * 1023.0) as u32;
            let key = morton(cell(0)) | morton(cell(1)) << 1 | morton(cell(2)) << 2;
            keys.items()[slot.index()] = (key, Some(slot));
        }
        keys.items()[..self.len].sort_unstable();
        let mut sorted = Mirror::new(self.tree, thread, self.room())?;
        for &(_, slot) in &keys.items()[..self.len] {
            let slot = slot?;
            let (tested, object) = (self.tested(slot), self.object(slot)?);
            sorted.insert(object, tested);
        }
        sorted.added = 0;
        Some(sorted)
    }

    fn room(&mut self) -> usize {
        self.blocks.items().len() * 4
    }

    fn object(&mut self, slot: Slot) -> Option<raw::TreeObject> {
        self.blocks.items()[slot.block()].objects[slot.lane()]
    }

    fn start(&mut self, object: raw::TreeObject) -> usize {
        let mask = self.slots.items().len() - 1;
        (object.address().wrapping_mul(FIBONACCI) >> 7) as usize & mask
    }

    /// Stop at this object or the bucket for inserting it. A new object
    /// (including every object during a sort or grow) needs only one lookup.
    fn lookup(&mut self, object: raw::TreeObject) -> (usize, Option<Slot>) {
        let mask = self.slots.items().len() - 1;
        let mut at = self.start(object);
        loop {
            let entry = self.slots.items()[at];
            if entry.is_none_or(|slot| self.object(slot) == Some(object)) {
                return (at, entry);
            }
            at = (at + 1) & mask;
        }
    }

    /// Moving a lane for erasure, sorting or growth moves its pending bit
    /// with it. An empty lane cannot leave a bit behind for its next owner.
    fn put(&mut self, slot: Slot, entry: Option<(raw::TreeObject, Tested)>) {
        let block = &mut self.blocks.items()[slot.block()];
        let group = &mut self.groups.items()[slot.group()];
        let lane = slot.lane();
        if let Some((object, tested)) = entry {
            for (row, corner) in block.corners.iter_mut().zip(tested.corners) {
                row[lane] = corner;
            }
            block.kinds[lane] = tested.kinds;
            block.objects[lane] = Some(object);
            group.place(slot, tested.moved);
        } else {
            for row in &mut block.corners {
                row[lane] = 0.0;
            }
            block.kinds[lane] = 0;
            block.objects[lane] = None;
            group.place(slot, false);
        }
    }

    fn moved(&mut self, slot: Slot) -> bool {
        self.groups.items()[slot.group()].moved & slot.bit() != 0
    }

    fn tested(&mut self, slot: Slot) -> Tested {
        let moved = self.moved(slot);
        let block = &self.blocks.items()[slot.block()];
        Tested { corners: core::array::from_fn(|k| block.corners[k][slot.lane()]), kinds: block.kinds[slot.lane()], moved }
    }

    /// Adds the object (or gives it its new box); false when it is full.
    fn insert(&mut self, object: raw::TreeObject, tested: Tested) -> bool {
        let (at, previous) = self.lookup(object);
        let slot = match previous {
            Some(slot) => slot,
            None if self.len == self.room() => return false,
            None => {
                let slot = Slot::at(self.len);
                self.len += 1;
                self.added += 1;
                self.slots.items()[at] = Some(slot);
                slot
            }
        };
        self.put(slot, Some((object, tested)));
        true
    }

    /// Takes the object out: the last slot's moves into its place.
    fn remove(&mut self, object: raw::TreeObject) {
        let (at, Some(slot)) = self.lookup(object) else { return };
        self.unlink(at);
        let last = Slot::at(self.len - 1);
        if slot != last {
            let moved = self.object(last).expect("a slot below len holds an object");
            let tested = self.tested(last);
            self.put(slot, Some((moved, tested)));
            let (moved_at, previous) = self.lookup(moved);
            debug_assert_eq!(previous, Some(last));
            self.slots.items()[moved_at] = Some(slot);
        }
        self.put(last, None);
        self.len = last.index();
    }

    /// Empties the slot index `at` (linear probing's deletion: the entries
    /// after it that belong before it move back).
    fn unlink(&mut self, mut at: usize) {
        let mask = self.slots.items().len() - 1;
        let mut next = (at + 1) & mask;
        while let Some(entry) = self.slots.items()[next] {
            let object = self.object(entry).expect("an entry names a held slot");
            let home = self.start(object);
            if (next.wrapping_sub(home) & mask) >= (next.wrapping_sub(at) & mask) {
                self.slots.items()[at] = Some(entry);
                at = next;
            }
            next = (next + 1) & mask;
        }
        self.slots.items()[at] = None;
    }

    /// The mirror with twice the room, the same objects; None when that
    /// room cannot be had.
    fn grown(&mut self, thread: &Thread) -> Option<Mirror> {
        let mut grown = Mirror::new(self.tree, thread, 2 * self.room())?;
        for slot in Slot::occupied(self.len) {
            let tested = self.tested(slot);
            let object = self.object(slot)?;
            grown.insert(object, tested);
        }
        Some(grown)
    }

    /// How far inside the frustum the object at `address` is by its far
    /// corners (below 0: outside), when it is in the mirror (the check's).
    fn margin(&mut self, address: u32, planes: &[Plane; 6]) -> Option<f32> {
        let slot = Slot::occupied(self.len).find(|&slot| self.object(slot).is_some_and(|object| object.address() == address))?;
        let corners = self.tested(slot).corners;
        let far = |plane: &Plane| {
            let [x, y, z] = plane.far.map(|k| corners[k]);
            ((plane.normal[0] * x + plane.normal[2] * z) + plane.normal[1] * y) + plane.d
        };
        Some(planes.iter().map(far).fold(f32::INFINITY, f32::min))
    }

    /// Each object the frustum takes, from block `first` on, until `found`
    /// says no more; the block to go on from (None at the end). A group
    /// whose box is outside is passed over. One entirely inside only
    /// needs the selection and type masks.
    fn visit(&mut self, mask: u32, planes: &[Plane; 6], selection: Selection, first: usize,
             mut found: impl FnMut(raw::TreeObject) -> bool) -> Option<usize> {
        let blocks = self.len.div_ceil(4);
        // A callback can erase objects between batches and shrink the remaining range.
        if first >= blocks {
            return None;
        }
        for group in first / GROUP..blocks.div_ceil(GROUP) {
            let lanes = match selection {
                Selection::All => u32::MAX,
                Selection::Moved => self.groups.items()[group].moved,
            };
            if lanes == 0 {
                continue;
            }
            let Some(coverage) = self.bounds(group).coverage(planes) else { continue };
            let start = first.max(group * GROUP);
            let end = blocks.min((group + 1) * GROUP);
            for (offset, block) in self.blocks.items()[start..end].iter().enumerate() {
                let eligible = match selection {
                    Selection::All => 0xF,
                    Selection::Moved => (lanes >> (((start + offset) % GROUP) * 4)) & 0xF,
                };
                if eligible == 0 {
                    continue;
                }
                let visible = match coverage {
                    Coverage::Whole => eligible,
                    // SAFETY: SSE, which the game's own code uses everywhere
                    // (the arena is built for pentium4).
                    Coverage::TestBlocks => eligible & unsafe { block.inside(planes) },
                };
                let taken = visible & (0..4).filter(|&lane| block.kinds[lane] & mask != 0)
                    .fold(0, |bits, lane| bits | 1 << lane);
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

/// Native moved bytes compared with the mirror immediately before unmove_all.
#[derive(Clone, Copy, Default)]
pub struct Movement {
    pub checked: u32,
    pub moved: u32,
    pub differ: u32,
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

    /// Only for SKHID_CULLING_CHECK. Include stationary and off-screen models
    /// so the comparison catches a setter missing from the mirror's hooks.
    pub fn compare_movement(&mut self, tree: &OctTree<'_>) -> Movement {
        let mut result = Movement::default();
        if let Some(mirror) = self.mirror(tree) {
            for slot in Slot::occupied(mirror.len) {
                let object = mirror.object(slot).expect("a slot below len holds an object");
                // SAFETY: this object is linked in the render thread's tree.
                let moved = unsafe { *object.moved() } != 0;
                result.checked += 1;
                result.moved += u32::from(moved);
                result.differ += u32::from(mirror.moved(slot) != moved);
            }
        }
        result
    }

    /// unmove_all: the tree's inserts and moves are the only setters while
    /// linked. Clear those native bytes once, including off-screen objects.
    /// False when the tree is not mirrored (the game's walk does it).
    pub fn unmove(&mut self, tree: &OctTree<'_>) -> bool {
        let Some(mirror) = self.mirror(tree) else { return false };
        for group in 0..mirror.len.div_ceil(GROUP_SLOTS) {
            let mut moved = core::mem::take(&mut mirror.groups.items()[group].moved);
            while moved != 0 {
                let slot = Slot::at(group * GROUP_SLOTS + moved.trailing_zeros() as usize);
                moved &= moved - 1;
                let object = mirror.object(slot).expect("a moved lane holds a linked object");
                // SAFETY: only linked objects have a bit in the mirror.
                // The render thread owns this tree through unmove_all.
                unsafe { *object.moved() = 0 };
            }
        }
        true
    }

    /// cuboid_query into `results`.
    pub fn fill(&mut self, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>, results: &mut TreeResults<'_>) -> Answer {
        let (Some(mirror), Some(planes)) = (self.queried(tree), cuboid.planes()) else { return Answer::Game };
        results.append(mirror, mask, &planes)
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
        mirror.visit(mask, &planes, Selection::All, 0, |object| {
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
    fn gather(&mut self, tree: &OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>, selection: Selection, first: usize,
              into: &mut [Option<raw::TreeObject>; HANDED]) -> Option<(usize, Option<usize>)> {
        let (mirror, planes) = (self.queried(tree)?, cuboid.planes()?);
        let mut count = 0;
        let next = mirror.visit(mask, &planes, selection, first, |object| {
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
    let selection = callback.selection();
    let mut batch = [None; HANDED];
    let mut first = Some(0);
    let mut mirrored = false;
    while let Some(from) = first {
        let Some((count, next)) = lock.with(thread, |mirrors| mirrors.gather(tree, mask, cuboid, selection, from, &mut batch)) else {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lane_contributes_to_the_group_bounds() {
        let reduce = |blocks: &[Block]| {
            // SAFETY: i686 tests use the same SSE baseline as the game.
            unsafe { Bounds::around(blocks) }
        };
        for slot in Slot::occupied(GROUP_SLOTS) {
            let mut blocks = [Block::default(); GROUP];
            let axis = slot.index() % 3;
            let mut expected = [0.0; 6];
            expected[axis] = -4.0;
            expected[axis + 3] = 9.0;
            for (row, value) in blocks[slot.block()].corners.iter_mut().zip(expected) {
                row[slot.lane()] = value;
            }
            assert_eq!(reduce(&blocks), Bounds::Finite(expected));
            for (lo, hi) in [(1.0, -1.0), (0.0, f32::NAN), (f32::NEG_INFINITY, 0.0), (0.0, f32::INFINITY)] {
                blocks[slot.block()].corners[axis][slot.lane()] = lo;
                blocks[slot.block()].corners[axis + 3][slot.lane()] = hi;
                assert_eq!(reduce(&blocks), Bounds::Unbounded);
            }
        }
    }
}

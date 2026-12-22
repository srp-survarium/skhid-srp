//! The streamed textures' pools as scene::process_streaming hands their slots to requests, for
//! patch 182 (texture_pool; client_patch.md 3.99).
//!
//! - resource_pools (0x11B090) makes one pool for each key of a fixed table: a size (top mip's
//!   width and height, its mips), BC1 or BC3, a fixed number of slots each (60 of 2048x2048
//!   BC1, 30 of BC3, 120 of 1024x1024, ...), whatever the video memory. The resource manager
//!   keeps them in an STLport map from the key to the pool (+94914h).
//! - Each batch, process_streaming (0x154020) gives every request that changes a texture's
//!   mips a free, unreserved slot of exactly the size it wants and reserves it; the load then
//!   takes that slot. A request whose size has no such slot is cancelled (0x1C89C0), so a
//!   texture that wants a full size whose slots are all taken keeps the mips it has, however
//!   few, until one of them frees: [`NoSlot`] is that request, at `streaming.no_slot`.
//!
//! The pools and requests are the render thread's: process_streaming runs on it, and the
//! async worker that makes the requests has finished with them before it.

use core::ptr::null;

use super::back_buffer::{succeeded, Desc};
use super::context::{Context, Reg};
use super::streaming::SceneKey;
use super::world::read;
use crate::raw;

/// A texture's size as a pool keys it: the top mip's width and height, and its mips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub width: u32,
    pub height: u32,
    pub mips: u32,
}

impl Level {
    /// The size `steps` mips down, if the texture has that mip.
    pub fn smaller(self, steps: u32) -> Option<Level> {
        if steps >= self.mips || steps >= 32 {
            return None;
        }
        let level = Level { width: self.width >> steps, height: self.height >> steps, mips: self.mips - steps };
        (level.width > 0 && level.height > 0).then_some(level)
    }
}

/// What a request has and asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want {
    /// Its texture's index in the scene's streamable textures.
    pub texture: u32,
    pub resident: Level,
    pub wanted: Level,
    /// The rest of the pools' key: the array size and the typeless DXGI format.
    pub array_size: u32,
    pub format: u32,
}

/// How the pool of one key stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    /// The table has no pool of that key.
    Absent,
    Slots { total: u32, reserved: u32, occupied: Occupants },
}

/// Who occupies a pool's slots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Occupants {
    /// Textures the scene streams (it can move them to another size).
    pub in_scene: u32,
    /// Textures the scene does not stream, baked camouflage (`user_data/`) ...
    pub baked_elsewhere: u32,
    /// ... and any other: nothing streams them, they keep their size while they live.
    pub other_elsewhere: u32,
}

/// A request at `streaming.no_slot`: no free, unreserved slot of the size it wants.
pub struct NoSlot {
    request: raw::PotentialRequest,
    texture: raw::StreamableTexture,
    /// The scene's streamable textures: the first, and how many.
    streamable: (raw::StreamableTexture, usize),
    pools: Option<raw::TexturePoolMap>,
    want: Want,
}

impl NoSlot {
    /// The request the site holds, with its texture and the pools.
    pub fn at_site(ctx: &Context<'_>) -> Option<NoSlot> {
        use raw::site::streaming_no_slot as site;
        // SAFETY: the site's ESI is the request process_streaming is at and EBP its frame,
        // whose first argument is the scene; the request's texture index is below the scene's
        // streamable textures' count (the game indexes it unchecked at 0x154165); the
        // resource manager is the render's, alive for the game. All the render thread's.
        unsafe {
            let request = site::request(ctx)?;
            let scene = site::frame(ctx)?.scene()?;
            let index = read(request.texture());
            let (first, end) = (scene.streamable()?, scene.streamable_end()?);
            let count = end.index_from(first).expect("the streamable textures' vector");
            assert!((index as usize) < count, "a streaming request's texture past the scene's");
            let texture = first.at(index as usize);
            let format = read(texture.texture().expect("a streamable texture's texture").pool_format());
            let pools = raw::image::render_resources().manager().and_then(|manager| manager.texture_pools());
            let want = Want {
                texture: index,
                resident: Level {
                    width: read(request.resident_width()),
                    height: read(request.resident_height()),
                    mips: read(request.resident_mips()),
                },
                wanted: Level {
                    width: read(request.wanted_width()),
                    height: read(request.wanted_height()),
                    mips: read(request.wanted_mips()),
                },
                array_size: read(request.array_size()),
                format,
            };
            Some(NoSlot { request, texture, streamable: (first, count), pools, want })
        }
    }

    pub fn want(&self) -> Want {
        self.want
    }

    /// The texture's path as the scene keeps it (no ".dds", no folder for a game texture).
    pub fn path(&self) -> &[u8] {
        // SAFETY: the texture's fixed_string, [begin, end), alive while it is streamed.
        unsafe {
            let (begin, end) = (self.texture.path(), self.texture.path_end());
            if begin.is_null() || end < begin {
                return &[];
            }
            core::slice::from_raw_parts(begin.cast_const(), end.offset_from(begin) as usize)
        }
    }

    /// How the pool of the texture's key at `level` stands.
    pub fn pool(&self, level: Level) -> Pool {
        let Some(pool) = self.find(level) else { return Pool::Absent };
        let (mut total, mut reserved, mut occupied) = (0, 0, Occupants::default());
        for slot in slots(pool) {
            total += 1;
            // SAFETY: a slot of a live pool; an occupied one's texture and name are its live
            // texture's (the take writes both, 0x3BD51A).
            unsafe {
                reserved += u32::from(read(slot.reserved()) != 0);
                if read(slot.occupied()) == 0 {
                    continue;
                }
                let texture = slot.texture();
                if self.streams(texture) {
                    occupied.in_scene += 1;
                } else if name_starts(slot.name(), b"user_data") {
                    occupied.baked_elsewhere += 1;
                } else {
                    occupied.other_elsewhere += 1;
                }
            }
        }
        Pool::Slots { total, reserved, occupied }
    }

    /// Whether the scene streams `texture`.
    fn streams(&self, texture: Option<raw::ResTexture>) -> bool {
        let (first, count) = self.streamable;
        // SAFETY: below the vector's count (at_site's).
        (0..count).any(|i| unsafe { first.at(i).texture() } == texture)
    }

    /// Takes a free, unreserved slot of the texture's key at `level` and makes the request ask
    /// for `level`: the slot reserved as process_streaming reserves one (0x1543C0), the
    /// request's mips and size those of `level`. False, and nothing written, when that pool
    /// has no such slot or there is no such pool.
    pub fn take(&mut self, level: Level) -> bool {
        let Some(pool) = self.find(level) else { return false };
        // SAFETY: the pool's slots and the request, the render thread's (module doc); the
        // free test is the game's own (0x154240: neither occupied nor reserved).
        unsafe {
            let Some(slot) = slots(pool).find(|slot| read(slot.occupied()) == 0 && read(slot.reserved()) == 0) else {
                return false;
            };
            slot.reserved().write_volatile(1);
            self.request.wanted_mips().write_volatile(level.mips);
            self.request.wanted_width().write_volatile(level.width);
            self.request.wanted_height().write_volatile(level.height);
        }
        self.want.wanted = level;
        true
    }

    /// Makes the pool of the texture's key at `level` one slot more, as a load with no slot
    /// left does (texture_pool::take 0x3D325D: add_texture with its key), and reserves it for
    /// the request, which keeps the size it wants. False, and nothing made, when the engine
    /// halved its table for the video memory (a quality offset), there is no such pool, its
    /// slots' room (1024) is full, or the device makes no texture of that size.
    ///
    /// add_texture cannot fail softly: a CreateTexture2D that fails asserts (0x3D30D8) and then
    /// AddRefs the texture it did not get (0x3D30F2); a push past the room asserts (0x3D35C2). So
    /// the room is looked at first, and the device is asked for a texture of the slot's desc
    /// first (add_texture's, 0x3D3029..0x3D307D), let go at once: add_texture's own, just
    /// after on the same thread, takes the memory that one had.
    pub fn grow(&mut self, level: Level) -> bool {
        let Some(pool) = self.find(level) else { return false };
        if !full_table() || room(pool) == 0 || !self.device_makes(level) {
            return false;
        }
        // SAFETY: add_texture with the pool's own key (pool+4Ch) and the pool, on the render
        // thread that owns them (module doc), as the game's take calls it; 0 for occupied, so
        // the new slot is free, and its texture made (no_texture 0): the room has a slot for
        // its push, and the device has just made a texture of that desc. It pushes the slot
        // last.
        unsafe {
            raw::engine_texture_pool_add(pool.key().cast_const().cast(), Some(pool), 0, 0);
            let slot = slots(pool).last().expect("the slot add_texture pushed");
            slot.reserved().write_volatile(1);
        }
        true
    }

    /// Whether the render device makes a texture of the slot's desc at `level` now: made and
    /// let go.
    fn device_makes(&self, level: Level) -> bool {
        const SHADER_RESOURCE: u32 = 8;
        const TEXTURE_CUBE: u32 = 4;
        let desc = Desc {
            width: level.width,
            height: level.height,
            mip_levels: level.mips,
            array_size: self.want.array_size,
            format: self.want.format,
            samples: 1,
            bind: SHADER_RESOURCE,
            misc: if self.want.array_size == 6 { TEXTURE_CUBE } else { 0 },
            ..Desc::default()
        };
        // SAFETY: the render device (its global, alive for the game) and its ID3D11Device
        // (+17Ch); CreateTexture2D with a desc of ours and no initial data, on the render
        // thread as add_texture calls it, and the texture it gave let go once.
        unsafe {
            let Some(device) = raw::image::device_global().device() else { return false };
            let d3d = device.d3d();
            if d3d.is_null() {
                return false;
            }
            let mut texture = None;
            let made = raw::engine_device_create_texture2d(d3d.cast(), (&raw const desc).cast(), null(), &mut texture);
            match texture {
                Some(texture) => {
                    raw::engine_d3d_resource_release(Some(texture));
                    succeeded(made)
                }
                None => false,
            }
        }
    }

    /// The pool of the texture's key at `level` (usage 0, as every pool's).
    fn find(&self, level: Level) -> Option<raw::TexturePool> {
        // SAFETY: the map's nodes, live while the pools are (the render's, for the game).
        unsafe { find(self.pools?.root(), level, self.want.array_size, self.want.format, 0) }
    }
}

/// At `texture_pool.take_none`: texture_pool::take found no slot of the kind it was asked (an
/// unpromised one for a made texture, a promised one for a streamed load) and is about to make
/// the pool a new one. The pool's first slot that holds no texture, promised or not, is given
/// instead when there is one (EAX, for the site's `taken` exit, which marks it taken): a load
/// whose promise a later batch cleared, as a scene's that was hidden before its loads came,
/// takes a free slot as it would have, and a pool grows only when every slot holds a texture.
pub fn take_any_free(ctx: &mut Context<'_>) -> bool {
    // SAFETY: the site's ESI, take's pool, on the thread that runs take (the render's, as its
    // own scan of the same slots just before); a slot with a texture of its own (+8) that no
    // res_texture lives in is what take's scan hits (0x3D3230..0x3D323A).
    let free = unsafe {
        raw::site::texture_pool_take_none::pool(ctx)
            .and_then(|pool| slots(pool).find(|slot| read(slot.occupied()) == 0 && slot.resource().is_some()))
    };
    match free {
        Some(slot) => {
            ctx.set_reg(Reg::Eax, slot.address());
            true
        }
        None => false,
    }
}

/// The node of the key in the subtree at `node`, by a walk of all of it (the map holds a few
/// dozen keys; its order is the game's comparator's, which the walk does not need).
///
/// # Safety
/// `node` is a live node of the pools' map, or none.
unsafe fn find(node: Option<raw::TexturePoolNode>, level: Level, array_size: u32, format: u32, depth: u32) -> Option<raw::TexturePool> {
    let node = node?;
    assert!(depth < 64, "the texture pools' map deeper than a red-black tree of them can be");
    // SAFETY: the caller's.
    unsafe {
        if read(node.width()) == level.width
            && read(node.height()) == level.height
            && read(node.mips()) == level.mips
            && read(node.array_size()) == array_size
            && read(node.format()) == format
            && read(node.usage()) == 0
        {
            return Some(node.pool().expect("a texture pool's node without its pool"));
        }
        find(node.left(), level, array_size, format, depth + 1).or_else(|| find(node.right(), level, array_size, format, depth + 1))
    }
}

/// Whether the C string at `name` starts with `prefix`.
///
/// # Safety
/// `name` is 0 or a live NUL-terminated string.
unsafe fn name_starts(name: *mut u8, prefix: &[u8]) -> bool {
    if name.is_null() {
        return false;
    }
    // SAFETY: the caller's; the walk stops at the string's NUL.
    prefix.iter().enumerate().all(|(i, &byte)| unsafe { name.add(i).read() } == byte)
}

/// Whether the engine made its pools at full size: the video memory held the whole table and
/// its 60 MB of non-streamable textures (quality offset 0, allocate_texture_pool 0x11A5C0).
fn full_table() -> bool {
    // SAFETY: the render's resource manager, alive for the game; its offset, set once the
    // pools are made.
    unsafe { raw::image::render_resources().manager().is_some_and(|manager| read(manager.texture_quality_offset()) == 0) }
}

/// How many more slots the pool's room holds.
fn room(pool: raw::TexturePool) -> usize {
    // SAFETY: a live pool's slot vector, its end and the end of its room.
    unsafe {
        match (pool.slots_end(), pool.slots_capacity()) {
            (Some(end), Some(capacity)) => capacity.index_from(end).expect("a texture pool's room"),
            _ => 0,
        }
    }
}

/// A pool's slots in their order.
fn slots(pool: raw::TexturePool) -> impl Iterator<Item = raw::TexturePoolSlot> {
    // SAFETY: a live pool's slot vector, [begin, end).
    let (first, count) = unsafe {
        match (pool.slots(), pool.slots_end()) {
            (Some(first), Some(end)) => (Some(first), end.index_from(first).expect("a texture pool's slots")),
            (None, None) => (None, 0),
            _ => panic!("a texture pool's slots"),
        }
    };
    // SAFETY: below the vector's count.
    (0..count).map(move |i| unsafe { first.expect("counted").at(i) })
}

/// One pool as it stands: its key's size and format, its slots and how many are taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolState {
    pub level: Level,
    pub format: u32,
    pub slots: u32,
    pub occupied: u32,
}

/// Every pool of the table as it stands now, told to `pool` (the lobby's timing: what a kept
/// look's textures take). Read from another thread than the render's, and only read: the map is
/// made once at the engine's start and never changes, a pool's slots lie in the pool's own room
/// (a buffer_vector inside it, which never moves) and only grow, and a slot's occupied byte is
/// one byte. A count read while the render thread takes or frees a slot is off by that slot.
pub fn each_pool(_: &super::hook::Thread, mut pool: impl FnMut(PoolState)) {
    // SAFETY: the render's resource manager, alive for the game, and its pools' map (above).
    let root = unsafe { raw::image::render_resources().manager().and_then(|manager| manager.texture_pools()).and_then(|pools| pools.root()) };
    // SAFETY: the map's root, a live node or none.
    unsafe { walk(root, 0, &mut pool) };
}

/// # Safety
/// `node` is a live node of the pools' map, or none.
unsafe fn walk(node: Option<raw::TexturePoolNode>, depth: u32, pool: &mut impl FnMut(PoolState)) {
    let Some(node) = node else { return };
    if depth >= 64 {
        return;
    }
    // SAFETY: the caller's node; its pool's slots as `slots` reads them, each byte volatile.
    unsafe {
        if let Some(found) = node.pool() {
            let (mut total, mut occupied) = (0, 0);
            for slot in slots(found) {
                total += 1;
                occupied += u32::from(read(slot.occupied()) != 0);
            }
            pool(PoolState {
                level: Level { width: read(node.width()), height: read(node.height()), mips: read(node.mips()) },
                format: read(node.format()),
                slots: total,
                occupied,
            });
        }
        walk(node.left(), depth + 1, pool);
        walk(node.right(), depth + 1, pool);
    }
}

/// A pool of the table, by its address: compared, and turned back into the pool only by
/// [`Batch::pop_free`], which finds it in the map first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolRef(usize);

impl PoolRef {
    /// A made-up pool for the patches' unit tests.
    #[cfg(test)]
    pub const fn at(address: usize) -> PoolRef {
        PoolRef(address)
    }
}

impl NoSlot {
    /// The pool of the texture's key at `level`, by its address.
    pub fn pool_ref(&self, level: Level) -> Option<PoolRef> {
        self.find(level).map(|pool| PoolRef(pool.address() as usize))
    }
}

/// The pools at `streaming.batch`: process_streaming before it gives the batch's requests their
/// slots (no slot is promised then: the reserved bytes are cleared next, 0x3D3510), on the render
/// thread that owns them.
pub struct Batch {
    pools: raw::TexturePoolMap,
}

impl Batch {
    pub fn at_site(ctx: &Context<'_>) -> Option<Batch> {
        // SAFETY: the site's ECX, the resource manager's pools (0x15413D), alive for the game.
        unsafe { raw::site::streaming_batch::pools(ctx) }.map(|pools| Batch { pools })
    }

    /// The last slot of `pool` goes, when it holds no texture and is promised to no request: its
    /// texture and its two views released as the pool's own clear releases them (0x3D31D1..
    /// 0x3D3204, each its vtable+8), and the slots' end one slot back. A texture's release finds
    /// its slot by the slot's texture (0x3D3570) and the take scans the pool (0x3D3240): nothing
    /// holds a slot's place. False, and nothing done, when the last slot is taken or the pool is
    /// not one of the map's.
    pub fn pop_free(&self, pool: PoolRef) -> bool {
        // SAFETY: the map's root and nodes, the render thread's (module doc).
        let Some(pool) = (unsafe { node_of(self.pools.root(), pool, 0) }) else { return false };
        // SAFETY: a live pool of the map, on its render thread: its slot vector [begin, end) in its
        // own room; the last slot's three COM references are the slot's own (add_texture's).
        unsafe {
            let (Some(first), Some(end)) = (pool.slots(), pool.slots_end()) else { return false };
            let count = end.index_from(first).expect("a texture pool's slots");
            if count == 0 {
                return false;
            }
            let last = first.at(count - 1);
            if read(last.occupied()) != 0 || read(last.reserved()) != 0 {
                return false;
            }
            for resource in [last.resource(), last.view(), last.view2()].into_iter().flatten() {
                raw::engine_d3d_resource_release(Some(resource));
            }
            last.set_resource(None);
            last.set_view(None);
            last.set_view2(None);
            pool.set_slots_end(Some(last));
        }
        true
    }
}

/// The pool `pool` names, if it is one of the map's under `node`.
///
/// # Safety
/// `node` is a live node of the pools' map, or none.
unsafe fn node_of(node: Option<raw::TexturePoolNode>, pool: PoolRef, depth: u32) -> Option<raw::TexturePool> {
    let node = node?;
    if depth >= 64 {
        return None;
    }
    // SAFETY: the caller's.
    unsafe {
        if let Some(found) = node.pool().filter(|found| found.address() as usize == pool.0) {
            return Some(found);
        }
        node_of(node.left(), pool, depth + 1).or_else(|| node_of(node.right(), pool, depth + 1))
    }
}

/// The render thread has joined the worker and assigned slots. Only plain
/// requests are in this vector. The reference-counted load records are built
/// later, in this order, at 0x1544B0.
pub struct Dispatch<'a> {
    list: raw::RequestList,
    site: &'a Context<'a>,
}

impl<'a> Dispatch<'a> {
    pub fn at_site(ctx: &'a Context<'a>) -> Option<(Self, SceneKey, [f32; 3])> {
        use raw::site::streaming_dispatch as site;
        // SAFETY: ESI is the scene's request vector and EBP the live process_streaming frame
        // (its scene argument still at +8 here, 0x1543D0). Its by-value eye goes to the next
        // worker, even with no requests.
        unsafe {
            let frame = site::frame(ctx)?;
            let list = site::list(ctx)?;
            let scene = frame.scene()?;
            let eye = [read(frame.eye_x()), read(frame.eye_y()), read(frame.eye_z())];
            Some((Self { list, site: ctx }, SceneKey::of(scene), eye))
        }
    }

    /// The batch's requests; None when the vector has no storage (no request yet).
    pub fn requests(&mut self) -> Option<Requests<'_>> {
        // SAFETY: the live vector is stable until this render thread resumes.
        let first = unsafe { self.list.accepted() }?;
        // SAFETY: as `first`.
        let end = unsafe { self.list.accepted_end() };
        let count = end.and_then(|end| end.index_from(first)).expect("the vector ends a whole number of requests on");
        // SAFETY: the site is streaming.dispatch's (`at_site`).
        let engine = unsafe { raw::site::streaming_dispatch::count(self.site) };
        assert_eq!(count, engine as usize, "the vector holds the engine's count");
        Some(Requests { first, count, _batch: self })
    }
}

pub struct Requests<'a> {
    first: raw::PotentialRequest,
    count: usize,
    _batch: &'a Dispatch<'a>,
}

impl Requests<'_> {
    pub fn indices(&self) -> core::ops::Range<usize> {
        0..self.count
    }

    pub fn get(&self, index: usize) -> Want {
        assert!(index < self.count);
        // SAFETY: the index is in the accepted prefix of the live vector.
        unsafe {
            let r = self.first.at(index);
            Want {
                texture: read(r.texture()),
                resident: Level {
                    width: read(r.resident_width()), height: read(r.resident_height()), mips: read(r.resident_mips()),
                },
                wanted: Level {
                    width: read(r.wanted_width()), height: read(r.wanted_height()), mips: read(r.wanted_mips()),
                },
                array_size: read(r.array_size()),
                format: read(r.format()),
            }
        }
    }

    pub fn exchange(&mut self, earlier: usize, later: usize) {
        assert!(earlier < later && later < self.count);
        // SAFETY: two distinct complete records in the joined worker's vector.
        // The engine copies 25 dwords at 0x156352. No entry owns a pointer
        // into itself or a slot. The engine reads the texture index from +0.
        unsafe {
            core::ptr::swap_nonoverlapping(
                self.first.at(earlier).address() as *mut u8,
                self.first.at(later).address() as *mut u8,
                raw::PotentialRequest::SIZE,
            );
        }
    }
}

//! Texture streaming's per-frame bookkeeping as patch 137 (texture_streaming) reads and writes
//! it (client_patch.md 3.79): the scene's streamable textures and the instances drawn with each,
//! and the resource manager's texture registry.
//!
//! - The scene (+126158h) keeps a vector of streamable textures (148h bytes each); each has a
//!   list of the objects drawn with it (+110h), one record per object, whose proxy (a
//!   streaming_texture_instance_proxy_base) answers for the object. scene::update_streaming_data
//!   (0x155980) rewrites every record from its proxy each frame, through four virtual calls:
//!   bound_sphere, last_render_time, texel_factor and +14h. The exe has three classes of proxy
//!   (its RTTI): a model's surface, a grass patch and a decal. [`Proxy`] is what each reports,
//!   read once here from its object by its vtable; [`update_streaming_data`] writes back what
//!   the patch makes of it, for every record: the lists' records, or the same ones found in
//!   their pool.
//! - The records come from one pool inside the scene (a single_size_buffer_allocator<36> at
//!   +118h: 8000h slots of 24h from +148h, a free list through the free slots' first word). A
//!   slot is free or a record on the list of a texture in the vector, never anything else:
//!   gather_streamable_textures takes a slot (0x1551BC, 0x1552A2: the pool's only two takers)
//!   and lists the record at once, and a record leaves a list only onto the free list (the
//!   pending removal, [`remove_pending`]; process_streaming's erase of an unused texture,
//!   remove_texture_predicate 0x153EA0; scene::clear_streaming, which drops every list and
//!   frees none of their records: [`release_at_clear`] frees them).
//! - The resource manager's texture registry (+8809Ch) is an STLport map from a texture's name
//!   to it. resource_manager::get_texture_video_memory_size (0x3BE280) sums the video memory of
//!   every texture whose name lacks "$user$" (strstr each), for renderer::render's statistics
//!   each frame. [`texture_registry`] walks it in the map's order and answers the name test
//!   with SSE2, 16 bytes at a time.
//!
//! The objects are the render thread's: both functions run on it, from process_streaming and
//! renderer::render, and nothing else writes the records or the registry while they run.

use core::arch::x86::{__m128i, _mm_cmpeq_epi8, _mm_load_si128, _mm_movemask_epi8, _mm_set1_epi8, _mm_storeu_si128};
use core::ffi::c_void;
use core::marker::PhantomData;

use core::sync::atomic::{AtomicU32, Ordering};

use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::{floats, read, write_floats};
use crate::raw;

/// A model surface's view of its instance, what its proxy's virtuals read
/// (render_surface_texture_instance_proxy, vtable 9F7060h).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// The instance's bound sphere (+10h): centre x, y, z, radius.
    pub sphere: [f32; 4],
    /// When it was last drawn (+48h).
    pub last_render_time: f32,
    /// The first three rows of its world matrix (+50h), x, y, z of each.
    pub rows: [[f32; 3]; 3],
    /// Its render surface's streaming_texture_factor (+38h, +4Ch).
    pub factor: f32,
}

/// A decal's box (+74h): min x, y, z, then max.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// What a texture instance's proxy answers for, by its class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Proxy {
    /// A model's surface (vtable 9F7060h).
    RenderSurface(Surface),
    /// A grass patch (vtable 9F7080h): its answers are constants.
    GrassPatch,
    /// A decal (vtable 9F70A0h).
    Decal(Aabb),
}

/// What a streaming record keeps of its proxy each frame: the bound sphere (centre, radius),
/// last_render_time and texel_factor, as the record's f32 (+0Ch, +1Ch, +20h).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub sphere: [f32; 4],
    pub last_render_time: f32,
    pub texel_factor: f32,
}

/// A proxy read: what it answers for, and the surface whose streaming mark its slot 14h
/// clears (a model's surface only; the other classes' slot 14h is a bare `ret`, 0x1AF330).
struct Read {
    proxy: Proxy,
    marked: Option<raw::RenderSurfaceInstance>,
}

/// Reads a proxy by its class. The exe has no other class of proxy: another vtable is a
/// broken record, a crash as the native's call through it would be.
///
/// # Safety
/// `proxy` is a live record's proxy, on the render thread.
unsafe fn read_proxy(proxy: raw::TextureInstanceProxy) -> Read {
    // SAFETY: the caller's: a live proxy; each class's fields are read behind its vtable only,
    // the pointers there as the native's methods follow them (none is 0 in a live proxy: the
    // native would fault on it).
    unsafe {
        match read(proxy.vtable()) {
            raw::image::RENDER_SURFACE_PROXY_VTABLE => {
                let instance = proxy.render_surface().instance().expect("a surface proxy's instance");
                let matrix = instance.transform();
                assert!(!matrix.is_null(), "a drawn surface's world matrix");
                let m: [f32; 12] = floats(matrix);
                let surface = instance.surface().expect("a surface instance's render surface");
                Read {
                    proxy: Proxy::RenderSurface(Surface {
                        sphere: floats(instance.sphere()),
                        last_render_time: read(instance.last_render_time()),
                        rows: [[m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]],
                        factor: read(surface.streaming_texture_factor()),
                    }),
                    marked: Some(instance),
                }
            }
            raw::image::GRASS_PATCH_PROXY_VTABLE => Read { proxy: Proxy::GrassPatch, marked: None },
            raw::image::DECAL_PROXY_VTABLE => {
                let decal = proxy.decal().decal().expect("a decal proxy's decal");
                let b: [f32; 6] = floats(decal.aabb());
                Read { proxy: Proxy::Decal(Aabb { min: [b[0], b[1], b[2]], max: [b[3], b[4], b[5]] }), marked: None }
            }
            _ => panic!("a streaming record's proxy of no known class"),
        }
    }
}

/// What scene::process_streaming does after update_streaming_data this frame (0x1540E3..0x154126).
pub enum Turn {
    /// Nothing in flight and nothing loaded: it launches the streaming worker, whose
    /// update_wanted_mips (0x1C2120) reads every record.
    Launch,
    /// A streamed texture in flight or a loaded one not yet made: it makes the loaded ones
    /// (process_ready_streaming_textures 0x154A00) and returns, no record read.
    Finish,
}

/// A second place that textures are asked for too, as its floats' bits; `NOWHERE` first: none.
static SECOND: [AtomicU32; 3] = [const { AtomicU32::new(NOWHERE) }; 3];
/// The eye that an instance is measured from where the second place is nearer to it than the drawn one.
static NEARER: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
/// No float of a place has these bits.
const NOWHERE: u32 = u32::MAX;

/// Asks textures for `eye` too, until it is asked for another place or none (patch 616, before a cut).
pub fn look_ahead(eye: Option<[f32; 3]>) {
    for (i, part) in SECOND.iter().enumerate() {
        part.store(eye.map_or(NOWHERE, |eye| eye[i].to_bits()), Ordering::Relaxed);
    }
}

/// At `texture_mips.eye`: the instance's mips are worked out from the nearer of the two places. A read that meets
/// the other thread's write gets a place of the old and of the new one, for one instance, once.
pub fn nearer_eye(ctx: &Context<'_>) {
    let second = SECOND.each_ref().map(|part| part.load(Ordering::Relaxed));
    if second[0] == NOWHERE {
        return;
    }
    let second = second.map(f32::from_bits);
    // SAFETY: the site's ESP: the eye pointer just pushed (three floats of the worker) and the instance's sphere
    // (four floats of the worker's frame), both alive for the call that follows. The pointer is replaced by one to
    // our own three floats, which live for ever and are written by this thread alone.
    unsafe {
        let Some(frame) = raw::site::texture_mips_eye::frame(ctx) else { return };
        let eye = frame.eye();
        let sphere = frame.sphere();
        if eye.is_null() {
            return;
        }
        let off = |from: [f32; 3]| (0..3).map(|i| (sphere.add(i).read() - from[i]) * (sphere.add(i).read() - from[i])).sum::<f32>();
        let drawn = [eye.read(), eye.add(1).read(), eye.add(2).read()];
        if off(second) < off(drawn) {
            for (part, value) in NEARER.iter().zip(second) {
                part.store(value.to_bits(), Ordering::Relaxed);
            }
            frame.set_eye(NEARER.as_ptr().cast_mut().cast());
        }
    }
}

/// This frame's [`Turn`], at update_streaming_data's start (`streaming.update`): its two
/// vectors are process_streaming's, which update_streaming_data does not change.
pub fn turn(ctx: &Context<'_>) -> Turn {
    use raw::site::streaming_update as site;
    // SAFETY: the site's EAX, process_streaming's scene, alive through the frame.
    let scene = unsafe { site::scene(ctx) }.expect("update_streaming_data's scene");
    // SAFETY: that scene, on its render thread.
    unsafe { turn_of(scene) }
}

/// Whose records update_streaming_data writes (`streaming.update`).
pub fn updated_scene(ctx: &Context<'_>) -> SceneKey {
    // SAFETY: the site's EAX, process_streaming's scene.
    SceneKey::of(unsafe { raw::site::streaming_update::scene(ctx) }.expect("update_streaming_data's scene"))
}

/// # Safety
/// `scene` is process_streaming's, on the render thread.
unsafe fn turn_of(scene: raw::Scene) -> Turn {
    // SAFETY: the caller's; two vectors' bounds, read on the render thread that alone changes them.
    let waiting = unsafe {
        read(scene.in_flight()) != read(scene.in_flight_end()) || read(scene.loaded()) != read(scene.loaded_end())
    };
    if waiting { Turn::Finish } else { Turn::Launch }
}

/// A scene, by its address: whose streaming a launch or a batch was. Identity only: no scene
/// pointer outlives a call to the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneKey(u32);

impl SceneKey {
    pub(in crate::vostok) fn of(scene: raw::Scene) -> SceneKey {
        SceneKey(scene.address())
    }

    /// A made-up scene for the patches' unit tests.
    #[cfg(test)]
    pub const fn at(address: u32) -> SceneKey {
        SceneKey(address)
    }
}

/// process_streaming before its update (`streaming.launch`): none while the scene has no
/// streamable texture (it returns then, 0x1540D6); else this frame's [`Turn`], the scene, and the
/// eye a launch gives the worker (process_streaming's by-value argument, 0x15497C), from which
/// the worker measures every instance's distance (update_wanted_mips 0x1C2120).
pub fn before_update(ctx: &Context<'_>) -> Option<(Turn, SceneKey, [f32; 3])> {
    use raw::site::streaming_launch as site;
    // SAFETY: the site's EDI and EBP, process_streaming's scene and frame, alive through the frame;
    // the vector's bounds and the eye, on the render thread that alone changes them.
    unsafe {
        let scene = site::scene(ctx).expect("process_streaming's scene");
        let frame = site::frame(ctx).expect("process_streaming's frame");
        if scene.streamable().map(|t| t.address()) == scene.streamable_end().map(|t| t.address()) {
            return None;
        }
        let eye = [read(frame.eye_x()), read(frame.eye_y()), read(frame.eye_z())];
        Some((turn_of(scene), SceneKey::of(scene), eye))
    }
}

/// At `streaming.launch`: the worker this frame may launch measures every instance from an eye
/// so far off that each texture's needed size is its smallest (calculate_needed_texture_mip_levels
/// 0x1C8640: the screen size falls with the distance and the mips are never under 5, 0x1C89A0).
/// The eye is process_streaming's by-value argument, which only the launch reads (0x15497C).
///
/// The loaded textures of this frame are all made, not four of them (the scene's own switch for
/// its first loads, 0x154A92): the scene is not seen, and its slots are wanted back.
pub fn seen_from_afar(ctx: &Context<'_>) {
    /// A square of it is 1e16, a float; a texel factor under a million metres gives 5 mips.
    const FAR: f32 = 1.0e8;
    use raw::site::streaming_launch as site;
    // SAFETY: the site's EBP, process_streaming's frame, alive through the frame: its own copy
    // of the eye, three floats, and the site's EDI, its scene, whose byte only this function
    // and its own callee read; both written on the render thread that runs them.
    unsafe {
        let frame = site::frame(ctx).expect("process_streaming's frame");
        frame.eye_x().write_volatile(0.0);
        frame.eye_y().write_volatile(FAR);
        frame.eye_z().write_volatile(0.0);
        site::scene(ctx).expect("process_streaming's scene").ready_unlimited().write_volatile(1);
    }
}

/// scene::update_streaming_data at its start (`streaming.update`): every record of every
/// streamable texture rewritten with what `record` makes of its proxy and the proxy's owner
/// (+4), then the proxy's slot 14h (a surface's streaming mark cleared). The caller leaves by
/// the site's `returned` exit.
///
/// The native finds the records by the vector's order and each texture's list. From
/// [`POOL_WALK_FROM`] records on they are found in their pool instead, in the slots' order:
/// the same records (the module's note: a slot that is not free is on a list), and the order
/// changes nothing written, since an update reads its record's proxy and the proxy's object,
/// which no update writes but for the surface's mark (cleared by each, read by none), and
/// writes its own record.
pub fn update_streaming_data(ctx: &Context<'_>, mut record: impl FnMut(Proxy) -> Record) {
    use raw::site::streaming_update as site;
    // SAFETY: the site's EAX, process_streaming's scene, alive through the frame.
    let scene = unsafe { site::scene(ctx) }.expect("update_streaming_data's scene");
    // SAFETY: the scene's pool, its count of records in use.
    let used = unsafe { read(scene.record_pool_used()) };
    let mut chunk = Chunk { records: [None; CHUNK], len: 0 };
    if used >= POOL_WALK_FROM {
        // SAFETY: the scene's pool, the render thread's.
        let pool = unsafe { RecordPool::of(scene) };
        let mut found = 0;
        for index in 0..pool.slots {
            if found == used {
                break;
            }
            // SAFETY: below the pool's slots.
            if let Slot::Record(at) = unsafe { pool.slot(index) } {
                chunk.gather(at, &mut record);
                found += 1;
            }
        }
        assert!(found == used, "the record pool's count of records in use");
    } else {
        // SAFETY: the scene's vector of streamable textures, begin and end (an empty one may be
        // two zeros).
        let (first, end) = unsafe { (scene.streamable(), scene.streamable_end()) };
        let count = match (first, end) {
            (Some(first), Some(end)) => end.index_from(first).expect("the streamable textures' vector"),
            (None, None) => 0,
            _ => panic!("the streamable textures' vector"),
        };
        for i in 0..count {
            // SAFETY: below the vector's length; its list of records, each live while listed.
            let mut next = unsafe { first.expect("counted").at(i).instances() };
            while let Some(at) = next {
                // SAFETY: a listed record; its `next` (+4) is not one of the fields an update writes.
                next = unsafe { at.next() };
                chunk.gather(at, &mut record);
            }
        }
    }
    chunk.update(&mut record);
}

/// From how many records in use the pool's slots are walked instead of the lists. A list's
/// walk waits for memory at every record (each `next` a load that follows the one before, the
/// records of one texture far apart in the pool); the pool's reads every slot up to the last
/// record, in the order memory brings them. With few records the lists are the shorter way
/// (a lobby's few records may sit high in a pool a match filled). Not measured in a game.
const POOL_WALK_FROM: u32 = 1024;

/// The scene's pool of streaming records as its allocator keeps it (single_size_buffer_allocator<36>,
/// its constructor 0x1523E0): the buffer's first slot and the slots' count.
struct RecordPool {
    first: raw::StreamingTextureInstance,
    slots: usize,
}

/// A slot of the pool, by its first word.
enum Slot {
    /// On the free list: the word is the next free slot, an address in the pool's buffer, or 0
    /// at the list's end (every free of the game's and of ours writes the list's head there).
    Free,
    /// A record on a texture's list: the word is its proxy, a block of the render's allocator
    /// (never 0 and never inside the buffer, which is the scene's own memory).
    Record(raw::StreamingTextureInstance),
}

impl RecordPool {
    /// # Safety
    /// `scene` is a live scene, on the render thread.
    unsafe fn of(scene: raw::Scene) -> RecordPool {
        // SAFETY: the caller's; the allocator's own two fields, set by its constructor.
        unsafe {
            RecordPool {
                first: scene.record_pool_buffer().expect("the record pool's buffer"),
                slots: read(scene.record_pool_capacity()) as usize,
            }
        }
    }

    /// # Safety
    /// `index` is below the pool's slots, on the render thread.
    unsafe fn slot(&self, index: usize) -> Slot {
        // SAFETY: the caller's: a slot of the buffer, its first word.
        let (at, word) = unsafe {
            let at = self.first.at(index);
            (at, read(at.slot_word()))
        };
        let inside = (word.wrapping_sub(self.first.address()) as usize) < self.slots * raw::StreamingTextureInstance::SIZE;
        if word == 0 || inside { Slot::Free } else { Slot::Record(at) }
    }

    /// Every slot onto the free list in the slots' order, the last one's link 0: the pool as
    /// its constructor leaves it (0x152410).
    ///
    /// # Safety
    /// No slot of `scene`'s pool, this one, is taken; on the render thread.
    unsafe fn chain(&self, scene: raw::Scene) {
        // SAFETY: the caller's: each slot of the buffer, free.
        unsafe {
            for index in 0..self.slots {
                let next = (index + 1 < self.slots).then(|| self.first.at(index + 1));
                self.first.at(index).set_free_next(next);
            }
            scene.set_record_pool_free((self.slots > 0).then_some(self.first));
        }
    }
}

/// A record no longer on a list, onto the pool's free list, as each of the game's frees does
/// (0x155AA6..0x155AB9, 0x153ED0..0x153EDD): its first word the list's head, the head it, the
/// pool's count less one; its own `next` left as it was.
///
/// # Safety
/// `record` is a record of `scene`'s pool that no list holds any more, on the render thread
/// with the streaming worker waited for.
unsafe fn free_record(scene: raw::Scene, record: raw::StreamingTextureInstance) {
    // SAFETY: the caller's; the pool's list and count are the scene's.
    unsafe {
        record.set_free_next(scene.record_pool_free());
        scene.set_record_pool_free(Some(record));
        let used = scene.record_pool_used();
        used.write_volatile(read(used).wrapping_sub(1));
    }
}

/// Records gathered in the walk's order, updated together so that what each one's update
/// reads (its proxy, the proxy's object, the object's matrix and surface) is asked of memory
/// a few records ahead: every one of them is a load that follows the one before, so one at a
/// time each waits for memory in turn.
const CHUNK: usize = 256;

/// How many records ahead each step's memory is asked for.
const AHEAD: usize = 4;

struct Chunk {
    records: [Option<raw::StreamingTextureInstance>; CHUNK],
    len: usize,
}

impl Chunk {
    /// One more record; a full chunk is updated.
    fn gather(&mut self, at: raw::StreamingTextureInstance, record: &mut impl FnMut(Proxy) -> Record) {
        self.records[self.len] = Some(at);
        self.len += 1;
        if self.len == CHUNK {
            self.update(record);
        }
    }

    /// Each gathered record rewritten in their order, as update_streaming_data's loop does;
    /// before it, the memory of the records ahead asked for (a prefetch changes no value, and the
    /// pointers followed for it are ones the update writes none of).
    fn update(&mut self, record: &mut impl FnMut(Proxy) -> Record) {
        let n = self.len;
        let at = |k: usize| self.records[k].expect("a gathered record");
        for k in 0..n.min(3 * AHEAD) {
            // SAFETY: a gathered record, live (the lists and the pool change on the render thread only).
            unsafe { ask_proxy(at(k)) };
        }
        for k in 0..n {
            // SAFETY: gathered records, live; the update's own reads and writes are the native's.
            unsafe {
                if k + 3 * AHEAD < n {
                    ask_proxy(at(k + 3 * AHEAD));
                }
                if k + 2 * AHEAD < n {
                    ask_object(at(k + 2 * AHEAD));
                }
                if k + AHEAD < n {
                    ask_fields(at(k + AHEAD));
                }
                update_record(at(k), record);
            }
        }
        self.len = 0;
    }
}

/// A record rewritten from its proxy: update_streaming_data's loop body.
///
/// # Safety
/// `at` is a listed record, on the render thread.
unsafe fn update_record(at: raw::StreamingTextureInstance, record: &mut impl FnMut(Proxy) -> Record) {
    // SAFETY: a listed record and its proxy (the native calls it unchecked); the record is the
    // scene's, written on the render thread only.
    unsafe {
        let proxy = at.proxy().expect("a streaming record's proxy");
        let Read { proxy: answers, marked } = read_proxy(proxy);
        let made = record(answers);
        write_floats(at.sphere(), made.sphere);
        at.last_render_time().write_volatile(made.last_render_time);
        at.texel_factor().write_volatile(made.texel_factor);
        at.owner().write_volatile(read(proxy.owner()));
        if let Some(instance) = marked {
            instance.streaming_mark().write_volatile(0);
        }
    }
}

/// Asks memory for the line at `address` (SSE `prefetcht0`: no load, no fault, no value).
fn ask(address: u32) {
    // SAFETY: a prefetch reads nothing the program sees and faults on no address.
    unsafe { core::arch::x86::_mm_prefetch::<{ core::arch::x86::_MM_HINT_T0 }>(address as usize as *const i8) }
}

/// The record's proxy asked for.
///
/// # Safety
/// `at` is a listed record.
unsafe fn ask_proxy(at: raw::StreamingTextureInstance) {
    // SAFETY: the caller's.
    if let Some(proxy) = unsafe { at.proxy() } {
        ask(proxy.address());
    }
}

/// The proxy's object asked for: a surface's instance (its sphere to its matrix's pointer,
/// +10h..+53h), a decal's box (+74h..+8Bh).
///
/// # Safety
/// `at` is a listed record.
unsafe fn ask_object(at: raw::StreamingTextureInstance) {
    // SAFETY: the caller's; each class's pointer read behind its vtable, as read_proxy does.
    unsafe {
        let Some(proxy) = at.proxy() else { return };
        match read(proxy.vtable()) {
            raw::image::RENDER_SURFACE_PROXY_VTABLE => {
                if let Some(instance) = proxy.render_surface().instance() {
                    ask(instance.address() + 0x10);
                    ask(instance.address() + 0x53);
                }
            }
            raw::image::DECAL_PROXY_VTABLE => {
                if let Some(decal) = proxy.decal().decal() {
                    ask(decal.address() + 0x74);
                    ask(decal.address() + 0x8B);
                }
            }
            _ => {}
        }
    }
}

/// A surface instance's matrix and render surface asked for.
///
/// # Safety
/// `at` is a listed record.
unsafe fn ask_fields(at: raw::StreamingTextureInstance) {
    // SAFETY: the caller's; the pointers read as read_proxy reads them.
    unsafe {
        let Some(proxy) = at.proxy() else { return };
        if read(proxy.vtable()) != raw::image::RENDER_SURFACE_PROXY_VTABLE {
            return;
        }
        let Some(instance) = proxy.render_surface().instance() else { return };
        let matrix = instance.transform() as usize as u32;
        ask(matrix);
        ask(matrix + 0x2B);
        if let Some(surface) = instance.surface() {
            ask(surface.address() + 0x4C);
        }
    }
}

/// A cheap rejection test for aligned owner keys. A hit always needs an exact comparison.
fn owner_bucket(owner: u32) -> usize {
    const GOLDEN: u32 = 0x9E37 << 16 | 0x79B1;
    (owner.wrapping_mul(GOLDEN) >> 22) as usize
}

/// scene::process_pending_remove_texture_instances's first loop (`streaming.pending_remove`, after
/// its wait for the worker): for each affected texture and each owner in the vector's order,
/// the texture's list walked in full, its records of that owner
/// pushed on the pool's free list (the pool's count less one each) and the others linked up again
/// in their order, as the native does; a removed record's own `next` is left as it was. The native
/// compares the owner through each record's proxy (+4); this compares the record's copy of it
/// (+8), which is always the same (fields_026g.tsv, `owner`), and so reads no proxy. The caller
/// leaves by the site's `walked` exit, to the native's second loop.
pub fn remove_pending(ctx: &Context<'_>) {
    use raw::site::streaming_pending_remove as site;
    // SAFETY: the site's EBP, the scene, on the render thread with the worker waited for; its
    // vectors' bounds (an empty one may be two zeros), each element below its end, the records
    // listed live, the pool's list and count the scene's: everything here is the native loop's.
    unsafe {
        let scene = site::scene(ctx).expect("process_pending_remove_texture_instances' scene");
        let (Some(first), Some(end)) = (scene.streamable(), scene.streamable_end()) else { return };
        let count = end.index_from(first).expect("the streamable textures' vector");
        let (Some(first_removal), Some(removals_end)) = (scene.removals(), scene.removals_end()) else { return };
        let removed = removals_end.index_from(first_removal).expect("the removals' vector");
        if removed == 0 {
            return;
        }
        let owner_at = |r| read(first_removal.at(r).owner());
        let mut pending = [false; 1024];
        for r in 0..removed {
            pending[owner_bucket(owner_at(r))] = true;
        }

        // Probe four independent chains together. Their records can be far
        // apart in the pool and each next address depends on the last read.
        // On a possible match, stop that probe and let the ordered pass below
        // process the texture. A collision can only cause an extra scan.
        for start in (0..count).step_by(32) {
            let mut lists = (0..(count - start).min(32)).filter_map(|lane| {
                first.at(start + lane).instances().map(|record| (1u32 << lane, record))
            });
            let mut heads = core::array::from_fn::<_, 4, _>(|_| lists.next());
            let mut hits = 0u32;
            let mut step = |at: &mut Option<(u32, raw::StreamingTextureInstance)>| {
                let Some((bit, record)) = *at else { return false };
                if pending[owner_bucket(read(record.owner()))] {
                    hits |= bit;
                } else if let Some(next) = record.next() {
                    *at = Some((bit, next));
                    return true;
                }
                *at = lists.next();
                at.is_some()
            };
            // Advance every live chain on each iteration, even if a neighbour
            // has more work. Start a fresh list whenever one finishes.
            while step(&mut heads[0]) | step(&mut heads[1]) | step(&mut heads[2]) | step(&mut heads[3]) {}
            while hits != 0 {
                let lane = hits.trailing_zeros() as usize;
                hits &= hits - 1;
                let texture = first.at(start + lane);
                for r in 0..removed {
                    let owner = owner_at(r);
                    let mut at = texture.instances();
                    let mut previous: Option<raw::StreamingTextureInstance> = None;
                    while let Some(record) = at {
                        at = record.next();
                        if read(record.owner()) == owner {
                            // Only the link into a removed record changes. Its own next
                            // stays intact, including when several neighbours leave.
                            match previous {
                                None => texture.set_instances(at),
                                Some(before) => before.set_next(at),
                            }
                            free_record(scene, record);
                        } else {
                            previous = Some(record);
                        }
                    }
                }
            }
        }
    }
}

/// scene::clear_streaming (0x153EF0, at every match's end; the scene lives on) at `streaming.clear`,
/// after its pending removal (which waits for the streaming worker) and before it empties the
/// proxies' vector and the streamable textures'. The game drops both as they are: every record
/// still on a list stays out of the pool's free list for the scene's life (taken, on no list:
/// a slot the pool never gives again, 8000h in all), and every proxy stays allocated. Here:
///
/// - each texture's list is emptied onto the pool's free list, the vector's order and each
///   list's, as process_streaming's erase of an unused texture frees its records
///   (remove_texture_predicate 0x153EA0). No slot is taken then (the module's note), and the
///   free list is chained anew in the slots' order, as the pool's constructor chains it: the
///   next match's records are then neighbours in the order they are made, as a new scene's
///   are, not strewn in the lists' order over every slot this match used;
/// - each proxy of the vector is given back to the render's allocator, as the pending removal
///   frees a removed owner's (0x155B75..0x155BAA: the block's start by its class, which for
///   the exe's three classes is the proxy itself, then doug_lea_allocator's free). Nothing
///   else holds one: a proxy is made for one gather (0x155913, 0x155378, 0x154F55), which
///   pushes it on this vector and into its records and keeps it nowhere else; the records are
///   freed above, and the worker that reads them is waited for.
///
/// The game then empties both vectors itself.
pub fn release_at_clear(ctx: &Context<'_>) {
    use raw::site::streaming_clear as site;
    // SAFETY: the site's ESI, clear_streaming's scene, on the render thread with the worker
    // waited for (0x155A09); its vectors' bounds (an empty one may be two zeros), each element
    // below its end, the records listed live.
    unsafe {
        let scene = site::scene(ctx).expect("clear_streaming's scene");
        if let (Some(first), Some(end)) = (scene.streamable(), scene.streamable_end()) {
            for i in 0..end.index_from(first).expect("the streamable textures' vector") {
                let texture = first.at(i);
                let mut at = texture.instances();
                texture.set_instances(None);
                while let Some(record) = at {
                    at = record.next();
                    free_record(scene, record);
                }
            }
        }
        if read(scene.record_pool_used()) == 0 {
            RecordPool::of(scene).chain(scene);
        }
        let (Some(first), Some(end)) = (scene.proxies(), scene.proxies_end()) else { return };
        let allocator = raw::image::render_allocator().allocator().expect("the render's allocator");
        for i in 0..end.index_from(first).expect("the proxies' vector") {
            let Some(proxy) = first.at(i).proxy() else { continue };
            match read(proxy.vtable()) {
                raw::image::RENDER_SURFACE_PROXY_VTABLE | raw::image::GRASS_PATCH_PROXY_VTABLE | raw::image::DECAL_PROXY_VTABLE => {}
                _ => panic!("a proxy of no known class"),
            }
            let mut block = proxy.address() as usize as *mut c_void;
            raw::engine_free(allocator.address() as usize as *mut c_void, block, &mut block);
        }
    }
}

/// The resource manager's texture registry at get_texture_video_memory_size's start
/// (`streaming.texture_memory`), in the map's order (its in-order successor,
/// _Rb_global::_M_increment 0x405490, from the header's first to the header).
pub struct TextureRegistry<'t> {
    header: raw::TextureRegistryNode,
    at: raw::TextureRegistryNode,
    thread: PhantomData<&'t Thread>,
}

/// One registered texture.
pub struct RegisteredTexture<'t> {
    node: raw::TextureRegistryNode,
    thread: PhantomData<&'t Thread>,
}

pub fn texture_registry<'t>(ctx: &'t Context<'_>) -> TextureRegistry<'t> {
    use raw::site::streaming_texture_memory as site;
    // SAFETY: the site's EAX, the render's resource manager (renderer::render reads the global
    // 0x226047C into it); its registry's header and first node.
    unsafe {
        let manager = site::manager(ctx).expect("get_texture_video_memory_size's resource manager");
        let header = manager.textures();
        TextureRegistry { header, at: header.left().expect("the registry's first"), thread: PhantomData }
    }
}

impl<'t> Iterator for TextureRegistry<'t> {
    type Item = RegisteredTexture<'t>;

    fn next(&mut self) -> Option<RegisteredTexture<'t>> {
        let node = self.at;
        if node.address() == self.header.address() {
            return None;
        }
        // SAFETY: a node of the live map (the walk starts at its first and stops at its header):
        // its links, as _M_increment follows them.
        self.at = unsafe { successor(node) };
        Some(RegisteredTexture { node, thread: PhantomData })
    }
}

/// The node after `x` in the map's order (_M_increment): the leftmost of its right subtree;
/// else up while it is a right child, and that parent, unless the climb ended at the header
/// (the root's parent is the header, whose right is the last node).
///
/// # Safety
/// `x` is a node of a live map other than its header.
unsafe fn successor(x: raw::TextureRegistryNode) -> raw::TextureRegistryNode {
    // SAFETY: the caller's; every link followed is the map's.
    unsafe {
        if let Some(mut y) = x.right() {
            while let Some(left) = y.left() {
                y = left;
            }
            return y;
        }
        let mut x = x;
        let mut y = x.parent().expect("a map node's parent");
        while y.right().map(|r| r.address()) == Some(x.address()) {
            x = y;
            y = y.parent().expect("a map node's parent");
        }
        if x.right().map(|r| r.address()) != Some(y.address()) { y } else { x }
    }
}

impl RegisteredTexture<'_> {
    /// Whether `needle` occurs in the texture's name (strstr's answer, before its NUL).
    pub fn name_contains(&self, needle: &Needle) -> bool {
        // SAFETY: the node's key, a NUL-terminated buffer string.
        let name = unsafe { self.node.name() };
        assert!(!name.is_null(), "a registered texture's name");
        let start = name as usize;
        let base = start & !15;
        // SAFETY: an aligned 16 bytes never cross a page, so a block holding a byte of the name
        // is readable whole, before its first byte and past its NUL; find_in_blocks asks for a
        // block only while none before it held the NUL, so each one asked holds a byte of it.
        find_in_blocks(needle, start - base, |i| unsafe { _mm_load_si128((base + 16 * i) as *const __m128i) })
    }

    /// Its video memory, bytes (m_mem_usage).
    pub fn memory(&self) -> u32 {
        // SAFETY: the node's value, the registered texture (the native reads it unchecked).
        unsafe { read(self.node.texture().expect("a registered texture").memory()) }
    }
}

/// Whether the render statistics are drawn (r_show_detailed_statistics), the one reader of
/// get_texture_video_memory_size's answer and of the texture pools' two sums.
pub fn statistics_shown() -> bool {
    // SAFETY: a byte of the image's data, the console variable's value (written by the console on
    // the main thread; a byte, read whole).
    unsafe { read(raw::image::console_flags().detailed_statistics()) != 0 }
}

/// get_texture_video_memory_size's answer (EAX), for its `returned` exit.
pub fn texture_memory_result(ctx: &mut Context<'_>, bytes: u32) {
    ctx.set_reg(Reg::Eax, bytes);
}

/// renderer::render's statistics at `streaming.pool_statistics`: no texture pools (ECX), so the
/// game's own test of them (0x13D8AB) passes both sums, as it does for a manager without pools.
pub fn no_pools_to_sum(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Ecx, 0);
}

/// A string to find in a name: 1 to 16 bytes, none of them NUL (a match must end before the
/// name's NUL, which no byte of the needle can stand for). Made at compile time.
pub struct Needle {
    bytes: [u8; 16],
    len: usize,
}

impl Needle {
    pub const fn new(text: &[u8]) -> Needle {
        assert!(!text.is_empty() && text.len() <= 16, "a needle of 1 to 16 bytes");
        let mut bytes = [0; 16];
        let mut i = 0;
        while i < text.len() {
            assert!(text[i] != 0, "a needle without NUL");
            bytes[i] = text[i];
            i += 1;
        }
        Needle { bytes, len: text.len() }
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// The positions of `byte` in a block, a bit each (SSE2: pcmpeqb, pmovmskb).
fn positions(block: __m128i, byte: u8) -> u32 {
    // SAFETY: SSE2 is the build's baseline (i686, target-cpu pentium4: link_026g.py; the host
    // tests' i686 too).
    unsafe { _mm_movemask_epi8(_mm_cmpeq_epi8(block, _mm_set1_epi8(byte as i8))) as u32 }
}

/// A block's bytes.
fn bytes(block: __m128i) -> [u8; 16] {
    let mut out = [0; 16];
    // SAFETY: SSE2 (as `positions`); writes the 16 bytes of `out`.
    unsafe { _mm_storeu_si128(out.as_mut_ptr().cast(), block) };
    out
}

/// Whether `needle` occurs in a NUL-terminated text before its NUL, the text given as the
/// aligned 16-byte blocks of its memory: `block(0)` holds its first byte at `skip`, and
/// `block(i)` is asked only while no block before it held the NUL. A block with neither the
/// needle's first byte nor a NUL is passed over whole; in another, each place of the first
/// byte before the NUL is a candidate, and one near the block's end reads on into the next
/// block, which then holds a byte of the text (no NUL in this one: the candidate is before it,
/// and the needle has none to match one).
fn find_in_blocks(needle: &Needle, skip: usize, mut block: impl FnMut(usize) -> __m128i) -> bool {
    let needle = needle.bytes();
    let mut index = 0;
    let mut from = !0u32 << skip;
    loop {
        let current = block(index);
        let nul = positions(current, 0) & from;
        let first = positions(current, needle[0]) & from;
        if nul | first != 0 {
            let before = if nul == 0 { !0 } else { (1u32 << nul.trailing_zeros()) - 1 };
            let mut candidates = first & before;
            let here = bytes(current);
            while candidates != 0 {
                let at = candidates.trailing_zeros() as usize;
                candidates &= candidates - 1;
                let split = needle.len().min(16 - at);
                if here[at..at + split] == needle[..split]
                    && (split == needle.len() || bytes(block(index + 1))[..needle.len() - split] == needle[split..])
                {
                    return true;
                }
            }
            if nul != 0 {
                return false;
            }
        }
        index += 1;
        from = !0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: Needle = Needle::new(b"$user$");

    fn load(block: &[u8; 16]) -> __m128i {
        // SAFETY: SSE2; reads the 16 bytes of `block`.
        unsafe { core::arch::x86::_mm_loadu_si128(block.as_ptr().cast()) }
    }

    /// `text` (its NUL added) placed `skip` bytes into aligned blocks, the rest filled with
    /// `fill`; the blocks asked are counted, and none may be asked past the NUL's.
    fn find(needle: &Needle, text: &[u8], skip: usize, fill: u8) -> bool {
        let mut memory = [[fill; 16]; 8];
        for (i, &b) in text.iter().chain([0u8].iter()).enumerate() {
            memory[(skip + i) / 16][(skip + i) % 16] = b;
        }
        let last = (skip + text.len()) / 16;
        find_in_blocks(needle, skip, |i| {
            assert!(i <= last, "a block past the NUL's asked");
            load(&memory[i])
        })
    }

    fn strstr(text: &[u8], needle: &[u8]) -> bool {
        text.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn as_strstr_at_every_place() {
        let names: &[&[u8]] = &[
            b"",
            b"$",
            b"$user",
            b"$user$",
            b"$user$rt_0",
            b"textures/terrain/grass_01",
            b"textures/$user$/skin",
            b"$$user$$",
            b"$use$user$",
            b"$us$user",
            b"textures/very/long/path/to/some/texture_name_$user$",
            b"textures/very/long/path/to/some/texture_name_$user",
            b"user$user$user",
            b"$user$$user$",
        ];
        for name in names {
            for skip in 0..16 {
                for fill in [0u8, b'$', b'u', b'x', 0xFF] {
                    assert_eq!(find(&USER, name, skip, fill), strstr(name, b"$user$"),
                               "{:?} at {skip}, fill {fill}", core::str::from_utf8(name));
                }
            }
        }
    }

    #[test]
    fn a_match_across_a_block() {
        for skip in 0..16 {
            for pad in 0..20 {
                let mut text = [b'a'; 40];
                text[pad..pad + 6].copy_from_slice(b"$user$");
                assert!(find(&USER, &text[..pad + 6], skip, 0));
                assert!(!find(&USER, &text[..pad + 5], skip, b'$'), "cut by its NUL");
            }
        }
    }

    #[test]
    fn nothing_after_the_nul() {
        let mut memory = [[0u8; 16]; 2];
        memory[0][..4].copy_from_slice(b"abc\0");
        memory[0][4..10].copy_from_slice(b"$user$");
        assert!(!find_in_blocks(&USER, 0, |i| load(&memory[i])));
    }

    // The patch's x87 model (texture_streaming's `record`) against this CPU's x87: the host
    // tests are i686 code, so the native's own instruction sequences run here.

    /// The render surface proxy's texel_factor (0x1C8B90) as its instructions compute it, the
    /// sqrt call (0x38960: fld, fsqrt) inlined, under the x87 control word `control`.
    fn native_texel_factor(matrix: &[f32; 16], factor: f32, control: u16) -> f32 {
        let (mut out, mut temps, mut saved) = (0f32, [0f32; 4], 0u16);
        // SAFETY: reads `matrix` and `factor`, writes `temps`, `out` and `saved`; the control
        // word is put back; every register it uses is declared.
        unsafe {
            core::arch::asm!(
                "fnstcw word ptr [{saved}]",
                "fldcw word ptr [{control}]",
                "movss xmm1, dword ptr [{m} + 4]",
                "movss xmm0, dword ptr [{m} + 8]",
                "movss xmm2, dword ptr [{m}]",
                "movaps xmm3, xmm1", "mulss xmm3, xmm1", "movaps xmm1, xmm0", "mulss xmm1, xmm0",
                "movaps xmm0, xmm2", "addss xmm3, xmm1", "mulss xmm0, xmm2", "addss xmm3, xmm0",
                "movss dword ptr [{t}], xmm3", "fld dword ptr [{t}]", "fsqrt", "fstp dword ptr [{t} + 4]",
                "movss xmm2, dword ptr [{m} + 16]",
                "movss xmm1, dword ptr [{m} + 20]",
                "movss xmm0, dword ptr [{m} + 24]",
                "movaps xmm3, xmm2", "mulss xmm3, xmm2", "movaps xmm2, xmm1", "mulss xmm2, xmm1",
                "movaps xmm1, xmm0", "addss xmm3, xmm2", "mulss xmm1, xmm0", "addss xmm3, xmm1",
                "movss dword ptr [{t}], xmm3", "fld dword ptr [{t}]", "fsqrt", "fstp dword ptr [{t} + 8]",
                "movss xmm2, dword ptr [{m} + 36]",
                "movss xmm1, dword ptr [{m} + 40]",
                "movss xmm0, dword ptr [{m} + 32]",
                "movaps xmm3, xmm2", "mulss xmm3, xmm2", "movaps xmm2, xmm1", "mulss xmm2, xmm1",
                "movaps xmm1, xmm0", "addss xmm3, xmm2", "mulss xmm1, xmm0", "addss xmm3, xmm1",
                "movss dword ptr [{t}], xmm3", "fld dword ptr [{t}]", "fsqrt", "fst dword ptr [{t} + 12]",
                "fld dword ptr [{t} + 8]",
                "fcomip st, st(1)",
                "fstp st(0)",
                "jbe 2f",
                "movss xmm0, dword ptr [{t} + 8]",
                "jmp 3f",
                "2:",
                "movss xmm0, dword ptr [{t} + 12]",
                "3:",
                "movss xmm1, dword ptr [{t} + 4]",
                "comiss xmm1, xmm0",
                "jbe 4f",
                "fld dword ptr [{f}]", "movss dword ptr [{t}], xmm1", "fmul dword ptr [{t}]",
                "jmp 5f",
                "4:",
                "fld dword ptr [{f}]", "movss dword ptr [{t}], xmm0", "fmul dword ptr [{t}]",
                "5:",
                "fstp dword ptr [{o}]",
                "fldcw word ptr [{saved}]",
                saved = in(reg) &mut saved,
                control = in(reg) &control,
                m = in(reg) matrix.as_ptr(),
                t = in(reg) temps.as_mut_ptr(),
                f = in(reg) &factor,
                o = in(reg) &mut out,
                out("xmm0") _, out("xmm1") _, out("xmm2") _, out("xmm3") _,
                out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
            );
        }
        out
    }

    /// The surface proxy's last_render_time (0x1C8B80: fld) as update_streaming_data stores it
    /// (fstp).
    fn native_load(x: f32) -> f32 {
        let mut out = 0f32;
        // SAFETY: reads `x`, writes `out`; the x87 stack is left as it was.
        unsafe {
            core::arch::asm!("fld dword ptr [{x}]", "fstp dword ptr [{o}]", x = in(reg) &x, o = in(reg) &mut out,
                             out("st(0)") _);
        }
        out
    }

    const SPECIAL: [u32; 18] = [
        0x0000_0000, 0x8000_0000, 0x7F80_0000, 0xFF80_0000, 0x7FC0_0000, 0xFFC0_0000, 0x7FC1_2345, 0xFFC0_0001,
        0x7F80_0001, 0xFF80_ABCD, 0x7FA0_0000, 0x0000_0001, 0x807F_FFFF, 0x0040_0000, 0x7F7F_FFFF, 0x5F80_0000,
        0x1F80_0000, 0x9F00_0001,
    ];

    /// A float of the specials or a random one, from a xorshift state.
    fn a_float(state: &mut u32, special: u32) -> f32 {
        *state ^= *state << 13;
        *state ^= *state >> 17;
        *state ^= *state << 5;
        if *state % 100 < special {
            f32::from_bits(SPECIAL[(*state >> 8) as usize % SPECIAL.len()])
        } else {
            ((*state >> 8) as f32 / 16_777_216.0 - 0.5) * 200.0
        }
    }

    #[test]
    fn the_x87_model_is_this_cpus_x87() {
        use crate::texture_streaming::record;
        let mut state = 0x1234_5678u32;
        for round in 0..200_000 {
            let special = [0, 10, 50][round % 3];
            let mut matrix = [0f32; 16];
            for value in &mut matrix {
                *value = a_float(&mut state, special);
            }
            let factor = a_float(&mut state, special);
            let time = a_float(&mut state, special);
            let rows = [[matrix[0], matrix[1], matrix[2]], [matrix[4], matrix[5], matrix[6]],
                        [matrix[8], matrix[9], matrix[10]]];
            let made = record(Proxy::RenderSurface(Surface { sphere: [0.0; 4], last_render_time: time, rows, factor }));
            for control in [0x27F, 0x37F] {
                let native = native_texel_factor(&matrix, factor, control);
                assert_eq!(made.texel_factor.to_bits(), native.to_bits(), "{matrix:?} {factor:?} {control:#x}");
            }
            assert_eq!(made.last_render_time.to_bits(), native_load(time).to_bits(), "{time:?}");
        }
    }
}

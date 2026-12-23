//! A map's baked occlusion on its static surfaces in the game (patch 446, docs/notes/baked-ao.md 6): the
//! project's index, the bundles' blocks made pages and tables on the render device, the target the G-buffer pass
//! writes each pixel's triangle record into, and the window of the records bound for each surface drawn.
//!
//! The files are `ao_grid::surface`'s. An index comes through the resources on the game's thread and is copied
//! ([`IndexFile`]); the render thread makes the pages (three texture arrays: the received share as BC4, the
//! blocked directions as BC5, the sky's share as BC4) and the three tables (a buffer of the triangles' records;
//! the charts' and the tiles' as textures of [`ROW`] records a row, since the game's reflection of a program
//! takes a buffer it declares for a constant buffer at its slot, 0x3DC4F1) empty ([`Loading::begin`]). The bundles come one at a time ([`BundleFile`]);
//! the render thread sends each of its blocks' images into the pages at the block's place and its records into
//! the tables, counted from the block's bases ([`Loading::feed`]), and makes a view of the triangle table for
//! each of the block's surfaces. The process holds one bundle at a time, never a page.
//!
//! Drawing. `stage_gbuffer::execute` sets three targets and an empty fourth slot; at `gbuffer.targets_set` the
//! fourth becomes [`IdTarget`]'s (R32_UINT, cleared to 0: "no texels") while a map's surface is drawn. Every
//! G-buffer pixel program (the pack surface-id) writes there the record it reads at the triangle's number from
//! the buffer at slot 126. A pixel's record is then a chart's (the surface has texels), [`BAKED`] (none
//! of its own, but it is among the bake's occluders: a masked card), [`MOVER`] (a model that is not: a player, a prop, a
//! door, a breakable lamp), a person's own (`Movers::window`), [`FIRST_PERSON`] (the hands and what they hold), or 0 (grass, particles). `baked_draw_026g.asm` binds that slot for each draw of `render_models` from the
//! draws' table ([`Draws`]); a surface instance it does not know comes to [`Surface::drawn`], which finds the
//! instance's render visual among the project's, checks the model's surfaces against the block's and enters the
//! surface's view (that of [`BAKED`] for one without texels, of [`MOVER`] for one that is not of the bake's occluders). After the function's loop the slot is
//! emptied ([`Surface::models_drawn`]), so nothing else the stage draws reads a window.

use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut};
use core::sync::atomic::{AtomicU32, Ordering};

use ao_grid::surface::{ABSENT, BAKED, BlockEntry, Chart, Counts, FIRST_PERSON, Index, MOST_TRIANGLES, MOVER, PAGE, Tile, block_at};

use super::back_buffer::succeeded;
use super::baked_ao::{Bytes, Com, device};
use super::context::Context;
use super::movers::Movers;
use super::render_stage::register_host as register_constant;
use super::world::read;
use super::Lock;
use crate::raw;

/// Why a map's surface files are not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not an index or a bundle this build reads.
    File(ao_grid::Error),
    /// A block that is not the one the index says (its sizes, its place in the pages).
    Block,
    /// No memory for a file's bytes or the tables of the game's side.
    Memory,
    /// The render device made no texture, buffer or view of the sizes asked.
    Device,
}

/// A project's index in memory of ours, parsed.
pub struct IndexFile {
    /// Over `bytes`, which never move and are freed after it (the fields drop in order).
    index: Index<'static>,
    bytes: Bytes,
}

impl IndexFile {
    /// A copy of the file `bytes` (the resources' own, pinned for the caller's call only), when it is an index.
    pub fn copy_of(bytes: &[u8]) -> Result<IndexFile, Refused> {
        let own = Bytes::copy_of(bytes).ok_or(Refused::Memory)?;
        // SAFETY: the slice is the allocation `own` holds, which does not move when `own` does and lives until
        // this IndexFile is dropped; `index` is never handed out with a lifetime longer than a borrow of this.
        let kept: &'static [u8] = unsafe { own.forever() };
        let index = Index::parse(kept).map_err(Refused::File)?;
        Ok(IndexFile { index, bytes: own })
    }

    pub fn index(&self) -> &Index<'_> {
        &self.index
    }

    pub fn size(&self) -> usize {
        self.bytes.get().len()
    }
}

/// A bundle's bytes in memory of ours.
pub struct BundleFile(Bytes);

impl BundleFile {
    pub fn copy_of(bytes: &[u8]) -> Result<BundleFile, Refused> {
        Bytes::copy_of(bytes).map(BundleFile).ok_or(Refused::Memory)
    }
}

/// DXGI formats.
pub(super) const R32_UINT: u32 = 42;
const R32G32B32A32_UINT: u32 = 3;
const BC4_UNORM: u32 = 80;
const BC5_UNORM: u32 = 83;
/// D3D11_BIND_SHADER_RESOURCE.
pub(super) const SHADER_RESOURCE: u32 = 8;
/// D3D11_SRV_DIMENSION_BUFFER, _TEXTURE2D and _TEXTURE2DARRAY.
const VIEW_BUFFER: u32 = 1;
pub(super) const VIEW_TEXTURE2D: u32 = 4;
const VIEW_TEXTURE2D_ARRAY: u32 = 5;
/// The records a row of a table's texture holds (`baked_ao_resolve.ps` reads record `i` at `(i % ROW, i / ROW)`).
const ROW: u32 = 4096;

/// A D3D11_TEXTURE2D_DESC.
#[repr(C)]
pub(super) struct TextureDesc {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) mip_levels: u32,
    pub(super) array_size: u32,
    pub(super) format: u32,
    pub(super) sample_count: u32,
    pub(super) sample_quality: u32,
    pub(super) usage: u32,
    pub(super) bind: u32,
    pub(super) cpu_access: u32,
    pub(super) misc: u32,
}

/// A D3D11_BUFFER_DESC.
#[repr(C)]
struct BufferDesc {
    bytes: u32,
    usage: u32,
    bind: u32,
    cpu_access: u32,
    misc: u32,
    stride: u32,
}

/// A D3D11_SHADER_RESOURCE_VIEW_DESC: for a buffer the first element and how many, for a texture array the first
/// mip, the mips, the first slice and the slices.
#[repr(C)]
pub(super) struct ViewDesc {
    pub(super) format: u32,
    pub(super) dimension: u32,
    pub(super) words: [u32; 4],
}

/// A D3D11_BOX.
#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct Region {
    pub(super) left: u32,
    pub(super) top: u32,
    pub(super) front: u32,
    pub(super) right: u32,
    pub(super) bottom: u32,
    pub(super) back: u32,
}

/// A resource of ours on the render device with one view of the whole of it.
pub(super) struct Viewed {
    pub(super) view: Com,
    pub(super) resource: raw::HwResource,
}

impl Drop for Viewed {
    fn drop(&mut self) {
        // SAFETY: the reference the device's Create call gave.
        unsafe { raw::engine_d3d_resource_release(Some(self.resource)) };
    }
}

pub(super) fn viewed(device: NonNull<u8>, resource: Option<raw::HwResource>, made: u32, desc: &ViewDesc) -> Result<Viewed, Refused> {
    let resource = resource.filter(|_| succeeded(made)).ok_or(Refused::Device)?;
    let mut view = null_mut();
    // SAFETY: a shader-readable resource of this device and a whole view description of ours.
    let seen = unsafe { raw::engine_pane_srv(device.as_ptr().cast(), Some(resource), (&raw const *desc).cast(), &mut view) };
    match NonNull::new(view).filter(|_| succeeded(seen)) {
        Some(view) => Ok(Viewed { view: Com(view), resource }),
        None => {
            // SAFETY: the resource's one reference, with no view of it.
            unsafe { raw::engine_d3d_resource_release(Some(resource)) };
            Err(Refused::Device)
        }
    }
}

/// An empty array of `pages` pages (one at least) of `format`.
fn pages(device: NonNull<u8>, pages: u32, format: u32) -> Result<Viewed, Refused> {
    let slices = pages.max(1);
    let desc = TextureDesc { width: PAGE, height: PAGE, mip_levels: 1, array_size: slices, format, sample_count: 1, sample_quality: 0, usage: 0, bind: SHADER_RESOURCE, cpu_access: 0, misc: 0 };
    let mut resource = None;
    // SAFETY: the render device's ID3D11Device on the render thread, a whole D3D11_TEXTURE2D_DESC of ours, no
    // initial data, one output slot.
    let made = unsafe { raw::engine_device_create_texture2d(device.as_ptr().cast(), (&raw const desc).cast(), null(), &mut resource) };
    viewed(device, resource, made, &ViewDesc { format, dimension: VIEW_TEXTURE2D_ARRAY, words: [0, 1, 0, slices] })
}

/// An empty texture of `records` records of four words (one row at least), [`ROW`] a row.
fn rows(device: NonNull<u8>, records: u32) -> Result<Viewed, Refused> {
    let format = R32G32B32A32_UINT;
    let desc = TextureDesc { width: ROW, height: records.div_ceil(ROW).max(1), mip_levels: 1, array_size: 1, format, sample_count: 1, sample_quality: 0, usage: 0, bind: SHADER_RESOURCE, cpu_access: 0, misc: 0 };
    let mut resource = None;
    // SAFETY: as `pages`.
    let made = unsafe { raw::engine_device_create_texture2d(device.as_ptr().cast(), (&raw const desc).cast(), null(), &mut resource) };
    viewed(device, resource, made, &ViewDesc { format, dimension: VIEW_TEXTURE2D, words: [0, 1, 0, 0] })
}

/// An empty buffer of `records` records (one at least) of `format` (`size` bytes each).
pub(super) fn table(device: NonNull<u8>, records: u32, format: u32, size: u32) -> Result<Viewed, Refused> {
    let records = records.max(1);
    let desc = BufferDesc { bytes: records.checked_mul(size).ok_or(Refused::Device)?, usage: 0, bind: SHADER_RESOURCE, cpu_access: 0, misc: 0, stride: 0 };
    let mut resource = None;
    // SAFETY: as `pages`, a whole D3D11_BUFFER_DESC.
    let made = unsafe { raw::engine_device_create_buffer(device.as_ptr().cast(), (&raw const desc).cast(), null(), &mut resource) };
    viewed(device, resource, made, &ViewDesc { format, dimension: VIEW_BUFFER, words: [0, records, 0, 0] })
}

/// Writes whole rows of `data` into `region` of a resource of ours that holds it.
pub(super) fn update(context: raw::ImmediateContext, resource: raw::HwResource, slice: u32, region: Region, data: &[u8], row: u32) {
    // SAFETY: our resource on its device's immediate context, on the render thread; the region is inside it
    // (the callers checked), the data whole rows of it, read before the call returns.
    unsafe {
        raw::engine_context_update_subresource(Some(context), Some(resource), slice, (&raw const region).cast(), data.as_ptr().cast(), row, data.len() as u32);
    }
}

/// A typed array in memory of the multithreaded allocator, zeroed.
pub(super) struct Array<T: Copy> {
    bytes: Bytes,
    len: usize,
    kind: core::marker::PhantomData<T>,
}

impl<T: Copy> Array<T> {
    /// `len` zeroed values; only for types every bit pattern of zero is a value of (numbers, raw addresses,
    /// `Option` of a non-zero, an enum of a set representation whose first variant holds nothing).
    pub(super) fn zeroed(len: usize) -> Option<Self> {
        let mut bytes = Bytes::allocate(len.max(1).checked_mul(core::mem::size_of::<T>())?)?;
        bytes.get_mut().fill(0);
        Some(Self { bytes, len, kind: core::marker::PhantomData })
    }

    /// Twice as long, the new half zeroed; false without the memory.
    pub(super) fn grow(&mut self) -> bool {
        let Some(mut grown) = Self::zeroed(self.len * 2) else { return false };
        grown.get_mut()[..self.len].copy_from_slice(self.get());
        *self = grown;
        true
    }

    pub(super) fn get(&self) -> &[T] {
        // SAFETY: `len` values of T in the allocation (the multithreaded allocator aligns to 8 at least, the most
        // any type here asks), every one written (zeroed at the start).
        unsafe { core::slice::from_raw_parts(self.bytes.get().as_ptr().cast(), self.len) }
    }

    /// The values' bytes.
    pub(super) fn raw(&self) -> &[u8] {
        self.bytes.get()
    }

    pub(super) fn get_mut(&mut self) -> &mut [T] {
        // SAFETY: as `get`, and ours alone by the borrow.
        unsafe { core::slice::from_raw_parts_mut(self.bytes.get_mut().as_mut_ptr().cast(), self.len) }
    }
}

/// A surface of a block as the game needs it once the bundle is gone.
#[derive(Clone, Copy)]
#[repr(C)]
struct SurfaceInfo {
    triangles: u32,
    place: u16,
    lod: u8,
    unused: u8,
}

/// A block of the index as the game keeps it.
#[derive(Clone, Copy)]
#[repr(C)]
struct BlockInfo {
    visual: u32,
    /// The first of its surfaces in the map's list, and how many.
    surfaces: u32,
    count: u32,
}

/// The draws' table `baked_draw_026g.asm` reads: the context, the view bound at the buffer slot, and the entries
/// (a surface instance's address, its view). [`SLOTS`] slots and one entry more, an instance in its slot's entry
/// or the next.
#[repr(C)]
struct DrawsHead {
    context: *mut c_void,
    bound: *mut c_void,
}

const SLOT_BITS: u32 = 14;
const SLOTS: usize = 1 << SLOT_BITS;
const ENTRY: usize = 8;
const DRAWS_LEN: usize = core::mem::size_of::<DrawsHead>() + (SLOTS + 1) * ENTRY;
/// The pixel shader's buffer slot of the triangle records' window (`t126`, the pack surface-id's).
const BUFFER_SLOT: u32 = 126;

/// The draws' table, alive for the process once made: the assembly reads it without a lock, so it is never freed,
/// and only the render thread (which alone runs that assembly) writes it.
struct Draws {
    memory: Bytes,
    /// The context the table's head holds, as the game's calls take it.
    context: Option<raw::ImmediateContext>,
    /// Whether an instance was entered since all were forgotten.
    entered: bool,
}

// SAFETY: memory of the multithreaded allocator; reached by the render thread alone (the static's lock hands it
// out, and the published address is read by that thread's own code).
unsafe impl Send for Draws {}

impl Draws {
    fn make() -> Option<Self> {
        let mut memory = Bytes::allocate(DRAWS_LEN)?;
        memory.get_mut().fill(0);
        Some(Self { memory, context: None, entered: false })
    }

    fn head(&mut self) -> &mut DrawsHead {
        // SAFETY: the allocation starts with a DrawsHead (two pointers, any bits a value), aligned by the allocator.
        unsafe { &mut *self.memory.get_mut().as_mut_ptr().cast::<DrawsHead>() }
    }

    fn entries(&mut self) -> &mut [[u32; 2]] {
        let head = core::mem::size_of::<DrawsHead>();
        // SAFETY: the SLOTS + 1 entries of two u32 after the head, inside the allocation.
        unsafe { core::slice::from_raw_parts_mut(self.memory.get_mut().as_mut_ptr().add(head).cast(), SLOTS + 1) }
    }

    fn slot(instance: u32) -> usize {
        // The multiplier is 2^32 over the golden ratio, 0x9E37 and 0x79B1 (the assembly's one constant).
        (instance.wrapping_mul(0x9E37 << 16 | 0x79B1) >> (32 - SLOT_BITS)) as usize
    }

    /// Enters `instance` with `view`: in its slot's entry when free or its own, else the next (whoever was there
    /// comes to the handler again at its next draw).
    fn enter(&mut self, instance: u32, view: *mut c_void) {
        let slot = Self::slot(instance);
        let entries = self.entries();
        let at = if entries[slot][0] == 0 || entries[slot][0] == instance { slot } else { slot + 1 };
        entries[at] = [instance, view as u32];
        self.entered = true;
    }

    /// Forgets one instance.
    fn leave(&mut self, instance: u32) {
        let slot = Self::slot(instance);
        for entry in &mut self.entries()[slot..slot + 2] {
            if entry[0] == instance {
                *entry = [0, 0];
            }
        }
    }

    /// Forgets every instance.
    fn forget(&mut self) {
        if core::mem::take(&mut self.entered) {
            self.entries().fill([0, 0]);
        }
    }

    /// Binds `view` at the buffer slot unless it is the one bound.
    fn bind(&mut self, view: *mut c_void) {
        let context = self.context;
        let head = self.head();
        if head.bound == view || context.is_none() {
            return;
        }
        head.bound = view;
        // SAFETY: the render thread's immediate context (set by `Surface::drawing` from the render device's), one
        // slot, a view of ours alive or none.
        unsafe { raw::engine_context_ps_set_shader_resources(context, BUFFER_SLOT, 1, &raw const head.bound) };
    }
}

/// What the assembly reads: the table's address, 0 while it is to leave the slot as it is.
#[repr(C)]
struct DrawBinding {
    published: AtomicU32,
    draws: Lock<Option<Draws>>,
}

#[unsafe(no_mangle)]
static SRP_BAKED_DRAW: DrawBinding = DrawBinding { published: AtomicU32::new(0), draws: Lock::new(None) };

/// A render visual that is not among the bake's occluders.
const NOT_BAKED: u32 = 0;
/// One that is, and has no texels.
const NO_BLOCK: u32 = u32::MAX;

/// A drawn static model that is one of the bake's occluders: where its surface records are, and each one's view.
#[derive(Clone, Copy)]
#[repr(C)]
struct Model {
    /// The instance's address; 0 an empty entry.
    instance: u32,
    /// Its first surface record's address.
    records: u32,
    /// The first of its records' windows in `Surface::by_record`, one for each record.
    first: u32,
    count: u32,
}

/// A map's surface on the render device, whole.
pub struct Surface {
    fine: Viewed,
    blocked: Viewed,
    sky: Viewed,
    triangles: Viewed,
    charts: Viewed,
    tiles: Viewed,
    /// A view of the triangle table for each surface of each block (null: a surface with no triangle).
    windows: Array<*mut c_void>,
    surfaces: Array<SurfaceInfo>,
    blocks: Array<BlockInfo>,
    /// What the bake has of each render visual: [`NOT_BAKED`], [`NO_BLOCK`] or its block + 1.
    visuals: Array<u32>,
    /// Windows as long as any mesh, each of one record: [`BAKED`], [`MOVER`], [`FIRST_PERSON`], [`ABSENT`]. A longer
    /// mesh's triangles past the end read 0, a draw without a model, which is shaded as [`BAKED`] and [`MOVER`] are.
    occluder: Viewed,
    mover: Viewed,
    first_person: Viewed,
    absent: Viewed,
    /// The drawn models that are occluders of the bake, by their instance's address (open addressing, a power of two).
    models: Array<Model>,
    /// The drawn models' records' windows (indices into `windows` + 1, [`BAKED`]: `occluder`, or [`ABSENT`]:
    /// `absent`), a model's after another's.
    by_record: Array<u32>,
    by_record_used: u32,
    spacing: f32,
    /// The bake's rule of distance: how near a face closes its direction, how far it leaves it open.
    distances: [f32; 2],
    /// The digest of the geometry the index was baked from.
    geometry: [u8; 16],
    /// The pages' and the tables' bytes of video memory.
    video: u64,
    /// The ID3D11Device that made it all, compared with the render device's before each use.
    device: NonNull<u8>,
}

// SAFETY: Direct3D 11's device objects are free-threaded; the views are bound, the tables written and the windows
// released on the render thread alone (every method takes the render thread's context).
unsafe impl Send for Surface {}

impl Drop for Surface {
    fn drop(&mut self) {
        for &view in self.windows.get() {
            if !view.is_null() {
                // SAFETY: the reference CreateShaderResourceView gave for this window.
                unsafe { raw::engine_dxgi_release(view) };
            }
        }
    }
}

/// A map's surface being loaded from its bundles.
pub struct Loading {
    surface: Surface,
    index: IndexFile,
    /// Each block's bases in the map's tables: the counts of the blocks before it.
    bases: Array<Counts>,
    /// Room for one block's largest table.
    scratch: Bytes,
    /// The bundle to feed and the next block of the index to look at for it.
    bundle: u32,
    cursor: u32,
}

/// What [`Loading::feed`] came to.
pub enum Fed {
    /// A block of this many bytes went; the bundle may have more: feed it again.
    More(usize),
    /// The bundle is done; the next one is wanted.
    Bundle,
    /// The render device is no longer the one that made the pages.
    Lost,
    Refused(Refused),
}

impl Loading {
    /// Makes the pages and the tables for `index`, empty; on the render thread.
    pub fn begin(_: &Context<'_>, index: IndexFile) -> Result<Loading, Refused> {
        let (device, context) = device().ok_or(Refused::Device)?;
        let view = index.index();
        let totals = view.totals();
        let blocks = view.blocks().len();
        let mut bases = Array::<Counts>::zeroed(blocks).ok_or(Refused::Memory)?;
        let mut infos = Array::<BlockInfo>::zeroed(blocks).ok_or(Refused::Memory)?;
        let mut visuals = Array::<u32>::zeroed(view.visuals as usize).ok_or(Refused::Memory)?;
        let mut occluders = 0usize;
        for (visual, slot) in visuals.get_mut().iter_mut().enumerate() {
            if view.occludes(visual as u32) {
                *slot = NO_BLOCK;
                occluders += 1;
            }
        }
        let (mut sum, mut largest) = (Counts::default(), 0usize);
        for (at, entry) in view.blocks().enumerate() {
            bases.get_mut()[at] = sum;
            infos.get_mut()[at] = BlockInfo { visual: entry.visual, surfaces: sum.surfaces, count: entry.counts.surfaces };
            // A block's visual is one of the index's occluders (`Index::parse`); one block a visual.
            let slot = &mut visuals.get_mut()[entry.visual as usize];
            if *slot != NO_BLOCK {
                return Err(Refused::Block);
            }
            *slot = at as u32 + 1;
            largest = largest.max(entry.counts.triangles as usize * 4).max(entry.counts.charts as usize * 16).max(entry.counts.tiles as usize * 16);
            sum = sum.and(entry.counts).ok_or(Refused::Block)?;
        }
        let models = (occluders.max(1) * 2).next_power_of_two();
        let surface = Surface {
            fine: pages(device, view.fine_pages, BC4_UNORM)?,
            blocked: pages(device, view.coarse_pages, BC5_UNORM)?,
            sky: pages(device, view.coarse_pages, BC4_UNORM)?,
            triangles: table(device, totals.triangles, R32_UINT, 4)?,
            charts: rows(device, totals.charts)?,
            tiles: rows(device, totals.tiles)?,
            windows: Array::zeroed(totals.surfaces as usize).ok_or(Refused::Memory)?,
            surfaces: Array::zeroed(totals.surfaces as usize).ok_or(Refused::Memory)?,
            blocks: infos,
            visuals,
            occluder: table(device, MOST_TRIANGLES, R32_UINT, 4)?,
            mover: table(device, MOST_TRIANGLES, R32_UINT, 4)?,
            first_person: table(device, MOST_TRIANGLES, R32_UINT, 4)?,
            absent: table(device, MOST_TRIANGLES, R32_UINT, 4)?,
            models: Array::zeroed(models).ok_or(Refused::Memory)?,
            by_record: Array::zeroed(occluders.max(1) * 8).ok_or(Refused::Memory)?,
            by_record_used: 0,
            spacing: view.spacing,
            distances: [view.full, view.reach],
            geometry: view.geometry,
            video: {
                let page = u64::from(PAGE) * u64::from(PAGE);
                // BC4 is half a byte a texel, BC5 one.
                u64::from(view.fine_pages.max(1)) * page / 2
                    + u64::from(view.coarse_pages.max(1)) * (page + page / 2)
                    + u64::from(totals.triangles) * 4
                    + (u64::from(totals.charts) + u64::from(totals.tiles)) * 16
                    + 4 * u64::from(MOST_TRIANGLES) * 4
            },
            device,
        };
        let mut scratch = Bytes::allocate(largest.max(MOST_TRIANGLES as usize * 4)).ok_or(Refused::Memory)?;
        let marks = &mut scratch.get_mut()[..MOST_TRIANGLES as usize * 4];
        for (window, record) in [(&surface.occluder, BAKED), (&surface.mover, MOVER), (&surface.first_person, FIRST_PERSON), (&surface.absent, ABSENT)] {
            marks.as_chunks_mut::<4>().0.fill(record.to_le_bytes());
            update(context, window.resource, 0, Region { left: 0, top: 0, front: 0, right: marks.len() as u32, bottom: 1, back: 1 }, marks, marks.len() as u32);
        }
        Ok(Loading { surface, index, bases, scratch, bundle: 0, cursor: 0 })
    }

    /// The bundle wanted next: its number in the index and its id; none when every bundle was fed.
    pub fn wanted(&self) -> Option<(u32, ao_grid::surface::Id)> {
        self.index.index().bundles().nth(self.bundle as usize).map(|bundle| (self.bundle, bundle.id))
    }

    /// How many bundles are left, the one being fed with them.
    pub fn left(&self) -> u32 {
        self.index.index().bundles().len() as u32 - self.bundle
    }

    /// The bytes it holds in the game's memory: the index and the scratch.
    pub fn held(&self) -> usize {
        self.index.size() + self.scratch.get().len()
    }

    /// The whole surface, once no bundle is wanted.
    pub fn finish(self) -> Surface {
        self.surface
    }

    /// Writes `data`, records of four words, into a table's texture from record `first` on, a row's part at a time.
    fn records(context: raw::ImmediateContext, resource: raw::HwResource, first: u32, data: &[u8]) {
        let (mut at, mut left) = (first, data);
        while !left.is_empty() {
            let (row, column) = (at / ROW, at % ROW);
            let count = ((ROW - column) as usize).min(left.len() / 16);
            let (now, later) = left.split_at(count * 16);
            update(context, resource, 0, Region { left: column, top: row, front: 0, right: column + count as u32, bottom: row + 1, back: 1 }, now, now.len() as u32);
            at += count as u32;
            left = later;
        }
    }

    /// One block of the bundle `file` (the wanted one) goes to the device; on the render thread.
    pub fn feed(&mut self, _: &Context<'_>, file: &BundleFile) -> Fed {
        let Some((device, context)) = device().filter(|(device, _)| *device == self.surface.device) else { return Fed::Lost };
        let index = self.index.index;
        let next = index.blocks().enumerate().skip(self.cursor as usize).find(|(_, entry)| entry.bundle == self.bundle);
        let Some((at, entry)) = next else {
            self.bundle += 1;
            self.cursor = 0;
            return Fed::Bundle;
        };
        self.cursor = at as u32 + 1;
        match self.block(device, context, file, at, &entry, index.fine_pages, index.coarse_pages) {
            Ok(bytes) => Fed::More(bytes),
            Err(refused) => Fed::Refused(refused),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn block(&mut self, device: NonNull<u8>, context: raw::ImmediateContext, file: &BundleFile, at: usize, entry: &BlockEntry, fine_pages: u32, coarse_pages: u32) -> Result<usize, Refused> {
        let block = block_at(file.0.get(), entry.offset).map_err(Refused::File)?;
        let bytes = block.sizes.len().unwrap_or(0);
        if block.sizes.counts() != entry.counts {
            return Err(Refused::Block);
        }
        let base = self.bases.get()[at];
        // The images, each inside one page at a place of whole packed blocks.
        let image = |place: ao_grid::surface::Place, size: [u16; 2], pages: u32| {
            let inside = place.page < pages && (0..2).all(|axis| place.at[axis] % 4 == 0 && place.at[axis] + u32::from(size[axis]) <= PAGE);
            inside.then_some(Region { left: place.at[0], top: place.at[1], front: 0, right: place.at[0] + u32::from(size[0]), bottom: place.at[1] + u32::from(size[1]), back: 1 })
        };
        if block.sizes.fine[0] > 0 && block.sizes.fine[1] > 0 {
            let region = image(entry.fine, block.sizes.fine, fine_pages).ok_or(Refused::Block)?;
            update(context, self.surface.fine.resource, entry.fine.page, region, block.fine, u32::from(block.sizes.fine[0]) / 4 * 8);
        }
        if block.sizes.coarse[0] > 0 && block.sizes.coarse[1] > 0 {
            let region = image(entry.coarse, block.sizes.coarse, coarse_pages).ok_or(Refused::Block)?;
            let row = u32::from(block.sizes.coarse[0]) / 4;
            update(context, self.surface.blocked.resource, entry.coarse.page, region, block.blocked, row * 16);
            update(context, self.surface.sky.resource, entry.coarse.page, region, block.sky, row * 8);
        }
        // The tables: the block's records counted from the map's.
        let span = |first: u32, count: u32, size: u32| Region { left: first * size, top: 0, front: 0, right: (first + count) * size, bottom: 1, back: 1 };
        let scratch = self.scratch.get_mut();
        fn write(scratch: &mut [u8], words: impl Iterator<Item = u32>) -> usize {
            let mut len = 0;
            for word in words {
                scratch[len..len + 4].copy_from_slice(&word.to_le_bytes());
                len += 4;
            }
            len
        }
        if entry.counts.triangles > 0 {
            let len = write(scratch, block.triangles().map(|record| if record == BAKED { BAKED } else { record + base.charts }));
            update(context, self.surface.triangles.resource, 0, span(base.triangles, entry.counts.triangles, 4), &scratch[..len], len as u32);
        }
        if entry.counts.charts > 0 {
            let mut sound = true;
            let placed = block.charts().map(|chart| chart.placed(entry.fine, entry.coarse, base.tiles));
            let len = write(scratch, placed.flat_map(|chart| {
                sound &= chart.is_some();
                chart.map_or([0; 4], Chart::words)
            }));
            if !sound {
                return Err(Refused::Block);
            }
            Self::records(context, self.surface.charts.resource, base.charts, &scratch[..len]);
        }
        if entry.counts.tiles > 0 {
            let mut sound = true;
            let moved = block.tiles().map(|tile| tile.moved(entry.fine, entry.coarse));
            let len = write(scratch, moved.flat_map(|tile| {
                sound &= tile.is_some();
                tile.map_or([0; 4], Tile::words)
            }));
            if !sound {
                return Err(Refused::Block);
            }
            Self::records(context, self.surface.tiles.resource, base.tiles, &scratch[..len]);
        }
        // The surfaces: what the game checks a drawn model against, and each one's window of the triangle table.
        let mut first = base.triangles;
        for (surface, to) in block.surfaces().zip(base.surfaces as usize..) {
            self.surface.surfaces.get_mut()[to] = SurfaceInfo { triangles: surface.triangles, place: surface.place, lod: surface.lod, unused: 0 };
            if surface.triangles > 0 {
                let desc = ViewDesc { format: R32_UINT, dimension: VIEW_BUFFER, words: [first, surface.triangles, 0, 0] };
                let mut view = null_mut();
                // SAFETY: the triangle table of this device and a view of a part of it that is inside it (the
                // index's sums are the table's size).
                let made = unsafe { raw::engine_pane_srv(device.as_ptr().cast(), Some(self.surface.triangles.resource), (&raw const desc).cast(), &mut view) };
                if view.is_null() || !succeeded(made) {
                    return Err(Refused::Device);
                }
                self.surface.windows.get_mut()[to] = view;
            }
            first += surface.triangles;
        }
        Ok(bytes)
    }
}

/// The resolve's constant and its texture slots (`baked_ao_resolve.ps`: `t44` the id target, then the charts'
/// and the tiles' tables, the fine pages, the blocked directions', the sky's).
const LATTICE: &core::ffi::CStr = c"baked_ao_lattice";
const RESOLVE_SLOT: u32 = 44;
const RESOLVE_VIEWS: usize = 6;

struct Host(raw::ConstantHost);

// SAFETY: as vostok::baked_ao's hosts: alive for the process, written by the render thread alone.
unsafe impl Send for Host {}

static HOST: Lock<Option<Host>> = Lock::new(None);

/// Registers the resolve's constant at `stage_lights.constructed`.
pub fn register_hosts(ctx: &Context<'_>) {
    let host = register_constant(LATTICE).map(Host);
    HOST.with(ctx.thread(), |slot| *slot = host);
}

/// The project a surface's render visuals are looked up in: only on the render thread while the patch's state says
/// the project is alive (the caller holds that state's lock).
#[derive(Clone, Copy)]
pub struct ProjectVisuals(raw::SimpleGameProject);

// SAFETY: an address; read through only under the rule above.
unsafe impl Send for ProjectVisuals {}

impl ProjectVisuals {
    pub(crate) fn of(project: raw::SimpleGameProject) -> Self {
        Self(project)
    }

    /// The model instance of its visual `visual`.
    ///
    /// # Safety
    /// The project is alive, on the render thread, and has as many visuals.
    pub(super) unsafe fn instance(self, visual: u32) -> Option<raw::ModelInstance> {
        // SAFETY: the caller's.
        unsafe { self.0.visuals()?.at(visual as usize).model()?.render_instance().instance() }
    }
}

/// What a drawn surface instance came to.
pub enum Drawn {
    /// Entered in the draws' table.
    Entered,
    /// Entered as [`ABSENT`]: its model is the project's render visual of this number, but not the baked one.
    OtherModel(u32),
    /// Entered as [`MOVER`]: no window for a person's own record.
    NoPerson(Refused),
    /// Not entered: no memory for its model's windows.
    Refused(Refused),
}

impl Surface {
    /// Its bytes of video memory: the pages and the tables.
    pub fn bytes(&self) -> u64 {
        self.video
    }

    /// The digest of the geometry it was baked from: the map's grids must be of the same.
    pub fn geometry(&self) -> [u8; 16] {
        self.geometry
    }

    pub fn usable(&self, _: &Context<'_>) -> bool {
        device().is_some_and(|(device, _)| device == self.device)
    }

    /// Whether the project's render visuals are the baked ones: as many, each block's at its position.
    pub fn of_project(index: &Index<'_>, project: ProjectVisuals) -> bool {
        // SAFETY: the project is alive (the caller's rule); its visuals are `visual_count` records.
        unsafe {
            if project.0.visual_count().read() != index.visuals {
                return false;
            }
            let Some(visuals) = project.0.visuals() else { return index.visuals == 0 };
            index.blocks().all(|block| {
                // A render visual's transform is a row-vector 4 x 4: its position the last row's first three.
                let transform = visuals.at(block.visual as usize).transform();
                (0..3).all(|axis| read(transform.add(12 + axis)).to_bits() == block.position[axis].to_bits())
            })
        }
    }

    /// The bake's rule of distance: how near a face closes its direction, how far it leaves it open.
    pub(super) fn distances(&self) -> [f32; 2] {
        self.distances
    }

    /// How many render visuals the project has.
    pub(super) fn visuals(&self) -> u32 {
        self.visuals.get().len() as u32
    }

    /// Whether the project's visual `visual` is one of the bake's occluders.
    pub(super) fn occludes(&self, visual: u32) -> bool {
        self.visuals.get()[visual as usize] != NOT_BAKED
    }

    /// The project's visual `model` is the instance of.
    ///
    /// # Safety
    /// The project is alive, on the render thread.
    unsafe fn visual(&self, project: ProjectVisuals, model: raw::ModelInstance) -> Option<u32> {
        // SAFETY: the caller's; `of_project` saw as many visuals as the index has.
        (0..self.visuals()).find(|&at| unsafe { project.instance(at) }.is_some_and(|instance| instance.address() == model.address()))
    }

    /// Whether `model` is one of the bake's occluders.
    ///
    /// # Safety
    /// As `visual`.
    pub(super) unsafe fn has(&self, project: ProjectVisuals, model: raw::ModelInstance) -> bool {
        // SAFETY: the caller's.
        unsafe { self.visual(project, model) }.is_some_and(|visual| self.occludes(visual))
    }

    /// The first person's models are drawn next (`gbuffer.targets_set`): all of them write [`FIRST_PERSON`].
    pub fn drawing(&self, ctx: &Context<'_>) -> bool {
        let Some((_, context)) = device().filter(|(device, _)| *device == self.device) else { return false };
        SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
            if slot.is_none() {
                *slot = Draws::make();
            }
            let Some(draws) = slot.as_mut() else { return false };
            draws.context = Some(context);
            draws.head().context = context.address() as *mut c_void;
            SRP_BAKED_DRAW.published.store(0, Ordering::Release);
            draws.bind(self.first_person.view.0.as_ptr());
            true
        })
    }

    /// `gbuffer.draw` for a surface instance the draws' table does not hold: finds its window and enters it.
    pub fn drawn(&mut self, ctx: &Context<'_>, project: ProjectVisuals, movers: Option<&mut Movers>) -> Drawn {
        // SAFETY: the site's EDX is the surface instance render_models is drawing (0x1777E2), alive for the draw.
        let Some(record) = (unsafe { raw::site::gbuffer_draw::surface(ctx) }) else { return Drawn::Entered };
        let (view, drawn) = match self.window(ctx, record, project, movers) {
            Ok(found) => found,
            Err(refused) => return Drawn::Refused(refused),
        };
        SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
            if let Some(draws) = slot.as_mut() {
                draws.enter(record.address(), view);
                draws.bind(view);
            }
        });
        drawn
    }

    /// The view for a drawn surface record, and what it came to.
    fn window(&mut self, ctx: &Context<'_>, record: raw::RenderSurfaceInstance, project: ProjectVisuals, mut movers: Option<&mut Movers>) -> Result<(*mut c_void, Drawn), Refused> {
        let mover = self.mover.view.0.as_ptr();
        // SAFETY: a surface record being drawn: its model instance is alive, and when its vtable is the static
        // instance's, so are its original, its records and its levels' lists (assign_original 0x16ED80 made
        // them before the instance was added to a scene).
        unsafe {
            let Some(model) = record.model() else { return Ok((mover, Drawn::Entered)) };
            if let Some(movers) = movers.as_mut() {
                match movers.window(ctx, model) {
                    Ok(Some(view)) => return Ok((view, Drawn::Entered)),
                    Ok(None) => {}
                    Err(refused) => return Ok((mover, Drawn::NoPerson(refused))),
                }
            }
            if model.vtable().read() != raw::image::STATIC_INSTANCE_VTABLE || movers.is_some_and(|movers| movers.knows(model.address())) {
                return Ok((mover, Drawn::Entered));
            }
            let (found, drawn) = match self.model(model.address()) {
                Some(found) => (found, Drawn::Entered),
                None => match self.resolve(model, project)? {
                    Some(found) => found,
                    None => return Ok((mover, Drawn::Entered)),
                },
            };
            let at = record.address().wrapping_sub(found.records) / raw::RenderSurfaceInstance::SIZE as u32;
            // A record outside its model's own is none the bake can know.
            let window = if at < found.count { self.by_record.get()[(found.first + at) as usize] } else { ABSENT };
            let view = match window {
                BAKED => self.occluder.view.0.as_ptr(),
                ABSENT => self.absent.view.0.as_ptr(),
                window => self.windows.get()[window as usize - 1],
            };
            Ok((view, drawn))
        }
    }

    fn model(&self, instance: u32) -> Option<Model> {
        let models = self.models.get();
        let mask = models.len() - 1;
        let mut at = Draws::slot(instance) & mask;
        loop {
            match models[at] {
                Model { instance: 0, .. } => return None,
                found if found.instance == instance => return Some(found),
                _ => at = (at + 1) & mask,
            }
        }
    }

    /// The render visual `model` is of, if it is one of the bake's occluders: its records' views worked out and kept,
    /// all of them [`ABSENT`] when it is not the baked model.
    ///
    /// # Safety
    /// `model` is a static instance being drawn; the project is alive.
    unsafe fn resolve(&mut self, model: raw::ModelInstance, project: ProjectVisuals) -> Result<Option<(Model, Drawn)>, Refused> {
        // SAFETY: the caller's.
        unsafe {
            // Its block's surfaces; an occluder without a block has none.
            let Some(visual) = self.visual(project, model) else { return Ok(None) };
            let baked = match self.visuals.get()[visual as usize] {
                NOT_BAKED => return Ok(None),
                NO_BLOCK => 0..0,
                block => {
                    let info = self.blocks.get()[block as usize - 1];
                    info.surfaces..info.surfaces + info.count
                }
            };
            let instance = model.static_render();
            // Without records nothing of it is drawn.
            let Some(records) = instance.surfaces() else { return Ok(None) };
            let record_count = u32::from(instance.surface_count().read());
            let first = self.by_record_used;
            while (first + record_count) as usize > self.by_record.get().len() {
                if !self.by_record.grow() {
                    return Err(Refused::Memory);
                }
            }
            let slots = &mut self.by_record.get_mut()[first as usize..(first + record_count) as usize];
            // What the block does not name of the model (its masked cards, at every level) occludes in the bake too.
            slots.fill(BAKED);
            let same = baked.into_iter().all(|surface| match baked_record(instance, records, record_count, self.surfaces.get()[surface as usize]) {
                Some(at) => {
                    // A record two levels share keeps the first level's window: the same mesh, the same texels.
                    if slots[at] == BAKED {
                        slots[at] = surface + 1;
                    }
                    true
                }
                None => false,
            });
            if !same {
                slots.fill(ABSENT);
            }
            self.by_record_used = first + record_count;
            let found = Model { instance: model.address(), records: records.address(), first, count: record_count };
            let models = self.models.get_mut();
            let mask = models.len() - 1;
            let mut at = Draws::slot(found.instance) & mask;
            while models[at].instance != 0 {
                at = (at + 1) & mask;
            }
            models[at] = found;
            Ok(Some((found, if same { Drawn::Entered } else { Drawn::OtherModel(visual) })))
        }
    }

    /// The resolve's program is bound: it gets the id target, the tables, the pages and the lattice.
    /// `scene`: false in the glass layer's run, whose pixels' records are of what is behind the pane.
    pub fn shade(&self, ctx: &Context<'_>, id: &IdTarget, scene: bool) {
        let Some((_, context)) = device().filter(|(device, _)| *device == self.device) else { return };
        let views: [*mut c_void; RESOLVE_VIEWS] =
            [id.view.0.as_ptr(), self.charts.view.0.as_ptr(), self.tiles.view.0.as_ptr(), self.fine.view.0.as_ptr(), self.blocked.view.0.as_ptr(), self.sky.view.0.as_ptr()];
        // SAFETY: the render thread's immediate context; retained views of this device.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(context), RESOLVE_SLOT, RESOLVE_VIEWS as u32, views.as_ptr()) };
        let side = self.spacing * ao_grid::surface::TILE as f32;
        if let Some(host) = HOST.with(ctx.thread(), |slot| slot.as_ref().map(|host| host.0)) {
            constant(host, [self.spacing, side, f32::from(u8::from(scene)), 0.0]);
        }
    }
}

/// The place among a model's `count` records of the one the bake's surface `baked` is of: the level's list has the
/// surface's place, and the record there is a mesh of as many triangles. None when the model is another.
///
/// # Safety
/// `instance` is a static instance being drawn, `records` its records.
unsafe fn baked_record(instance: raw::StaticRenderModelInstance, records: raw::RenderSurfaceInstance, count: u32, baked: SurfaceInfo) -> Option<usize> {
    // SAFETY: the caller's: its original and its levels' lists live as long as it.
    unsafe {
        let lods = instance.original()?.lods()?;
        let list = match baked.lod {
            0 => lods.list0(),
            1 => lods.list1(),
            2 => lods.list2(),
            _ => return None,
        };
        if list.is_null() || u16::from(read(lods.counts().add(usize::from(baked.lod)))) <= baked.place {
            return None;
        }
        let at = u32::from(read(list.add(usize::from(baked.place))));
        (at < count && mesh_triangles(records.at(at as usize)) == baked.triangles).then_some(at as usize)
    }
}

/// How many triangles a drawn surface record's mesh has.
///
/// # Safety
/// `record` is a surface record of a live model.
pub(super) unsafe fn mesh_triangles(record: raw::RenderSurfaceInstance) -> u32 {
    // SAFETY: the caller's: its mesh is alive.
    unsafe { record.surface().map_or(0, |mesh| mesh.triangles().read()) }
}

/// Writes a constant where the bound program has it: after a technique's apply, on the render thread.
pub(super) fn constant(host: raw::ConstantHost, value: [f32; 4]) {
    // SAFETY: as vostok::baked_ao::constants: after the technique's apply, on the render thread.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        let bound = read(host.bound_program()) == read(backend.pixel_program_stamp()) && read(host.pixel_slot()) != u16::MAX && read(host.pixel_bytes()) == 16;
        if bound {
            raw::engine_set_ps_constant(Some(host), Some(backend), value.as_ptr());
        }
    }
}

/// After the resolve's draw: its views are off the context.
pub fn unbound(_: &Context<'_>) {
    let Some((_, context)) = device() else { return };
    let none: [*mut c_void; RESOLVE_VIEWS] = [null_mut(); RESOLVE_VIEWS];
    // SAFETY: the render thread's immediate context; empty slots.
    unsafe {
        raw::engine_context_ps_set_shader_resources(Some(context), RESOLVE_SLOT, RESOLVE_VIEWS as u32, none.as_ptr());
    }
}

/// `gbuffer.models_drawn` of the first person's models: nothing has a window bound, and the assembly binds each of the
/// world's its own.
pub fn first_person_drawn(ctx: &Context<'_>) {
    SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
        if let Some(draws) = slot.as_mut() {
            draws.bind(null_mut());
            SRP_BAKED_DRAW.published.store(draws.memory.get().as_ptr() as u32, Ordering::Release);
        }
    });
}

/// `gbuffer.models_drawn` of the world's models: nothing has a window bound.
pub fn world_drawn(ctx: &Context<'_>) {
    SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
        SRP_BAKED_DRAW.published.store(0, Ordering::Release);
        if let Some(draws) = slot.as_mut() {
            draws.bind(null_mut());
        }
    });
}

/// No baked surface is drawn (another scene's frame, a map without one, a surface let go): the assembly binds
/// nothing, the slot is empty and the table forgets every instance. On the render thread, before the surface's
/// windows are released.
pub fn not_drawing(ctx: &Context<'_>) {
    SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
        SRP_BAKED_DRAW.published.store(0, Ordering::Release);
        if let Some(draws) = slot.as_mut() {
            draws.bind(null_mut());
            draws.forget();
        }
    });
}

/// Views the draws' table holds are to be another's, or gone: it forgets every instance, and none is bound.
pub fn views_changed(ctx: &Context<'_>) {
    SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
        if let Some(draws) = slot.as_mut() {
            draws.bind(null_mut());
            draws.forget();
        }
    });
}

/// `model.added`: the surface records of a model that enters a scene may be where those of one that left were: what the
/// draws' table has of them is forgotten.
pub fn model_added(ctx: &Context<'_>) {
    // SAFETY: the site's ESI is add_model's model, which it holds a reference of, on the render thread.
    let Some((records, count)) = (unsafe { raw::site::model_added::model(ctx).and_then(|model| super::movers::records(model)) }) else { return };
    SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
        if let Some(draws) = slot.as_mut() {
            for at in 0..count {
                // SAFETY: one of the model's `count` records: its address alone.
                draws.leave(unsafe { records.at(at) }.address());
            }
        }
    });
}

/// The target the G-buffer pass writes each pixel's triangle record into: the patch's own, of the G-buffer's size.
pub struct IdTarget {
    target: raw::RenderTarget,
    view: Com,
    size: [u32; 2],
}

// SAFETY: made, bound and released on the render thread; the state that owns it only moves it between threads
// inside its lock, never uses it elsewhere.
unsafe impl Send for IdTarget {}

impl Drop for IdTarget {
    fn drop(&mut self) {
        // SAFETY: the resource manager that made the target takes it back, as new_rt's own release (0x162A53).
        unsafe {
            if let Some(manager) = raw::image::render_resources().manager() {
                let count = self.target.references();
                core::ptr::write(count, read(count).wrapping_sub(1));
                if read(count) == 0 {
                    raw::engine_release_render_target(Some(manager), Some(self.target));
                }
            }
        }
    }
}

impl IdTarget {
    /// A target of `size`, as render_size.rs makes its own (create_render_target as new_rt at 0x162A0E), R32_UINT.
    pub fn make(_: &Context<'_>, size: [u32; 2]) -> Option<Self> {
        let (device, _) = device()?;
        // SAFETY: the render resources' manager on the thread that makes the game's other targets; a colour
        // target (usage 1) with no name, initial texture, pool or multisampling.
        unsafe {
            let manager = raw::image::render_resources().manager()?;
            let target = raw::engine_create_render_target(Some(manager), null(), size[0], size[1], R32_UINT, 1, None, 0, 0, 0)?;
            let count = target.references();
            core::ptr::write(count, read(count).wrapping_add(1));
            let resource = target.texture().and_then(|texture| texture.hw_resource());
            let mut view = null_mut();
            let made = match resource {
                Some(resource) => raw::engine_pane_srv(device.as_ptr().cast(), Some(resource), null(), &mut view),
                None => u32::MAX,
            };
            match NonNull::new(view).filter(|_| succeeded(made) && read(target.view()) != 0) {
                Some(view) => Some(Self { target, view: Com(view), size }),
                None => {
                    core::ptr::write(count, read(count).wrapping_sub(1));
                    raw::engine_release_render_target(Some(manager), Some(target));
                    None
                }
            }
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// `gbuffer.targets_set`: cleared to "no texels" and set as the backend's fourth target for the models' draws.
    pub fn bind(&self, _: &Context<'_>) {
        let Some((_, context)) = device() else { return };
        let zero = [0.0f32; 4];
        // SAFETY: the render thread; our target's view on the immediate context, and the backend's fourth slot
        // with its changed byte, as set_render_targets (0x11B6B2..0x11B6C0) writes them.
        unsafe {
            let view = read(self.target.view());
            raw::engine_context_clear_render_target_view(Some(context), view as *mut c_void, zero.as_ptr());
            let Some(backend) = raw::image::backend_global().backend() else { return };
            core::ptr::write(backend.render_target3(), view);
            core::ptr::write(backend.render_target3_changed(), 1);
        }
    }
}

/// After the last models that record (`gbuffer.models_drawn` of the world's): the backend's fourth slot is empty
/// again, as `stage_gbuffer::execute` set it. What the stage draws next has programs with three outputs or
/// fewer, which would leave a bound fourth target undefined.
pub fn recorded(_: &Context<'_>) {
    // SAFETY: the render thread; the backend's fourth slot and its changed byte, as set_render_targets
    // (0x11B6B2..0x11B6C0) writes them for no target.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        core::ptr::write(backend.render_target3(), 0);
        core::ptr::write(backend.render_target3_changed(), 1);
    }
}

/// The size of the G-buffer's targets this frame: that of the texture behind the backend's first target, which
/// `stage_gbuffer::execute` has just set (`gbuffer.targets_set`).
pub fn frame_size(_: &Context<'_>) -> Option<[u32; 2]> {
    // SAFETY: the backend's first slot holds the view set_render_targets (0x11B666) wrote, an
    // ID3D11RenderTargetView of a 2D texture the game's target table keeps alive; GetResource gives a reference
    // of its texture, released here; the description is a whole D3D11_TEXTURE2D_DESC of ours.
    unsafe {
        let backend = raw::image::backend_global().backend()?;
        let view = read(backend.render_target0());
        if view == 0 {
            return None;
        }
        let mut resource = None;
        raw::engine_view_get_resource(view as *mut c_void, &mut resource);
        let resource = resource?;
        let mut desc = TextureDesc { width: 0, height: 0, mip_levels: 0, array_size: 0, format: 0, sample_count: 0, sample_quality: 0, usage: 0, bind: 0, cpu_access: 0, misc: 0 };
        raw::engine_texture2d_get_desc(Some(resource), (&raw mut desc).cast());
        raw::engine_d3d_resource_release(Some(resource));
        (desc.width > 0 && desc.height > 0).then_some([desc.width, desc.height])
    }
}

//! A map's baked occlusion grids in the game (patch 446, docs/notes/baked-ao.md): the file's bytes, the 3D
//! textures made of them, and what the one draw that reads them is given.
//!
//! The file (`ao-grid`) comes through the resources as raw data, on the thread that asked (the game's): its packed
//! bytes are copied into memory of the multithreaded allocator ([`GridFile`]), a few MiB. The render thread makes
//! a 3D texture of each of its four volumes (the near grid's open and directed volumes, over where players are,
//! and the far grid's, over every face of the map) and sends them layer by layer ([`Fill`]): one layer is
//! unpacked at a time into one layer's bytes, so the process never holds a volume whole. The textures are the
//! patch's own (CreateTexture3D, their default views), never resources of the game's managers.
//!
//! The draw is the occlusion stage's spatial filter with patch 240's technique 4 (`baked_ao_resolve.ps`). After
//! the technique is applied (`ssao.filter_applied`) [`shade`] gives the bound program the four textures at the
//! pixel shader's slots from [`SLOT`] (the pass's own textures take the first slots; the game's handler sends
//! only its list's non-zero entries, so a slot the list leaves empty keeps what the patch bound) and its
//! constants ([`NAMES`]); after the stage's draws [`unbound`] takes the textures off the context again, so they
//! are bound only while their map draws.

use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};

use ao_grid::{Layers, Layout, Map, Values, Volume};

use super::back_buffer::succeeded;
use super::context::Context;
use super::render_stage::register_host;
use super::world::read;
use super::Lock;
use crate::raw;

/// The pixel shader's texture slot the first volume is bound at, the others at the next three (`register(t40)` to
/// `t43` in baked_ao_resolve.ps). A program's textures are a list by slot of at most 64 (res_texture_list's
/// inline room, its constructor 0x3D8880: a program that names a higher slot stops the game at its compile), and
/// the technique's own take the first.
const SLOT: u32 = 40;
/// A map's volumes: the near grid's open and directed, the far grid's.
const VOLUMES: usize = 4;
/// The draw's constants: each volume's two ([`placed`]), in the volumes' order, and x what the occlusion target
/// holds for "open", y 1 when the map's bake is absent.
const NAMES: [&CStr; 2 * VOLUMES + 1] = [
    c"baked_ao_near", c"baked_ao_near_at", c"baked_ao_near_dir", c"baked_ao_near_dir_at",
    c"baked_ao_far", c"baked_ao_far_at", c"baked_ao_far_dir", c"baked_ao_far_dir_at",
    c"baked_ao_shade",
];
/// DXGI_FORMAT_R8_UNORM and DXGI_FORMAT_R8G8B8A8_UNORM.
const R8_UNORM: u32 = 61;
const R8G8B8A8_UNORM: u32 = 28;
/// D3D11_BIND_SHADER_RESOURCE.
const SHADER_RESOURCE: u32 = 8;

/// Bytes of the multithreaded allocator, freed when dropped.
pub(super) struct Bytes {
    at: NonNull<u8>,
    len: usize,
}

// SAFETY: memory of the game's multithreaded allocator, which any thread may allocate from and free to; the bytes
// are reached only through the one owner.
unsafe impl Send for Bytes {}

impl Bytes {
    pub(super) fn allocate(len: usize) -> Option<Bytes> {
        let size = u32::try_from(len).ok().filter(|&size| size != 0)?;
        // SAFETY: the game's MT allocation (ESI the size, the allocator object as make_save_descriptor gives it),
        // from any thread.
        let at = unsafe { raw::engine_mt_allocate(size, Some(raw::image::mt_allocator())) };
        NonNull::new(at).map(|at| Bytes { at, len })
    }

    /// A copy of `bytes`.
    pub(super) fn copy_of(bytes: &[u8]) -> Option<Bytes> {
        let mut own = Bytes::allocate(bytes.len())?;
        own.get_mut().copy_from_slice(bytes);
        Some(own)
    }

    /// The bytes with no borrow of this.
    ///
    /// # Safety
    /// The slice is not used after this is dropped (the allocation does not move when this does).
    pub(super) unsafe fn forever(&self) -> &'static [u8] {
        // SAFETY: the `len` bytes allocated; the caller keeps to their life.
        unsafe { core::slice::from_raw_parts(self.at.as_ptr(), self.len) }
    }

    pub(super) fn get(&self) -> &[u8] {
        // SAFETY: the `len` bytes allocated, alive until this is dropped.
        unsafe { core::slice::from_raw_parts(self.at.as_ptr(), self.len) }
    }

    pub(super) fn get_mut(&mut self) -> &mut [u8] {
        // SAFETY: as `get`, and ours alone by the borrow.
        unsafe { core::slice::from_raw_parts_mut(self.at.as_ptr(), self.len) }
    }
}

impl Drop for Bytes {
    fn drop(&mut self) {
        // SAFETY: the MT memory allocated, freed once.
        unsafe { raw::engine_mt_free_memory(self.at.as_ptr()) }
    }
}

/// Why a grid's file is not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not a grid this build reads.
    File(ao_grid::Error),
    /// No memory for its bytes, or for one layer.
    Memory,
    /// The render device made no texture of its size, or no view of it.
    Device,
}

/// A map's file in memory of ours, parsed.
pub struct GridFile {
    /// Over `bytes`, which never move and are freed after it (the fields drop in order).
    map: Map<'static>,
    bytes: Bytes,
}

impl GridFile {
    /// A copy of the file `bytes` (the resources' own, pinned for the caller's call only), when it is a map's grids.
    pub fn copy_of(bytes: &[u8]) -> Result<GridFile, Refused> {
        let own = Bytes::copy_of(bytes).ok_or(Refused::Memory)?;
        // SAFETY: the slice is the allocation `own` holds, which does not move when `own` does and lives until
        // this GridFile is dropped; `map` is never handed out with a lifetime longer than a borrow of this.
        let kept: &'static [u8] = unsafe { own.forever() };
        let map = Map::parse(kept).map_err(Refused::File)?;
        Ok(GridFile { map, bytes: own })
    }

    /// The near grid's open and directed volumes, then the far grid's.
    fn volumes(&self) -> [Volume<'_>; VOLUMES] {
        [self.map.near.open, self.map.near.directed, self.map.far.open, self.map.far.directed]
    }

    /// The near grid's and the far grid's open volumes.
    pub fn layouts(&self) -> [Layout; 2] {
        [self.map.near.open.layout, self.map.far.open.layout]
    }

    /// How many bytes of the game's memory the file takes.
    pub fn size(&self) -> usize {
        self.bytes.get().len()
    }
}

/// One reference to a COM object, let go when dropped.
pub(super) struct Com(pub(super) NonNull<c_void>);

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: IUnknown::Release for our reference; Direct3D 11's objects count references on any thread.
        unsafe { raw::engine_dxgi_release(self.0.as_ptr()) };
    }
}

/// One volume's 3D texture, the patch's own: the texture and its default shader resource view.
pub(super) struct Texture {
    pub(super) view: Com,
    resource: raw::HwResource,
    pub(super) layout: Layout,
    values: Values,
}

impl Drop for Texture {
    fn drop(&mut self) {
        // SAFETY: the reference CreateTexture3D gave.
        unsafe { raw::engine_d3d_resource_release(Some(self.resource)) };
    }
}

/// A map's volumes as textures.
pub struct Textures {
    volumes: [Texture; VOLUMES],
    /// The digest of the geometry the file was baked from.
    geometry: [u8; 16],
    /// The ID3D11Device that made them, compared with the render device's before each use.
    device: NonNull<u8>,
}

// SAFETY: Direct3D 11's device objects are free-threaded (the game's device is not made single-threaded, 0x3BB10A):
// the textures may be let go on the game's thread; their views are bound, and their layers sent, on the render
// thread alone (`Fill::send`, `shade`).
unsafe impl Send for Textures {}

impl Textures {
    /// The near grid's and the far grid's open volumes.
    pub fn layouts(&self) -> [Layout; 2] {
        [self.volumes[0].layout, self.volumes[2].layout]
    }

    /// The digest of the geometry they were baked from: the map's surface must be of the same.
    pub fn geometry(&self) -> [u8; 16] {
        self.geometry
    }

    /// Their bytes of video memory.
    pub fn bytes(&self) -> u64 {
        self.volumes.iter().map(|texture| texture.layout.len() * texture.values as u64).sum()
    }

    /// Whether the render device is still the one that made them; on the render thread.
    pub fn usable(&self, _: &Context<'_>) -> bool {
        device().is_some_and(|(device, _)| device == self.device)
    }
}

/// The render device's ID3D11Device and immediate context, on the render thread.
pub(super) fn device() -> Option<(NonNull<u8>, raw::ImmediateContext)> {
    // SAFETY: the render device's global, alive for the game; read on the render thread, which alone uses the
    // immediate context.
    unsafe {
        let device = raw::image::device_global().device()?;
        Some((NonNull::new(device.d3d())?, device.context()?))
    }
}

/// A D3D11_TEXTURE3D_DESC.
#[repr(C)]
struct Desc {
    width: u32,
    height: u32,
    depth: u32,
    mip_levels: u32,
    format: u32,
    usage: u32,
    bind: u32,
    cpu_access: u32,
    misc: u32,
}

/// A D3D11_BOX: one layer of the texture.
#[repr(C)]
struct LayerBox {
    left: u32,
    top: u32,
    front: u32,
    right: u32,
    bottom: u32,
    back: u32,
}

/// An empty 3D texture for `volume` on `device` (a byte a value: R8 or RGBA8), with its view.
pub(super) fn texture(device: NonNull<u8>, volume: &Volume<'_>) -> Result<Texture, Refused> {
    let (layout, values) = (volume.layout, volume.values());
    let [width, height, depth] = layout.cells();
    let format = match values {
        Values::Open => R8_UNORM,
        Values::Directed => R8G8B8A8_UNORM,
    };
    let desc = Desc { width, height, depth, mip_levels: 1, format, usage: 0, bind: SHADER_RESOURCE, cpu_access: 0, misc: 0 };
    let mut resource = None;
    // SAFETY: the render device's ID3D11Device on the render thread, a whole D3D11_TEXTURE3D_DESC of ours, no
    // initial data, one output slot.
    let made = unsafe {
        raw::engine_device_create_texture3d(device.as_ptr().cast(), (&raw const desc).cast(), null(), &mut resource)
    };
    let resource = resource.filter(|_| succeeded(made)).ok_or(Refused::Device)?;
    let mut view = null_mut();
    // SAFETY: a shader-readable texture of this device and its default view (the whole texture, its format).
    let viewed = unsafe { raw::engine_pane_srv(device.as_ptr().cast(), Some(resource), null(), &mut view) };
    match NonNull::new(view).filter(|_| succeeded(viewed)) {
        Some(view) => Ok(Texture { view: Com(view), resource, layout, values }),
        None => {
            // SAFETY: the texture's one reference, with no view of it.
            unsafe { raw::engine_d3d_resource_release(Some(resource)) };
            Err(Refused::Device)
        }
    }
}

/// Unpacks `layers` of a parsed volume one after another into `layer`, room for one of them, and sends each to the
/// volume's `texture`, until `budget` bytes went or none is left; the bytes that went. On the render thread, with the
/// immediate context of the device that made the texture.
pub(super) fn send_layers(context: raw::ImmediateContext, layers: &mut Layers<'_>, texture: &Texture, layer: &mut [u8], budget: usize) -> usize {
    let [width, height, depth] = texture.layout.cells();
    let values = texture.values as u32;
    let layer_bytes = texture.layout.layer_len() * values as usize;
    let mut sent = 0;
    while layers.left() > 0 && sent < budget {
        let front = depth - layers.left();
        if !layers.next_into(layer) {
            // The file was parsed: every layer unpacks.
            break;
        }
        let place = LayerBox { left: 0, top: 0, front, right: width, bottom: height, back: front + 1 };
        // SAFETY: our texture on its device's immediate context, on the render thread; the box is one
        // layer inside it, the data one layer of rows of `width` cells of `values` bytes, read before
        // the call returns.
        unsafe {
            raw::engine_context_update_subresource(
                Some(context), Some(texture.resource), 0, (&raw const place).cast(),
                layer.as_ptr().cast(), width * values, layer_bytes as u32,
            );
        }
        sent += layer_bytes;
    }
    sent
}

/// A map's textures being filled from its file, some layers a frame, a volume after another.
pub struct Fill {
    /// Over `file`'s bytes (see [`GridFile`]); dropped before it.
    layers: [Layers<'static>; VOLUMES],
    /// Room for one layer of any of the volumes.
    layer: Bytes,
    textures: Textures,
    file: GridFile,
}

/// A [`Fill`] after a frame's share.
pub enum Filled {
    /// Layers are left.
    Partly(Fill),
    Whole(Textures),
    /// The render device is no longer the one that made the textures.
    Lost,
}

impl Fill {
    /// Makes the textures for `file`'s volumes, empty; on the render thread.
    pub fn begin(_: &Context<'_>, file: GridFile) -> Result<Fill, Refused> {
        let volumes = file.volumes();
        let room = volumes.iter().map(Volume::layer_bytes).max().unwrap_or(0);
        let layer = Bytes::allocate(room).ok_or(Refused::Memory)?;
        let (device, _) = device().ok_or(Refused::Device)?;
        let [a, b, c, d] = &volumes;
        let textures = Textures { volumes: [texture(device, a)?, texture(device, b)?, texture(device, c)?, texture(device, d)?], geometry: file.map.geometry, device };
        Ok(Fill { layers: [file.map.near.open.layers(), file.map.near.directed.layers(), file.map.far.open.layers(), file.map.far.directed.layers()], layer, textures, file })
    }

    /// Sends layers until `budget` bytes went or none is left; on the render thread.
    pub fn send(mut self, _: &Context<'_>, budget: usize) -> Filled {
        let Some((_, context)) = device().filter(|(device, _)| *device == self.textures.device) else {
            return Filled::Lost;
        };
        let mut sent = 0;
        for (layers, texture) in self.layers.iter_mut().zip(&self.textures.volumes) {
            sent += send_layers(context, layers, texture, self.layer.get_mut(), budget.saturating_sub(sent));
        }
        if self.left() == 0 {
            let Fill { textures, .. } = self;
            Filled::Whole(textures)
        } else {
            Filled::Partly(self)
        }
    }

    /// The layers not yet sent.
    pub fn left(&self) -> u32 {
        self.layers.iter().map(Layers::left).sum()
    }

    /// The bytes it holds in the game's memory: the packed file and one layer.
    pub fn held(&self) -> usize {
        self.file.size() + self.layer.get().len()
    }
}

struct Hosts([raw::ConstantHost; NAMES.len()]);

// SAFETY: a constant host lives as long as the backend that made it, the process; only its address crosses from
// the constructor's thread to the render thread, which alone writes through it.
unsafe impl Send for Hosts {}

static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

/// Registers the program's constants at `stage_lights.constructed`, where a stage registers its own.
pub fn register_hosts(ctx: &Context<'_>) {
    let mut hosts = [None; NAMES.len()];
    for (host, name) in hosts.iter_mut().zip(NAMES) {
        *host = register_host(name);
    }
    let hosts = hosts.iter().all(Option::is_some).then(|| Hosts(hosts.map(|host| host.expect("all are there"))));
    HOSTS.with(ctx.thread(), |slot| *slot = hosts);
}

/// Writes the draw's constants ([`NAMES`]' order) where the bound program has them.
fn constants(ctx: &Context<'_>, values: [[f32; 4]; NAMES.len()]) {
    let Some(hosts) = HOSTS.with(ctx.thread(), |slot| slot.as_ref().map(|hosts| hosts.0)) else { return };
    // SAFETY: after the technique's apply (0x17DBC2) on the render thread, as the stage's own set_constant calls
    // after an apply; a host the bound program does not have as a float4 is left alone, as
    // backend::set_ps_constant itself tests.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        for (host, value) in hosts.into_iter().zip(values) {
            let bound = read(host.bound_program()) == read(backend.pixel_program_stamp())
                && read(host.pixel_slot()) != u16::MAX
                && read(host.pixel_bytes()) == 16;
            if bound {
                raw::engine_set_ps_constant(Some(host), Some(backend), value.as_ptr());
            }
        }
    }
}

/// How far out along the surface's normal the draw reads a volume, in its cells: at the surface itself the
/// texture's filter would mix in the cells behind it.
const OUT: f32 = 0.75;

/// A volume's two constants: xyz 1 / its size and how far out along the normal it is read; xyz -corner / size and
/// its cell.
fn placed(layout: Layout) -> [[f32; 4]; 2] {
    let (size, corner) = (layout.size(), layout.corner());
    [
        [1.0 / size[0], 1.0 / size[1], 1.0 / size[2], OUT * layout.cell()],
        [-corner[0] / size[0], -corner[1] / size[1], -corner[2] / size[2], layout.cell()],
    ]
}

/// The bound program (the baked draw's) reads `textures`; the occlusion target's values are `encode` times what
/// they mean (1; 102/255 on a 0.11 weather's scene, whose programs read 2.5 times the target). On the render
/// thread, with `textures` usable.
pub fn shade(ctx: &Context<'_>, textures: &Textures, encode: f32) {
    let Some((_, context)) = device().filter(|(device, _)| *device == textures.device) else { return };
    let views = textures.volumes.each_ref().map(|texture| texture.view.0.as_ptr());
    // SAFETY: the render thread's immediate context; retained views of this device, which the context keeps
    // references of while they are bound.
    unsafe { raw::engine_context_ps_set_shader_resources(Some(context), SLOT, VOLUMES as u32, views.as_ptr()) };
    let mut values = [[0.0; 4]; NAMES.len()];
    for (pair, texture) in values.chunks_exact_mut(2).zip(&textures.volumes) {
        pair.copy_from_slice(&placed(texture.layout));
    }
    values[2 * VOLUMES] = [encode, 0.0, 0.0, 0.0];
    constants(ctx, values);
}

/// The bound program (the baked draw's) reads nothing and writes full light, `encode`.
pub fn absent(ctx: &Context<'_>, encode: f32) {
    let mut values = [[0.0; 4]; NAMES.len()];
    values[2 * VOLUMES] = [encode, 1.0, 0.0, 0.0];
    constants(ctx, values);
}

/// After the stage's draws: no view of ours stays on the context.
pub fn unbound(_: &Context<'_>) {
    let Some((_, context)) = device() else { return };
    let none: [*mut c_void; VOLUMES] = [null_mut(); VOLUMES];
    // SAFETY: the render thread's immediate context; empty slots.
    unsafe { raw::engine_context_ps_set_shader_resources(Some(context), SLOT, VOLUMES as u32, none.as_ptr()) };
}

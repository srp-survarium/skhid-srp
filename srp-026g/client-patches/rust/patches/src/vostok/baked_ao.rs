//! A map's baked occlusion grid in the game (patch 446, docs/notes/baked-ao.md): its file's bytes, the 3D texture
//! made of them, and the one pass that reads it.
//!
//! The file (`ao-grid`) comes through the resources as raw data, on the thread that asked (the game's): its packed
//! bytes are copied into memory of the multithreaded allocator ([`GridFile`]), a few MiB. The render thread makes
//! an R8 3D texture of the grid's size and sends it layer by layer ([`Fill`]): one layer is unpacked at a time into
//! one layer's bytes, so the process never holds the grid whole. The texture is the patch's own (CreateTexture3D,
//! its default view), never a resource of the game's managers.
//!
//! The pass is stage_ambient_lighting's fill that multiplies the ambient diffuse by the screen-space occlusion
//! (`apply_ssao_and_hba.ps`, 0x182530; renderer-026g.md 5.5), on every occlusion level and with it off. At
//! `ambient.occlusion_applied` its program is bound: [`shade`] gives it the texture at the pixel shader's slot
//! [`SLOT`] (the pass's own textures take slots 0 and 1; the game's handler sends only its list's non-zero entries,
//! so a slot the list leaves empty keeps what the patch bound) and two constants, and [`unshaded`] zeroes them, which the program reads as
//! "no grid".

use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};

use ao_grid::{Grid, Layers, Layout};

use super::back_buffer::succeeded;
use super::context::Context;
use super::render_stage::{RenderSceneId, register_host};
use super::world::read;
use super::Lock;
use crate::raw;

/// The pixel shader's texture slot the grid is bound at (`register(t40)` in apply_ssao_and_hba.ps). A program's
/// textures are a list by slot of at most 64 (res_texture_list's inline room, its constructor 0x3D8880: a
/// program that names a higher slot stops the game at its compile), and this pass's own take 0 and 1.
const SLOT: u32 = 40;
const SCALE_NAME: &CStr = c"baked_ao_scale";
const OFFSET_NAME: &CStr = c"baked_ao_offset";
const SHADE_NAME: &CStr = c"baked_ao_shade";
/// DXGI_FORMAT_R8_UNORM.
const R8_UNORM: u32 = 61;
/// D3D11_BIND_SHADER_RESOURCE.
const SHADER_RESOURCE: u32 = 8;

/// Bytes of the multithreaded allocator, freed when dropped.
struct Bytes {
    at: NonNull<u8>,
    len: usize,
}

// SAFETY: memory of the game's multithreaded allocator, which any thread may allocate from and free to; the bytes
// are reached only through the one owner.
unsafe impl Send for Bytes {}

impl Bytes {
    fn allocate(len: usize) -> Option<Bytes> {
        let size = u32::try_from(len).ok().filter(|&size| size != 0)?;
        // SAFETY: the game's MT allocation (ESI the size, the allocator object as make_save_descriptor gives it),
        // from any thread.
        let at = unsafe { raw::engine_mt_allocate(size, Some(raw::image::mt_allocator())) };
        NonNull::new(at).map(|at| Bytes { at, len })
    }

    fn get(&self) -> &[u8] {
        // SAFETY: the `len` bytes allocated, alive until this is dropped.
        unsafe { core::slice::from_raw_parts(self.at.as_ptr(), self.len) }
    }

    fn get_mut(&mut self) -> &mut [u8] {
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

/// A grid's file in memory of ours, parsed.
pub struct GridFile {
    /// Over `bytes`, which never move and are freed after it (the fields drop in order).
    grid: Grid<'static>,
    bytes: Bytes,
}

impl GridFile {
    /// A copy of the file `bytes` (the resources' own, pinned for the caller's call only), when it is a grid.
    pub fn copy_of(bytes: &[u8]) -> Result<GridFile, Refused> {
        let mut own = Bytes::allocate(bytes.len()).ok_or(Refused::Memory)?;
        own.get_mut().copy_from_slice(bytes);
        // SAFETY: the slice is the allocation `own` holds, which does not move when `own` does and lives until
        // this GridFile is dropped; `grid` is never handed out with a lifetime longer than a borrow of this.
        let kept: &'static [u8] = unsafe { core::slice::from_raw_parts(own.at.as_ptr(), own.len) };
        let grid = Grid::parse(kept).map_err(Refused::File)?;
        Ok(GridFile { grid, bytes: own })
    }

    pub fn layout(&self) -> Layout {
        self.grid.layout
    }

    /// How many bytes of the game's memory the file takes.
    pub fn size(&self) -> usize {
        self.bytes.get().len()
    }
}

/// One reference to a COM object, let go when dropped.
struct Com(NonNull<c_void>);

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: IUnknown::Release for our reference; Direct3D 11's objects count references on any thread.
        unsafe { raw::engine_dxgi_release(self.0.as_ptr()) };
    }
}

/// The grid's 3D texture, the patch's own: the texture and its default shader resource view.
pub struct Texture {
    view: Com,
    resource: raw::HwResource,
    /// The ID3D11Device that made it, compared with the render device's before each use.
    device: NonNull<u8>,
    layout: Layout,
}

// SAFETY: Direct3D 11's device objects are free-threaded (the game's device is not made single-threaded, 0x3BB10A):
// the texture may be let go on the game's thread; its view is bound, and its layers sent, on the render thread
// alone (`Fill::send`, `shade`).
unsafe impl Send for Texture {}

impl Drop for Texture {
    fn drop(&mut self) {
        // SAFETY: the reference CreateTexture3D gave.
        unsafe { raw::engine_d3d_resource_release(Some(self.resource)) };
    }
}

impl Texture {
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Its bytes of video memory.
    pub fn bytes(&self) -> u64 {
        self.layout.len()
    }
}

/// The render device's ID3D11Device and immediate context, on the render thread.
fn device() -> Option<(NonNull<u8>, raw::ImmediateContext)> {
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

/// A grid's texture being filled from its file, some layers a frame.
pub struct Fill {
    /// Over `file`'s bytes (see [`GridFile`]); dropped before it.
    layers: Layers<'static>,
    layer: Bytes,
    texture: Texture,
    file: GridFile,
}

/// A [`Fill`] after a frame's share.
pub enum Filled {
    /// Layers are left.
    Partly(Fill),
    Whole(Texture),
    /// The render device is no longer the one that made the texture.
    Lost,
}

impl Fill {
    /// Makes the texture for `file`'s grid, empty; on the render thread.
    pub fn begin(_: &Context<'_>, file: GridFile) -> Result<Fill, Refused> {
        let layout = file.layout();
        let layer = Bytes::allocate(layout.layer_len()).ok_or(Refused::Memory)?;
        let (device, _) = device().ok_or(Refused::Device)?;
        let [width, height, depth] = layout.cells();
        let desc = Desc { width, height, depth, mip_levels: 1, format: R8_UNORM, usage: 0, bind: SHADER_RESOURCE, cpu_access: 0, misc: 0 };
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
        let view = NonNull::new(view).filter(|_| succeeded(viewed)).map(Com);
        let Some(view) = view else {
            // SAFETY: the texture's one reference, with no view of it.
            unsafe { raw::engine_d3d_resource_release(Some(resource)) };
            return Err(Refused::Device);
        };
        let layers = file.grid.layers();
        Ok(Fill { layers, layer, texture: Texture { view, resource, device, layout }, file })
    }

    /// Sends layers until `budget` bytes went or none is left; on the render thread.
    pub fn send(mut self, _: &Context<'_>, budget: usize) -> Filled {
        let Some((_, context)) = device().filter(|(device, _)| *device == self.texture.device) else {
            return Filled::Lost;
        };
        let [width, height, depth] = self.texture.layout.cells();
        let layer_len = self.texture.layout.layer_len();
        let mut sent = 0;
        while self.layers.left() > 0 && sent < budget {
            let front = depth - self.layers.left();
            if !self.layers.next_into(self.layer.get_mut()) {
                // The file was parsed: every layer unpacks.
                break;
            }
            let place = LayerBox { left: 0, top: 0, front, right: width, bottom: height, back: front + 1 };
            // SAFETY: our texture on its device's immediate context, on the render thread; the box is one layer
            // inside it, the data one layer of `width` byte rows, read before the call returns.
            unsafe {
                raw::engine_context_update_subresource(
                    Some(context), Some(self.texture.resource), 0, (&raw const place).cast(),
                    self.layer.get().as_ptr().cast(), width, layer_len as u32,
                );
            }
            sent += layer_len;
        }
        if self.layers.left() == 0 {
            let Fill { texture, .. } = self;
            Filled::Whole(texture)
        } else {
            Filled::Partly(self)
        }
    }

    /// The layers not yet sent.
    pub fn left(&self) -> u32 {
        self.layers.left()
    }

    /// The bytes it holds in the game's memory: the packed file and one layer.
    pub fn held(&self) -> usize {
        self.file.size() + self.layer.get().len()
    }
}

struct Hosts {
    scale: raw::ConstantHost,
    offset: raw::ConstantHost,
    shade: raw::ConstantHost,
}

// SAFETY: a constant host lives as long as the backend that made it, the process; only its address crosses from
// the constructor's thread to the render thread, which alone writes through it.
unsafe impl Send for Hosts {}

static HOSTS: Lock<Option<Hosts>> = Lock::new(None);

/// Whether a view of ours may still be at [`SLOT`]: let go at the next pass without a grid.
static BOUND: Lock<bool> = Lock::new(false);

/// Registers the program's two constants at `stage_lights.constructed`, where a stage registers its own.
pub fn register_hosts(ctx: &Context<'_>) {
    let hosts = match (register_host(SCALE_NAME), register_host(OFFSET_NAME), register_host(SHADE_NAME)) {
        (Some(scale), Some(offset), Some(shade)) => Some(Hosts { scale, offset, shade }),
        _ => None,
    };
    HOSTS.with(ctx.thread(), |slot| *slot = hosts);
}

/// The scene the frame at `ambient.occlusion_applied` draws.
pub fn drawn_scene(ctx: &Context<'_>) -> Option<RenderSceneId> {
    // SAFETY: the site's EBX is the ambient stage executing (0x18253A), its +4 the renderer context, whose scene
    // renderer::render wrote on this thread before the stages; only its address is kept.
    unsafe { raw::site::ambient_occlusion_applied::stage(ctx)?.context()?.scene() }.map(RenderSceneId::of)
}

/// Writes the pass's two constants where the bound program has them.
fn constants(ctx: &Context<'_>, scale: [f32; 4], offset: [f32; 4], shade: [f32; 4]) {
    let Some(hosts) = HOSTS.with(ctx.thread(), |slot| slot.as_ref().map(|hosts| [hosts.scale, hosts.offset, hosts.shade])) else {
        return;
    };
    // SAFETY: after apply_pass (0x182574) on the render thread, as the stage's own set_ps_constant calls that
    // follow the site; a host the bound program does not have as a float4 (the game's own program, another
    // pack's) is left alone, as backend::set_ps_constant itself tests.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        for (host, value) in hosts.into_iter().zip([scale, offset, shade]) {
            let bound = read(host.bound_program()) == read(backend.pixel_program_stamp())
                && read(host.pixel_slot()) != u16::MAX
                && read(host.pixel_bytes()) == 16;
            if bound {
                raw::engine_set_ps_constant(Some(host), Some(backend), value.as_ptr());
            }
        }
    }
}

/// How far out along the surface's normal the pass reads the grid, in cells: at the surface itself the texture's
/// filter would mix in the cells behind it.
const OUT: f32 = 0.75;

/// The pass reads `texture`, its value to the power `strength`; the occlusion target's values are `encode` times
/// what they mean (1; 102/255 on a 0.11 weather's scene, whose programs read 2.5 times the target). False when the
/// render device is no longer the texture's.
pub fn shade(ctx: &Context<'_>, texture: &Texture, encode: f32, strength: f32) -> bool {
    let Some((_, context)) = device().filter(|(device, _)| *device == texture.device) else { return false };
    let views = [texture.view.0.as_ptr()];
    // SAFETY: the render thread's immediate context; one retained view of this device, which the context keeps a
    // reference of while it is bound.
    unsafe { raw::engine_context_ps_set_shader_resources(Some(context), SLOT, 1, views.as_ptr()) };
    BOUND.with(ctx.thread(), |bound| *bound = true);
    let size = texture.layout.size();
    let corner = texture.layout.corner();
    constants(
        ctx,
        [1.0 / size[0], 1.0 / size[1], 1.0 / size[2], OUT * texture.layout.cell()],
        [-corner[0] / size[0], -corner[1] / size[1], -corner[2] / size[2], encode],
        [strength, 0.0, 0.0, 0.0],
    );
    true
}

/// The pass reads no grid: its constants zero, and a view of ours no longer bound.
pub fn unshaded(ctx: &Context<'_>) {
    constants(ctx, [0.0; 4], [0.0; 4], [0.0; 4]);
    if BOUND.with(ctx.thread(), |bound| core::mem::take(bound)) {
        let Some((_, context)) = device() else { return };
        let none: [*mut c_void; 1] = [null_mut()];
        // SAFETY: the render thread's immediate context; an empty slot.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(context), SLOT, 1, none.as_ptr()) };
    }
}

/// Which of the pass's two techniques a compile site is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Technique {
    /// The occlusion alone (`apply_ssao.textures`).
    Plain,
    /// With the height-based ambient (`apply_ssao.textures_hba`).
    HeightBased,
}

/// At the pass's two compile sites: its program also gets the G-buffer's normal, and technique 0's the linear depth
/// that technique 1 has from the game (0x1CFD29), for a program that reads the grid at the pixel's place. One that
/// names neither (the game's own) is bound neither.
pub fn bind_inputs(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: the site's EBX is the compile's effect_compiler, alive while its compile runs, with the technique's
    // pass open (begin_pass 0x1CFBF9, 0x1CFCCD); the names live for the process; the other arguments are the
    // game's own at 0x1CFD13..0x1CFD29.
    unsafe {
        let compiler = match technique {
            Technique::Plain => raw::site::apply_ssao_textures::compiler(ctx),
            Technique::HeightBased => raw::site::apply_ssao_textures_hba::compiler(ctx),
        };
        let Some(compiler) = compiler else { return };
        let bind = |slot: &'static CStr, target: &'static CStr| {
            raw::engine_set_texture(Some(compiler), slot.as_ptr().cast(), target.as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0);
        };
        if technique == Technique::Plain {
            bind(c"t_position", c"$user$position");
        }
        bind(c"t_normal", c"$user$normal");
    }
}

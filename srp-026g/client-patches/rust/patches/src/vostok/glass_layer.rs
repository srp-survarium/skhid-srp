//! The glass layer's engine side (patch 447, docs/notes/glass-layer.md): the
//! one-layer surfaces the frame's G-buffer pass drew and where they are on
//! the screen, the targets kept while the lighting stages run a second time
//! over their see-through texels, and the engine calls of that run.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut, write};

use super::back_buffer::Desc;
use super::render_size::{ColourTarget, Size};
use super::world::{floats, read, write_floats};
use super::{Context, Lock, Reg, Thread, ThreadBound};
use crate::glass_layer::{Ball, Blend, Class, Decal, Rect, Region, Volume};
use crate::raw;

/// The stages executed again over the layer after the decals, in the frame's
/// order: pre-rain, AO, ambient, lights, sun mask, composition, fog.
const AGAIN: [usize; 7] = [4, 5, 6, 7, 9, 11, 12];
const GBUFFER: usize = 1;
const DECALS: usize = 2;
const AO: usize = 5;
const AMBIENT: usize = 6;
const SUN_MASK: usize = 9;
const COMPOSITION: usize = 11;
const DISTORTION: usize = 19;

/// Pixel slots the engine never binds, read by the pack glass-layer's
/// programs by number.
///
/// 125, the mode: unbound in the opaque frame. The G-buffer programs keep
/// their see-through texels under either value: under `LAST` they write the
/// fragment's view depth, under `STEP` the G-buffer, of the fragments in the
/// plane of the nearest (the least view depth at 123) and not behind the
/// opaque depth (at 122). The reflection's mark keeps to glass, which it
/// tells by the alpha of the albedo before the decals at 124. The composite
/// writes the lit glass by its opacity under `STEP`, where that albedo (at
/// 122) has glass, lays it (at 124) over the kept frame (at 123) under
/// `LAST`, and is 1 under `SLATE`.
const FIRST_SLOT: u32 = 122;
const STEP: u8 = 255;
const LAST: u8 = 128;
const SLATE: u8 = 64;

// Render targets by their index in the context's table (renderer-026g.md 1.1).
const HALF_DEPTH: usize = 0;
const LOCAL_SPECULAR: usize = 7;
const SUN_SHADOW: usize = 8;
const POSITION: usize = 9;
const NORMAL: usize = 10;
const ALBEDO: usize = 13;
const PARAMETERS: usize = 15;
const AO_HISTORY: [usize; 4] = [23, 25, 27, 30];
const ACCUM_DIFFUSE: usize = 31;
const ACCUM_SPECULAR: usize = 34;
const GENERIC0: usize = 55;

const CLEAR_STENCIL: u32 = 2;
/// DXGI_FORMAT_R24_UNORM_X8_TYPELESS, a depth-stencil's depth as the engine
/// itself reads it (res_texture::create_shader_resource_view 0x3D0C5F).
const R24_UNORM_X8: u32 = 46;
/// DXGI_FORMAT_R32_FLOAT: one float a pixel kept whole.
const R32_FLOAT: u32 = 41;
/// DXGI_FORMAT_R16G16B16A16_FLOAT, as the particles' own accumulator (target 57, 0x1637D6).
const R16G16B16A16_FLOAT: u32 = 10;
/// D3D11_SRV_DIMENSION_TEXTURE2D.
const TEXTURE2D: u32 = 4;

/// The one-layer surfaces of a frame's opaque G-buffer pass, as the engine's
/// own lists hold surfaces (their addresses, in the order drawn), each with
/// its bound.
pub(crate) const SHEETS: usize = 4096;

/// Whether `render_models` is drawing the frame's G-buffer. The temporal
/// resolve draws the same surfaces a second time in the middle of the frame,
/// for their depth (patch 451), and the layer's run draws the sheets itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    /// The frame's G-buffer pass: every sheet drawn is noted.
    Open,
    Closed,
}

struct Sheets {
    list: List,
    surfaces: [u32; SHEETS],
    balls: [Ball; SHEETS],
    count: usize,
    /// Where the scene can show any of them: empty with none.
    seen: Region,
}

static DRAWN: Lock<Sheets> = Lock::new(Sheets {
    list: List::Closed,
    surfaces: [0; SHEETS],
    balls: [Ball { centre: [0.0; 3], radius: 0.0 }; SHEETS],
    count: 0,
    seen: Region::EMPTY,
});

/// The frame begins: nothing drawn yet.
pub fn open(thread: &Thread) {
    forget(thread);
    DRAWN.with(thread, |sheets| sheets.list = List::Open);
}

/// The frame's G-buffer is drawn: its sheets are all noted.
pub fn close_list(thread: &Thread) {
    DRAWN.with(thread, |sheets| sheets.list = List::Closed);
}

/// The frame's layer is laid: no later stage meets its sheets.
pub fn forget(thread: &Thread) {
    DRAWN.with(thread, |sheets| {
        sheets.count = 0;
        sheets.seen = Region::EMPTY;
    });
}

/// The part of the scene the frame's layer covers, none when it has no
/// glass in view.
pub fn seen(thread: &Thread) -> Option<Region> {
    DRAWN.with(thread, |sheets| Some(sheets.seen).filter(|region| !region.is_empty()))
}

/// At `glass_layer.surface`, which the entry reaches for a one-layer
/// material alone: the surface the G-buffer pass is drawing.
pub fn collect(ctx: &Context<'_>) {
    use raw::site::glass_layer_surface as site;
    if DRAWN.with(ctx.thread(), |sheets| sheets.list) == List::Closed {
        return;
    }
    // SAFETY: render_models' frames at this site: its arguments on EBP, the
    // surface of this turn of its loop at [esp+0Ch]; the stage's context is
    // the frame's, its generic0 made.
    let (surface, pre_pass, first_person, bounds, ball, view_projection, size) = unsafe {
        let args = site::args(ctx).expect("render_models' arguments");
        let surface = site::frame(ctx).and_then(|frame| frame.surface()).expect("the surface being drawn");
        let context = args.stage().and_then(|stage| stage.context()).expect("the G-buffer stage's context");
        let frame = context.targets().and_then(|table| table.places().at(GENERIC0).target()?.texture()?.hw_resource());
        let desc = desc_of(frame.expect("generic0"));
        let [x, y, z, radius]: [f32; 4] = floats(surface.sphere());
        (surface, read(args.pre_pass()) != 0, read(args.first_person()) != 0, floats::<6>(surface.bounds()),
         Ball { centre: [x, y, z], radius }, floats::<16>(context.view_projection()),
         Size { width: desc.width, height: desc.height })
    };
    if pre_pass {
        return; // the colour pass draws it again
    }
    // The layer run draws the world's surfaces under the world's projection.
    // No first-person model has one-layer glass; one that did would lose its
    // see-through texels without a word.
    assert!(!first_person, "glass_layer: a first-person surface with a one-layer material");
    let shown = Region::of_box(&view_projection, &bounds, size.width, size.height);
    DRAWN.with(ctx.thread(), |sheets| {
        assert!(sheets.count < SHEETS, "glass_layer: more one-layer surfaces in a frame than its list holds");
        sheets.surfaces[sheets.count] = surface.address();
        sheets.balls[sheets.count] = ball;
        sheets.count += 1;
        sheets.seen = sheets.seen.with(shown);
    });
}

/// At `glass_layer.stage_done`: the slot that just ran.
pub fn slot_done(ctx: &Context<'_>) -> usize {
    use raw::site::glass_layer_stage_done as site;
    // SAFETY: EBX is the place just done in the vector that begins at the
    // renderer's +150h (EDI), four bytes a place.
    let (first, done) = unsafe {
        (site::renderer(ctx).and_then(|renderer| renderer.places()).expect("the stage vector"), site::slot(ctx).expect("the slot done"))
    };
    (done.address() - first.address()) as usize / 4
}

/// At `glass_layer.light`: what the lights' stage would draw of the light.
pub fn light(ctx: &Context<'_>) -> Volume {
    // SAFETY: EAX is the light the walk took; the fields light::xform_calc
    // (0x1CAFB0) builds its volume from.
    unsafe {
        let light = raw::site::glass_layer_light::light(ctx).expect("the light taken");
        Volume {
            kind: read(light.kind()) & 0xF,
            position: floats(light.position()),
            range: read(light.range()),
            penumbra: read(light.penumbra()),
            extents: floats(light.extents()),
        }
    }
}

/// Whether anything the light draws can touch a sheet of the frame.
pub fn lights(thread: &Thread, volume: &Volume) -> bool {
    let Some(reach) = volume.reach() else { return true };
    DRAWN.with(thread, |sheets| sheets.balls[..sheets.count].iter().any(|sheet| reach.touches(sheet)))
}

/// A single reference a D3D11 creation method or getter returned.
struct Com(NonNull<c_void>);

impl Com {
    /// SAFETY: the creation method returns exactly one reference on success.
    unsafe fn take(hr: u32, ptr: *mut c_void) -> Option<Self> {
        NonNull::new(ptr).filter(|_| (hr as i32) >= 0).map(Self)
    }

    fn ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: IUnknown::Release for our reference.
        unsafe { raw::engine_dxgi_release(self.ptr()) };
    }
}

/// One reference to a texture: ours, or one a view's GetResource gave.
struct Resource(raw::HwResource);

impl Drop for Resource {
    fn drop(&mut self) {
        // SAFETY: the reference CreateTexture2D or GetResource returned.
        unsafe { raw::engine_d3d_resource_release(Some(self.0)) };
    }
}

fn desc_of(texture: raw::HwResource) -> Desc {
    let mut desc = Desc::default();
    // SAFETY: a live 2D texture and room for its D3D11_TEXTURE2D_DESC.
    unsafe { raw::engine_texture2d_get_desc(Some(texture), (&raw mut desc).cast()) };
    desc
}

fn same(a: &Desc, b: &Desc) -> bool {
    (a.width, a.height, a.mip_levels, a.array_size, a.format, a.samples, a.quality, a.usage, a.bind, a.cpu_access, a.misc)
        == (b.width, b.height, b.mip_levels, b.array_size, b.format, b.samples, b.quality, b.usage, b.bind, b.cpu_access, b.misc)
}

/// A texture of ours with the size and format of one of the frame's.
struct Twin {
    texture: Resource,
    desc: Desc,
}

impl Twin {
    fn of(device: *mut c_void, source: raw::HwResource) -> Option<Self> {
        let desc = desc_of(source);
        let mut texture = None;
        // SAFETY: the source's own descriptor, no initial data, one output.
        let hr = unsafe { raw::engine_device_create_texture2d(device, (&raw const desc).cast(), null(), &mut texture) };
        ((hr as i32) >= 0).then_some(())?;
        Some(Self { texture: Resource(texture?), desc })
    }

    fn fits(&self, source: raw::HwResource) -> bool {
        same(&self.desc, &desc_of(source))
    }
}

/// A texture of ours with its shader view, for what a program reads from a
/// numbered slot.
struct Viewed {
    twin: Twin,
    view: Com,
}

impl Viewed {
    /// `format`: the view's own, for a typeless texture; none, the texture's.
    fn view_of(device: *mut c_void, twin: Twin, format: Option<u32>) -> Option<Self> {
        // A D3D11_SHADER_RESOURCE_VIEW_DESC of a whole one-mip 2D texture.
        let desc = format.map(|format| [format, TEXTURE2D, 0, 1, 0, 0]);
        let desc = desc.as_ref().map_or(null(), |desc| desc.as_ptr().cast());
        let mut view = null_mut();
        // SAFETY: a shader-readable texture of this device; its default view,
        // or a full descriptor read in the call.
        let hr = unsafe { raw::engine_pane_srv(device, Some(twin.texture.0), desc, &mut view) };
        // SAFETY: the preceding CreateShaderResourceView returned this pair.
        let view = unsafe { Com::take(hr, view) }?;
        Some(Self { twin, view })
    }
}

/// A 1x1 texture whose value at slot 125 is a program's mode.
fn mode_texture(device: *mut c_void, value: u8) -> Option<Viewed> {
    texel_texture(device, [value; 4])
}

/// A 1x1 R8G8B8A8_UNORM texture: a few numbers a program reads by slot.
fn texel_texture(device: *mut c_void, texel: [u8; 4]) -> Option<Viewed> {
    #[repr(C)]
    struct Initial {
        data: *const u8,
        pitch: u32,
        slice: u32,
    }
    // R8G8B8A8_UNORM (28), one texel, immutable, shader resource.
    let desc = Desc { width: 1, height: 1, mip_levels: 1, array_size: 1, format: 28, samples: 1, usage: 1, bind: 8, ..Desc::default() };
    let initial = Initial { data: texel.as_ptr(), pitch: 4, slice: 4 };
    let mut texture = None;
    // SAFETY: a full descriptor and one subresource's data, read in the call.
    let hr = unsafe {
        raw::engine_device_create_texture2d(device, (&raw const desc).cast(), (&raw const initial).cast(), &mut texture)
    };
    ((hr as i32) >= 0).then_some(())?;
    Viewed::view_of(device, Twin { texture: Resource(texture?), desc }, None)
}

/// What the run reads and writes of the engine's frame, found once a run.
struct Frame {
    backend: raw::Backend,
    context: raw::RendererContext,
    table: raw::RenderTargetTable,
    d3d: raw::ImmediateContext,
    device: *mut c_void,
    stages: raw::StageSlot,
}

impl Frame {
    /// SAFETY: at `glass_layer.stage_done`, on the render thread, inside
    /// execute_stages: the renderer, its stages and its context's targets are
    /// the frame's.
    unsafe fn at(ctx: &Context<'_>) -> Option<Self> {
        // SAFETY: the site's EDI is the renderer whose stages are running.
        let stages = unsafe { raw::site::glass_layer_stage_done::renderer(ctx)?.places()? };
        // SAFETY: the G-buffer stage's context is the frame's; the globals are
        // made before any stage runs.
        unsafe {
            let context = stages.at(GBUFFER).stage()?.context()?;
            let device = raw::image::device_global().device()?;
            Some(Self {
                backend: raw::image::backend_global().backend()?,
                context,
                table: context.targets()?,
                d3d: device.context()?,
                device: device.d3d().cast(),
                stages,
            })
        }
    }

    fn stage(&self, slot: usize) -> Option<raw::Stage> {
        // SAFETY: a place of the renderer's 27-place stage vector.
        unsafe { self.stages.at(slot).stage() }
    }

    fn target(&self, index: usize) -> Option<raw::RenderTarget> {
        // SAFETY: a place of the context's target table.
        unsafe { self.table.places().at(index).target() }
    }

    fn texture(&self, index: usize) -> Option<raw::HwResource> {
        // SAFETY: a made target's texture and its D3D resource.
        unsafe { self.target(index)?.texture()?.hw_resource() }
    }

    /// The base depth-stencil's view (the render output's, or a scaled
    /// frame's own) and its texture.
    fn depth(&self) -> Option<(*mut c_void, Resource)> {
        // SAFETY: m_base_zb, the view every stage of the frame binds.
        let view = unsafe { read(self.backend.base_depth_stencil()) } as usize as *mut c_void;
        let mut resource = None;
        // SAFETY: a live view returns one reference to its resource.
        unsafe { raw::engine_view_get_resource(NonNull::new(view)?.as_ptr(), &mut resource) };
        Some((view, Resource(resource?)))
    }

    fn copy(&self, to: raw::HwResource, from: raw::HwResource) {
        // SAFETY: two live textures of one descriptor on this device.
        unsafe { raw::engine_context_copy_resource(Some(self.d3d), Some(to), Some(from)) };
    }

    /// The pixels of `rect` alone, for a colour texture (a depth-stencil is
    /// copied whole or not at all).
    fn copy_part(&self, to: raw::HwResource, from: raw::HwResource, rect: Rect) {
        // A D3D11_BOX: left, top, front, right, bottom, back.
        let part = [rect.left as u32, rect.top as u32, 0, rect.right as u32, rect.bottom as u32, 1];
        // SAFETY: two live textures of one descriptor on this device, and a
        // box inside them (the rectangle is clamped to the scene's size).
        unsafe {
            raw::engine_context_copy_subresource_region(Some(self.d3d), Some(to), 0, part[0], part[1], 0, Some(from), 0,
                                                        part.as_ptr().cast());
        }
    }

    fn bind(&self, targets: [Option<raw::RenderTarget>; 4]) {
        let [a, b, c, d] = targets;
        // SAFETY: backend::set_render_targets with nullable targets, as the
        // stages call it; then the base depth-stencil, as they set it inline.
        unsafe {
            raw::engine_set_render_targets(a, b, c, d, Some(self.backend));
            write(self.backend.depth_stencil(), read(self.backend.base_depth_stencil()));
            write(self.backend.depth_stencil_dirty(), 1);
        }
    }

    /// Views (or none) into the four slots from 122 on.
    fn slots(&self, views: [*mut c_void; 4]) {
        // SAFETY: slots the engine never binds; the views are alive for the run.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 4, views.as_ptr()) };
    }

    /// No target bound, on the device too (the backend binds at its next
    /// draw): what was a target can then be read.
    fn release(&self) {
        // SAFETY: the backend's reset, then the device's own with no views;
        // the backend is told its first slot is to be set again.
        unsafe {
            raw::engine_reset_render_targets(Some(self.backend));
            raw::engine_context_om_set_render_targets(Some(self.d3d), 0, null(), null_mut());
            write(self.backend.render_target0_changed(), 1);
            write(self.backend.depth_stencil_dirty(), 1);
        }
    }

    fn scissor(&self, rect: Rect) {
        // SAFETY: one D3D11_RECT, read in the call.
        unsafe { raw::engine_context_rs_set_scissor_rects(Some(self.d3d), 1, (&raw const rect).cast()) };
    }

    /// The viewport the backend last set, as it is cached.
    fn viewport(&self) -> [f32; 6] {
        // SAFETY: the backend's viewport cache, six floats.
        unsafe { floats(self.backend.viewport()) }
    }

    /// The one-layer resolve's pass applied: its program is the pack's composite.
    fn composite(&self) {
        // SAFETY: the distortion stage's effect_olta, compiled with the
        // stage; its one technique, applied as its stage applies it.
        unsafe {
            let effect = self.stage(DISTORTION).and_then(|stage| stage.resolve()).expect("glass_layer: the resolve's effect");
            write(effect.technique(), 0);
            raw::engine_apply_effect_pass(Some(effect));
        }
    }

    /// A fill of `target` alone, without depth, by the pass applied.
    fn fill(&self, target: raw::RenderTarget) {
        // SAFETY: the system renderer's fill of one target, which lets go of
        // the reference added here.
        unsafe {
            write(target.references(), read(target.references()) + 1);
            let system = raw::image::system_renderer_global().renderer();
            raw::engine_system_fill_surface(system, Some(target), None, None, None, None, 0);
        }
        self.release();
    }
}

/// A D3D11_BLEND_DESC's record of a target: enabled, source, destination and
/// operation for colour and for alpha, the write mask.
type BlendRecord = [u32; 8];

/// A D3D11_BLEND_DESC: alpha to coverage, whether each target has its own
/// record (or all the first's), eight records.
type BlendDesc = [u32; 66];

/// A blend of the run's own: not one of the engine's, whose cache holds 32
/// and stops the game at the next.
fn blend_state(device: *mut c_void, desc: &BlendDesc) -> Option<Com> {
    let mut state = null_mut();
    // SAFETY: a full descriptor, read in the call, and one output.
    let hr = unsafe { raw::engine_device_create_blend_state(device, desc.as_ptr().cast(), &mut state) };
    // SAFETY: the preceding CreateBlendState returned this pair.
    unsafe { Com::take(hr, state) }
}

fn on_every_target(record: BlendRecord) -> BlendDesc {
    let mut desc = [0; 66];
    desc[2..].chunks_exact_mut(8).for_each(|place| place.copy_from_slice(&record));
    desc
}

/// The alpha alone is written.
const ALPHA: BlendRecord = [0, 2, 1, 1, 2, 1, 1, 0x08];
/// The least value written stays: ONE, ONE, MIN (4).
const LEAST: BlendRecord = [1, 2, 2, 4, 2, 2, 4, 0x0F];
/// The game's blend of a decal with one thing changed, the albedo's alpha
/// (the glass's opacity): covered or kept. The colour, the other targets
/// (the normal, the parameters) and every write mask are the game's.
fn decal_blend(mut desc: BlendDesc, decal: Decal) -> BlendDesc {
    if desc[1] == 0 {
        // One record for all: the same, said for each.
        let first: BlendRecord = core::array::from_fn(|at| desc[2 + at]);
        desc = on_every_target(first);
        desc[1] = 1;
    }
    // Source, destination, operation of target 0's alpha: ZERO 1, ONE 2, INV_SRC_ALPHA 6, ADD 1.
    desc[6..9].copy_from_slice(&match decal {
        Decal::Covers => [2, 6, 1],
        Decal::Tints => [1, 2, 1],
    });
    desc
}

/// The decals' blends made, each with the game's it was made from (its cache
/// holds 32).
type DecalBlends = [Option<(u32, Com)>; 32];

static DECAL_BLENDS: Lock<Option<ThreadBound<DecalBlends>>> = Lock::new(None);

/// The run's blend for a decal drawn with the game's `source`.
fn on_glass(thread: &Thread, source: u32, decal: Decal) -> u32 {
    let mut made = DECAL_BLENDS
        .with(thread, |slot| slot.take())
        .and_then(|bound| bound.into_inner(thread).ok())
        .unwrap_or([const { None }; 32]);
    let place = made.iter_mut().find(|place| place.as_ref().is_none_or(|(from, _)| *from == source));
    let (_, own) = place.expect("glass_layer: more blends than the game keeps").get_or_insert_with(|| {
        // SAFETY: the render thread: the device is the frame's.
        let device = unsafe { raw::image::device_global().device().map(|device| device.d3d()) }.expect("glass_layer: the device").cast();
        (source, blend_state(device, &decal_blend(blend_desc(source), decal)).expect("glass_layer: a decal's blend"))
    });
    let own = own.ptr() as usize as u32;
    DECAL_BLENDS.with(thread, |slot| *slot = Some(ThreadBound::new(thread, made)));
    own
}

fn blend_desc(state: u32) -> BlendDesc {
    let mut desc = [0u32; 66];
    // SAFETY: a live ID3D11BlendState and room for its descriptor.
    unsafe { raw::engine_blend_state_get_desc(state as usize as *mut c_void, desc.as_mut_ptr().cast()) };
    desc
}

/// Depth and stencil written by every fragment the program keeps: no test
/// between them, so the last drawn stays.
fn last_depth(device: *mut c_void) -> Option<Com> {
    // A D3D11_DEPTH_STENCIL_DESC: depth on, written, ALWAYS (8); stencil on,
    // masks FFh; both faces KEEP (1), KEEP, REPLACE (3), ALWAYS.
    let desc = [1u32, 1, 8, 1, 0xFFFF, 1, 1, 3, 8, 1, 1, 3, 8];
    let mut state = null_mut();
    // SAFETY: a full descriptor, read in the call, and one output.
    let hr = unsafe { raw::engine_device_create_depth_stencil_state(device, desc.as_ptr().cast(), &mut state) };
    // SAFETY: the preceding CreateDepthStencilState returned this pair.
    unsafe { Com::take(hr, state) }
}

/// What the run keeps of the first layer and makes of the glass.
struct Kept {
    device: *mut c_void,
    /// `generic0`: the lit opaque frame the glass is laid over.
    frame: Viewed,
    /// The first layer's depth and stencil, which every stage after reads.
    depth: Viewed,
    half_depth: Twin,
    sun: Twin,
    /// The albedo as the sheets' draw left it: its alpha tells the glass
    /// from the rest, which a decal's opacity on it later does not.
    sheet: Viewed,
    /// The AO's history: the first layer's while the layer's is in the targets.
    ao_first: [Twin; 4],
    ao_layer: [Twin; 4],
    /// The render frame the layer's AO history is of.
    ao_frame: Option<u32>,
    /// The least view depth of the see-through fragments at a pixel.
    nearest: ColourTarget,
    /// The glass's light times its opacity, and its opacity.
    glass: ColourTarget,
    step: Viewed,
    last: Viewed,
    slate: Viewed,
    alpha: Com,
    least: Com,
    painter: Com,
    /// What a later draw's blend is to its program, by `Class`.
    classes: [Viewed; 3],
}

impl Kept {
    fn make(thread: &Thread, frame: &Frame, depth: raw::HwResource) -> Option<Self> {
        let twin = |index| Twin::of(frame.device, frame.texture(index)?);
        let four = |_: ()| Some([twin(AO_HISTORY[0])?, twin(AO_HISTORY[1])?, twin(AO_HISTORY[2])?, twin(AO_HISTORY[3])?]);
        let scene = twin(GENERIC0)?;
        let size = Size { width: scene.desc.width, height: scene.desc.height };
        Some(Self {
            device: frame.device,
            frame: Viewed::view_of(frame.device, scene, None)?,
            depth: Viewed::view_of(frame.device, Twin::of(frame.device, depth)?, Some(R24_UNORM_X8))?,
            half_depth: twin(HALF_DEPTH)?,
            sun: twin(SUN_SHADOW)?,
            sheet: Viewed::view_of(frame.device, twin(ALBEDO)?, None)?,
            ao_first: four(())?,
            ao_layer: four(())?,
            ao_frame: None,
            nearest: ColourTarget::make(thread, size, R32_FLOAT)?,
            glass: ColourTarget::make(thread, size, R16G16B16A16_FLOAT)?,
            step: mode_texture(frame.device, STEP)?,
            last: mode_texture(frame.device, LAST)?,
            slate: mode_texture(frame.device, SLATE)?,
            alpha: blend_state(frame.device, &on_every_target(ALPHA))?,
            least: blend_state(frame.device, &on_every_target(LEAST))?,
            painter: last_depth(frame.device)?,
            // The pane's light counts once (red), by the fragment's alpha
            // (green), or not; blue says the texel is there.
            classes: [
                texel_texture(frame.device, [255, 0, 255, 255])?,
                texel_texture(frame.device, [0, 0, 255, 255])?,
                texel_texture(frame.device, [0, 255, 255, 255])?,
            ],
        })
    }

    fn fits(&self, frame: &Frame, depth: raw::HwResource) -> bool {
        let fits = |twin: &Twin, index| frame.texture(index).is_some_and(|texture| twin.fits(texture));
        self.device == frame.device
            && fits(&self.frame.twin, GENERIC0)
            && self.depth.twin.fits(depth)
            && fits(&self.half_depth, HALF_DEPTH)
            && fits(&self.sun, SUN_SHADOW)
            && fits(&self.sheet.twin, ALBEDO)
            && self.ao_first.iter().zip(AO_HISTORY).all(|(twin, index)| fits(twin, index))
    }
}

static KEPT: Lock<Option<ThreadBound<Kept>>> = Lock::new(None);

/// The render output closes: the device's textures go with it.
pub fn close(thread: &Thread) {
    KEPT.with(thread, |slot| *slot = None);
    DECAL_BLENDS.with(thread, |slot| *slot = None);
}

/// The state objects of the run's own, as addresses, while it runs.
#[derive(Clone, Copy)]
struct Own {
    alpha: u32,
    least: u32,
    painter: u32,
}

static OWN: Lock<Option<Own>> = Lock::new(None);

/// A pass's states as the backend is shown them for one of the run's draws.
struct Shown(UnsafeCell<[u32; 5]>);

// SAFETY: written on the render thread alone, inside the hook at the entry
// of the function that reads it; that function returns before the next write.
unsafe impl Sync for Shown {}

static SHOWN: Shown = Shown(UnsafeCell::new([0; 5]));

/// What one of the run's own draws replaces of a pass's states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaced {
    /// The blend: the alpha alone is written (the albedo's, before the sheets).
    Alpha,
    /// The blend: the least value written stays (the nearest sheet's depth).
    Least,
    /// The blend: a decal's on glass.
    Decal(Decal),
    /// The depth-stencil: the last fragment kept stays.
    Depth,
}

/// At `glass_layer.states` during one of the run's own draws: the
/// backend takes the pass's states with one of them replaced by the run's.
pub fn show(ctx: &mut Context<'_>, replaced: Replaced) {
    let own = OWN.with(ctx.thread(), |own| *own).expect("glass_layer: a draw of the run's outside the run");
    // SAFETY: ECX is the res_state the function is about to read: +4, +8,
    // +0Ch and +10h of it (0x3D77A6..0x3D77E5) and nothing else.
    let (rasterizer, depth_stencil, blend, stencil_ref) = unsafe {
        let state = raw::site::glass_layer_states::state(ctx).expect("the pass's states");
        (read(state.rasterizer()), read(state.depth_stencil()), read(state.blend()), read(state.stencil_ref()))
    };
    let shown = match replaced {
        Replaced::Alpha => [0, rasterizer, depth_stencil, own.alpha, stencil_ref],
        Replaced::Least => [0, rasterizer, depth_stencil, own.least, stencil_ref],
        Replaced::Decal(decal) => [0, rasterizer, depth_stencil, on_glass(ctx.thread(), blend, decal), stencil_ref],
        Replaced::Depth => [0, rasterizer, own.painter, blend, stencil_ref],
    };
    // SAFETY: `Shown`'s rule: this hook, on the render thread.
    unsafe { SHOWN.0.get().write(shown) };
    ctx.set_reg(Reg::Ecx, SHOWN.0.get() as usize as u32);
}

/// The layer run of one frame, from its start after the water to `finish`.
/// Between the two its steps are called in order, the caller saying which
/// is running (the hooks the stages and draws re-enter ask).
pub struct Pass {
    frame: Frame,
    depth: Resource,
    kept: Kept,
    region: Region,
    gbuffer: raw::Stage,
    temporal: bool,
}

impl Pass {
    /// At `glass_layer.stage_done` after the water: the first layer kept
    /// and the slate cleaned for the glass.
    pub fn begin(ctx: &Context<'_>, region: Region) -> Pass {
        let thread = ctx.thread();
        // SAFETY: the site, on the render thread.
        let frame = unsafe { Frame::at(ctx) }.expect("glass_layer: the frame's renderer, context and device");
        let (depth_view, depth) = frame.depth().expect("glass_layer: the frame's depth-stencil");
        let old = KEPT.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok());
        let mut kept = match old {
            Some(kept) if kept.fits(&frame, depth.0) => kept,
            other => {
                drop(other);
                DECAL_BLENDS.with(thread, |slot| *slot = None);
                Kept::make(thread, &frame, depth.0).expect("glass_layer: the kept targets")
            }
        };
        let address = |state: &Com| state.ptr() as usize as u32;
        let own = Own {
            alpha: address(&kept.alpha),
            least: address(&kept.least),
            painter: address(&kept.painter),
        };
        OWN.with(thread, |slot| *slot = Some(own));
        // One order for every frame: a later sheet wins a tie with an earlier.
        DRAWN.with(thread, |sheets| sheets.surfaces[..sheets.count].sort_unstable());
        let texture = |index| frame.texture(index).expect("glass_layer: a frame target");
        let gbuffer = frame.stage(GBUFFER).expect("glass_layer: the G-buffer stage");
        // SAFETY: the view the stages draw this frame, on the render thread.
        let (render_frame, temporal) = unsafe {
            let view = frame.context.scene_view().expect("glass_layer: the scene view");
            let options = raw::image::render_options_global().options().expect("glass_layer: the render options");
            (read(view.render_frame()), read(options.post_process_quality()) == 3 && read(options.ssao_temporal()) != 0)
        };

        // The first layer: its frame, and what a later stage of it still
        // reads. The run draws inside the region alone; what it clears whole
        // is copied whole.
        frame.copy_part(kept.frame.twin.texture.0, texture(GENERIC0), region.rect);
        frame.copy(kept.depth.twin.texture.0, depth.0);
        frame.copy(kept.half_depth.texture.0, texture(HALF_DEPTH));
        frame.copy(kept.sun.texture.0, texture(SUN_SHADOW));
        if temporal {
            // The AO filters over its last frame: each layer over its own. A
            // layer history older than the last frame is none (cleared).
            let fresh = kept.ao_frame == Some(render_frame.wrapping_sub(1));
            for ((first, layer), index) in kept.ao_first.iter().zip(&kept.ao_layer).zip(AO_HISTORY) {
                frame.copy(first.texture.0, texture(index));
                if fresh {
                    frame.copy(texture(index), layer.texture.0);
                }
            }
            if !fresh {
                let history = AO_HISTORY.map(|index| frame.target(index));
                frame.bind(history);
                // SAFETY: the backend's packed-colour clear of the bound targets.
                unsafe { raw::engine_clear_render_targets(Some(frame.backend), 0) };
            }
            kept.ao_frame = Some(render_frame);
        }

        // A clean slate for what the stages accumulate, and no stencil: the
        // glass alone will have one.
        frame.bind([frame.target(ACCUM_DIFFUSE), frame.target(ACCUM_SPECULAR), frame.target(LOCAL_SPECULAR), None]);
        // SAFETY: the frame-start clears of these targets, by the engine's own
        // functions (perform_surfaces_clearing 0x13C660 and each stage's
        // clear_surfaces); the stencil of the base depth-stencil, depth kept.
        unsafe {
            raw::engine_clear_render_targets(Some(frame.backend), 0);
            for stage in [AO, AMBIENT, SUN_MASK].into_iter().filter_map(|slot| frame.stage(slot)) {
                raw::engine_stage_clear_surfaces(Some(stage));
            }
            raw::engine_context_clear_depth_stencil(Some(frame.d3d), depth_view, CLEAR_STENCIL, 1.0, 0);
        }
        Pass { frame, depth, kept, region, gbuffer, temporal }
    }

    fn confine(&self) {
        self.frame.scissor(self.region.in_viewport(&self.frame.viewport()));
    }

    /// The frame's one-layer surfaces through the G-buffer pass's own draw,
    /// in the run's order.
    fn draw(&self, ctx: &Context<'_>) {
        // render_models re-enters `collect`'s site: the list is copied out of its lock.
        let (surfaces, count) = DRAWN.with(ctx.thread(), |sheets| (sheets.surfaces, sheets.count));
        let range = [surfaces.as_ptr(), surfaces[count..].as_ptr()];
        let mut draws = 0u32;
        // SAFETY: render_models over a list of this frame's surfaces (their
        // addresses, begin and end), as execute calls it for the world's
        // colour pass (0x177CD2): no pre-pass, not the first person.
        unsafe { raw::engine_gbuffer_render_models(range.as_ptr().cast(), Some(self.gbuffer), &mut draws, 0, 0) };
    }

    /// The albedo's alpha 1 over the region (`Replaced::Alpha`): the sheets'
    /// is then the only other value there. A decal the frame drew into the
    /// albedo (`draw_to_gbuffer`) left its own.
    pub fn slate(&self) {
        let frame = &self.frame;
        self.confine();
        frame.slots([null_mut(), null_mut(), null_mut(), self.kept.slate.view.ptr()]);
        frame.composite();
        frame.fill(frame.target(ALBEDO).expect("glass_layer: the albedo"));
    }

    /// The view depth of the nearest see-through fragment at each pixel:
    /// every sheet drawn with no depth buffer, the least depth staying
    /// (`Replaced::Least`). A 32-bit float tells sheets apart that the
    /// 24-bit depth cannot.
    pub fn nearest(&self, ctx: &Context<'_>) {
        let frame = &self.frame;
        let nearest = self.kept.nearest.target();
        const NONE: [f32; 4] = [f32::MAX; 4];
        // SAFETY: the target's own view cleared; it alone bound, with no
        // depth-stencil, as the backend's fields are set by the stages.
        unsafe {
            raw::engine_context_clear_render_target_view(Some(frame.d3d), read(nearest.view()) as usize as *mut c_void, NONE.as_ptr());
            raw::engine_set_render_targets(Some(nearest), None, None, None, Some(frame.backend));
            write(frame.backend.depth_stencil(), 0);
            write(frame.backend.depth_stencil_dirty(), 1);
        }
        self.confine();
        frame.slots([null_mut(), null_mut(), null_mut(), self.kept.last.view.ptr()]);
        self.draw(ctx);
        frame.release();
    }

    /// The see-through texels into the G-buffer, over the first layer's:
    /// of each pixel's fragments in front of the opaque depth and in the
    /// nearest's plane, the last drawn (`Replaced::Depth`).
    pub fn sheets(&self, ctx: &Context<'_>) {
        let frame = &self.frame;
        // Patch 427's order: albedo first.
        frame.bind([frame.target(ALBEDO), frame.target(NORMAL), frame.target(PARAMETERS), None]);
        self.confine();
        let nearest = self.kept.nearest.shader_view();
        frame.slots([self.kept.depth.view.ptr(), nearest as usize as *mut c_void, null_mut(), self.kept.step.view.ptr()]);
        self.draw(ctx);
        frame.slots([null_mut(), null_mut(), null_mut(), self.kept.step.view.ptr()]);
        frame.copy_part(self.kept.sheet.twin.texture.0, frame.texture(ALBEDO).expect("glass_layer: the albedo"), self.region.rect);
    }

    /// Target 9 from the depth the glass wrote, then the decals on the glass
    /// (`Replaced::Decal`): the materials drawn into the albedo, as the
    /// G-buffer stage draws them after that copy (0x177D30), and the decals'
    /// stage. The first have no stencil test and darken the albedo beside the
    /// glass once more, which nothing reads after the frame's composition.
    pub fn decals(&self, ctx: &Context<'_>) {
        position(ctx, &self.frame, self.gbuffer);
        self.confine();
        // SAFETY: the G-buffer stage's own draw of the view's list, as its
        // execute calls it: it binds the albedo and the base depth itself.
        unsafe { raw::engine_gbuffer_render_forward_models(Some(self.gbuffer)) };
        self.confine();
        if let Some(stage) = self.frame.stage(DECALS) {
            // SAFETY: the stage's own execute, as execute_stages calls it.
            unsafe { raw::engine_stage_execute(Some(stage)) };
        }
    }

    /// The lighting stages again, over the glass.
    pub fn light(&self) {
        let frame = &self.frame;
        let step = self.kept.step.view.ptr();
        let sheet = self.kept.sheet.view.ptr();
        // A place without a stage is passed over, as execute_stages passes it.
        for (slot, stage) in AGAIN.into_iter().filter_map(|slot| Some((slot, frame.stage(slot)?))) {
            // A stage leaves the rectangle of its last viewport; each begins
            // under the region's.
            self.confine();
            if slot == COMPOSITION {
                frame.slots([null_mut(), null_mut(), sheet, step]);
            }
            // SAFETY: the stage's own execute, as execute_stages calls it.
            unsafe { raw::engine_stage_execute(Some(stage)) };
            if slot == COMPOSITION {
                frame.slots([null_mut(), null_mut(), null_mut(), step]);
            }
        }
    }

    /// The glass laid over the kept frame, and the first layer back for the
    /// stages that follow.
    pub fn finish(self, ctx: &Context<'_>) {
        let Pass { frame, depth, kept, region, gbuffer, temporal } = self;
        let texture = |index| frame.texture(index).expect("glass_layer: a frame target");
        frame.scissor(region.in_viewport(&frame.viewport()));

        // The glass's light by its opacity (the albedo's alpha), then that
        // over the kept frame, through the resolve's effect: its program is the
        // pack's composite. A pixel outside the region has no glass.
        let glass = kept.glass.target();
        frame.bind([Some(glass), None, None, None]);
        // SAFETY: the backend's clear of the bound target.
        unsafe { raw::engine_clear_render_targets(Some(frame.backend), 0) };
        let lit = kept.glass.shader_view();
        frame.slots([kept.sheet.view.ptr(), null_mut(), null_mut(), kept.step.view.ptr()]);
        frame.composite();
        frame.fill(glass);
        frame.slots([null_mut(), kept.frame.view.ptr(), lit as usize as *mut c_void, kept.last.view.ptr()]);
        frame.composite();
        frame.fill(frame.target(GENERIC0).expect("glass_layer: generic0"));
        frame.slots([null_mut(); 4]);

        // The first layer back.
        frame.copy(depth.0, kept.depth.twin.texture.0);
        position(ctx, &frame, gbuffer);
        frame.copy(texture(HALF_DEPTH), kept.half_depth.texture.0);
        frame.copy(texture(SUN_SHADOW), kept.sun.texture.0);
        if temporal {
            for ((first, layer), index) in kept.ao_first.iter().zip(&kept.ao_layer).zip(AO_HISTORY) {
                frame.copy(layer.texture.0, texture(index));
                frame.copy(texture(index), first.texture.0);
            }
        }
        frame.scissor(Rect::of_viewport(&frame.viewport()));

        // What the frame draws from here on reads the pane at its pixel.
        let laid = Laid { nearest: kept.nearest.shader_view(), glass: lit, classes: [0, 1, 2].map(|class| kept.classes[class].view.ptr() as usize as u32), told: None };
        laid.show(frame.d3d, true);
        let thread = ctx.thread();
        LAID.with(thread, |slot| *slot = Some(laid));
        OWN.with(thread, |slot| *slot = None);
        KEPT.with(thread, |slot| *slot = Some(ThreadBound::new(thread, kept)));
    }
}

/// The pane as the frame's later draws read it (pack glass-layer's forward
/// and particle programs): shader views by their addresses, alive in `KEPT`
/// while this is set.
#[derive(Clone, Copy)]
struct Laid {
    /// The view depth of the nearest sheet, at slot 123.
    nearest: u32,
    /// Its light times its opacity, and its opacity, at slot 124.
    glass: u32,
    classes: [u32; 3],
    /// The class at slot 122.
    told: Option<Class>,
}

impl Laid {
    /// The pane's two textures bound, or not: without them a program finds
    /// no pane at its pixel.
    fn show(&self, d3d: raw::ImmediateContext, shown: bool) {
        let views = if shown { [self.nearest, self.glass] } else { [0; 2] }.map(|view| view as usize as *mut c_void);
        // SAFETY: slots the engine never binds; the views are alive, see `Laid`.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(d3d), FIRST_SLOT + 1, 2, views.as_ptr()) };
    }
}

static LAID: Lock<Option<Laid>> = Lock::new(None);

/// The device's immediate context, inside a stage's execute.
fn immediate() -> raw::ImmediateContext {
    // SAFETY: the render thread, inside a stage's execute: the device and
    // its context are the frame's.
    unsafe { raw::image::device_global().device().and_then(|device| device.context()) }.expect("glass_layer: the device's context")
}

/// The blends met, by their state objects' addresses (a state lives as long
/// as the device; the engine's own cache holds 32).
static BLENDS: Lock<([(u32, Blend); 48], usize)> = Lock::new(([(0, Blend::NONE); 48], 0));

/// At `glass_layer.states` after the layer was laid: the blend of the pass
/// whose states the backend is taking.
pub fn blend(ctx: &Context<'_>) -> Blend {
    // SAFETY: ECX is the res_state the function is about to read.
    let state = unsafe { read(raw::site::glass_layer_states::state(ctx).expect("the pass's states").blend()) };
    BLENDS.with(ctx.thread(), |(known, count)| {
        if let Some((_, blend)) = known[..*count].iter().find(|(address, _)| *address == state) {
            return *blend;
        }
        let desc = blend_desc(state);
        let blend = Blend { enabled: desc[2] != 0, source: desc[3], destination: desc[4], operation: desc[5] };
        if *count < known.len() {
            known[*count] = (state, blend);
            *count += 1;
        }
        blend
    })
}

/// Tells the programs of the draws that follow how their blend takes the
/// pane's light: a texel at slot 122, or none for a blend whose fragments
/// are drawn as they are.
pub fn tell(thread: &Thread, class: Option<Class>) {
    let view = LAID.with(thread, |laid| {
        let laid = laid.as_mut()?;
        (laid.told != class).then(|| {
            laid.told = class;
            class.map_or(0, |class| laid.classes[class as usize])
        })
    });
    if let Some(view) = view {
        let view = view as usize as *mut c_void;
        // SAFETY: a slot the engine never binds; the view is alive, see `Laid`.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(immediate()), FIRST_SLOT, 1, &view) };
    }
}

/// At `glass_layer.scissor` after the layer was laid: a viewport is being
/// set. The first person's draws have their own, whose depth range ends
/// before the world's begins (foreground_begin 0x13E083): they are in front
/// of every pane, and find none.
pub fn foreground(ctx: &Context<'_>) {
    // SAFETY: set_viewports' ESI at the site, the viewport's six floats.
    let [.., far]: [f32; 6] = unsafe { floats(raw::site::glass_layer_scissor::viewport(ctx).expect("the viewport").floats()) };
    if let Some(laid) = LAID.with(ctx.thread(), |laid| *laid) {
        laid.show(immediate(), far >= 1.0);
    }
}

/// The frame's forward draws are done: nothing of the layer stays bound.
pub fn lift(thread: &Thread) {
    if LAID.with(thread, |laid| laid.take()).is_some() {
        let none = [null_mut::<c_void>(); 4];
        // SAFETY: slots the engine never binds.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(immediate()), FIRST_SLOT, 4, none.as_ptr()) };
    }
}

/// Target 9 is a copy of the hardware depth (0x177CD7..0x177D27): made again
/// from the depth as it is now.
fn position(ctx: &Context<'_>, frame: &Frame, gbuffer: raw::Stage) {
    // SAFETY: the stage's effect_copy_depth_rt and the texture it reads,
    // then its fill of target 9, which lets go of the reference added here.
    unsafe {
        let effect = gbuffer.copy_depth().expect("glass_layer: the depth copy's effect");
        write(effect.technique(), 0);
        raw::engine_apply_effect_pass(Some(effect));
        let source = crate::hud_options::scaled_depth(ctx.thread())
            .map(super::render_size::DepthTexture::texture)
            .or_else(|| frame.backend.render_output().and_then(|output| output.depth_texture()));
        let name = raw::image::depth_texture_name().text().cast_const();
        if raw::engine_ps_texture_set(Some(frame.backend.ps_textures()), name, source) != 0 {
            write(frame.backend.ps_textures_changed(), 1);
        }
        let position = frame.target(POSITION).expect("glass_layer: target 9");
        write(position.references(), read(position.references()) + 1);
        raw::engine_gbuffer_fill_surface(Some(position), Some(frame.context));
        raw::engine_reset_render_targets(Some(frame.backend));
    }
}

/// At `glass_layer.scissor` in the layer's run: the rectangle the engine is
/// about to set for a viewport, kept to the layer's where the viewport is
/// the scene's or a halving of it. A shadow map's is left alone.
pub fn confine(ctx: &Context<'_>, region: &Region) {
    use raw::site::glass_layer_scissor as site;
    // SAFETY: set_viewports' frame at the site: its caller's return address
    // on EBP, the viewport's six floats at ESI, the rectangle's four int32,
    // all written, at EAX.
    unsafe {
        let from = read(site::frame(ctx).expect("set_viewports' frame").return_address());
        if from == raw::image::SHADOW_MAP_VIEWPORT_RETURN {
            return;
        }
        let viewport: [f32; 6] = floats(site::viewport(ctx).expect("the viewport").floats());
        let Some(inside) = region.in_halving(&viewport) else { return };
        let out = site::rect(ctx).expect("the rectangle");
        write(out.left(), inside.left);
        write(out.top(), inside.top);
        write(out.right(), inside.right);
        write(out.bottom(), inside.bottom);
    }
}

/// At `glass_layer.ao_fill` and `.ao_filled` in the layer's run: the AO's
/// own fill sets no viewport, so it draws its half-size target under the
/// rectangle last set. This sets one.
pub fn scissor_now(rect: Rect) {
    let d3d = Some(immediate());
    // SAFETY: one D3D11_RECT, read in the call.
    unsafe { raw::engine_context_rs_set_scissor_rects(d3d, 1, (&raw const rect).cast()) };
}

/// The AO's `prev_view` as the frame's first AO found it: last frame's view.
static PREV_VIEW: Lock<[f32; 16]> = Lock::new([0.0; 16]);

/// At `glass_layer.ao_begin` in the opaque frame.
pub fn keep_prev_view(thread: &Thread) {
    // SAFETY: the stage's static, which the render thread alone reads and writes.
    let view = unsafe { floats(raw::image::ao_statics().prev_view()) };
    PREV_VIEW.with(thread, |kept| *kept = view);
}

/// At `glass_layer.ao_begin` in the layer run: the first execute left this
/// frame's view there; the layer's last frame had the same camera.
pub fn restore_prev_view(thread: &Thread) {
    let view = PREV_VIEW.with(thread, |kept| *kept);
    // SAFETY: as keep_prev_view.
    unsafe { write_floats(raw::image::ao_statics().prev_view(), view) };
}

/// At `glass_layer.rain_map` in the layer run: the rain map's matrix as the
/// first execute left it on the renderer, in place of a second map.
pub fn rain_matrix(ctx: &Context<'_>) {
    use raw::site::glass_layer_rain_map as site;
    // SAFETY: the site's ESI is the stage, its [esp+8] the 16 floats the
    // skipped call would fill; the renderer's +60h holds this frame's (0x17CC39).
    unsafe {
        let stage = site::stage(ctx).expect("the pre-rain stage");
        let frame = site::frame(ctx).expect("the pre-rain frame");
        let matrix: [f32; 16] = floats(stage.renderer().expect("the renderer").rain_matrix());
        write_floats(frame.matrix(), matrix);
    }
}

/// At `glass_layer.resolve`: generic1 as the distortion reads it, in place
/// of the one-layer resolve's draw (no G-buffer row holds a stipple).
pub fn frame_to_generic1(ctx: &Context<'_>) {
    const GENERIC1: usize = 56;
    // SAFETY: the site's ESI is the stage; its context's targets 55 and 56
    // are made; the engine's own copy between them is the same call (0x1ABA64).
    unsafe {
        let stage = raw::site::glass_layer_resolve::stage(ctx).expect("the distortion stage");
        let table = stage.context().and_then(|context| context.targets()).expect("the render targets");
        let texture = |index| table.places().at(index).target()?.texture()?.hw_resource();
        let d3d = raw::image::device_global().device().and_then(|device| device.context());
        raw::engine_context_copy_resource(d3d, texture(GENERIC1), texture(GENERIC0));
    }
}

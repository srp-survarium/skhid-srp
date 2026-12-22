//! The glass layer's engine side (patch 447, docs/notes/glass-layer.md): the
//! one-layer surfaces the frame's G-buffer pass drew, the targets kept while
//! the lighting stages run a second time over their see-through texels, and
//! the engine calls of that run.

use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut, write};

use super::back_buffer::Desc;
use super::world::{floats, read, write_floats};
use super::{Context, Lock, Thread, ThreadBound};
use crate::raw;

/// The stages executed again over the layer, in the frame's order: decals,
/// pre-rain, AO, ambient, lights, sun mask, composition, fog.
const AGAIN: [usize; 8] = [2, 4, 5, 6, 7, 9, 11, 12];
const GBUFFER: usize = 1;
const AO: usize = 5;
const AMBIENT: usize = 6;
const SUN_MASK: usize = 9;
const COMPOSITION: usize = 11;
const DISTORTION: usize = 19;

/// The mode texture of the pack glass-layer's programs: unbound, the opaque
/// frame; bound, the layer run. The G-buffer programs then keep the
/// see-through texels, and the reflection mask marks glass pixels alone,
/// which it tells by the albedo's alpha at the slot before it.
const MODE_SLOT: u32 = 125;
const GLASS_SLOT: u32 = 124;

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
const GENERIC1: usize = 56;

const CLEAR_STENCIL: u32 = 2;

/// The one-layer surfaces of a frame's opaque G-buffer pass, as the engine's
/// own lists hold surfaces: their addresses, in the order drawn.
pub(crate) const SHEETS: usize = 4096;

struct Sheets {
    surfaces: [u32; SHEETS],
    count: usize,
}

static DRAWN: Lock<Sheets> = Lock::new(Sheets { surfaces: [0; SHEETS], count: 0 });

/// The frame begins: nothing drawn yet.
pub fn forget(thread: &Thread) {
    DRAWN.with(thread, |sheets| sheets.count = 0);
}

pub fn drawn(thread: &Thread) -> usize {
    DRAWN.with(thread, |sheets| sheets.count)
}

/// At `glass_layer.surface`, which the entry reaches for a one-layer
/// material alone: the surface the G-buffer pass is drawing.
pub fn collect(ctx: &Context<'_>) {
    use raw::site::glass_layer_surface as site;
    // SAFETY: render_models' frames at this site: its arguments on EBP, the
    // surface of this turn of its loop at [esp+0Ch].
    let (surface, pre_pass, first_person) = unsafe {
        let args = site::args(ctx).expect("render_models' arguments");
        let surface = site::frame(ctx).and_then(|frame| frame.surface()).expect("the surface being drawn");
        (surface, read(args.pre_pass()) != 0, read(args.first_person()) != 0)
    };
    if pre_pass {
        return; // the colour pass draws it again
    }
    // The layer run draws the world's surfaces under the world's projection.
    // No first-person model has one-layer glass; one that did would lose its
    // see-through texels without a word.
    assert!(!first_person, "glass_layer: a first-person surface with a one-layer material");
    DRAWN.with(ctx.thread(), |sheets| {
        assert!(sheets.count < SHEETS, "glass_layer: more one-layer surfaces in a frame than its list holds");
        sheets.surfaces[sheets.count] = surface.address();
        sheets.count += 1;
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

    fn mode(&self, view: *mut c_void) {
        // SAFETY: one view (or none) into a slot the engine never binds.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), MODE_SLOT, 1, &view) };
    }

    /// The albedo and the mode for the composition's reflection mask.
    fn glass(&self, views: [*mut c_void; 2]) {
        // SAFETY: two views (or none) into slots the engine never binds.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), GLASS_SLOT, 2, views.as_ptr()) };
    }
}

/// A target's texture with a shader view, for the two textures a program
/// reads from slot 125.
struct Viewed {
    twin: Twin,
    view: Com,
}

impl Viewed {
    fn view_of(device: *mut c_void, twin: Twin) -> Option<Self> {
        let mut view = null_mut();
        // SAFETY: a shader-readable texture of this device, its default view.
        let hr = unsafe { raw::engine_device_create_shader_resource_view(device, Some(twin.texture.0), null(), &mut view) };
        // SAFETY: the preceding CreateShaderResourceView returned this pair.
        let view = unsafe { Com::take(hr, view) }?;
        Some(Self { twin, view })
    }
}

/// The 1x1 texture whose presence at slot 125 is the layer's mode.
fn mode_texture(device: *mut c_void) -> Option<Viewed> {
    #[repr(C)]
    struct Initial {
        data: *const u8,
        pitch: u32,
        slice: u32,
    }
    static ONE: [u8; 4] = [255; 4];
    // R8_UNORM (61), one texel, immutable, shader resource.
    let desc = Desc { width: 1, height: 1, mip_levels: 1, array_size: 1, format: 61, samples: 1, usage: 1, bind: 8, ..Desc::default() };
    let initial = Initial { data: ONE.as_ptr(), pitch: 4, slice: 4 };
    let mut texture = None;
    // SAFETY: a full descriptor and one subresource's data, read in the call.
    let hr = unsafe {
        raw::engine_device_create_texture2d(device, (&raw const desc).cast(), (&raw const initial).cast(), &mut texture)
    };
    ((hr as i32) >= 0).then_some(())?;
    Viewed::view_of(device, Twin { texture: Resource(texture?), desc })
}

/// The first layer's targets the run overwrites and a later stage reads.
struct Kept {
    device: *mut c_void,
    /// `generic0`: the lit opaque frame the glass is laid over.
    frame: Viewed,
    depth: Twin,
    position: Twin,
    half_depth: Twin,
    sun: Twin,
    /// The AO's history: the first layer's while the layer's is in the targets.
    ao_first: [Twin; 4],
    ao_layer: [Twin; 4],
    /// The render frame the layer's AO history is of.
    ao_frame: Option<u32>,
    mode: Viewed,
}

impl Kept {
    fn make(frame: &Frame, depth: raw::HwResource) -> Option<Self> {
        let twin = |index| Twin::of(frame.device, frame.texture(index)?);
        let four = |_: ()| Some([twin(AO_HISTORY[0])?, twin(AO_HISTORY[1])?, twin(AO_HISTORY[2])?, twin(AO_HISTORY[3])?]);
        Some(Self {
            device: frame.device,
            frame: Viewed::view_of(frame.device, twin(GENERIC0)?)?,
            depth: Twin::of(frame.device, depth)?,
            position: twin(POSITION)?,
            half_depth: twin(HALF_DEPTH)?,
            sun: twin(SUN_SHADOW)?,
            ao_first: four(())?,
            ao_layer: four(())?,
            ao_frame: None,
            mode: mode_texture(frame.device)?,
        })
    }

    fn fits(&self, frame: &Frame, depth: raw::HwResource) -> bool {
        let fits = |twin: &Twin, index| frame.texture(index).is_some_and(|texture| twin.fits(texture));
        self.device == frame.device
            && fits(&self.frame.twin, GENERIC0)
            && self.depth.fits(depth)
            && fits(&self.position, POSITION)
            && fits(&self.half_depth, HALF_DEPTH)
            && fits(&self.sun, SUN_SHADOW)
            && self.ao_first.iter().zip(AO_HISTORY).all(|(twin, index)| fits(twin, index))
    }
}

static KEPT: Lock<Option<ThreadBound<Kept>>> = Lock::new(None);

/// The render output closes: the device's textures go with it.
pub fn close(thread: &Thread) {
    KEPT.with(thread, |slot| *slot = None);
}

/// At `glass_layer.stage_done` after the water: the layer run. The lock is
/// not held while the stages execute; they re-enter this patch's hooks.
pub fn run(ctx: &Context<'_>) {
    let thread = ctx.thread();
    // SAFETY: the site, on the render thread.
    let frame = unsafe { Frame::at(ctx) }.expect("glass_layer: the frame's renderer, context and device");
    let (depth_view, depth) = frame.depth().expect("glass_layer: the frame's depth-stencil");
    let old = KEPT.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok());
    let mut kept = match old {
        Some(kept) if kept.fits(&frame, depth.0) => kept,
        other => {
            drop(other);
            Kept::make(&frame, depth.0).expect("glass_layer: the kept targets")
        }
    };
    layer(ctx, &frame, depth_view, &depth, &mut kept);
    KEPT.with(thread, |slot| *slot = Some(ThreadBound::new(thread, kept)));
}

fn layer(ctx: &Context<'_>, frame: &Frame, depth_view: *mut c_void, depth: &Resource, kept: &mut Kept) {
    let texture = |index| frame.texture(index).expect("glass_layer: a frame target");
    let gbuffer = frame.stage(GBUFFER).expect("glass_layer: the G-buffer stage");
    // SAFETY: the view the stages draw this frame, on the render thread.
    let (render_frame, temporal) = unsafe {
        let view = frame.context.scene_view().expect("glass_layer: the scene view");
        let options = raw::image::render_options_global().options().expect("glass_layer: the render options");
        (read(view.render_frame()), read(options.post_process_quality()) == 3 && read(options.ssao_temporal()) != 0)
    };

    // The first layer: its frame, and what a later stage of it still reads.
    frame.copy(kept.frame.twin.texture.0, texture(GENERIC0));
    frame.copy(kept.depth.texture.0, depth.0);
    frame.copy(kept.position.texture.0, texture(POSITION));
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

    // The see-through texels into the G-buffer, over the first layer's.
    // Patch 427's order: albedo first.
    frame.bind([frame.target(ALBEDO), frame.target(NORMAL), frame.target(PARAMETERS), None]);
    frame.mode(kept.mode.view.ptr());
    // render_models re-enters `collect`'s site: the list is copied out of its lock.
    let (surfaces, count) = DRAWN.with(ctx.thread(), |sheets| (sheets.surfaces, sheets.count));
    let range = [surfaces.as_ptr(), surfaces[count..].as_ptr()];
    let mut draws = 0u32;
    // SAFETY: render_models over a list of this frame's surfaces (their
    // addresses, begin and end), as execute calls it for the world's colour
    // pass (0x177CD2): no pre-pass, not the first person.
    unsafe { raw::engine_gbuffer_render_models(range.as_ptr().cast(), Some(gbuffer), &mut draws, 0, 0) };
    frame.mode(null_mut());
    // Target 9 is a copy of the hardware depth (0x177CD7..0x177D27).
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

    // SAFETY: the albedo target's own shader view, alive with the target.
    let albedo = unsafe { read(frame.target(ALBEDO).and_then(|target| target.texture()).expect("glass_layer: the albedo").shader_view()) };
    // A place without a stage is passed over, as execute_stages passes it.
    for (slot, stage) in AGAIN.into_iter().filter_map(|slot| Some((slot, frame.stage(slot)?))) {
        if slot == COMPOSITION {
            frame.glass([albedo as usize as *mut c_void, kept.mode.view.ptr()]);
        }
        // SAFETY: the stage's own execute, as execute_stages calls it.
        unsafe { raw::engine_stage_execute(Some(stage)) };
        if slot == COMPOSITION {
            frame.glass([null_mut(); 2]);
        }
    }

    // The layer over the kept frame by its opacity (albedo alpha), through
    // the resolve's effect: its program (pack glass-layer) reads the kept
    // frame at slot 125. Into generic1, then back, as the resolve went.
    // SAFETY: effect_olta's one technique; the system renderer's fill of one
    // target without depth, which lets go of the reference added here.
    unsafe {
        let effect = frame.stage(DISTORTION).and_then(|stage| stage.resolve()).expect("glass_layer: the resolve's effect");
        write(effect.technique(), 0);
        raw::engine_apply_effect_pass(Some(effect));
        frame.mode(kept.frame.view.ptr());
        let target = frame.target(GENERIC1).expect("glass_layer: generic1");
        write(target.references(), read(target.references()) + 1);
        let system = raw::image::system_renderer_global().renderer();
        raw::engine_system_fill_surface(system, Some(target), None, None, None, None, 0);
        frame.mode(null_mut());
        raw::engine_reset_render_targets(Some(frame.backend));
    }
    frame.copy(texture(GENERIC0), texture(GENERIC1));

    // The first layer back for the stages that follow.
    frame.copy(depth.0, kept.depth.texture.0);
    frame.copy(texture(POSITION), kept.position.texture.0);
    frame.copy(texture(HALF_DEPTH), kept.half_depth.texture.0);
    frame.copy(texture(SUN_SHADOW), kept.sun.texture.0);
    if temporal {
        for ((first, layer), index) in kept.ao_first.iter().zip(&kept.ao_layer).zip(AO_HISTORY) {
            frame.copy(layer.texture.0, texture(index));
            frame.copy(texture(index), first.texture.0);
        }
        kept.ao_frame = Some(render_frame);
    }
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

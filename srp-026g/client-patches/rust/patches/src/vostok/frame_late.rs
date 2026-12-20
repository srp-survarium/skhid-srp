//! Patch 425's late first person (the gun layer's step 2; the logic is
//! `patches::frame_gun`; docs/notes/frame-warp.md, "Step 2: the late first
//! person"): the world's G-buffer drawn without the first person, today's AO
//! and god rays given it in their inputs, and after the world's last pass
//! the first person drawn on a depth-stencil of its own and lit by the
//! frame's own deferred stages again, then merged back.
//!
//! - [`FirstPerson`]: the first person's surfaces of a frame's sorted
//!   G-buffer list, kept where its draw is skipped (`gbuffer.first_person`);
//!   drawn again as render_models'
//!   own list ([`FirstPerson::draw`]).
//! - [`StageCall`] at `renderer.stage`: which slot is about to run.
//! - [`Late`]: the targets (the first person's depth-stencil, the AO's depth
//!   D', normals N' and linear depth P'), made through the engine at the
//!   scene's shape; [`Late::prepare`] (D', N', P' of the world with the first
//!   person), [`Late::light`] (the pass), [`Views`] (rt 9's and rt 10's views
//!   swapped, set back when dropped... by `restore`).
//!
//! Every call is on the render thread inside one of the hooks, between two
//! of the game's context calls; the backend's words written are the ones the
//! stages write (its slots, depth-stencils and their changed bytes).

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::NonNull;

use super::context::Context;
use super::device_context::{Child, DepthStencilView, Real, RenderTargetView};
use super::frame_layers::{ColourTarget, Refused, desc_of};
use super::frame_warp::SceneDepth;
use super::hook::Thread;
use super::render_size::{DepthTarget, Size};
use super::world::{floats, read};
use crate::raw;

/// The most first-person surfaces a frame keeps (a gun, its parts, an
/// optic, the hands: some tens).
pub const SURFACES: usize = 256;

/// D3D11_CLEAR_STENCIL.
const CLEAR_STENCIL: u32 = 2;

/// The first person's surfaces of a frame's G-buffer list; `range` is
/// render_models' list (begin, end) over `surfaces`, written where it is
/// drawn.
pub struct FirstPerson {
    surfaces: [u32; SURFACES],
    count: usize,
    range: [u32; 2],
}

/// Why a frame's first person was not kept (its draw then made as today).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlisted {
    /// More surfaces than [`SURFACES`].
    TooMany,
    /// The site's frame or list could not be read.
    NoList,
}

impl FirstPerson {
    pub const EMPTY: FirstPerson = FirstPerson { surfaces: [0; SURFACES], count: 0, range: [0; 2] };

    pub fn count(&self) -> usize {
        self.count
    }

    /// At `gbuffer.first_person`: the frame's sorted list's first-person
    /// surfaces (the model's +114h or the surface's +63h, render_models' own
    /// test 0x1773E1..0x177402).
    pub fn keep(&mut self, ctx: &Context<'_>) -> Result<(), Unlisted> {
        // SAFETY: the context is this site's: EBP stage_gbuffer::execute's
        // frame, its sorted list's bounds written before the site
        // (0x177B4D..0x177B6F).
        let (first, end) = unsafe {
            let frame = raw::site::gbuffer_first_person::frame(ctx).ok_or(Unlisted::NoList)?;
            (frame.list_begin(), frame.list_end())
        };
        let count = match (first, end) {
            (Some(first), Some(end)) => end.index_from(first).ok_or(Unlisted::NoList)?,
            _ => 0,
        };
        self.count = 0;
        let Some(first) = first else { return Ok(()) };
        for place in 0..count {
            // SAFETY: a place below the list's count; each holds a live
            // surface instance for the frame (render_models reads the same).
            let surface = unsafe { first.at(place).surface() }.ok_or(Unlisted::NoList)?;
            // SAFETY: the surface's model (+3Ch) and both bytes, which only
            // the game's thread writes between frames (weapon::set_foreground).
            let foreground = unsafe {
                read(surface.foreground()) != 0 || surface.model().is_some_and(|model| read(model.foreground()) != 0)
            };
            if !foreground {
                continue;
            }
            if self.count == SURFACES {
                return Err(Unlisted::TooMany);
            }
            self.surfaces[self.count] = surface.address();
            self.count += 1;
        }
        Ok(())
    }

    /// render_models of the kept surfaces with the first person's flag, into
    /// whatever the backend has bound (the caller's targets), between
    /// foreground_begin and foreground_end.
    fn draw(&mut self, stage: raw::StageGbuffer, renderer: raw::StageOwner) {
        let begin = self.surfaces.as_ptr() as usize as u32;
        self.range = [begin, begin + 4 * self.count as u32];
        let mut draws = 0u32;
        // SAFETY: the renderer and its G-buffer stage, on the render thread;
        // render_models walks the two words of `range` (our surfaces, live
        // instances of this frame's list) and counts its draws into `draws`,
        // all alive for the call; foreground_begin and
        // foreground_end as the stage brackets its own call (0x177C9E,
        // 0x177CB6).
        unsafe {
            raw::engine_foreground_begin(Some(renderer));
            raw::engine_gbuffer_render_models(self.range.as_ptr().cast(), Some(stage), &mut draws, 0, 1);
            raw::engine_foreground_end(Some(renderer));
        }
    }
}

/// The renderer's stages the pass runs again, read once at a site.
#[derive(Clone, Copy)]
pub struct Stages {
    renderer: raw::StageOwner,
    context: raw::RendererContext,
    gbuffer: raw::StageGbuffer,
    decals: Option<raw::StageDecalsAccumulate>,
    pre_rain: Option<raw::StagePreRain>,
    ambient: Option<raw::StageAmbientLighting>,
    lights: Option<raw::StageLights>,
    shadow_mask: Option<raw::StageShadowMask>,
    composition: Option<raw::StageComposition>,
    forward: Option<raw::StageForward>,
}

impl Stages {
    /// # Safety
    /// `renderer` is the frame's renderer, at a site of its render thread.
    unsafe fn of(renderer: raw::StageOwner) -> Option<Stages> {
        // SAFETY: the caller's: the renderer's context (+1D4h) and its stage
        // vector (+150h), filled by its constructor (0x139B40) for the run.
        unsafe {
            let stages = renderer.stages()?;
            Some(Stages {
                renderer,
                context: renderer.context()?,
                gbuffer: stages.gbuffer()?,
                decals: stages.decals(),
                pre_rain: stages.pre_rain(),
                ambient: stages.ambient(),
                lights: stages.lights(),
                shadow_mask: stages.shadow_mask(),
                composition: stages.composition(),
                forward: stages.forward(),
            })
        }
    }
}

/// `renderer.stage`: the slot of the renderer's stage vector about to run.
pub struct StageCall<'h> {
    pub slot: usize,
    stages: Stages,
    _hook: PhantomData<&'h Context<'h>>,
}

impl<'h> StageCall<'h> {
    pub fn at(ctx: &'h Context<'_>) -> Option<StageCall<'h>> {
        // SAFETY: the context is this site's: EDI the renderer, EBX the place
        // in its stage vector (+150h), ESI the stage about to run.
        let (renderer, place) = unsafe { (raw::site::renderer_stage::renderer(ctx)?, raw::site::renderer_stage::place(ctx)?) };
        // SAFETY: the renderer's vector's begin, written at its constructor.
        let first = unsafe { renderer.stages() }?.address();
        let slot = (place.address().checked_sub(first)? / 4) as usize;
        // SAFETY: the frame's renderer, on its render thread.
        let stages = unsafe { Stages::of(renderer) }?;
        Some(StageCall { slot, stages, _hook: PhantomData })
    }

    pub fn stages(&self) -> Stages {
        self.stages
    }
}

/// `foreground.start`'s view of the renderer, for the pass.
pub fn stages_at_foreground(ctx: &Context<'_>) -> Option<Stages> {
    // SAFETY: the context is foreground.start's: ESI the stage_foreground,
    // its renderer (+8).
    let renderer = unsafe { raw::site::foreground_start::stage(ctx)?.owner()? };
    // SAFETY: the frame's renderer, on its render thread.
    unsafe { Stages::of(renderer) }
}

/// `gbuffer.first_person`'s view of the renderer.
pub fn stages_at_gbuffer(ctx: &Context<'_>) -> Option<Stages> {
    // SAFETY: the context is this site's: EBX the G-buffer stage, its
    // renderer (+8).
    let renderer = unsafe { raw::site::gbuffer_first_person::stage(ctx)?.owner()? };
    // SAFETY: as stages_at_foreground.
    unsafe { Stages::of(renderer) }
}

/// The frame's targets the pass reads and writes, as the context's table
/// holds them.
struct Table {
    position: raw::ResTexture,
    normal: raw::ResTexture,
    normal_target: raw::RenderTarget,
    albedo_target: raw::RenderTarget,
    parameters_target: raw::RenderTarget,
    diffuse: raw::RenderTarget,
    specular: raw::RenderTarget,
    local_specular: Option<raw::RenderTarget>,
}

impl Table {
    /// # Safety
    /// `context` is the frame's renderer context, on its render thread.
    unsafe fn of(context: raw::RendererContext) -> Option<Table> {
        // SAFETY: the caller's: the context's table (+119Ch) and its
        // entries, made with the frame's targets.
        unsafe {
            let table = context.targets()?;
            Some(Table {
                position: table.position()?,
                normal: table.normal()?,
                normal_target: table.normal_target()?,
                albedo_target: table.albedo_target()?,
                parameters_target: table.parameters_target()?,
                diffuse: table.accum_diffuse()?,
                specular: table.accum_specular()?,
                local_specular: table.accum_local_specular(),
            })
        }
    }
}

/// What the pass's targets are made of: the scene's depth-stencil's size,
/// the normals' and the linear depth's formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    size: Size,
    normal: u32,
    position: u32,
}

/// The scene's depth-stencil texture (the render output's, or render scale's
/// own), what the G-buffer draws into.
fn scene_depth_texture(depth: SceneDepth) -> Option<raw::ResTexture> {
    match depth {
        // SAFETY: the render backend's global and its render output, the
        // frame's; its depth res_texture (+D8h).
        SceneDepth::Output => unsafe { raw::image::backend_global().backend()?.render_output()?.depth_texture() },
        SceneDepth::Own(texture) => Some(texture.res_texture()),
    }
}

impl Shape {
    pub fn of(stages: &Stages, depth: SceneDepth) -> Option<Shape> {
        // SAFETY: the frame's context, on its render thread.
        let table = unsafe { Table::of(stages.context) }?;
        // SAFETY: live textures of the engine's: their +1ACh.
        let (normal, position, depth) = unsafe {
            (table.normal.hw_resource()?, table.position.hw_resource()?, scene_depth_texture(depth)?.hw_resource()?)
        };
        let (normal, position, depth) = (desc_of(normal), desc_of(position), desc_of(depth));
        Some(Shape { size: Size { width: depth.width, height: depth.height }, normal: normal.format, position: position.format })
    }
}

/// rt 9's and rt 10's shader views as the engine had them, to set back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Views {
    position: u32,
    normal: Option<u32>,
    context: u32,
}

/// The late first person's targets.
pub struct Late {
    shape: Shape,
    /// The first person's own depth-stencil.
    gun: DepthTarget,
    /// The world's depth with the first person drawn in (D').
    depth: DepthTarget,
    /// The world's normals with the first person's (N').
    normal: ColourTarget,
    /// D' linearised (P'): today's rt 9.
    position: ColourTarget,
}

/// The backend's targets as a pass found them, to set back.
struct Bound {
    targets: [u32; 4],
    depth: u32,
    base: u32,
}

fn backend() -> Option<raw::Backend> {
    // SAFETY: the render backend's global, a pointer the game sets once.
    unsafe { raw::image::backend_global().backend() }
}

impl Bound {
    fn now(backend: raw::Backend) -> Bound {
        // SAFETY: the backend's slots and depth-stencils, plain words the
        // render thread alone writes.
        unsafe {
            Bound {
                targets: [read(backend.render_target0()), read(backend.render_target1()), read(backend.render_target2()),
                          read(backend.render_target3())],
                depth: read(backend.depth_stencil()),
                base: read(backend.base_depth_stencil()),
            }
        }
    }

    /// The backend's slots `targets` and both depth-stencils `depth`, each
    /// marked changed, as set_render_targets (0x11B650) and the stages write
    /// them.
    fn set(backend: raw::Backend, targets: [u32; 4], depth: u32, base: u32) {
        // SAFETY: as now; the views the caller's, alive for the pass.
        unsafe {
            for (i, view) in targets.into_iter().enumerate() {
                let (slot, changed) = match i {
                    0 => (backend.render_target0(), backend.render_target0_changed()),
                    1 => (backend.render_target1(), backend.render_target1_changed()),
                    2 => (backend.render_target2(), backend.render_target2_changed()),
                    _ => (backend.render_target3(), backend.render_target3_changed()),
                };
                if read(slot) != view {
                    slot.write(view);
                    changed.write(1);
                }
            }
            backend.base_depth_stencil().write(base);
            if read(backend.depth_stencil()) != depth {
                backend.depth_stencil().write(depth);
                backend.depth_stencil_dirty().write(1);
            }
        }
    }

    fn back(self, backend: raw::Backend) {
        Bound::set(backend, self.targets, self.depth, self.base);
    }
}

/// A render target's view (+14h).
fn target_view(target: raw::RenderTarget) -> u32 {
    // SAFETY: a target of the engine's, alive for the frame: its +14h.
    unsafe { read(target.view()) }
}

impl Late {
    pub fn make(thread: &Thread, shape: Shape) -> Result<Late, Refused> {
        let gun = DepthTarget::make(thread, shape.size).ok_or(Refused::NoDevice)?;
        let depth = DepthTarget::make(thread, shape.size).ok_or(Refused::NoDevice)?;
        let normal = ColourTarget::make(thread, shape.size, shape.normal)?;
        let position = ColourTarget::make(thread, shape.size, shape.position)?;
        Ok(Late { shape, gun, depth, normal, position })
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// D', N' and P': the world's depth and normals copied, the first
    /// person's G-buffer drawn into them (its normals into N' alone), D'
    /// linearised into P' by the G-buffer stage's own copy_depth_rt. After
    /// the world's G-buffer (slot 2's start).
    pub fn prepare(&self, real: &Real<'_>, stages: &Stages, depth: SceneDepth, first_person: &mut FirstPerson) -> bool {
        let (Some(backend), Some(table)) = (backend(), unsafe { Table::of(stages.context) }) else { return false };
        // SAFETY: live textures of the engine's: their +1ACh.
        let sources = unsafe { (table.normal.hw_resource(), scene_depth_texture(depth).and_then(|t| t.hw_resource())) };
        let (Some(normal), Some(scene), Some(into_normal), Some(into_depth)) =
            (sources.0, sources.1, self.normal.resource(), self.depth.texture().and_then(|t| unsafe { t.res_texture().hw_resource() }))
        else {
            return false;
        };
        // SAFETY: our targets made of the sources' size and formats (Shape),
        // the sources the engine's for the frame, none mapped.
        unsafe {
            real.copy_resource(into_normal, normal);
            real.copy_resource(into_depth, scene);
        }
        let found = Bound::now(backend);
        let n = self.normal.view().map_or(0, |view| view.address());
        Bound::set(backend, [n, 0, 0, 0], self.depth.view(), self.depth.view());
        first_person.draw(stages.gbuffer, stages.renderer);
        found.back(backend);
        self.linearise(stages)
    }

    /// P' = copy_depth_rt of D' (0x177CDE..0x177D2C: technique 0 of the
    /// stage's effect, D' as t_depth_render_target, fill_surface of P').
    fn linearise(&self, stages: &Stages) -> bool {
        let (Some(backend), Some(texture)) = (backend(), self.depth.texture()) else { return false };
        // SAFETY: the G-buffer stage's copy effect (+5Ch), applied as the
        // stage applies it; the backend's pixel textures on the render
        // thread; D''s texture and P''s target ours, alive for the call
        // (fill_surface lets the one reference `lent` gave go).
        unsafe {
            let Some(effect) = stages.gbuffer.copy_depth_effect() else { return false };
            effect.technique().write(0);
            raw::engine_apply_effect_pass(Some(effect));
            if raw::engine_ps_texture_set(Some(backend.ps_textures()), c"t_depth_render_target".as_ptr().cast(),
                                          Some(texture.res_texture())) != 0
            {
                backend.ps_textures_changed().write(1);
            }
            raw::engine_fill_target(Some(self.position.lent()), Some(stages.context));
        }
        true
    }

    /// rt 9's shader view P''s (and rt 10's N''s with `normal`): the views
    /// the engine had, to set back with [`Late::restore`].
    pub fn swap(&self, stages: &Stages, normal: bool) -> Option<Views> {
        // SAFETY: the frame's context, on its render thread.
        let table = unsafe { Table::of(stages.context) }?;
        let (position, normals) = (self.position.texture()?, self.normal.texture()?);
        // SAFETY: the engine's two textures and ours, all alive for the
        // frame; +1B4h, the view every flush of a slot binds (0x3D6B5E).
        unsafe {
            let views = Views {
                position: read(table.position.shader_view()),
                normal: normal.then(|| read(table.normal.shader_view())),
                context: stages.context.address(),
            };
            table.position.shader_view().write(read(position.shader_view()));
            if normal {
                table.normal.shader_view().write(read(normals.shader_view()));
            }
            Some(views)
        }
    }

    /// The engine's views set back.
    pub fn restore(stages: &Stages, views: Views) {
        if stages.context.address() != views.context {
            return;
        }
        // SAFETY: as swap: the engine's textures of the same context.
        unsafe {
            let Some(table) = Table::of(stages.context) else { return };
            table.position.shader_view().write(views.position);
            if let Some(normal) = views.normal {
                table.normal.shader_view().write(normal);
            }
        }
    }

    /// The pass, at slot 22's start: the first person drawn on a
    /// depth-stencil of its own (the scene's depth then, its stencil clear:
    /// the world's surfaces nearer than it hide it as they did, and only its
    /// pixels are marked), lit by the deferred stages again (the lights that
    /// `reaches` gives) and composed into generic0 at its pixels, its
    /// emission; then that depth copied back into the scene's: today's
    /// depth. rt 9's view is P''s already (the caller's swap).
    pub fn light(&self, real: &Real<'_>, stages: &Stages, depth: SceneDepth, first_person: &mut FirstPerson,
                 reaches: impl Fn(Light) -> bool) -> bool {
        let (Some(backend), Some(table)) = (backend(), unsafe { Table::of(stages.context) }) else { return false };
        // SAFETY: the scene's depth texture, the engine's for the frame, and ours: their +1ACh.
        let (scene, gun) = unsafe {
            (scene_depth_texture(depth).and_then(|t| t.hw_resource()),
             self.gun.texture().and_then(|t| t.res_texture().hw_resource()))
        };
        let (Some(scene), Some(gun), Some(gun_at)) = (scene, gun, NonNull::new(self.gun.view() as usize as *mut c_void))
        else {
            return false;
        };
        // SAFETY: one size and format (Shape: both made of the scene's), neither mapped.
        unsafe { real.copy_resource(gun, scene) };
        // SAFETY: our depth-stencil's view, alive while `self` is.
        let gun_view: Child<'_, DepthStencilView> = unsafe { Child::borrowed(gun_at) };
        real.clear_depth_stencil(gun_view, CLEAR_STENCIL, 1.0, 0);
        let found = Bound::now(backend);
        // its G-buffer, as slot 1 binds it (0x177C40..0x177C4E)
        Bound::set(backend, [target_view(table.normal_target), target_view(table.albedo_target),
                             target_view(table.parameters_target), 0], self.gun.view(), self.gun.view());
        first_person.draw(stages.gbuffer, stages.renderer);
        // the accumulators as the frame's start leaves them (perform_surfaces_clearing 0x13C766..0x13C789)
        let local_specular = table.local_specular.filter(|_| ssr());
        for target in [Some(table.diffuse), Some(table.specular), local_specular].into_iter().flatten() {
            if let Some(view) = NonNull::new(target_view(target) as usize as *mut c_void) {
                // SAFETY: the engine's target's view, alive for the frame.
                let view: Child<'_, RenderTargetView> = unsafe { Child::borrowed(view) };
                real.clear_render_target(view, [0.0; 4]);
            }
        }
        // SAFETY: the renderer's stages, on the render thread, each run as
        // execute_stages runs it (ECX the stage), on our depth-stencil.
        unsafe {
            if let Some(stage) = stages.decals {
                raw::engine_decals_execute(Some(stage));
            }
            if let Some(stage) = stages.pre_rain {
                raw::engine_pre_rain_execute(Some(stage));
            }
            if let Some(stage) = stages.ambient {
                raw::engine_ambient_execute(Some(stage));
            }
        }
        if let Some(lights) = stages.lights.filter(|&lights| lights_on(lights)) {
            // as stage_lights::execute (0x193415..0x1934CC): the world matrix the identity, its two targets
            Bound::set(backend, [target_view(table.diffuse), target_view(local_specular.unwrap_or(table.specular)), 0, 0],
                       self.gun.view(), self.gun.view());
            const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
            // SAFETY: the frame's context, on the render thread; set_w copies the 16 floats.
            unsafe { raw::engine_context_set_w(IDENTITY.as_ptr(), Some(stages.context)) };
            for light in visible_lights(stages) {
                if light.drawn() && reaches(light) {
                    // SAFETY: the lights stage and a light of its visible
                    // list, as stage_lights::execute calls it (0x19350F).
                    unsafe { raw::engine_render_light(Some(lights), Some(light.0)) };
                }
            }
        }
        // SAFETY: as above.
        unsafe {
            if let Some(stage) = stages.shadow_mask {
                raw::engine_shadow_mask_execute(Some(stage));
            }
            if let Some(stage) = stages.composition {
                raw::engine_composition_execute(Some(stage));
            }
        }
        // its emission, in its first-person pass (patch 385's)
        if let Some(forward) = stages.forward {
            // SAFETY: the renderer, as the opaque forward stage brackets its
            // first-person draws (0x1ABD91, 0x1ABDA8).
            unsafe { raw::engine_foreground_begin(Some(stages.renderer)) };
            super::emission::draw_first_person_of(forward);
            // SAFETY: as above.
            unsafe { raw::engine_foreground_end(Some(stages.renderer)) };
        }
        found.back(backend);
        // SAFETY: as the first copy, the other way.
        unsafe { real.copy_resource(scene, gun) };
        true
    }
}

/// stage_lights::execute's own tests (0x19337B..0x1933BE): the stage on and
/// the deferred lights' option (its effects are made at the stage's load).
fn lights_on(lights: raw::StageLights) -> bool {
    // SAFETY: the renderer's lights stage and the render options' global: two bytes.
    unsafe {
        let option = raw::image::render_options_global().options().is_some_and(|o| read(o.deferred_lights()) != 0);
        read(lights.enabled()) != 0 && option
    }
}

/// `options::use_ssr` (0x3CD460): SSR on (opt+134h) at a lighting quality of
/// 2 or more (opt+D8h): the local lights' specular into rt 7.
fn ssr() -> bool {
    // SAFETY: the render options' global, set once; two of its words.
    unsafe {
        let Some(options) = raw::image::render_options_global().options() else { return false };
        read(options.use_ssr()) != 0 && read(options.lighting_quality()) >= 2
    }
}

/// A light of the frame's visible list.
#[derive(Clone, Copy)]
pub struct Light(raw::Light);

impl Light {
    /// Drawn by stage_lights::execute (enabled, and not hi-Z-occluded without
    /// a refresh: 0x1934E5..0x19350B).
    fn drawn(self) -> bool {
        // SAFETY: a light of the frame's list, alive for the frame; three bytes.
        unsafe {
            let hiz = raw::image::render_options_global().options().is_some_and(|o| read(o.use_hiz_occlusion()) != 0);
            read(self.0.enabled()) != 0 && !(hiz && read(self.0.occluded()) != 0 && read(self.0.refresh()) == 0)
        }
    }

    /// Its position, range, whether a spot, and its penumbra.
    pub fn place(self) -> ([f32; 3], f32, bool, f32) {
        // SAFETY: as drawn.
        unsafe {
            let position: [f32; 3] = floats(self.0.position());
            (position, read(self.0.range()), read(self.0.flags()) & 0xF == 1, read(self.0.penumbra()))
        }
    }
}

fn visible_lights(stages: &Stages) -> impl Iterator<Item = Light> {
    // SAFETY: the frame's scene view (+4170h) and its visible lights' bounds,
    // which stage_visibility filled before the stages.
    let (first, count) = unsafe {
        let view = stages.context.scene_view();
        let first = view.and_then(|v| v.visible_lights());
        let end = view.and_then(|v| v.visible_lights_end());
        let count = match (first, end) {
            (Some(first), Some(end)) => end.index_from(first).unwrap_or(0),
            _ => 0,
        };
        (first, count)
    };
    // SAFETY: places below the count, each a live light of the frame.
    (0..count).filter_map(move |place| unsafe { first?.at(place).light() }.map(Light))
}

/// The frame's eye (context +54A4h, world) and the projection it draws with
/// (+4F58h, row vectors), for the shell the first person lies on.
pub fn eye(stages: &Stages) -> ([f32; 3], [f32; 16]) {
    // SAFETY: the frame's context: the eye (set_v) and the projection (set_p).
    unsafe { (floats(stages.context.eye()), floats(stages.context.projection())) }
}

//! The temporal resolve's engine side (patch 451, frame_resolve.rs;
//! renderer-026g.md 10.1, "The temporal resolve"): the frame at
//! `frame.opaque_lit`, its depth and motion drawn again without the jitter,
//! the targets kept from frame to frame, and the draw itself. The render
//! thread's.

use core::ffi::c_void;
use core::ptr::{null, null_mut, write};

use super::back_buffer::Desc;
use super::motion_vectors::Matrix;
use super::render_size::{ColourTarget, Size};
use super::render_stage::{self, RenderSceneId, ViewFrame};
use super::world::{floats, read};
use super::{Context, Thread};
use crate::raw;

/// Places of the context's targets.
const POSITION: usize = 9;
const MOTION: usize = 18;
const FRAME: usize = 55;
/// The G-buffer stage's place in the renderer's stages.
const GBUFFER: usize = 1;
/// The sky's forward stage (stage_forward +94h).
const SKY: u32 = 1;

/// DXGI_FORMAT_R16G16B16A16_FLOAT: the history, a colour and what it holds.
const HISTORY: u32 = 10;
/// The first of the six slots the program reads by number (116 to 121): the
/// engine binds none so high.
const FIRST_SLOT: u32 = 116;

/// Whether the forward stage at `frame.opaque_lit` is the sky's.
pub fn is_opaque_lit(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's EBX is the stage executing; +94h a field its
    // constructor wrote.
    unsafe { raw::site::frame_opaque_lit::stage(ctx).is_some_and(|stage| stage.mode().read() == SKY) }
}

/// The program's own constants, registered with the G-buffer stage's.
#[derive(Clone, Copy)]
pub struct Hosts([raw::ConstantHost; 6]);

// SAFETY: a constant host lives as long as the backend that made it; only
// the render thread reads the handles, inside its frame.
unsafe impl Send for Hosts {}

/// The six float4 of temporal_antialiasing.ps, in the order it names them.
pub type Constants = [[f32; 4]; 6];

impl Hosts {
    pub fn register(_: &Context<'_>) -> Option<Hosts> {
        let [x, y, z, lens, held, frame] = [
            c"srp_resolve_view_x", c"srp_resolve_view_y", c"srp_resolve_view_z",
            c"srp_resolve_lens", c"srp_resolve_held", c"srp_resolve_frame",
        ].map(render_stage::register_host);
        Some(Hosts([x?, y?, z?, lens?, held?, frame?]))
    }
}

/// The targets of ours, made at the frame's size and formats.
pub struct Targets {
    size: Size,
    /// The last two resolves' pictures; `newest` is the last one's.
    history: [ColourTarget; 2],
    newest: usize,
    /// The resolve's picture in the frame's own format, on its way there.
    picture: ColourTarget,
    /// The unjittered depth of the frame before.
    kept_depth: ColourTarget,
    /// The depth and the motion the lit frame was drawn with.
    sampled_depth: ColourTarget,
    sampled_motion: ColourTarget,
}

impl Targets {
    pub fn size(&self) -> Size {
        self.size
    }
}

/// What a frame is seen with, its jitter taken off.
#[derive(Clone, Copy)]
pub struct Seen {
    pub frame: ViewFrame,
    pub scene: RenderSceneId,
    pub view: Matrix,
    pub projection: Matrix,
    /// The first person's near and far plane and the greatest depth its
    /// viewport writes.
    pub held: [f32; 3],
}

#[cfg(test)]
impl Seen {
    pub fn for_test(number: u32) -> Seen {
        let identity: Matrix = core::array::from_fn(|i| if i % 5 == 0 { 1.0 } else { 0.0 });
        Seen {
            frame: ViewFrame::for_test(number),
            scene: RenderSceneId::for_test(1),
            view: identity,
            projection: identity,
            held: [0.02, 10.0, 0.12],
        }
    }
}

/// The frame at `frame.opaque_lit`.
pub struct Frame {
    stage: raw::StageForward,
    owner: raw::StageOwner,
    post: raw::StagePostprocess,
    gbuffer: raw::Stage,
    context: raw::RendererContext,
    table: raw::RenderTargetTable,
    backend: raw::Backend,
    d3d: raw::ImmediateContext,
    /// The resolve's effect and the depth copy's.
    resolve: raw::ResEffect,
    copy_depth: raw::ResEffect,
}

impl Frame {
    /// None while one of the two effects is still being made: the
    /// post-process and the G-buffer stage draw nothing without them either.
    pub fn at(ctx: &Context<'_>) -> Option<Frame> {
        // SAFETY: the site's EBX is the stage executing on the render
        // thread; its renderer, that renderer's stages and their one context
        // live as long as it, the globals are set before any stage runs.
        unsafe {
            let stage = raw::site::frame_opaque_lit::stage(ctx).expect("the forward stage");
            let owner = stage.owner().expect("the stage's renderer");
            let post = owner.stages().and_then(|stages| stages.postprocess()).expect("the post-process stage");
            let gbuffer = owner.places().and_then(|places| places.at(GBUFFER).stage()).expect("the G-buffer stage");
            let context = stage.context().expect("the stage's context");
            Some(Frame {
                stage, owner, post, gbuffer, context,
                table: context.targets().expect("the context's targets"),
                backend: raw::image::backend_global().backend().expect("the backend"),
                d3d: raw::image::device_global().device().and_then(|device| device.context()).expect("the device"),
                resolve: post.temporal_effect()?,
                copy_depth: gbuffer.copy_depth()?,
            })
        }
    }

    fn target(&self, place: usize) -> raw::RenderTarget {
        // SAFETY: a place of the context's table; the frame's targets are made.
        unsafe { self.table.places().at(place).target() }.expect("a target of the frame")
    }

    fn texture(target: raw::RenderTarget) -> raw::HwResource {
        // SAFETY: a made target's texture and its D3D resource.
        unsafe { target.texture().and_then(|texture| texture.hw_resource()) }.expect("a target's texture")
    }

    fn shader_view(target: raw::RenderTarget) -> *mut c_void {
        // SAFETY: as `texture`: its ID3D11ShaderResourceView.
        unsafe { target.texture().map_or(0, |texture| read(texture.shader_view())) as usize as *mut c_void }
    }

    fn desc(target: raw::RenderTarget) -> Desc {
        let mut desc = Desc::default();
        // SAFETY: a live 2D texture and room for its descriptor.
        unsafe { raw::engine_texture2d_get_desc(Some(Self::texture(target)), (&raw mut desc).cast()) };
        desc
    }

    pub fn size(&self) -> Size {
        let desc = Self::desc(self.target(FRAME));
        Size { width: desc.width, height: desc.height }
    }

    /// The targets for this frame's size. The game's own of that size are
    /// made, so a refusal is the device's end.
    pub fn make_targets(&self, thread: &Thread) -> Targets {
        let size = self.size();
        let of = |format| ColourTarget::make(thread, size, format).expect("frame_resolve: a target of the temporal resolve");
        let like = |place| of(Self::desc(self.target(place)).format);
        Targets {
            size,
            history: [of(HISTORY), of(HISTORY)],
            newest: 0,
            picture: like(FRAME),
            kept_depth: like(POSITION),
            sampled_depth: like(POSITION),
            sampled_motion: like(MOTION),
        }
    }

    fn copy(&self, to: raw::RenderTarget, from: raw::RenderTarget) {
        // SAFETY: two textures of one size and format on this device.
        unsafe { raw::engine_context_copy_resource(Some(self.d3d), Some(Self::texture(to)), Some(Self::texture(from))) };
    }

    /// No target bound, on the device too (the backend binds at its next
    /// draw): what was a target can then be read.
    fn release(&self) {
        // SAFETY: the backend's reset, then the device's own with no views;
        // the backend is told to set its first slot and the depth again.
        unsafe {
            raw::engine_reset_render_targets(Some(self.backend));
            raw::engine_context_om_set_render_targets(Some(self.d3d), 0, null(), null_mut());
            write(self.backend.render_target0_changed(), 1);
            write(self.backend.depth_stencil_dirty(), 1);
        }
    }

    /// The emission of the frame's surfaces, which the opaque forward stage
    /// would add only after this one: it is their light.
    pub fn draw_emission(&self) {
        super::emission::draw_early(self.stage, self.owner);
    }

    /// The depth and motion the lit frame was drawn with, kept beside the
    /// ones about to be drawn in their place.
    pub fn keep_sampled(&self, targets: &Targets) {
        self.release();
        self.copy(targets.sampled_depth.target(), self.target(POSITION));
        self.copy(targets.sampled_motion.target(), self.target(MOTION));
    }

    /// Takes the jitter off the frame's projection, for everything drawn
    /// from here on. push_jittering kept the projection it changed on the
    /// context's stack, where the frame's end takes it back from.
    pub fn unjitter(&self) {
        // SAFETY: on a jittered frame the stack's last entry is 16 f32
        // below its top; set_projection copies ours.
        unsafe {
            let top = read(self.context.projections_top()) as usize as *mut f32;
            let own: Matrix = floats(top.sub(16));
            raw::engine_set_projection(own.as_ptr(), Some(self.context));
        }
    }

    /// The frame's opaque surfaces into its depth again, by the G-buffer
    /// stage's own draws in its own order (0x177C9A..0x177CD2) with no
    /// colour bound, then target 9 from that depth, as it does (0x177CD7).
    /// Every later stage tests and reads this depth.
    pub fn draw_depth(&self, ctx: &Context<'_>) {
        const DEPTH_AND_STENCIL: u32 = 3;
        let mut drawn = 0;
        // SAFETY: the frame's own depth-stencil, cleared as the frame's
        // start clears it (0x13C93D), and set as the stages set it inline;
        // the G-buffer stage's functions on the frame's own list of
        // surfaces, inside the frame; the copy's effect and fill as the
        // stage's, the fill letting go of the reference added here.
        unsafe {
            let depth = read(self.backend.base_depth_stencil());
            self.release();
            raw::engine_context_clear_depth_stencil(Some(self.d3d), depth as usize as *mut c_void, DEPTH_AND_STENCIL, 1.0, 0);
            raw::engine_set_render_targets(None, None, None, None, Some(self.backend));
            write(self.backend.depth_stencil(), depth);
            write(self.backend.depth_stencil_dirty(), 1);
            let surfaces: *const c_void = self.context.scene_view().expect("the frame's view").gbuffer_surfaces().cast();
            raw::engine_foreground_begin(Some(self.owner));
            raw::engine_gbuffer_render_models(surfaces, Some(self.gbuffer), &mut drawn, 0, 1);
            raw::engine_foreground_end(Some(self.owner));
            raw::engine_gbuffer_render_grass(Some(self.gbuffer));
            raw::engine_gbuffer_render_particles(Some(self.gbuffer));
            raw::engine_gbuffer_render_models(surfaces, Some(self.gbuffer), &mut drawn, 0, 0);

            write(self.copy_depth.technique(), 0);
            raw::engine_apply_effect_pass(Some(self.copy_depth));
            let source = crate::hud_options::scaled_depth(ctx.thread())
                .map(super::render_size::DepthTexture::texture)
                .or_else(|| self.backend.render_output().and_then(|output| output.depth_texture()));
            let name = raw::image::depth_texture_name().text().cast_const();
            if raw::engine_ps_texture_set(Some(self.backend.ps_textures()), name, source) != 0 {
                write(self.backend.ps_textures_changed(), 1);
            }
            let position = self.target(POSITION);
            retain(position);
            raw::engine_gbuffer_fill_surface(Some(position), Some(self.context));
        }
        self.release();
    }

    /// The motion pass again, against that depth: every surface's vector and
    /// previous depth at the pixel's centre.
    pub fn draw_motion(&self) {
        // SAFETY: target 18's own view, cleared as the frame's start clears
        // it; then the post-process stage's pass, as at `gbuffer.executed`.
        unsafe {
            let view = read(self.target(MOTION).view()) as usize as *mut c_void;
            raw::engine_context_clear_render_target_view(Some(self.d3d), view, [0f32; 4].as_ptr());
            raw::engine_accumulate_motion_vectors(Some(self.post));
        }
    }

    /// What the frame is seen with from [`Self::unjitter`] on.
    pub fn seen(&self) -> Seen {
        // SAFETY: the context's scene, view and projection and the
        // renderer's first-person planes, written for this frame.
        unsafe {
            Seen {
                frame: render_stage::view_frame(self.post).2,
                scene: RenderSceneId::of(self.context.scene().expect("the frame's scene")),
                view: floats(self.context.view()),
                projection: floats(self.context.projection()),
                held: [read(self.owner.foreground_near()), read(self.owner.foreground_far()), read(self.owner.foreground_depth())],
            }
        }
    }

    /// The resolve: from the lit frame, its two depths and motions, the
    /// history and the depth it was made with, the next history and the
    /// picture, which takes the lit frame's place. The unjittered depth is
    /// kept for the next frame.
    pub fn resolve(&self, targets: &mut Targets, hosts: &Hosts, constants: &Constants) {
        let Targets { history, newest, picture, kept_depth, sampled_depth, sampled_motion, .. } = targets;
        let next = 1 - *newest;
        let frame = self.target(FRAME);
        self.release();
        // SAFETY: the context's last adapted luminance, a 1x1 texture made
        // with its targets.
        let adapted = unsafe { self.table.adapted_luminance().map_or(0, |texture| read(texture.shader_view())) } as usize as *mut c_void;
        let views = [
            Self::shader_view(sampled_depth.target()), Self::shader_view(sampled_motion.target()), Self::shader_view(frame),
            Self::shader_view(history[*newest].target()), Self::shader_view(kept_depth.target()), adapted,
        ];
        assert!(views.iter().all(|view| !view.is_null()), "frame_resolve: an input without a view");
        // SAFETY: slots the engine never binds, given back empty after the
        // draw; the effect's one technique as its stage applies it; each
        // constant the 16 bytes a float4's binding reads; the system
        // renderer's fill of the two targets, which lets go of the
        // references added here.
        unsafe {
            write(self.resolve.technique(), 0);
            raw::engine_apply_effect_pass(Some(self.resolve));
            for (host, value) in hosts.0.iter().zip(constants) {
                raw::engine_set_ps_constant(Some(*host), Some(self.backend), value.as_ptr());
            }
            raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 6, views.as_ptr());
            retain(history[next].target());
            retain(picture.target());
            let system = raw::image::system_renderer_global().renderer();
            raw::engine_system_fill_surface(system, Some(history[next].target()), Some(picture.target()), None, None, None, 0);
        }
        self.release();
        // SAFETY: the same six slots, emptied.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 6, [null_mut(); 6].as_ptr()) };
        self.copy(frame, picture.target());
        self.copy(kept_depth.target(), self.target(POSITION));
        *newest = next;
    }
}

/// One reference more, as get_t adds before a fill that lets go of it.
///
/// # Safety
/// `target` is alive, on the render thread.
unsafe fn retain(target: raw::RenderTarget) {
    // SAFETY: as the caller says: its count, a plain word of the render thread's.
    unsafe { write(target.references(), read(target.references()).wrapping_add(1)) }
}

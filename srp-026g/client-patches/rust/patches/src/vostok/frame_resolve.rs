//! The temporal resolve's engine side (patch 451, frame_resolve.rs;
//! renderer-026g.md 10.1, "The temporal resolve"): the frame at
//! `frame.opaque_lit`, its depth and motion drawn again without the jitter,
//! the targets kept from frame to frame, and the draw itself. The render
//! thread's.

use core::ffi::c_void;
use core::ptr::{null, null_mut, write};

use super::back_buffer::Desc;
use super::motion_vectors::Matrix;
use super::occlusion;
use super::render_size::{self, ColourTarget, Scratch, Size, WindowTargets};
use super::render_stage::{self, RenderSceneId, ViewFrame};
use super::world::{floats, read};
use super::{Context, Thread};
use crate::raw;

/// Places of the context's targets.
const POSITION: usize = 9;
const MOTION: usize = 18;
const FRAME: usize = 55;
const NORMAL: usize = 10;
/// The gloss, in y (the G-buffer's parameters).
const PARAMETERS: usize = 15;
/// The distortion's offsets and mask.
const DISTORTION: [usize; 2] = [16, 17];
/// $user$accumulator_diffuse: the light on the opaque frame.
const LIGHT: usize = 31;
/// $user$generic1, of the frame's own format: what is drawn over the frame
/// copies it there again before it reads it, so it is free here.
const COPY: usize = 56;
/// The stages' places in the renderer's: the G-buffer and the distortion's offsets.
const GBUFFER: usize = 1;
pub const DECALS: usize = 2;
const OFFSETS: usize = 3;
/// The sky's forward stage (stage_forward +94h).
const SKY: u32 = 1;

/// DXGI_FORMAT_R16G16B16A16_FLOAT: the history, a colour and what it holds.
const HISTORY: u32 = 10;
/// The first of the nine slots the program reads by number (113 to 121): the
/// engine binds none so high.
const FIRST_SLOT: u32 = 113;

/// Whether the forward stage at `frame.opaque_lit` is the sky's.
pub fn is_opaque_lit(ctx: &Context<'_>) -> bool {
    // SAFETY: the site's EBX is the stage executing; +94h a field its
    // constructor wrote.
    unsafe { raw::site::frame_opaque_lit::stage(ctx).is_some_and(|stage| stage.mode().read() == SKY) }
}

/// The program's own constants, registered with the G-buffer stage's.
#[derive(Clone, Copy)]
pub struct Hosts([raw::ConstantHost; 12]);

// SAFETY: a constant host lives as long as the backend that made it; only
// the render thread reads the handles, inside its frame.
unsafe impl Send for Hosts {}

/// The float4 of temporal_antialiasing.ps that say what the frame is seen
/// with and where its light is read, in the order it names them: the six of
/// the picture, then the water's box and this view space to the world.
pub type Constants = [[f32; 4]; 11];

/// srp_resolve_draw's x: what a draw of the program makes.
#[derive(Clone, Copy)]
enum Draw {
    Picture = 0,
    /// The picture, and the light on the frame's surfaces and their gloss of
    /// this frame alone.
    Light = 1,
    /// The same, the light and the gloss over the last frame's.
    LightOverLast = 2,
    /// Those into the frame's own targets.
    LightBack = 3,
}

impl Hosts {
    pub fn register(_: &Context<'_>) -> Option<Hosts> {
        let [x, y, z, lens, held, frame, low, high, world_x, world_y, world_z, draw] = [
            c"srp_resolve_view_x", c"srp_resolve_view_y", c"srp_resolve_view_z",
            c"srp_resolve_lens", c"srp_resolve_held", c"srp_resolve_frame",
            c"srp_resolve_water_low", c"srp_resolve_water_high",
            c"srp_resolve_world_x", c"srp_resolve_world_y", c"srp_resolve_world_z", c"srp_resolve_draw",
        ].map(render_stage::register_host);
        Some(Hosts([x?, y?, z?, lens?, held?, frame?, low?, high?, world_x?, world_y?, world_z?, draw?]))
    }
}

/// The G-buffer's effect among a material's, and that effect's technique that
/// draws depth alone (stage_gbuffer::render_models 0x1774A7; z_only.ps).
const GBUFFER_EFFECT: usize = 1;
const DEPTH_ONLY: usize = 9;

/// What a surface of the frame is, for how its depth is drawn again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Solid {
    /// Its vertex key (render surface +48h) and its material's wind_motion.
    pub key: u32,
    pub wind: u8,
    pub drawn: occlusion::Drawn,
    /// The game moved its model from where it was added.
    pub moved: bool,
    /// Its G-buffer pixel program leaves texels out: an alpha test or
    /// one-layer glass.
    pub discards: bool,
    /// Its G-buffer vertex program reads a texture, as a displacement
    /// sequence's does; the depth-only technique's reads none.
    pub displaced: bool,
    /// Its effect has the depth-only technique, with both programs.
    pub has_depth_only: bool,
}

/// What a surface's depth is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthTechnique {
    /// The G-buffer's own programs.
    Gbuffer,
    /// The effect's depth-only technique: no texture, no material constant,
    /// one pixel program for every material.
    DepthOnly,
}

/// The surface stage_gbuffer::render_models is about to draw, at
/// `gbuffer.technique`.
pub struct DepthSurface {
    args: raw::GbufferModelsArgs,
    solid: Solid,
}

impl DepthSurface {
    pub fn at(ctx: &Context<'_>) -> Option<DepthSurface> {
        use raw::site::gbuffer_technique as site;
        // SAFETY: render_models' frames at this site: its arguments on EBP,
        // the surface of this turn of its loop at [esp+0Ch], ESI that
        // surface's material record (0x177473..0x17748B). The record's
        // effect, its techniques, their first passes and those passes'
        // programs are made before a surface with them is listed, and the
        // render thread alone lets go of them.
        unsafe {
            let args = site::args(ctx)?;
            let record = site::record(ctx)?;
            let instance = site::frame(ctx)?.surface()?;
            let effect = record.effects().at(GBUFFER_EFFECT).effect();
            let programs = |technique: usize| {
                let first = effect?.techniques()?;
                let count = effect?.techniques_end()?.index_from(first)?;
                let pass = (technique < count).then(|| first.at(technique).technique())??.passes()?.pass()?;
                Some((pass.vertex_shader()?, pass.pixel_shader()?))
            };
            let reads_none = |(vertex, _): (raw::ResVs, raw::ResPs)| vertex.textures().is_some_and(|list| list.begin() == list.end());
            Some(DepthSurface {
                args,
                solid: Solid {
                    key: instance.surface()?.vertex_type().read(),
                    wind: record.wind_motion().read(),
                    drawn: occlusion::Drawn::of_surface(instance),
                    moved: instance.model()?.moved().read() != 0,
                    discards: record.use_alpha_test().read() != 0 || record.use_olta().read() != 0,
                    displaced: !programs(0).is_some_and(reads_none),
                    has_depth_only: programs(DEPTH_ONLY).is_some(),
                },
            })
        }
    }

    pub fn solid(&self) -> Solid {
        self.solid
    }

    /// Makes render_models draw the surface with `technique`: its pre-pass
    /// byte, which the site's replayed cmp reads for this surface.
    pub fn draw_with(&self, technique: DepthTechnique) {
        // SAFETY: render_models' third argument, a byte of its own frame
        // that it reads for each surface and nowhere after its loop.
        unsafe { write(self.args.pre_pass(), u8::from(technique == DepthTechnique::DepthOnly)) }
    }
}

/// A box of the world: its low and its high corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldBox {
    pub low: [f32; 3],
    pub high: [f32; 3],
}

impl WorldBox {
    fn with(self, other: WorldBox) -> WorldBox {
        WorldBox {
            low: core::array::from_fn(|i| self.low[i].min(other.low[i])),
            high: core::array::from_fn(|i| self.high[i].max(other.high[i])),
        }
    }
}

/// At `water.draws`: the box around the water surfaces the stage is about to
/// draw.
pub fn water(ctx: &Context<'_>) -> Option<WorldBox> {
    // SAFETY: EBP is stage_screen_space_reflections::execute's frame: its
    // own vector of the camera's water surfaces, which it walks right after
    // the site; each a live surface of the frame, its world box six f32.
    unsafe {
        let frame = raw::site::water_draws::frame(ctx)?;
        let first = frame.water()?;
        let count = frame.water_end()?.index_from(first)?;
        let mut all: Option<WorldBox> = None;
        for place in 0..count {
            let [lx, ly, lz, hx, hy, hz]: [f32; 6] = floats(first.at(place).surface()?.bounds());
            let one = WorldBox { low: [lx, ly, lz], high: [hx, hy, hz] };
            all = Some(all.map_or(one, |all| all.with(one)));
        }
        all
    }
}

/// What [`Frame::draw_depth`] draws of the frame's surfaces.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    Depth,
    /// Their normals and the decals on them too, which the glass's AO reads
    /// beside a pane. No pass reads the other two of the G-buffer there: the
    /// parameters are the resolved gloss by then, and the albedo is read at
    /// the glass's own pixels.
    Surfaces,
}

/// The depth and the motion the lit frame was drawn with; nothing after the
/// resolve reads them.
enum Sampled {
    /// Copies: what the window's pixels are resolved with is drawn in their place.
    Copied(Scratch),
    /// Still in the samples' own targets.
    InPlace,
}

/// The targets of ours, made at the frame's size and formats.
pub struct Targets {
    size: Size,
    /// The last two resolves' pictures; `newest` is the last one's.
    history: [ColourTarget; 2],
    newest: usize,
    /// The unjittered depth of the frame before.
    kept_depth: ColourTarget,
    sampled: Sampled,
    /// The last two resolves' light and gloss, from the first frame that
    /// draws something that reads them; `newest` is the last one's.
    light: Option<([ColourTarget; 2], usize)>,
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

/// The frame at `frame.opaque_lit`: `table` its targets from the resolve on,
/// `lit` those the lit frame is in, the same but below the window's size.
pub struct Frame {
    stage: raw::StageForward,
    owner: raw::StageOwner,
    post: raw::StagePostprocess,
    gbuffer: raw::Stage,
    context: raw::RendererContext,
    table: raw::RenderTargetTable,
    lit: raw::RenderTargetTable,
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
            let table = context.targets().expect("the context's targets");
            Some(Frame {
                stage, owner, post, gbuffer, context,
                table,
                lit: table,
                backend: raw::image::backend_global().backend().expect("the backend"),
                d3d: raw::image::device_global().device().and_then(|device| device.context()).expect("the device"),
                resolve: post.temporal_effect()?,
                copy_depth: gbuffer.copy_depth()?,
            })
        }
    }

    /// The lit frame stays where it is and all that follows is drawn at the
    /// window's size, into targets of its own.
    pub fn show_at_window(self, thread: &Thread, window: WindowTargets) -> Frame {
        self.release();
        let table = render_size::show_at_window(thread, self.context, self.owner, self.lit, window);
        Frame { table, ..self }
    }

    fn at_window(&self) -> bool {
        self.table != self.lit
    }

    fn target(&self, place: usize) -> raw::RenderTarget {
        Self::target_of(self.table, place)
    }

    fn target_of(table: raw::RenderTargetTable, place: usize) -> raw::RenderTarget {
        // SAFETY: a place of one of the frame's tables, whose targets are made.
        unsafe { table.places().at(place).target() }.expect("a target of the frame")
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
        assert_eq!([POSITION, MOTION].map(|place| Self::desc(self.target(place)).format), [Scratch::DEPTH, Scratch::COLOUR],
                   "frame_resolve: the frame's depth and motion have other formats");
        Targets {
            size,
            history: [of(HISTORY), of(HISTORY)],
            newest: 0,
            kept_depth: of(Scratch::DEPTH),
            sampled: if self.at_window() {
                Sampled::InPlace
            } else {
                Sampled::Copied(Scratch::of(thread, size).expect("frame_resolve: the targets shared with the glass"))
            },
            light: None,
        }
    }

    fn copy(&self, to: raw::RenderTarget, from: raw::RenderTarget) {
        // SAFETY: two textures of one size and format on this device.
        unsafe { raw::engine_context_copy_resource(Some(self.d3d), Some(Self::texture(to)), Some(Self::texture(from))) };
    }

    /// No target bound, on the device too (the backend binds at its next
    /// draw): what was a target can then be read. Binding one takes it off
    /// the slots that read it, which the backend does not know: it binds all
    /// of the next pass's textures again.
    fn release(&self) {
        // SAFETY: the backend's reset, then the device's own with no views;
        // the backend is told to set its first slot and the depth again.
        unsafe {
            raw::engine_reset_render_targets(Some(self.backend));
            raw::engine_context_om_set_render_targets(Some(self.d3d), 0, null(), null_mut());
            write(self.backend.render_target0_changed(), 1);
            write(self.backend.depth_stencil_dirty(), 1);
            write(self.backend.ps_textures_changed(), 1);
        }
    }

    /// The emission of the frame's surfaces, which the opaque forward stage
    /// would add only after this one: it is their light.
    pub fn draw_emission(&self) {
        super::emission::draw_early(self.stage, self.owner);
    }

    /// The depth and motion the lit frame was drawn with, kept beside the
    /// ones about to be drawn in their place: the frame's two targets take
    /// the kept ones' textures for theirs. Nothing of what those held is
    /// seen: target 9's fill tests nothing (it binds no depth-stencil,
    /// 0x1769CD) and the motion is cleared.
    pub fn keep_sampled(&self, targets: &Targets) {
        let Sampled::Copied(kept) = &targets.sampled else { return };
        self.release();
        render_size::exchange(kept.depth.target(), self.target(POSITION));
        render_size::exchange(kept.colour.target(), self.target(MOTION));
        render_size::take_targets_again(self.context, self.table);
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
    /// colour bound, or the normals' target alone, then target 9 from that depth,
    /// as it does (0x177CD7). Every later stage tests and reads this depth.
    /// Which technique a surface is drawn with is `gbuffer.technique`'s
    /// ([`DepthSurface`]), surface by surface.
    pub fn draw_depth(&self, ctx: &Context<'_>, what: Drawn) {
        let normal = match what {
            Drawn::Depth => None,
            Drawn::Surfaces => Some(self.target(NORMAL)),
        };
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
            raw::engine_set_render_targets(None, normal, None, None, Some(self.backend));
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
        if what == Drawn::Surfaces {
            // SAFETY: the decals' own stage, as execute_stages calls it after
            // the G-buffer's: it reads the depth just copied.
            unsafe {
                if let Some(stage) = self.owner.places().and_then(|places| places.at(DECALS).stage()) {
                    raw::engine_stage_execute(Some(stage));
                }
            }
            self.release();
        }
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

    /// The heat haze's offsets again, without the jitter: their stage ran
    /// before the lighting and their apply comes after the resolve. The stage
    /// clears them itself, but only when the view has something for it
    /// (0x17B59E); nothing is no distortion, not the last one drawn.
    pub fn draw_offsets(&self) {
        // SAFETY: the two targets' own views; the stage's own execute, as
        // execute_stages calls it, on the render thread between two stages
        // (it keeps nothing from one execute to the next, glass-layer.md).
        unsafe {
            for place in DISTORTION {
                let view = read(self.target(place).view()) as usize as *mut c_void;
                raw::engine_context_clear_render_target_view(Some(self.d3d), view, [0f32; 4].as_ptr());
            }
            let stage = self.owner.places().and_then(|places| places.at(OFFSETS).stage());
            raw::engine_stage_execute(Some(stage.expect("the distortion's stage")));
        }
        self.release();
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
    /// picture, which takes the lit frame's place. `light`: the light on its
    /// surfaces and their gloss too, over the last frame's where that was
    /// resolved as well. The unjittered depth is kept for the next frame.
    pub fn resolve(&self, thread: &Thread, targets: &mut Targets, hosts: &Hosts, constants: &Constants, light: Option<LightHistory>) {
        let next = 1 - targets.newest;
        let (kept, frame) = (targets.history[next].target(), self.target(FRAME));
        // At the window's size the picture's place is not the lit frame, which the draw reads.
        let picture = if self.at_window() { frame } else { self.target(COPY) };
        match light {
            // A pixel's surface and its place a frame ago are the same for both: one draw looks for them.
            Some(history) => self.resolve_light(thread, targets, hosts, constants, history, [kept, picture]),
            None => self.draw(targets, hosts, constants, Draw::Picture, [null_mut(); 3], [Some(kept), Some(picture), None]),
        }
        if picture != frame {
            render_size::exchange(frame, picture);
            render_size::take_targets_again(self.context, self.table);
        }
        self.copy(targets.kept_depth.target(), self.target(POSITION));
        targets.newest = next;
    }

    /// The picture into `picture` (its history and its place) and, by the
    /// same draw, the light and the gloss into their history; then those
    /// into the frame's own targets, at the pixels they were made for: the
    /// water's foam and gloss and the 0.11 rain read them after the resolve,
    /// at their own pixel. The other channels of the parameters are the gloss
    /// too there: nothing reads them after this but the glass, which writes
    /// its own first.
    fn resolve_light(&self, thread: &Thread, targets: &mut Targets, hosts: &Hosts, constants: &Constants, history: LightHistory,
                     picture: [raw::RenderTarget; 2]) {
        let size = targets.size;
        let of = || ColourTarget::make(thread, size, HISTORY).expect("frame_resolve: a target of the light's history");
        let (light, newest) = targets.light.take().unwrap_or_else(|| ([of(), of()], 0));
        let next = 1 - newest;
        let [sampled_light, sampled_gloss] = [LIGHT, PARAMETERS].map(|place| Self::target_of(self.lit, place));
        let [lit, gloss] = [LIGHT, PARAMETERS].map(|place| self.target(place));
        let draw = match history {
            LightHistory::None => Draw::Light,
            LightHistory::Last => Draw::LightOverLast,
        };
        let views = [Self::shader_view(sampled_light), Self::shader_view(sampled_gloss), Self::shader_view(light[newest].target())];
        let [history, place] = picture;
        self.draw(targets, hosts, constants, draw, views, [Some(history), Some(place), Some(light[next].target())]);
        let made = [null_mut(), null_mut(), Self::shader_view(light[next].target())];
        self.draw(targets, hosts, constants, Draw::LightBack, made, [Some(lit), Some(gloss), None]);
        targets.light = Some((light, next));
    }

    /// One draw of the program over the frame into `into`: `light` at its
    /// first three numbered slots, the resolve's own at the rest.
    fn draw(&self, targets: &Targets, hosts: &Hosts, constants: &Constants, draw: Draw, light: [*mut c_void; 3],
            into: [Option<raw::RenderTarget>; 3]) {
        self.release();
        // SAFETY: the context's last adapted luminance, a 1x1 texture made
        // with its targets.
        let adapted = unsafe { self.table.adapted_luminance().map_or(0, |texture| read(texture.shader_view())) } as usize as *mut c_void;
        let (depth, motion) = match &targets.sampled {
            Sampled::Copied(kept) => (kept.depth.target(), kept.colour.target()),
            Sampled::InPlace => (Self::target_of(self.lit, POSITION), Self::target_of(self.lit, MOTION)),
        };
        let own = [
            Self::shader_view(depth), Self::shader_view(motion),
            Self::shader_view(Self::target_of(self.lit, FRAME)), Self::shader_view(targets.history[targets.newest].target()),
            Self::shader_view(targets.kept_depth.target()), adapted,
        ];
        assert!(own.iter().all(|view| !view.is_null()), "frame_resolve: an input without a view");
        let mut views = [null_mut(); 9];
        views[..3].copy_from_slice(&light);
        views[3..].copy_from_slice(&own);
        let what = [f32::from(draw as u8), 0.0, 0.0, 0.0];
        // SAFETY: slots the engine never binds, given back empty after the
        // draw; the effect's one technique as its stage applies it; each
        // constant the 16 bytes a float4's binding reads; the system
        // renderer's fill of the targets, which lets go of the references
        // added here.
        unsafe {
            write(self.resolve.technique(), 0);
            raw::engine_apply_effect_pass(Some(self.resolve));
            for (host, value) in hosts.0.iter().zip(constants.iter().chain([&what])) {
                raw::engine_set_ps_constant(Some(*host), Some(self.backend), value.as_ptr());
            }
            raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 9, views.as_ptr());
            into.into_iter().flatten().for_each(|target| retain(target));
            let system = raw::image::system_renderer_global().renderer();
            raw::engine_system_fill_surface(system, into[0], into[1], into[2], None, None, 0);
        }
        self.release();
        // SAFETY: the same nine slots, emptied.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 9, [null_mut(); 9].as_ptr()) };
    }
}

/// What the light's resolve goes on from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightHistory {
    None,
    /// The last frame's, whose picture and depth are the resolve's own.
    Last,
}

/// The resolver's targets are gone: the shared ones go with them, but where
/// the glass still holds them.
pub fn let_go(thread: &Thread) {
    Scratch::let_go(thread);
}

/// One reference more, as get_t adds before a fill that lets go of it.
///
/// # Safety
/// `target` is alive, on the render thread.
unsafe fn retain(target: raw::RenderTarget) {
    // SAFETY: as the caller says: its count, a plain word of the render thread's.
    unsafe { write(target.references(), read(target.references()).wrapping_add(1)) }
}

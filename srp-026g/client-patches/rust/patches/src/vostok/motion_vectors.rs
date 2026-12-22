//! The object motion pass (accumulate_motion_vectors 0x1B1B50 and its draw,
//! `stage_postprocess::render_models` 0x1B18B0; renderer-026g.md 10.1, "The
//! motion data"), for patch 450 (motion_data). The render thread's.
//!
//! The previous transform is the surface's world matrix of the frame before
//! times the view matrix of the frame before (row vectors); a static
//! surface's shader (`motion_vectors_accumulation.ps`) projects its
//! model-space position through it with this frame's projection and writes
//! the pixel's position less that, with the object flag.

use super::context::Context;
use super::occlusion::Drawn;
use super::world::{floats, write_floats};
use crate::raw;

/// A row-vector 4x4 matrix, row after row.
pub type Matrix = [f32; 16];

/// A surface the pass draws motion vectors for, before its previous
/// transform goes to the shader.
pub struct MotionDraw {
    frame: raw::MotionVectorDrawFrame,
    pub drawn: Drawn,
    /// Its world matrix this frame.
    pub world: Matrix,
    /// The view matrix this frame draws with.
    pub view: Matrix,
}

impl MotionDraw {
    pub fn at(ctx: &Context<'_>) -> Option<MotionDraw> {
        // SAFETY: the site's EBP is the surface render_models draws, alive
        // for the pass, and its ESP render_models' frame: its matrix of this
        // frame (+28h) and the previous transform it made just before
        // (+0F0h, 0x1B1A15) and reads just after (0x1B1A1D), its stage
        // (+138h), whose renderer context holds the frame's view matrix.
        unsafe {
            let surface = raw::site::motion_vectors_previous::surface(ctx)?;
            let frame = raw::site::motion_vectors_previous::frame(ctx)?;
            let context = frame.stage()?.context()?;
            Some(MotionDraw {
                frame,
                drawn: Drawn::of_surface(surface),
                world: floats(frame.current()),
                view: floats(context.view()),
            })
        }
    }

    /// The previous transform the shader takes.
    pub fn set_previous(self, previous: Matrix) {
        // SAFETY: 16 f32 of render_models' own frame, which it reads next
        // (0x1B1A1D); nothing else holds them.
        unsafe { write_floats(self.frame.previous(), previous) }
    }
}

// ---- patch 450: the motion data (renderer-026g.md 10.1, "The motion data") ----

use core::ffi::CStr;

use super::config::ConfigTable;
use super::render_stage::{self, ViewFrame};
use super::Reg;

/// What the frame's motion pass is drawn from, read at its start
/// (`motion_vectors.accumulate`).
#[derive(Clone, Copy)]
pub struct PassFrame {
    pub frame: ViewFrame,
    /// The view matrix the frame is drawn with.
    pub view: Matrix,
    /// The stage's copy of the view matrix its last post-process ended with.
    pub previous_view: Matrix,
    /// The projection's focal lengths (elements 0 and 5), the world's.
    pub focal: [f32; 2],
    /// scene_time, seconds.
    pub time: f32,
    /// wind_info_parameters: the direction's x and z and the strength.
    pub wind: [f32; 3],
}

impl PassFrame {
    pub fn at(ctx: &Context<'_>) -> PassFrame {
        // SAFETY: the site is accumulate_motion_vectors' start: [esp+4] its
        // stage argument, executing on the render thread, whose context and
        // scene view are the frame's (set_scene_view 0x13D244).
        unsafe {
            let stage = raw::site::motion_vectors_accumulate::frame(ctx)
                .and_then(|frame| frame.stage())
                .expect("accumulate_motion_vectors' stage");
            let (context, view, frame) = render_stage::view_frame(stage);
            let projection: Matrix = floats(context.projection());
            PassFrame {
                frame,
                view: floats(context.view()),
                previous_view: floats(stage.previous_view()),
                focal: [projection[0], projection[5]],
                time: context.scene_time().read(),
                wind: [view.wind_x().read(), view.wind_y().read(), view.wind_strength().read()],
            }
        }
    }
}

/// The four float4 the vertex programs of grass and of statics the wind
/// moves take for their position a frame ago (the pack `motion-vectors`:
/// the G-buffer's own programs with that one more output).
struct Before {
    view: [raw::ConstantHost; 3],
    wind: raw::ConstantHost,
}

impl Before {
    fn register(view: [&CStr; 3], wind: &CStr) -> Option<Before> {
        let [x, y, z] = view.map(render_stage::register_host);
        Some(Before { view: [x?, y?, z?], wind: render_stage::register_host(wind)? })
    }
}

/// Those constants by their names in the programs built from source and by
/// the names London's 0.42 programs carry them in (motion_vectors_042.py's
/// CARRIERS: no program has both), and the wind's own constant, which the
/// motion pass's statics need set as the G-buffer's draw sets it
/// (0x1774F0..0x177569).
pub struct Hosts {
    before: [Before; 2],
    wind_now: raw::ConstantHost,
}

// SAFETY: a constant host lives as long as the backend that made it; only
// the render thread reads the handles, inside its frame.
unsafe impl Send for Hosts {}

impl Hosts {
    /// Registers them, where a stage's constructor registers its own
    /// (`gbuffer.bake_host`).
    pub fn register(_: &Context<'_>) -> Option<Hosts> {
        Some(Hosts {
            before: [
                Before::register([c"srp_motion_view_x", c"srp_motion_view_y", c"srp_motion_view_z"], c"srp_motion_wind")?,
                Before::register(
                    [c"detail_normal_parameters", c"sequence_parameters", c"uv_scrolling_parameters0"],
                    c"specular_fresnel_roughness_parameters",
                )?,
            ],
            wind_now: render_stage::register_host(c"wind_info_parameters")?,
        })
    }

    /// Sets the frame before's view and wind in the vertex program bound now
    /// (nothing where it has none of them: set_constant 0x14AE60 tests the
    /// program), for a draw of the motion pass alone; with `wind_now` this
    /// frame's wind, which the motion pass's draw of a static does not set (the
    /// grass's own draw does).
    pub fn set(&self, _: &Context<'_>, view: &[[f32; 4]; 3], wind: [f32; 4], wind_now: Option<[f32; 4]>) {
        // SAFETY: on the render thread between a pass's apply and its draw;
        // each value is the 16 bytes a float4's binding reads.
        unsafe {
            let Some(backend) = raw::image::backend_global().backend() else { return };
            for before in &self.before {
                for (host, row) in before.view.iter().zip(view) {
                    raw::engine_set_vs_constant(Some(backend), Some(*host), row.as_ptr());
                }
                raw::engine_set_vs_constant(Some(backend), Some(before.wind), wind.as_ptr());
            }
            if let Some(wind_now) = wind_now {
                raw::engine_set_vs_constant(Some(backend), Some(self.wind_now), wind_now.as_ptr());
            }
        }
    }
}

/// The G-buffer effect's technique that draws motion vectors
/// (render_models 0x1B1952).
const MOTION_TECHNIQUE: u32 = 7;
/// The G-buffer stage's number in a material's effects (grass_patch::render
/// 0x1CCBA6 with stage_gbuffer::render_grass's 1).
const GBUFFER_STAGE: u32 = 1;
/// stage_gbuffer::render_grass's draw distance (the float at 0xA2DC60).
const GRASS_DISTANCE: f32 = 1_000_000.0;

/// At `motion_vectors.world_models`: the scene's grass into the motion
/// pass, as stage_gbuffer::render_grass (0x177F60) draws it into the
/// G-buffer, with the motion technique.
pub fn draw_grass(ctx: &Context<'_>) {
    // SAFETY: the site's EBP is accumulate_motion_vectors' frame, its stage
    // the one executing; the motion target and the frame's depth are bound
    // (0x1B1B7A..0x1B1BF8). grass_world::render takes the context, its
    // view-projection and eye as render_grass passes them, and culls and
    // draws the patches the frame's own culling kept, on this thread.
    unsafe {
        let Some(context) = raw::site::motion_vectors_world_models::frame(ctx)
            .and_then(|frame| frame.stage())
            .and_then(|stage| stage.context())
        else { return };
        let Some(world) = context.scene().and_then(|scene| scene.grass_world()) else { return };
        raw::engine_grass_world_render(
            Some(world), Some(context), context.view_projection(), context.eye(),
            GBUFFER_STAGE, MOTION_TECHNIQUE, GRASS_DISTANCE, None, 0,
        );
    }
}

/// A surface accumulate_motion_vectors' lists hold, at the predicate that
/// keeps or leaves it (`motion_vectors.filter`).
pub struct Listed {
    /// Its vertex key (render surface +48h).
    pub key: u32,
    /// Its material's wind_motion for that vertex type.
    pub wind: u8,
    pub drawn: Drawn,
    /// Whether its material has a G-buffer effect: the motion technique is
    /// that effect's.
    pub has_effect: bool,
    /// Whether the game ever moved its model from where it was added.
    pub moved: bool,
    pub list: List,
}

/// accumulate_motion_vectors' two lists (the predicate's byte).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// The G-buffer's surfaces (scene view +84ACh).
    Gbuffer,
    /// The surfaces of the models the scene moved since the frame before
    /// (+494h).
    Moved,
}

impl Listed {
    pub fn at(ctx: &Context<'_>) -> Option<Listed> {
        // SAFETY: the site's EAX is the list's element, a live surface
        // instance of the frame's lists, and [esp+0Ch] the predicate's
        // argument, the pointer to the list's byte; the material lookup is
        // the function's own (0x1B1845..0x1B186F).
        unsafe {
            let instance = raw::site::motion_vectors_filter::surface(ctx)?;
            let list = raw::site::motion_vectors_filter::frame(ctx)?.list();
            let surface = instance.surface()?;
            let record = raw::engine_surface_material_effects(Some(surface))?;
            let moved = instance.model()?.moved().read() != 0;
            Some(Listed {
                moved,
                key: surface.vertex_type().read(),
                wind: record.wind_motion().read(),
                drawn: Drawn::of_surface(instance),
                has_effect: record.effects().at(GBUFFER_STAGE as usize).effect().is_some(),
                list: if list.read() != 0 { List::Gbuffer } else { List::Moved },
            })
        }
    }
}

/// `motion_vectors.filter`'s answer: AL 1 leaves the surface out.
pub fn decide(ctx: &mut Context<'_>, keep: bool) {
    ctx.set_reg8(Reg::Eax, u8::from(!keep));
}

impl MotionDraw {
    /// The surface's vertex key (render surface +48h).
    pub fn key(ctx: &Context<'_>) -> Option<u32> {
        // SAFETY: as `at`: the site's EBP is the surface render_models draws.
        unsafe { Some(raw::site::motion_vectors_previous::surface(ctx)?.surface()?.vertex_type().read()) }
    }

    /// The world-view matrix the surface is drawn with (set_w 0x149D10 at
    /// 0x1B194A made it from its matrix and the frame's view).
    pub fn world_view(ctx: &Context<'_>) -> Option<Matrix> {
        // SAFETY: as `at`; the context's world-view is 16 f32 the render
        // thread wrote for this draw.
        unsafe {
            let context = raw::site::motion_vectors_previous::frame(ctx)?.stage()?.context()?;
            Some(floats(context.world_view()))
        }
    }

    /// The previous transform render_models made (0x1B1A15): the surface's
    /// world matrix of the frame before times the stage's view of it.
    pub fn previous(&self) -> Matrix {
        // SAFETY: 16 f32 of render_models' own frame, written just before
        // the site.
        unsafe { floats(self.frame.previous()) }
    }
}

/// A material's motion pass at its compile (`material.begin_pass`).
pub fn is_motion_pass(pixel_shader: Option<&CStr>) -> bool {
    pixel_shader == Some(c"motion_vectors_accumulation")
}

/// A value of a material's effect config as its compile reads one
/// (effect_motion_vectors_accumulation::compile 0x1D5536..0x1D554C: the
/// key's table, its `value`).
pub fn config_value(config: Option<&ConfigTable<'_>>, key: &CStr) -> u32 {
    use super::config::ConfigValue;
    let number = |value: ConfigValue<'_>| match value {
        ConfigValue::Boolean(on) => u32::from(on),
        ConfigValue::Integer(n) => n,
        ConfigValue::Number(n) => n as u32,
        _ => 0,
    };
    match config.and_then(|table| table.get(key).ok().flatten()) {
        Some(ConfigValue::Table(table)) => table.get(c"value").ok().flatten().map_or(0, number),
        Some(value) => number(value),
        None => 0,
    }
}

/// Whether a temporal resolve or the motion blur reads the motion target
/// this frame: r_antialiasing_method 2 (temporal) or 4 (SMAA T2x), or
/// r_motion_blur_quality not 0.
pub fn has_reader() -> bool {
    // SAFETY: the engine owns the render options for the renderer's lifetime.
    unsafe {
        raw::image::render_options_global().options().is_some_and(|options| {
            matches!(options.antialiasing_method().read(), 2 | 4) || options.motion_blur_quality().read() != 0
        })
    }
}

/// At `gbuffer.executed`: the frame's motion pass, drawn by the
/// post-process stage's own accumulate_motion_vectors against the depth the
/// G-buffer just made.
pub fn draw_pass(ctx: &Context<'_>) {
    // SAFETY: the site's EBX is the G-buffer stage executing on the render
    // thread; its renderer's stage vector holds the frame's post-process
    // stage (slot 23), alive as long as the renderer. The function binds its
    // own targets and viewport and puts the viewport back; every later stage
    // binds its own targets.
    unsafe {
        let stage = raw::site::gbuffer_executed::stage(ctx)
            .and_then(|stage| stage.owner())
            .and_then(|owner| owner.stages())
            .and_then(|stages| stages.postprocess());
        if let Some(stage) = stage {
            raw::engine_accumulate_motion_vectors(Some(stage));
        }
    }
}

/// The frame of the post-process stage at `motion_vectors.post_gate`.
pub fn post_frame(ctx: &Context<'_>) -> ViewFrame {
    // SAFETY: EBP is stage_postprocess::execute's stage, on the render thread.
    unsafe { render_stage::view_frame(raw::site::motion_vectors_post_gate::stage(ctx).expect("the post-process stage")).2 }
}

/// The motion technique's compile, at one of its four copies' write of the
/// pass's depth comparison (`motion_effect.depth_function_*`).
#[derive(Clone, Copy)]
pub enum MotionCompile {
    A,
    B,
    C,
    D,
}

/// How a motion pass tests the frame's depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum DepthTest {
    /// D3D11_COMPARISON_EQUAL.
    Equal = 3,
    /// D3D11_COMPARISON_LESS_EQUAL, the game's.
    LessEqual = 4,
}

/// Writes the comparison in place of the site's own write (the handler
/// skips it).
pub fn set_depth_test(ctx: &Context<'_>, site: MotionCompile, test: DepthTest) {
    // SAFETY: the site's register is the effect compiler of the compile in
    // progress, on its thread; the skipped instruction writes this field.
    unsafe {
        let compiler = match site {
            MotionCompile::A => raw::site::motion_effect_depth_function_a::compiler(ctx),
            MotionCompile::B => raw::site::motion_effect_depth_function_b::compiler(ctx),
            MotionCompile::C => raw::site::motion_effect_depth_function_c::compiler(ctx),
            MotionCompile::D => raw::site::motion_effect_depth_function_d::compiler(ctx),
        };
        if let Some(compiler) = compiler {
            compiler.depth_function().write(test as u32);
        }
    }
}

/// The identity of a model's world matrix: its address, which a surface
/// instance's +50h holds. Never read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatrixId(core::num::NonZeroU32);

impl MatrixId {
    pub fn number(self) -> u32 {
        self.0.get()
    }

    #[cfg(test)]
    pub fn test(id: u32) -> MatrixId {
        MatrixId(core::num::NonZeroU32::new(id).unwrap())
    }
}

/// A model entering the scene (`model.added`): it stands where it is put,
/// moved by nothing yet. Its world matrix's identity.
pub fn model_added(ctx: &Context<'_>) -> Option<MatrixId> {
    // SAFETY: the site's ESI is add_model's model, which it holds a
    // reference of, on the render thread; `moved` is a byte of its own
    // padding that only these two functions write.
    unsafe {
        let model = raw::site::model_added::model(ctx)?;
        model.moved().write(0);
        core::num::NonZeroU32::new(model.world() as usize as u32).map(MatrixId)
    }
}

/// A model of the scene the game gives a world matrix (`model.moved`): the
/// one it has, which it was drawn with.
pub struct Moving {
    pub matrix: MatrixId,
    pub was: Matrix,
}

impl Moving {
    /// None where the new matrix is the old one. The model is noted as moved.
    pub fn at(ctx: &Context<'_>) -> Option<Moving> {
        // SAFETY: the site's ESI is update_model's model, which it holds a
        // reference of, on the render thread, and its frame's transform the
        // 16 f32 set_transform copies over the model's next (0x158CBE).
        unsafe {
            let model = raw::site::model_moved::model(ctx)?;
            let (world, new) = (model.world(), raw::site::model_moved::frame(ctx)?.transform());
            let (was, new): (Matrix, Matrix) = (floats(world), floats(new));
            if was == new {
                return None;
            }
            model.moved().write(1);
            Some(Moving { matrix: MatrixId(core::num::NonZeroU32::new(world as usize as u32)?), was })
        }
    }
}

/// A surface of the pass before its previous world matrix meets the
/// previous view (`motion_vectors.previous_world`).
pub struct WorldBefore {
    frame: raw::MotionVectorDrawFrame,
    pub matrix: MatrixId,
    /// Its world matrix this frame.
    pub now: Matrix,
}

impl WorldBefore {
    pub fn at(ctx: &Context<'_>) -> Option<WorldBefore> {
        // SAFETY: the site's EBP is the surface render_models draws and its
        // ESP render_models' frame, as at `motion_vectors.previous`; the
        // surface's +50h is its model's world matrix, which render_models
        // copied into the frame (0x1B1940).
        unsafe {
            let surface = raw::site::motion_vectors_previous_world::surface(ctx)?;
            let frame = raw::site::motion_vectors_previous_world::frame(ctx)?;
            let matrix = MatrixId(core::num::NonZeroU32::new(surface.transform() as usize as u32)?);
            Some(WorldBefore { frame, matrix, now: floats(frame.current()) })
        }
    }

    /// The world matrix of the frame before the game multiplies next.
    pub fn set(self, before: Matrix) {
        // SAFETY: 16 f32 of render_models' own frame, read next (0x1B1A0E).
        unsafe { write_floats(self.frame.previous_world(), before) }
    }
}

/// The identity of a skeleton instance: its address. Never read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkeletonId(core::num::NonZeroU32);

impl SkeletonId {
    pub fn number(self) -> u32 {
        self.0.get()
    }

    /// The instance update_render_matrices is about to pose
    /// (`render.skeleton_update`).
    pub fn updating(ctx: &Context<'_>) -> Option<SkeletonId> {
        // SAFETY: the site's EDI is the function's instance argument.
        let instance = unsafe { raw::site::render_skeleton_update::instance(ctx)? };
        core::num::NonZeroU32::new(instance.address()).map(SkeletonId)
    }

    /// The instance whose palettes set_constants uploads
    /// (`skeleton.previous_palette`).
    pub fn uploading(ctx: &Context<'_>) -> Option<SkeletonId> {
        // SAFETY: the site's EDI is the instance set_constants draws.
        let instance = unsafe { raw::site::skeleton_previous_palette::instance(ctx)? };
        core::num::NonZeroU32::new(instance.address()).map(SkeletonId)
    }
}

/// At `skeleton.previous_palette`: the previous palette the draw uploads is
/// the instance's current one (EDX, which set_constants pushes at 0x15A577).
pub fn upload_current_palette_as_previous(ctx: &mut Context<'_>) {
    // SAFETY: the site's EDI is the instance being drawn; its current
    // palette (+229Ch) is the buffer set_constants uploaded as the current
    // one just before (0x15A53A), as long as the previous.
    let current = unsafe {
        raw::site::skeleton_previous_palette::instance(ctx).and_then(|instance| instance.matrices())
    };
    if let Some(current) = current {
        ctx.set_reg(Reg::Edx, current.address());
    }
}

/// At `render.skeleton_bone`'s `kept` exit: the loop goes on past the copy
/// of the bone's current matrix over its previous one, with the bone's
/// offset where the copy's own code leaves it (lea ebx,[ecx+eax], 0x15A7C5).
pub fn keep_previous_bone(ctx: &mut Context<'_>) {
    let offset = ctx.reg(Reg::Ecx).wrapping_add(ctx.reg(Reg::Eax));
    ctx.set_reg(Reg::Ebx, offset);
}

/// The focal lengths of the projection the pass draws with now (the
/// context's: the first person's own after foreground_begin).
pub fn focal_now(ctx: &Context<'_>) -> Option<[f32; 2]> {
    // SAFETY: as `MotionDraw::at`: the stage's context, whose projection is
    // 16 f32 the render thread set for this draw.
    unsafe {
        let context = raw::site::motion_vectors_previous::frame(ctx)?.stage()?.context()?;
        let projection: Matrix = floats(context.projection());
        Some([projection[0], projection[5]])
    }
}

/// At `motion_vectors.first_person`: the pass's first-person surfaces drawn
/// once at the front of the depth range, so that every pixel of the first
/// person is written whatever depth the frame has there (the pass's own
/// first-person depth came out behind the frame's on some triangles,
/// renderer-026g.md 10.2). The game's own draw follows, at the frame's
/// depth: where it passes, which is where the pass's depth and the frame's
/// agree, the nearest surface's vector replaces whichever was drawn last.
pub fn draw_first_person_whole(ctx: &Context<'_>) {
    const LEAST: usize = 4;
    const GREATEST: usize = 5;
    // SAFETY: the render backend's global, on the render thread inside
    // accumulate_motion_vectors after foreground_begin; its viewport is six
    // floats, which set_viewports reads from ours for each call. The site's
    // EBP is the function's frame: its stage and its list of surfaces, which
    // render_models takes as the game's own call right after the site does.
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        let Some(frame) = raw::site::motion_vectors_first_person::frame(ctx) else { return };
        let foreground: [f32; 6] = floats(backend.viewport());
        let mut whole = foreground;
        whole[GREATEST] = whole[LEAST];
        raw::engine_set_viewports(whole.as_ptr(), Some(backend));
        raw::engine_render_motion_models(frame.surfaces().cast_const().cast(), frame.stage(), 1);
        raw::engine_set_viewports(foreground.as_ptr(), Some(backend));
    }
}

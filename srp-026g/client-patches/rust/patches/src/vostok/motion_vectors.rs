//! One surface's motion vectors as `stage_postprocess::render_models`
//! (0x1B18B0, accumulate_motion_vectors' draw; renderer-026g.md 10.1) is
//! about to upload its previous transform (site `motion_vectors.previous`),
//! and the pass's first-person draw (site `motion_vectors.first_person`),
//! for patch 215 (first_person_motion). The render thread's.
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

/// At `motion_vectors.first_person`: the pass draws its first-person
/// surfaces at the front of the depth range, so each is written whole,
/// whatever depth the frame has there (the viewport's greatest depth
/// becomes its least; the pass tests the frame's depth with less-or-equal
/// and writes none, 0x1D55C3).
pub fn draw_first_person_whole(_: &Context<'_>) {
    const LEAST: usize = 4;
    const GREATEST: usize = 5;
    // SAFETY: the render backend's global, on the render thread inside
    // accumulate_motion_vectors; its viewport is six floats, which
    // set_viewports reads from ours for the call; foreground_end's code
    // sets the game's own back after the draw (0x1B1E3A).
    unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        let mut viewport: [f32; 6] = floats(backend.viewport());
        viewport[GREATEST] = viewport[LEAST];
        raw::engine_set_viewports(viewport.as_ptr(), Some(backend));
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
/// the G-buffer's own programs with that one more output), and the wind's
/// own constant, which the motion pass's statics need set as the G-buffer's
/// draw sets it (0x1774F0..0x177569).
pub struct Hosts {
    view: [raw::ConstantHost; 3],
    wind: raw::ConstantHost,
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
            view: [
                render_stage::register_host(c"srp_motion_view_x")?,
                render_stage::register_host(c"srp_motion_view_y")?,
                render_stage::register_host(c"srp_motion_view_z")?,
            ],
            wind: render_stage::register_host(c"srp_motion_wind")?,
            wind_now: render_stage::register_host(c"wind_info_parameters")?,
        })
    }

    /// Sets the frame before's view and wind in the vertex program bound now
    /// (nothing where it has none of them: set_constant 0x14AE60 tests the
    /// program), and with `wind_now` this frame's wind, which the motion
    /// pass's draw of a static does not set (the grass's own draw does).
    pub fn set(&self, _: &Context<'_>, view: &[[f32; 4]; 3], wind: [f32; 4], wind_now: Option<[f32; 4]>) {
        // SAFETY: on the render thread between a pass's apply and its draw;
        // each value is the 16 bytes a float4's binding reads.
        unsafe {
            let Some(backend) = raw::image::backend_global().backend() else { return };
            for (host, row) in self.view.iter().zip(view) {
                raw::engine_set_vs_constant(Some(backend), Some(*host), row.as_ptr());
            }
            raw::engine_set_vs_constant(Some(backend), Some(self.wind), wind.as_ptr());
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
            Some(Listed {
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

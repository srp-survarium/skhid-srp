//! The rain stages at their draw, on the render thread (patch 130,
//! docs/notes/client_patch.md section 3.82): which scene the frame draws,
//! the technique a stage applies, and stage_rain's drop scales. Every field
//! is fields_026g.tsv's, every site sites_026g.tsv's.
//!
//! - `pre_rain.wet_gate`, `pre_rain.wet_apply`: stage_pre_rain::execute
//!   (0x17CA20), ESI the stage;
//! - `rain.drop_scales`, `rain.drops_apply`: stage_rain::execute (0x1ADB00),
//!   EBP the stage;
//! - `atmosphere.god_rays`: the god-rays pass's entry (0x1A5520), its stack
//!   argument the stage_atmosphere;
//! - `composition.technique`, `composition.constants`:
//!   stage_composition::execute (0x1A8170), EBP the stage (patch 178).
//!
//! A stage's renderer context (+4) names the frame's scene (+416Ch, which
//! renderer::render 0x13D010 stores each frame before the stages run) and its
//! scene view (+4170h); both stay alive for the frame.

use core::num::NonZeroU32;
use core::sync::atomic::{AtomicU32, Ordering};

use super::context::{Context, Reg};
use super::log::{self, Piece::Text};
use super::sync::Lock;
use crate::raw;

/// A render scene (vostok::render::scene) as an id: compared, never read
/// through. The same scene is the context's while a game scene is drawn and
/// that game scene's +4 (fields_026g.tsv `render_scene`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderSceneId(NonZeroU32);

impl RenderSceneId {
    pub(in crate::vostok) fn of(scene: raw::Scene) -> RenderSceneId {
        RenderSceneId(NonZeroU32::new(scene.address()).expect("a handle is never 0"))
    }
}

/// A technique of an effect, as res_effect::apply (0x11C1B0) takes it in ECX.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Technique(u32);

impl Technique {
    pub const fn new(index: u32) -> Technique {
        Technique(index)
    }
}

/// The stage sites a frame's scene is read at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageSite {
    /// `pre_rain.wet_gate`.
    WetGate,
    /// `pre_rain.wet_apply`.
    WetApply,
    /// `rain.drop_scales`.
    DropScales,
    /// `rain.drops_apply`.
    DropsApply,
    /// `atmosphere.god_rays`.
    GodRays,
    /// `atmosphere.god_rays_rays`.
    GodRaysRays,
    /// `atmosphere.god_rays_apply`.
    GodRaysApply,
    /// `atmosphere.geometry_fog`.
    GeometryFog,
    /// `atmosphere.geometry_fog_applied`.
    GeometryFogApplied,
    /// `atmosphere.tables_due`.
    TablesDue,
    /// `atmosphere.tables_apply`.
    TablesApply,
    /// `atmosphere.sky_apply`.
    SkyApply,
    TemporalApply,
    Jitter,
    HistorySource,
    AberrationApply,
    /// `postprocess.blend_apply`.
    PostBlendApply,
    /// `postprocess.blend_constants`.
    PostBlendConstants,
    /// `ambient.skylight_gate`.
    SkylightGate,
    /// The head of the ambient stage's probe loop.
    ProbeNext,
    /// `ambient.skylight_apply`.
    SkylightApply,
    /// `ambient.skylight_constants`.
    SkylightConstants,
    /// `atmosphere.tables_constants`.
    TablesConstants,
    /// `atmosphere.clouds_apply`.
    CloudsApply,
    /// `postprocess.copy_apply`.
    CopyApply,
    SsaoDecode,
    /// `gbuffer.targets_set`.
    GbufferTargets,
    SsaoTechnique,
    SsaoClear,
    BloomGather,
    BloomCombine,
    FlareTarget,
    MotionApply,
    MotionInput,
    MotionTarget,
    MotionDone,
    /// `atmosphere.clouds_constants`.
    CloudsConstants,
    /// `composition.technique`.
    CompositionTechnique,
    /// `composition.constants`.
    CompositionConstants,
}

/// The renderer context of the stage at `site`.
fn context(ctx: &Context<'_>, site: StageSite) -> Option<raw::RendererContext> {
    // SAFETY: the context is the site's own (the handler is that site's):
    // ESI, EBP or (at ssao.clear_full) EDI is the stage executing, on the render thread, alive for its
    // execute; +4 its renderer context, the renderer's for its life.
    unsafe {
        match site {
            StageSite::WetGate => raw::site::pre_rain_wet_gate::stage(ctx)?.context(),
            StageSite::WetApply => raw::site::pre_rain_wet_apply::stage(ctx)?.context(),
            StageSite::DropScales => raw::site::rain_drop_scales::stage(ctx)?.context(),
            StageSite::DropsApply => raw::site::rain_drops_apply::stage(ctx)?.context(),
            StageSite::GodRays => raw::site::atmosphere_god_rays::frame(ctx)?.stage()?.context(),
            StageSite::GodRaysRays => raw::site::atmosphere_god_rays_rays::stage(ctx)?.context(),
            StageSite::GodRaysApply => raw::site::atmosphere_god_rays_apply::stage(ctx)?.context(),
            StageSite::GeometryFog => raw::site::atmosphere_geometry_fog::stage(ctx)?.context(),
            StageSite::GeometryFogApplied => raw::site::atmosphere_geometry_fog_applied::stage(ctx)?.context(),
            StageSite::TablesDue => raw::site::atmosphere_tables_due::stage(ctx)?.context(),
            StageSite::TablesApply => raw::site::atmosphere_tables_apply::stage(ctx)?.context(),
            StageSite::SkyApply => raw::site::atmosphere_sky_apply::stage(ctx)?.context(),
            StageSite::TemporalApply => raw::site::postprocess_temporal_apply::stage(ctx)?.context(),
            StageSite::Jitter => raw::site::taa_jitter_offsets::renderer(ctx),
            StageSite::HistorySource => raw::site::postprocess_history_source::stage(ctx)?.context(),
            StageSite::AberrationApply => raw::site::postprocess_aberration_apply::stage(ctx)?.context(),
            StageSite::PostBlendApply => raw::site::postprocess_blend_apply::stage(ctx)?.context(),
            StageSite::PostBlendConstants => raw::site::postprocess_blend_constants::stage(ctx)?.context(),
            StageSite::ProbeNext => raw::site::env_probes_next::stage(ctx)?.stage()?.context(),
            StageSite::SkylightGate => raw::site::ambient_skylight_gate::stage(ctx)?.context(),
            StageSite::SkylightApply => raw::site::ambient_skylight_apply::stage(ctx)?.context(),
            StageSite::SkylightConstants => raw::site::ambient_skylight_constants::stage(ctx)?.context(),
            StageSite::TablesConstants => raw::site::atmosphere_tables_constants::stage(ctx)?.context(),
            StageSite::CloudsApply => raw::site::atmosphere_clouds_apply::stage(ctx)?.context(),
            StageSite::SsaoDecode => raw::site::ssao_decode_position::stage(ctx)?.context(),
            StageSite::GbufferTargets => raw::site::gbuffer_targets_set::stage(ctx)?.context(),
            StageSite::SsaoTechnique => raw::site::ssao_technique::stage(ctx)?.context(),
            StageSite::SsaoClear => raw::site::ssao_clear_full::stage(ctx)?.context(),
            StageSite::BloomGather => raw::site::postprocess_bloom_gather::stage(ctx)?.context(),
            StageSite::BloomCombine => raw::site::postprocess_bloom_combine::stage(ctx)?.context(),
            StageSite::FlareTarget => raw::site::postprocess_flare_target::stage(ctx)?.context(),
            StageSite::MotionApply => raw::site::postprocess_motion_apply::stage(ctx)?.context(),
            StageSite::MotionInput => raw::site::postprocess_motion_input::stage(ctx)?.context(),
            StageSite::MotionTarget => raw::site::postprocess_motion_target::stage(ctx)?.context(),
            StageSite::MotionDone => raw::site::postprocess_motion_done::stage(ctx)?.context(),
            StageSite::CopyApply => raw::site::postprocess_copy_apply::stage(ctx)?.context(),
            StageSite::CloudsConstants => raw::site::atmosphere_clouds_constants::stage(ctx)?.context(),
            StageSite::CompositionTechnique => raw::site::composition_technique::stage(ctx)?.context(),
            StageSite::CompositionConstants => raw::site::composition_constants::stage(ctx)?.context(),
        }
    }
}

/// The scene the frame draws (None before renderer::render named one).
pub fn drawn_scene(ctx: &Context<'_>, site: StageSite) -> Option<RenderSceneId> {
    // SAFETY: the renderer context's scene field, written by renderer::render
    // on this thread before it ran the stages; only its address is kept.
    unsafe { context(ctx, site)?.scene() }.map(RenderSceneId::of)
}

/// Which of the renderer's two atmosphere stages a god-rays pass is for
/// (stage_atmosphere +ACh, its constructor's argument).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtmosphereStage {
    /// 0: the sky's (the scattering lookup's update, the dome).
    Sky,
    /// 1: the geometry's.
    Geometry,
}

/// The stage the god-rays pass at `atmosphere.god_rays` draws for (None for
/// a mode neither stage has).
pub fn god_rays_stage(ctx: &Context<'_>) -> Option<AtmosphereStage> {
    // SAFETY: the site's ESP is the pass's entry, its argument the stage
    // executing (stage_atmosphere::execute pushes it, alive for its call);
    // +ACh a field its constructor wrote.
    let mode = unsafe { raw::site::atmosphere_god_rays::frame(ctx)?.stage()?.mode().read() };
    match mode {
        0 => Some(AtmosphereStage::Sky),
        1 => Some(AtmosphereStage::Geometry),
        _ => None,
    }
}

/// A scene view (vostok::render::scene_view) as an id: compared, never read
/// through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneViewId(NonZeroU32);

impl SceneViewId {
    fn of(view: raw::SceneView) -> SceneViewId {
        SceneViewId(NonZeroU32::new(view.address()).expect("a handle is never 0"))
    }

    #[cfg(test)]
    pub fn test(id: u32) -> SceneViewId {
        SceneViewId(NonZeroU32::new(id).expect("a test id is not 0"))
    }
}

/// The god-rays pass at `atmosphere.god_rays_mask`, past its gates: the
/// stage it draws for and the frame's scene view (None for a mode neither
/// stage has).
pub fn god_rays_drawing(ctx: &Context<'_>) -> Option<(AtmosphereStage, SceneViewId)> {
    // SAFETY: the site's EBX is the stage executing (the pass's argument,
    // alive for its call); +ACh a field its constructor wrote, +4 its
    // renderer context, whose scene view renderer::render stored for this
    // frame; only the view's address is kept.
    let (mode, view) = unsafe {
        let stage = raw::site::atmosphere_god_rays_mask::stage(ctx)?;
        (stage.mode().read(), stage.context()?.scene_view()?)
    };
    let stage = match mode {
        0 => AtmosphereStage::Sky,
        1 => AtmosphereStage::Geometry,
        _ => return None,
    };
    Some((stage, SceneViewId::of(view)))
}

/// Comparable identity only. The post-process stage looks up its own live
/// forward stage, never dereferences an address saved from a previous hook.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ForwardId(u32);

#[derive(Clone, Copy)]
pub enum Foreground {
    Early,
    Late(ForwardId),
}

/// World calls can visit the foreground branch too. Leave those to the
/// original pass test. Even a surface without a material needs a decision
/// in the extra foreground pass.
pub fn foreground<'a>(ctx: &'a Context<'_>) -> Option<(Foreground, Option<&'a [u8]>)> {
    // SAFETY: render_forward_models keeps its entry frame in EBP
    // (0x1AB340). The return address and first argument follow saved EBP.
    let pass = unsafe {
        let frame = raw::site::forward_reticle::frame(ctx)?;
        match frame.return_address().read() {
            raw::image::FORWARD_SKY_FOREGROUND_RETURN | raw::image::FORWARD_OPAQUE_FOREGROUND_RETURN => Foreground::Early,
            raw::image::FORWARD_LATE_FIRST_RETURN | raw::image::FORWARD_LATE_SECOND_RETURN => {
                Foreground::Late(ForwardId(frame.stage()?.address()))
            }
            _ => return None,
        }
    };
    Some((pass, foreground_material(ctx)))
}

fn foreground_material<'a>(ctx: &'a Context<'_>) -> Option<&'a [u8]> {
    // SAFETY: EBX is the frame's current surface (0x1AB410). Its render
    // surface and material are held for this draw on the render thread.
    let material = unsafe { raw::site::forward_reticle::surface(ctx)?.surface()?.material()? };
    // SAFETY: the name is the instance's own 260-byte inline buffer
    // (0x16AFC1..0x16AFE5), populated before publication at 0x13643E.
    unsafe { super::ui::c_string(material.material_name(), 260) }.map(core::ffi::CStr::to_bytes)
}

/// The bounding sphere updated at set_transform (0x157EF0), in world
/// space, and the foreground projection active for this very draw.
pub struct MarkView {
    pub sphere: [f32; 4],
    pub view_projection: [f32; 16],
    pub focal: [f32; 2],
}

pub fn mark_view(ctx: &Context<'_>) -> Option<MarkView> {
    use super::world::floats;

    // SAFETY: forward.reticle runs inside execute_foreground between
    // foreground_begin and foreground_end. The stage and EBX surface are
    // held for this draw on the render thread.
    let (context, surface) = unsafe {
        (raw::site::forward_reticle::frame(ctx)?.stage()?.context()?, raw::site::forward_reticle::surface(ctx)?)
    };
    // SAFETY: update_bounds writes four floats at +10h. Both matrices
    // are 16 contiguous floats in the live renderer context.
    let (sphere, view_projection, projection): (_, _, [f32; 16]) =
        unsafe { (floats(surface.sphere()), floats(context.view_projection()), floats(context.projection())) };
    Some(MarkView { sphere, view_projection, focal: [projection[0], projection[5]] })
}

/// Remove the temporal sample offset from a mark's projection only.
/// Keep the weapon FOV, depth and shared world projection intact.
pub fn centre_foreground(ctx: &Context<'_>) {
    // SAFETY: ESP at 0x13E0C2 names foreground_begin's private projection
    // copy, after the 16 floats were copied and before the push.
    let Some(frame) = (unsafe { raw::site::weapon_view_foreground::frame(ctx) }) else { return };
    // SAFETY: elements 8 and 9 of this stack-local perspective matrix.
    unsafe { frame.jitter_x().write(0.0) };
    // SAFETY: element 9 in the same live copy.
    unsafe { frame.jitter_y().write(0.0) };
}

#[derive(Clone, Copy)]
pub enum BeforeBlend {
    AfterBloom,
    Plain,
}

/// Repeat only slot 15's foreground call from stage_foreground::execute.
/// It binds the frame and depth targets, brackets the draws with the
/// foreground projection, then restores the viewport. It re-enters the
/// surface hook for each foreground surface.
pub fn draw_foreground(ctx: &Context<'_>, site: BeforeBlend, expected: ForwardId) {
    // SAFETY: EBP at both sites is the live post-process stage. Its
    // renderer owns slot 15 for this frame (0x1AF372..0x1AF38B).
    let stage = unsafe {
        let post = match site {
            BeforeBlend::AfterBloom => raw::site::postprocess_reticle::stage(ctx),
            BeforeBlend::Plain => raw::site::postprocess_reticle_plain::stage(ctx),
        };
        post.and_then(|post| post.owner()?.stages()?.forward())
    };
    if let Some(stage) = stage.filter(|stage| ForwardId(stage.address()) == expected) {
        // SAFETY: same live forward stage, on its render thread in the
        // same view. The post-process has finished sampling the frame.
        unsafe { raw::engine_execute_foreground(Some(stage)) }
    }
}

/// Which of the renderer's two forward stages runs (stage_forward +94h),
/// with what decides whether its copy of generic0 into generic1 is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForwardStage {
    /// 0: the opaque forward models' (slot 15).
    Opaque,
    /// 1: the sky's (slot 13). `empty`: it lists no model to draw.
    Sky { empty: bool },
}

/// The forward stage at `forward.copy`, before its copy of generic0 into
/// generic1 (None for a mode neither stage has).
pub fn forward_copy(ctx: &Context<'_>) -> Option<ForwardStage> {
    // SAFETY: the site's EBX is the stage executing (the renderer's, alive
    // with it), +94h a field its constructor wrote.
    let mode = unsafe { raw::site::forward_copy::stage(ctx)?.mode().read() };
    match mode {
        0 => Some(ForwardStage::Opaque),
        1 => {
            // SAFETY: the site's EBP is the stage's execute's frame, whose
            // two list words it wrote before the site (0x1ABA0E, 0x1ABA15).
            let (begin, end) = unsafe {
                let frame = raw::site::forward_copy::frame(ctx)?;
                (frame.models_begin().read(), frame.models_end().read())
            };
            Some(ForwardStage::Sky { empty: begin == end })
        }
        _ => None,
    }
}

/// What `forward.copy`'s skip leaves: ESI 0, as the skipped span does
/// (0x1ABAC9), for the sky's draw that pushes it (0x1ABB04) and the opaque
/// stage's target slots (0x1ABB63..0x1ABBB1).
pub fn skip_forward_copy(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Esi, 0);
}

/// The apply sites: `pre_rain.wet_apply` (the wet pass, technique 0) and
/// `rain.drops_apply` (the sprite drops, technique 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplySite {
    Wet,
    Drops,
    /// `atmosphere.tables_apply` (the scattering tables, technique 0).
    Tables,
    Temporal,
    Aberration,
    /// `postprocess.blend_apply` (the post blend of the index in EAX, technique 0).
    PostBlend,
    Motion,
}

/// The machine for the site's exit to its res_effect::apply call with
/// `technique` of the stage's own effect: EAX the effect (the stage's +18h,
/// or +34h), ECX the technique, as the two replaced instructions would load
/// them with the game's technique. The caller takes the site's `apply` exit.
pub fn apply_technique(ctx: &mut Context<'_>, site: ApplySite, technique: Technique) {
    // SAFETY: the site's stage (see `context`); its effect field is a
    // res_effect address the stage's constructor stored, passed on in EAX
    // as the replaced `mov eax,[...]` passes it.
    let effect = unsafe {
        match site {
            ApplySite::Wet => raw::site::pre_rain_wet_apply::stage(ctx).map(|stage| stage.wet_effect().read()),
            ApplySite::Drops => raw::site::rain_drops_apply::stage(ctx).map(|stage| stage.drops_effect().read()),
            ApplySite::Tables => raw::site::atmosphere_tables_apply::stage(ctx)
                .and_then(|stage| stage.scattering_effect())
                .map(|effect| effect.address()),
            ApplySite::Motion => raw::site::postprocess_motion_apply::stage(ctx)
                .and_then(|stage| stage.motion_effect())
                .map(|effect| effect.address()),
            ApplySite::Temporal => raw::site::postprocess_temporal_apply::stage(ctx)
                .and_then(|stage| stage.temporal_effect())
                .map(|effect| effect.address()),
            ApplySite::Aberration => raw::site::postprocess_aberration_apply::stage(ctx)
                .and_then(|stage| stage.aberration_effect())
                .map(|effect| effect.address()),
            ApplySite::PostBlend => raw::site::postprocess_blend_apply::stage(ctx)
                .and_then(|stage| match ctx.reg(Reg::Eax) {
                    0 => stage.blend_00(),
                    1 => stage.blend_01(),
                    2 => stage.blend_10(),
                    3 => stage.blend_11(),
                    index => panic!("a post blend index past 3: {index}"),
                })
                .map(|effect| effect.address()),
        }
    }
    .expect("the stage executing");
    ctx.set_reg(Reg::Eax, effect);
    ctx.set_reg(Reg::Ecx, technique.0);
}

/// Makes `technique` the one apply_pass applies of the composition effect
/// stage_composition::execute chose (`composition.technique`: EAX, its
/// res_effect), in the place of the game's 0. The caller takes the site's
/// `apply` exit, past the game's write.
pub fn set_composition_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: the site's EAX is the effect the stage holds (one of its
    // +10h..+2Ch, made by its constructor, alive with the stage); +5620h is
    // the technique the next apply_pass reads, written here as the game does.
    unsafe {
        let effect = raw::site::composition_technique::effect(ctx).expect("the composition effect");
        effect.technique().write(technique.0);
    }
}

/// The environment's rain_u_scale and rain_v_scale of the frame's scene view
/// (`rain.drop_scales`).
pub fn rain_scales(ctx: &Context<'_>) -> Option<(f32, f32)> {
    // SAFETY: the frame's scene view (see `context`), its environment's two
    // floats, read on the render thread that draws it.
    unsafe {
        let view = context(ctx, StageSite::DropScales)?.scene_view()?;
        Some((view.rain_u_scale().read(), view.rain_v_scale().read()))
    }
}

/// Sets rain_drops_parameters1.z and .w as stage_rain::execute copies them
/// into the constant after this site (`rain.drop_scales`: its two locals).
pub fn set_drop_parameters(ctx: &Context<'_>, z: f32, w: f32) {
    // SAFETY: the site's ESP frame is stage_rain::execute's own, its two f32
    // locals at +40h and +44h read only by the two copies the span starts.
    unsafe {
        let frame = raw::site::rain_drop_scales::frame(ctx).expect("the site's ESP");
        frame.parameters1_z().write(z);
        frame.parameters1_w().write(w);
    }
}

/// The geometry fog of 0.11e (patch v011w_render): 0.26g's stage_atmosphere
/// draws one pass of its scattering effect, technique 5; 0.11e drew two,
/// a multiplicative and an additive one, which 0.26g still compiles as
/// techniques 3 and 4 (effect_atmospheric_scattering::compile 0x1D2585,
/// 0x1D2722; their stencil and targets as 5's, their blends dst x src and
/// one + one). The multiplicative pass takes 5's place at
/// `atmosphere.geometry_fog`, the additive one is drawn after it, before the
/// god rays (`atmosphere.god_rays`, the geometry stage).
pub const FOG_MULTIPLY: Technique = Technique::new(3);
pub const FOG_ADD: Technique = Technique::new(4);

/// 0.11e's scattering tables and sky (patch v011w_render): techniques 6
/// and 7, the twins effect_atmospheric_scattering compiles of its 0 and 1
/// (the same passes with 0.11e's pixel shaders; `vostok::effect_compile`).
pub const TABLES_V011W: Technique = Technique::new(6);
pub const SKY_V011W: Technique = Technique::new(7);

/// Makes the sky stage remake its scattering tables this frame
/// (`atmosphere.tables_due`): the scene view's targets id made unequal to
/// the context's (ECX), as a resize makes it; the tables' pass writes the
/// context's again once it made them (0x1A44EB).
pub fn remake_tables(ctx: &Context<'_>) {
    let targets = ctx.reg(Reg::Ecx);
    // SAFETY: the site's ESI is the frame's scene view (execute loaded it
    // from the context's +4170h at 0x1A42EB), read and written only by this
    // stage on the render thread; the replayed cmp reads the field next.
    unsafe {
        let view = raw::site::atmosphere_tables_due::view(ctx).expect("the frame's scene view");
        view.atmosphere_targets().write(!targets);
    }
}

/// Sets the technique the sky's pass applies (`atmosphere.sky_apply`; the
/// caller takes its `applied` exit, past the game's write of 1).
pub fn set_sky_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: as `set_fog_technique`, at this site.
    unsafe {
        let effect = raw::site::atmosphere_sky_apply::stage(ctx)
            .and_then(|stage| stage.scattering_effect())
            .expect("the stage's scattering effect");
        effect.technique().write(technique.0);
    }
}

/// 0.11e's post (patch v011w_render): technique 1 of each post blend, the
/// twin effect_complex_post_process_blend compiles of its one technique with
/// `complex_post_process_blend_v011w_026g` (0.11e's equations on 0.26g's inputs).
pub const POST_V011W: Technique = Technique::new(1);

/// SMAA T2x's two-sample resolve (`smaa_resolve`): the temporal effect's
/// technique 2, the twin compiled after 0.11e's (v011w_render).
pub const SMAA_RESOLVE: Technique = Technique::new(2);

/// The temporal upscale of the 85% and 67% scales, after the native, 0.11e
/// and SMAA T2x techniques.
pub const TEMPORAL_UPSCALE: Technique = Technique::new(3);

/// The effect vector at +E8h starts with pass 000. The renderer selected
/// 100 when EDX is (E8h/4) + 4. Keep every other combination native.
pub fn aberration_only(ctx: &Context<'_>) -> bool {
    ctx.reg(Reg::Edx) == 0x3e
}

/// 0.11e grains the tone-mapped linear image before grading. Its phase
/// comes from the same frame counter, its strength directly from the
/// weather. Only this frame's copy loses the later 0.26g grain pass.
pub fn prepare_alpha_post(ctx: &Context<'_>) {
    let quality = post_process_quality().expect("render options");
    // SAFETY: the live postprocess frame at blend_apply owns both the
    // phase vector passed at 0x1B2B75 and the copy tested at 0x1B337D.
    unsafe {
        let frame = raw::site::postprocess_blend_apply::frame(ctx).expect("postprocess frame");
        let enabled = frame.final_c().read() != 0 && quality > 0;
        frame.grain_scale().write(if enabled { frame.grain_intensity().read() } else { 0.0 });
        frame.final_c().write(0);
        // All three donor post materials enable aberration. The native
        // quality gate at 0x1B334A still determines whether it runs.
        frame.final_a().write(1);
    }
}

/// Sets 0.11e's two filmic constants for the bound post blend
/// (`postprocess.blend_constants`): the hosts 0.26g registers at its
/// constant block and never sets.
pub fn set_filmic(ctx: &Context<'_>, packed_0: [f32; 4], packed_1: [f32; 4]) {
    // SAFETY: the site's EBP is the post stage executing, on the render
    // thread; its two hosts are its constructor's (0x1AF7C0); the blend's
    // program is bound (0x1B2A3E), so set_ps_constant writes them for it.
    unsafe {
        let stage = raw::site::postprocess_blend_constants::stage(ctx).expect("the post stage executing");
        let backend = backend();
        raw::engine_set_ps_constant(stage.filmic_0_constant(), Some(backend), packed_0.as_ptr());
        raw::engine_set_ps_constant(stage.filmic_1_constant(), Some(backend), packed_1.as_ptr());
    }
}

/// 0.11e's skylight (patch v011w_render): technique 3, the twin
/// effect_skylight compiles of render_skylight's technique 1 with
/// `skylight_v011w` (0.11e's program, which lights shade by height, a
/// six-face sky colour, wrap light, the sun's colour and AO; 0.26g's writes
/// skylight_parameters0 flat).
pub const SKYLIGHT_V011W: Technique = Technique::new(3);

/// The three appended bloom techniques, in effect compiler order.
const HIGHLIGHTS: Technique = Technique::new(3);
const FLARE: Technique = Technique::new(4);
const SUM_LEVELS: Technique = Technique::new(5);

/// Consume the reference from get_rt in the same draw as 0x1B265C..0x1B2661.
fn draw_post_target(context: raw::RendererContext, index: u32) {
    let mut target = core::ptr::null_mut();
    // SAFETY: execute is on the render thread with the stage's live
    // context and a bloom, present or generic0 target.
    unsafe {
        raw::engine_render_target(Some(context), index, &mut target);
        raw::engine_fill_post_target(target);
    }
}

/// The two reductions before the game's original lens flare test.
/// Native bloom uses the intensity at ESP+33Ch and the halo at +348h.
pub(crate) fn gather_wide(ctx: &Context<'_>) {
    use crate::wide_bloom::Pass;
    // SAFETY: 0x1B2521 in postprocess execute. The scene and constants
    // belong to the same frame throughout both draws.
    let (stage, frame) = unsafe {
        (raw::site::postprocess_bloom_gather::stage(ctx).expect("post stage"),
         raw::site::postprocess_bloom_gather::frame(ctx).expect("post frame"))
    };
    // SAFETY: execute holds both objects for this invocation.
    let (effect, context) = unsafe {
        (stage.bloom_effect().expect("bloom effect"), stage.context().expect("post context"))
    };
    // SAFETY: both effect rounds appended First when the setting was on.
    unsafe {
        effect.technique().write(Pass::First as u32);
        raw::engine_apply_effect_pass(Some(effect));
    }
    draw_post_target(context, 38);
    // SAFETY: mirror 0x1B25BA..0x1B25D1 and 0x1AF500. All four floats
    // live until set_ps_constant copies them to the bound gather.
    unsafe {
        let scale = [frame.bloom_intensity().read(), 1.0, 0.0, 0.0];
        let color = [frame.bloom_red().read(), frame.bloom_green().read(), frame.bloom_blue().read(), 1.0];
        effect.technique().write(Pass::Gather as u32);
        raw::engine_apply_effect_pass(Some(effect));
        let backend = backend();
        raw::engine_set_ps_constant(stage.bloom_scale(), Some(backend), scale.as_ptr());
        raw::engine_set_ps_constant(stage.bloom_color(), Some(backend), color.as_ptr());
    }
    draw_post_target(context, 40);
}

/// After the optional flare, before renderer::blur takes either target.
pub(crate) fn resolve_wide(ctx: &Context<'_>) -> crate::wide_bloom::Levels {
    use crate::wide_bloom::Levels;
    let levels = if ctx.reg(Reg::Ebx) as u8 == 0 { Levels::Three } else { Levels::Six };
    // SAFETY: EBP still owns the live post stage and its context after
    // the flare block. The effect is held until the final combine.
    let (effect, context) = unsafe {
        let stage = raw::site::postprocess_bloom_blur::stage(ctx).expect("post stage");
        (stage.bloom_effect().expect("bloom effect"), stage.context().expect("post context"))
    };
    for &pass in levels.after_flare() {
        // SAFETY: the two effect compiles enumerated the same pass list.
        unsafe {
            effect.technique().write(pass as u32);
            raw::engine_apply_effect_pass(Some(effect));
        }
        draw_post_target(context, pass.target(levels));
    }
    levels
}

/// At options.aa_choices the menu has pushed the three stock keys and
/// their count: the row takes `count` keys at `labels`, a static table of
/// thin pointers as the native one at 0xA742E8.
pub(crate) fn aa_choices(ctx: &Context<'_>, labels: &'static [&'static [u8; 20]]) {
    // SAFETY: only at the push of the receiver. Both outgoing dwords
    // belong to this call. The menu only reads the static table.
    unsafe {
        let frame = raw::site::options_aa_choices::frame(ctx).expect("option arguments");
        frame.set_labels(labels.as_ptr().cast_mut().cast());
        frame.count().write(labels.len() as u32);
    }
}

/// Whether `item` is the Antialiasing row's: its command r_antialiasing_method's
/// (by its name, as patch 348 tells Texture filtering's).
///
/// # Safety
/// `item` is a live options item of any kind: its command is options_item_base's.
unsafe fn antialiasing_row(item: raw::OptionsItemInt) -> bool {
    // SAFETY: the caller's; a command is a live console variable while its row is.
    unsafe { item.command().is_some_and(|command| command.name().read() == raw::image::ANTIALIASING_COMMAND_NAME) }
}

/// `options.item_initialized`: the tab just loaded its item's saved and shown
/// choice from the command (patch 348 keeps it below the count); the
/// Antialiasing row's becomes `place()`, the index of the method's label.
pub(crate) fn place_aa_choice(ctx: &Context<'_>, place: impl FnOnce() -> u8) {
    let index = ctx.reg(Reg::Esi) as usize;
    // SAFETY: EDI is the tab initialize_data loops over and ESI the index of
    // the item it just loaded, below the tab's count (both callee-saved across
    // the item's initialize); the tab holds its items while the menu does.
    let item = unsafe {
        let tab = raw::site::options_item_initialized::tab(ctx).expect("the options tab");
        tab.items().expect("the tab's items").at(index).item().expect("the tab's item")
    };
    // SAFETY: a live item of the tab; the command is every kind's.
    if !unsafe { antialiasing_row(item) } {
        return;
    }
    let choice = place();
    // SAFETY: r_antialiasing_method's row is an options_item_int (options.aa_choices
    // makes it); the menu's thread alone reads and writes its choices.
    unsafe {
        item.saved().write(choice);
        item.shown().write(choice);
    }
}

/// `options.item_applied`: Apply formats the row's shown choice (AL); the
/// Antialiasing row's, the index of its label, becomes `method(index)`, the
/// value its command takes.
pub(crate) fn apply_aa_choice(ctx: &mut Context<'_>, method: impl FnOnce(u8) -> u8) {
    // SAFETY: ESI is the options_item_int whose apply runs (0x2612A4).
    let row = unsafe { antialiasing_row(raw::site::options_item_applied::item(ctx).expect("the applied item")) };
    if row {
        let index = ctx.reg(Reg::Eax) as u8;
        ctx.set_reg8(Reg::Eax, method(index));
    }
}

const SMAA: u8 = 3;

/// Replace the writes between 0x1B22F7 and 0x1B2314 for SMAA: its spatial
/// passes, and with `two_samples` (SMAA T2x) temporal AA's path too (BL,
/// read at 0x1B2361 for the object motion, and the stage's flag), which
/// resolves with `smaa_resolve`.
pub(crate) fn select_smaa(ctx: &mut Context<'_>, two_samples: bool) {
    // SAFETY: the stage owns these three byte locals until its return.
    unsafe {
        let frame = raw::site::postprocess_aa_method::frame(ctx).expect("postprocess frame");
        frame.spatial_aa().write(SMAA);
        frame.sharpen().write(0);
        frame.taa().write(u8::from(two_samples));
    }
    ctx.set_reg8(Reg::Ebx, u8::from(two_samples));
}

/// Return true with BL selecting the new generic0 for copy_rewrite.
pub(crate) fn draw_smaa(ctx: &mut Context<'_>) -> bool {
    use crate::smaa::Pass::*;
    // SAFETY: ESP is the same stage frame that recorded the method.
    let frame = unsafe { raw::site::postprocess_aa_draw::frame(ctx).expect("postprocess frame") };
    // SAFETY: initialised even if no AA is requested.
    if unsafe { frame.spatial_aa().read() } != SMAA {
        return false;
    }
    // SAFETY: after the complex blend the live stage in EBP owns its
    // spatial effect and renderer context until after the final copy.
    let (effect, context) = unsafe {
        let stage = raw::site::postprocess_aa_draw::stage(ctx).expect("post stage");
        (stage.spatial_effect().expect("spatial effect"), stage.context().expect("renderer context"))
    };
    for pass in [Edges, Weights, Blend] {
        // SAFETY: both effect compiles appended these three techniques.
        // The stage runs on the render thread, just before 0x1B2CA4.
        unsafe {
            effect.technique().write(pass as u32);
            raw::engine_apply_effect_pass(Some(effect));
        }
        draw_post_target(context, pass.target());
    }
    ctx.set_reg8(Reg::Ebx, 1);
    true
}

pub(crate) enum ReflectionStage {
    Mask,
    Composition,
}

pub(crate) fn reflection_frame(ctx: &Context<'_>, stage: ReflectionStage) -> Option<ViewFrame> {
    // SAFETY: ESI holds the executing stage at these two sites. Its
    // renderer context and view stay live for the duration of execute.
    unsafe {
        let context = match stage {
            ReflectionStage::Mask => raw::site::reflection_draw_mask::stage(ctx)?.context()?,
            ReflectionStage::Composition => raw::site::reflection_pyramid::stage(ctx)?.context()?,
        };
        let view = context.scene_view()?;
        Some(ViewFrame { view: SceneViewId::of(view), number: view.render_frame().read() })
    }
}

/// Replace the technique write immediately before apply_pass.
pub(crate) fn select_reflection(ctx: &Context<'_>, draw: crate::smooth_reflections::Draw) {
    use crate::smooth_reflections::Draw;
    // SAFETY: EAX at each site is the effect just loaded from the ambient
    // (+D4h) or composition (+34h) stage. The render thread holds it through
    // the following apply_pass, which reads this same technique field.
    unsafe {
        let effect = match draw {
            Draw::Mask => raw::site::reflection_draw_mask::effect(ctx),
            Draw::Trace => raw::site::reflection_draw_trace::effect(ctx),
            Draw::Resolve => raw::site::reflection_draw_resolve::effect(ctx),
        };
        effect.expect("the reflection effect").technique().write(draw.technique());
    }
}

/// Only reached on the geometry path where High lighting already
/// applies effect_ssr. The normal stencil setup follows these draws.
pub(crate) fn reflection_depths(ctx: &Context<'_>) {
    // SAFETY: ESI holds stage_composition for process_ssr_and_compose_result.
    // The effect and context are owned for the duration of execute.
    let (effect, context) = unsafe {
        let stage = raw::site::reflection_pyramid::stage(ctx).expect("composition");
        (stage.reflections().expect("reflection effect"), stage.context().expect("context"))
    };
    for level in crate::smooth_reflections::levels() {
        // SAFETY: both compiler rounds append these six single-pass
        // techniques after index 3. This thread owns the live effect.
        unsafe {
            effect.technique().write(level as u32);
            raw::engine_apply_effect_pass(Some(effect));
        }
        draw_post_target(context, level.target());
    }
}

/// `postprocess.copy_source`: whether SMAA drew this invocation's generic0,
/// the gamma copy's source with temporal AA on too (SMAA T2x).
pub(crate) fn smaa_drew(ctx: &Context<'_>) -> bool {
    // SAFETY: ESP is the stage's frame (the copy's apply_pass pushed
    // nothing); the byte was written at the method and is read here only.
    unsafe { raw::site::postprocess_copy_source::frame(ctx).expect("postprocess frame").spatial_aa().read() == SMAA }
}

/// Gather directly from generic0. The converter stores 0.11e's bloom_scale
/// as bloom_ratio. Its linear halo colour is the native gather's colour.
pub fn gather_highlights(ctx: &mut Context<'_>) {
    // SAFETY: EBP is the post stage and ESP its frame before the pushes
    // at 0x1B2521. The copied environment and stage effects live for execute.
    let context = unsafe {
        let stage = raw::site::postprocess_bloom_gather::stage(ctx).expect("post stage");
        let frame = raw::site::postprocess_bloom_gather::frame(ctx).expect("post frame");
        let effect = stage.bloom_effect().expect("bloom effect");
        let scale = [frame.bloom_ratio().read(), 1.0, 0.0, 0.0];
        let color = [frame.bloom_red().read(), frame.bloom_green().read(), frame.bloom_blue().read(), 1.0];
        effect.technique().write(HIGHLIGHTS.0);
        raw::engine_apply_effect_pass(Some(effect));
        let backend = backend();
        raw::engine_set_ps_constant(stage.bloom_scale(), Some(backend), scale.as_ptr());
        raw::engine_set_ps_constant(stage.bloom_color(), Some(backend), color.as_ptr());
        stage.context().expect("post context")
    };
    draw_post_target(context, 0x28);
    // BL selects the long blur chain at 0x1B283E. All three 0.11e
    // projects use advanced bloom, independently of the lens mask.
    ctx.set_reg(Reg::Ebx, 1);
}

/// After the 64x level, the 4x blur scratch is free. Put the sum there,
/// then resume the native mask binding and lens constant upload.
pub fn combine_highlights(ctx: &mut Context<'_>) {
    // SAFETY: the same render thread and post frame after the 64x blur
    // has returned. The stage owns the effect and context until the draw.
    let (context, effect, mask) = unsafe {
        let stage = raw::site::postprocess_bloom_combine::stage(ctx).expect("post stage");
        let frame = raw::site::postprocess_bloom_combine::frame(ctx).expect("post frame");
        let effect = stage.bloom_effect().expect("bloom effect");
        effect.technique().write(SUM_LEVELS.0);
        raw::engine_apply_effect_pass(Some(effect));
        (stage.context().expect("post context"), effect, frame.has_lens_mask().read())
    };
    draw_post_target(context, 0x2e);
    ctx.set_reg(Reg::Eax, effect.address());
    ctx.set_reg(Reg::Ecx, FLARE.0);
    ctx.set_reg(Reg::Ebx, u32::from(mask));
}

/// One full-resolution gather after the four stock techniques.
pub const MOTION_V011W: Technique = Technique::new(4);
/// The same 0.11e pass with its input taken from the TAA copy.
pub const MOTION_FROM_HISTORY: Technique = Technique::new(5);

/// Start RT 13 with opaque alpha. Pixels missed by geometry must not
/// look like the surviving half of a glass pair to the OLTA resolve.
pub(crate) fn clear_albedo(ctx: &Context<'_>) {
    // SAFETY: EAX at gbuffer.clear_albedo holds the caller's reference to
    // the albedo target through set_render_targets at 0x177C4E.
    let Some(target) = (unsafe { raw::site::gbuffer_clear_albedo::target(ctx) }) else { return };
    // SAFETY: the referenced render target owns this view for the draw.
    let view = unsafe { target.view().read() };
    if view == 0 {
        return;
    }
    // SAFETY: this is stage_gbuffer::execute on the render thread. Its
    // immediate context owns the frame, as at 0x3C885F in clear_render_targets.
    let device = unsafe { raw::image::device_global().device().and_then(|d| d.context()) };
    let Some(device) = device else { return };
    let color = [0.0, 0.0, 0.0, 1.0];
    // SAFETY: a live RTV on that context, with four floats for the call.
    unsafe { raw::engine_context_clear_render_target_view(Some(device), view as *mut _, color.as_ptr()) }
}

/// After the optional TAA resolve and history copy, RT 32 is also free
/// for the full-size motion input. The shader reads it while writing present.
pub fn copy_motion_input(ctx: &Context<'_>) {
    // SAFETY: this is the render thread inside stage_postprocess::execute.
    // The stage holds both RGBA8 targets through this draw. The same pair
    // is copied at 0x1B2EAE for TAA. No references outlive the stage.
    let (device, scratch, present) = unsafe {
        let context = raw::site::postprocess_motion_input::stage(ctx)
            .and_then(|stage| stage.context())
            .expect("postprocess context");
        let targets = context.targets().expect("postprocess targets");
        let resource = |texture: Option<raw::ResTexture>| texture.and_then(|t| t.hw_resource()).expect("postprocess texture");
        let device = raw::image::device_global().device().and_then(|d| d.context()).expect("immediate context");
        (device, resource(targets.post_scratch()), resource(targets.present()))
    };
    // SAFETY: distinct resources of the same dimensions and format on the
    // immediate context above. The renderer owns both for the whole frame.
    unsafe { raw::engine_context_copy_resource(Some(device), Some(scratch), Some(present)) }
}

/// ECX, the target argument of renderer_context::get_rt at 0x1B306F.
pub fn motion_into_present(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Ecx, 0x34);
}

/// effect_copy_image's twin of its technique 0 (the gamma copy): 0 copy,
/// 1 copy_image_simple, then the two again, 2 with 0.11e's program.
pub const COPY_V011W: Technique = Technique::new(2);

/// 0.11e's god rays (patch v011w_render): technique 4 of effect_god_rays, the
/// twin of its technique 1 (the rays) with `god_rays_v011w`.
pub const GOD_RAYS_V011W: Technique = Technique::new(4);

/// Sets the technique the god-rays pass draws its rays with
/// (`atmosphere.god_rays_rays`; the caller takes its `applied` exit).
pub fn set_god_rays_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: the site's EBX is the atmosphere stage executing its god-rays
    // pass, on the render thread; +54h its effect_god_rays, the
    // constructor's; +5620h the technique apply_pass reads next.
    unsafe {
        let effect = raw::site::atmosphere_god_rays_rays::stage(ctx)
            .and_then(|stage| stage.god_rays_effect())
            .expect("the stage's god-rays effect");
        effect.technique().write(technique.0);
    }
}

/// Sets the technique the post stage's gamma copy applies
/// (`postprocess.copy_apply`; the caller takes its `applied` exit).
pub fn set_copy_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: the site's EBP is the post stage executing, on the render
    // thread; +B4h its effect_copy_image, the constructor's; +5620h the
    // technique apply_pass reads next.
    unsafe {
        let effect = raw::site::postprocess_copy_apply::stage(ctx)
            .and_then(|stage| stage.copy_effect())
            .expect("the post stage's copy effect");
        effect.technique().write(technique.0);
    }
}

/// Sets the technique the skylight's pass applies (`ambient.skylight_apply`;
/// the caller takes its `applied` exit).
pub fn set_skylight_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: the site's ESI is the ambient stage (render_skylight's EAX), on
    // the render thread; +58h its skylight effect, the constructor's; +5620h
    // the technique apply_pass reads next.
    unsafe {
        let effect = raw::site::ambient_skylight_apply::stage(ctx)
            .and_then(|stage| stage.skylight_effect())
            .expect("the ambient stage's skylight effect");
        effect.technique().write(technique.0);
    }
}

/// The frame's sun: its direction (toward the ground) and intensity, as the
/// view's environment holds them (`ambient.skylight_constants`).
pub fn skylight_sun(ctx: &Context<'_>) -> ([f32; 3], f32) {
    // SAFETY: the frame's scene view (see `context`) and its environment,
    // read on the render thread that draws it; environment_sun_direction
    // writes the three floats it is given.
    unsafe {
        let view = context(ctx, StageSite::SkylightConstants)
            .and_then(|context| context.scene_view())
            .expect("the frame's scene view");
        let environment = view.environment();
        let mut direction = [0.0f32; 3];
        raw::engine_sun_direction(Some(environment), direction.as_mut_ptr());
        (direction, environment.sun_intensity().read())
    }
}

/// Uploads 0.11e's skylight constants for the bound skylight program
/// (`ambient.skylight_constants`): skylight_parameters0..7 as 0.11e's
/// stage_ambient_lighting::execute packs them, 6 to the vertex shader too,
/// and s_eye_ray_corner the context's; and its fill without the default
/// depth-stencil, as 0.11e draws it (reset_depth_stencil_target): bound, its
/// stencil test (NOT_EQUAL 0) fails on every pixel of 0.26g's frame.
pub fn set_skylight(ctx: &Context<'_>, parameters: &[[f32; 4]; 8]) {
    // SAFETY: the site's ESI is the ambient stage; its hosts are its
    // constructor's; the skylight's program is bound (0x182469), so
    // set_ps_constant writes them for it; the context's eye rays are the
    // frame's.
    unsafe {
        let stage = raw::site::ambient_skylight_constants::stage(ctx).expect("the ambient stage executing");
        let context = stage.context().expect("the stage's renderer context");
        let backend = backend();
        let hosts = [
            stage.skylight_constant_0(),
            stage.skylight_constant_1(),
            stage.skylight_constant_2(),
            stage.skylight_constant_3(),
            stage.skylight_constant_4(),
            stage.skylight_constant_5(),
            stage.skylight_constant_6(),
            stage.skylight_constant_7(),
        ];
        for (host, values) in hosts.into_iter().zip(parameters) {
            raw::engine_set_ps_constant(host, Some(backend), values.as_ptr());
        }
        raw::engine_set_vs_constant(Some(backend), stage.skylight_constant_6(), parameters[6].as_ptr());
        let eye_ray = [context.eye_ray_x().read(), context.eye_ray_y().read(), context.eye_ray_z().read(), 0.0];
        raw::engine_set_ps_constant(stage.eye_ray_constant(), Some(backend), eye_ray.as_ptr());
        let fill = raw::site::ambient_skylight_constants::frame(ctx).expect("the site's ESP");
        fill.default_depth().write(0);
    }
}

/// The render target the geometry fog draws into (renderer_context::get_rt
/// 0x11C1D0 with 37h, as execute takes it at 0x1A5123).
const FOG_TARGET: u32 = 0x37;

/// `atmosphere.geometry_fog`: the stage's effect applies `technique`
/// instead of 5 (the site's `applied` exit skips execute's own write).
pub fn set_fog_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: the site's EBP is the stage executing (its execute's frame
    // pointer), on the render thread; +50h its scattering effect, which the
    // constructor made; +5620h the technique apply_pass reads next.
    unsafe {
        let effect = raw::site::atmosphere_geometry_fog::stage(ctx)
            .and_then(|stage| stage.scattering_effect())
            .expect("the stage's scattering effect");
        effect.technique().write(technique.0);
    }
}

/// The constant 0.11e's fog passes read as inscatter_parameters: .x the
/// weather's inscatter distance (both passes read .x alone).
fn inscatter(distance: f32) -> [f32; 4] {
    [distance, 1.0, 0.0, 0.0]
}

fn backend() -> raw::Backend {
    // SAFETY: the render backend's global, set once at the render system's
    // start, before any stage executes.
    unsafe { raw::image::backend_global().backend() }.expect("the render backend")
}

/// `atmosphere.geometry_fog_applied`: the multiplicative pass's program is
/// bound; its inscatter_parameters.
pub fn set_multiply_constants(ctx: &Context<'_>, distance: f32) {
    let value = inscatter(distance);
    // SAFETY: the site's stage (above); its inscatter host the constructor
    // made; set_ps_constant writes the bound pixel shader's constant and
    // reads `value` during the call only.
    unsafe {
        let stage = raw::site::atmosphere_geometry_fog_applied::stage(ctx).expect("the stage executing");
        raw::engine_set_ps_constant(stage.inscatter_constant(), Some(backend()), value.as_ptr());
    }
}

/// At the god rays' entry in the geometry stage, after the multiplicative
/// pass: the additive pass, as execute draws a fog pass (0x1A50FA..0x1A512E:
/// apply_pass, the pass's constants, target 37h, fill_surfaces), with
/// 0.11e stage_atmosphere::execute starts each invocation with (0, 1, 0).
/// Only atmosphere_on_sky changes it to the sun direction. The geometry
/// invocation keeps the zenith for both passes (0.11e fog-add draw c5).
pub fn draw_fog_add(ctx: &Context<'_>, distance: f32) {
    // SAFETY: the site's ESP is the god-rays pass's entry, its argument the
    // stage executing (execute pushes it at 0x1A5133, alive for the call);
    // the stage's effect, hosts and context are its constructor's; every
    // engine call runs on this, the render thread, as execute's own do, and
    // the target fill_surfaces takes is the reference get_rt made (it
    // releases it, as execute's).
    unsafe {
        let stage = raw::site::atmosphere_god_rays::frame(ctx)
            .and_then(|frame| frame.stage())
            .expect("the stage the god rays draw for");
        let effect = stage.scattering_effect().expect("the stage's scattering effect");
        let context = stage.context().expect("the stage's renderer context");
        effect.technique().write(FOG_ADD.0);
        raw::engine_apply_effect_pass(Some(effect));
        let to_sun = [0.0f32, 1.0, 0.0, 1.0];
        let backend = backend();
        raw::engine_set_ps_constant(stage.to_sun_constant(), Some(backend), to_sun.as_ptr());
        let scattering = inscatter(distance);
        raw::engine_set_ps_constant(stage.inscatter_constant(), Some(backend), scattering.as_ptr());
        let eye_ray = [context.eye_ray_x().read(), context.eye_ray_y().read(), context.eye_ray_z().read(), 0.0];
        raw::engine_set_ps_constant(stage.eye_ray_constant(), Some(backend), eye_ray.as_ptr());
        let mut target: *mut core::ffi::c_void = core::ptr::null_mut();
        raw::engine_render_target(Some(context), FOG_TARGET, &mut target);
        raw::engine_fill_atmosphere(Some(stage), target, core::ptr::null_mut(), 1);
    }
}

/// probe_diffuse_mult's constant host (patch 169): 0.44a5's particle
/// lighting multiplies a probe's diffuse light by it, which 0.26g's stage
/// registers no host for.
struct ProbeMultiplier(raw::ConstantHost);

// SAFETY: a constant host lives as long as the backend that made it, the
// process; only its address crosses from the constructor's thread to the
// render thread, which alone writes through it (set_ps_constant).
unsafe impl Send for ProbeMultiplier {}

static PROBE_MULTIPLIER: Lock<Option<ProbeMultiplier>> = Lock::new(None);

const PROBE_MULTIPLIER_NAME: &core::ffi::CStr = c"probe_diffuse_mult";

/// Registers probe_diffuse_mult's host at `stage_lights.constructed`, with
/// the game's own sequence for its other hosts (0x18FF3C..0x18FF6B): the
/// name's shared string in a holder, register_constant_host, the holder let
/// go. The backend returns the host already made for a name, so a second
/// stage_lights gets the same.
pub fn register_probe_multiplier(ctx: &Context<'_>) {
    // SAFETY: stage_lights' constructor runs where the game registers its
    // own hosts, the backend made ([2260490h]); the string's count is the
    // game's own reference counting (lock xadd, destroy at 0, 0x190140).
    let host = unsafe {
        let Some(backend) = raw::image::backend_global().backend() else { return };
        let string = raw::engine_shared_string_create(PROBE_MULTIPLIER_NAME.as_ptr().cast());
        let mut holder = None;
        raw::engine_shared_string_assign(&mut holder, string);
        let host = raw::engine_register_constant_host(Some(backend), &mut holder, 0);
        if let Some(held) = holder
            && AtomicU32::from_ptr(held.references()).fetch_sub(1, Ordering::AcqRel) == 1
        {
            raw::engine_shared_string_destroy(Some(held));
        }
        host
    };
    if let Some(host) = host {
        PROBE_MULTIPLIER.with(ctx.thread(), |slot| *slot = Some(ProbeMultiplier(host)));
    }
}

/// Sets probe_diffuse_mult at `stage_lights.particle_probe` as 0.44a5's
/// particle pass does (0x47BF20..0x47BF36): the batch's probe's diffuse
/// multiplier times the environment's probes diffuse intensity, 0 without
/// a probe. Nothing until the constructor registered its host.
pub fn set_probe_multiplier(ctx: &Context<'_>) {
    let Some(host) = PROBE_MULTIPLIER.with(ctx.thread(), |slot| slot.as_ref().map(|m| m.0)) else { return };
    use raw::site::stage_lights_particle_probe as site;
    // SAFETY: the site's registers: ESI the stage, its context's scene
    // view the frame's (alive for the frame), EBX the backend, [EBP-24h]
    // the batch's probe or 0 (alive for the pass); set_ps_constant on the
    // render thread with the pass's program bound, as the game's own sets
    // before and after this site.
    unsafe {
        let (Some(stage), Some(backend), Some(frame)) = (site::stage(ctx), site::backend(ctx), site::frame(ctx)) else { return };
        let Some(view) = stage.context().and_then(|context| context.scene_view()) else { return };
        let value = match frame.probe() {
            Some(probe) => probe.diffuse_multiplier().read() * view.probes_diffuse_intensity().read(),
            None => 0.0,
        };
        let buffer = [value, 0.0, 0.0, 0.0];
        raw::engine_set_ps_constant(Some(host), Some(backend), buffer.as_ptr());
    }
}

#[cfg(test)]
impl RenderSceneId {
    pub fn for_test(address: u32) -> RenderSceneId {
        RenderSceneId(NonZeroU32::new(address).expect("a test id is not 0"))
    }
}

/// 0.11e's clouds (patch v011w_render): technique 3 or 4, the twins each
/// effect_atmosphere_clouds compiles of its technique 0 (alpha blended) and 1
/// (modulating) with 0.11e's programs (`atmosphere_clouds_alpha_blend_v011w`,
/// `atmosphere_clouds_modulate_v011w`). Its third technique lights clouds.
const CLOUDS_TWINS: u32 = 3;

/// `atmosphere.clouds_apply`: the cloud effect 0.26g picks (the stage's
/// +40h + 4*(EDI + 2*EDX)) in EAX and the technique it picks by the
/// environment's blend mode (1 for 0, modulate; 0 else, alpha blend) as its
/// twin in ECX (the caller takes the `apply` exit, past 0.26g's own).
pub fn set_clouds_technique(ctx: &mut Context<'_>) {
    let index = ctx.reg(Reg::Edi) + 2 * ctx.reg(Reg::Edx);
    // SAFETY: the site's EBP is the stage executing and EBX the frame's scene
    // view's environment (its +118h, 0x1A4267), read on the render thread
    // that draws it; the effects are the constructor's.
    let (effect, mode) = unsafe {
        let stage = raw::site::atmosphere_clouds_apply::stage(ctx).expect("the atmosphere stage executing");
        let effect = match index {
            0 => stage.cloud_effect_0(),
            1 => stage.cloud_effect_1(),
            2 => stage.cloud_effect_2(),
            3 => stage.cloud_effect_3(),
            index => panic!("a cloud effect index past 3: {index}"),
        };
        let mode = raw::site::atmosphere_clouds_apply::environment(ctx).expect("the frame's environment").clouds_blend_mode().read();
        (effect.expect("the stage's cloud effect").address(), mode)
    };
    ctx.set_reg(Reg::Eax, effect);
    ctx.set_reg(Reg::Ecx, CLOUDS_TWINS + u32::from(mode == 0));
}

/// `atmosphere.clouds_constants`: 0.11e's sky_clouds_parameters0 (the
/// clouds' linear colour, the u tiling) and 1 (the horizon fade's power and
/// band) for the bound cloud program, over 0.26g's.
pub fn set_clouds(ctx: &Context<'_>, parameters_0: [f32; 4], parameters_1: [f32; 4]) {
    // SAFETY: the site's EBP is the stage executing, on the render thread;
    // its hosts are its constructor's (0x1A3D30, 0x1A3D7E); the cloud program
    // is bound (0x1A4E98), so set_ps_constant writes them for it.
    unsafe {
        let stage = raw::site::atmosphere_clouds_constants::stage(ctx).expect("the atmosphere stage executing");
        let backend = backend();
        raw::engine_set_ps_constant(stage.clouds_constant_0(), Some(backend), parameters_0.as_ptr());
        raw::engine_set_ps_constant(stage.clouds_constant_1(), Some(backend), parameters_1.as_ptr());
    }
}

/// `atmosphere.tables_constants`: 0.11e's atmosphere_parameters for the
/// bound tables program, the environment's four scattering multipliers
/// (rayleighSun, mieSun, rayleighPi, miePi), over 0.26g's (which sends the
/// sun's intensity in the first's place).
pub fn set_scattering_multipliers(ctx: &Context<'_>) {
    // SAFETY: the site's EBP is the stage executing and EBX the frame's scene
    // view's environment (its +118h, 0x1A4267), on the render thread; the
    // host is the constructor's; the tables program is bound (0x1A4422).
    unsafe {
        let stage = raw::site::atmosphere_tables_constants::stage(ctx).expect("the atmosphere stage executing");
        let environment = raw::site::atmosphere_tables_constants::environment(ctx).expect("the frame's environment");
        let values = [
            environment.rayleigh_sun().read(),
            environment.mie_sun().read(),
            environment.rayleigh_pi().read(),
            environment.mie_pi().read(),
        ];
        raw::engine_set_ps_constant(stage.scattering_constant(), Some(backend()), values.as_ptr());
    }
}


/// The four constants 0.44a5's composition programs read that 0.26g's
/// stage_composition registers no host for (patch 178): 0.44a5's own
/// stage_composition registers them (0x48DF10: +54h, +58h, +5Ch, +78h).
pub struct CompositionLighting {
    /// direct_translucency_color times direct_translucency_intensity, w 1
    /// (0.44a5's execute 0x48F883..0x48F8CB).
    pub direct_translucency_color: [f32; 3],
    pub sun_dir_vs_normal_factor: f32,
    pub translucency_power: f32,
    /// The diffuse factor of a surface sheltered from the rain (0.26g's
    /// programs: the constant 0.85).
    pub rain_shadow_diffuse_multiplier: f32,
}

struct CompositionHosts([raw::ConstantHost; 4]);

// SAFETY: as ProbeMultiplier's: hosts live as long as the backend, the
// process; only the render thread writes through them.
unsafe impl Send for CompositionHosts {}

static COMPOSITION_HOSTS: Lock<Option<CompositionHosts>> = Lock::new(None);

const COMPOSITION_HOST_NAMES: [&core::ffi::CStr; 4] =
    [c"direct_translucency_color", c"sun_dir_vs_normal_factor", c"translucency_power", c"rain_shadow_diffuse_multiplier"];

/// Registers a constant host by name with the game's own sequence (see
/// `register_probe_multiplier`); the backend returns the host already made
/// for a name.
pub(super) fn register_host(name: &core::ffi::CStr) -> Option<raw::ConstantHost> {
    // SAFETY: called where a stage's constructor registers its own hosts, the
    // backend made ([2260490h]); the string's count is the game's own
    // reference counting (lock xadd, destroy at 0).
    unsafe {
        let backend = raw::image::backend_global().backend()?;
        let string = raw::engine_shared_string_create(name.as_ptr().cast());
        let mut holder = None;
        raw::engine_shared_string_assign(&mut holder, string);
        let host = raw::engine_register_constant_host(Some(backend), &mut holder, 0);
        if let Some(held) = holder
            && AtomicU32::from_ptr(held.references()).fetch_sub(1, Ordering::AcqRel) == 1
        {
            raw::engine_shared_string_destroy(Some(held));
        }
        host
    }
}

struct BakeCoordinates(raw::ConstantHost);

// SAFETY: the backend owns the host for its lifetime. Only the render thread
// writes its value, after applying the material for the current surface.
unsafe impl Send for BakeCoordinates {}

/// Only the first field is part of the NASM interface. The filter can
/// inspect the registered host but cannot create or change a Rust handle.
/// Publication happens under the same lock as replacement. The backend
/// owns every registered host until rendering stops, including on rebind.
#[repr(C)]
struct BakeBinding {
    published: AtomicU32,
    host: Lock<Option<BakeCoordinates>>,
}

impl BakeBinding {
    fn register(&self, ctx: &Context<'_>, host: Option<BakeCoordinates>) {
        self.host.with(ctx.thread(), |slot| {
            *slot = host;
            self.published.store(slot.as_ref().map_or(0, |h| h.0.address()), Ordering::Release);
        });
    }

    fn current(&self, ctx: &Context<'_>) -> Option<raw::ConstantHost> {
        self.host.with(ctx.thread(), |slot| slot.as_ref().map(|h| h.0))
    }
}

#[unsafe(no_mangle)]
static SRP_BAKE_COORDINATES: BakeBinding = BakeBinding { published: AtomicU32::new(0), host: Lock::new(None) };

/// Registers `srp_weapon_bake_channels` at `gbuffer.bake_host`. With no host,
/// every surface draws with its material coordinates (a baked weapon's decal
/// and camouflage in the wrong place), so the stage says so once.
pub fn register_bake_coordinates(ctx: &Context<'_>) {
    let host = register_host(c"srp_weapon_bake_channels").map(BakeCoordinates);
    if host.is_none() {
        log::line(&[Text("weapon decals: no host srp_weapon_bake_channels: baked weapons drawn in material UVs")]);
    }
    SRP_BAKE_COORDINATES.register(ctx, host);
}

/// At `gbuffer.bake_coordinates`: one flag a channel (diffuse, normal,
/// fresnel, smoothness), 1 where the surface's override slot holds a bake.
pub fn set_bake_coordinates(ctx: &Context<'_>) {
    use raw::site::gbuffer_bake_coordinates as site;
    let Some(host) = SRP_BAKE_COORDINATES.current(ctx) else { return };
    // SAFETY: render_models has a live instance (EDX) and backend (EDI)
    // across this draw. Its four override slots, in D/N/F/S order, are the
    // ones it just used for t_base, t_normal, t_fresnel and t_roughness; the
    // value is the 16 bytes a host's binding reads.
    unsafe {
        let surface = site::surface(ctx).expect("render_models' surface");
        let backend = site::backend(ctx).expect("render_models' backend");
        let mut channels: [f32; 4] =
            core::array::from_fn(|i| if surface.textures().at(i).texture().is_some() { 1.0 } else { 0.0 });
        // A baked channel always takes precedence over the pose sheet.
        use super::occlusion::Drawn;
        if channels == [0.0; 4] && Drawn::of_surface(surface) == Drawn::FirstPerson {
            channels = crate::crab_dance::draw(ctx.thread()).channels();
        }
        raw::engine_set_ps_constant(Some(host), Some(backend), channels.as_ptr());
    }
}

/// Registers the four hosts at `composition.constructed`.
pub fn register_composition_lighting(ctx: &Context<'_>) {
    let [a, b, c, d] = COMPOSITION_HOST_NAMES.map(register_host);
    if let (Some(a), Some(b), Some(c), Some(d)) = (a, b, c, d) {
        COMPOSITION_HOSTS.with(ctx.thread(), |slot| *slot = Some(CompositionHosts([a, b, c, d])));
    }
}

/// 0.11e uses sun RGB cubed for transmitted light, while direct light
/// uses RGB raised to 2.2. Give the shader the unscaled linear RGB and
/// intensity separately so a black sun needs no special handling.
pub fn set_alpha_translucency(ctx: &Context<'_>) {
    let host = COMPOSITION_HOSTS.with(ctx.thread(), |slot| slot.as_ref().expect("composition hosts").0[0]);
    // SAFETY: EBP is the live stage at composition.constants. The frame
    // owns its scene view and the inline environment until the draw ends.
    let sun = unsafe {
        let view = context(ctx, StageSite::CompositionConstants).and_then(|c| c.scene_view()).expect("scene view");
        let env = view.environment();
        [env.sun_red().read(), env.sun_green().read(), env.sun_blue().read(), env.sun_intensity().read()]
    };
    // SAFETY: EDI is the renderer backend after apply_pass. The same
    // render thread registered this float4 host in the stage constructor.
    unsafe {
        let backend = raw::site::composition_constants::backend(ctx).expect("composition backend");
        raw::engine_set_ps_constant(Some(host), Some(backend), sun.as_ptr());
    }
}

/// Sets the four at `composition.constants`, the composition's program
/// bound: set_ps_constant with the site's backend, as the game sets its own
/// after it. Nothing until the constructor registered the hosts.
pub fn set_composition_lighting(ctx: &Context<'_>, lighting: &CompositionLighting) {
    let Some(hosts) = COMPOSITION_HOSTS.with(ctx.thread(), |slot| slot.as_ref().map(|hosts| hosts.0)) else { return };
    let [r, g, b] = lighting.direct_translucency_color;
    let values = [
        [r, g, b, 1.0],
        [lighting.sun_dir_vs_normal_factor, 0.0, 0.0, 0.0],
        [lighting.translucency_power, 0.0, 0.0, 0.0],
        [lighting.rain_shadow_diffuse_multiplier, 0.0, 0.0, 0.0],
    ];
    // SAFETY: the site's EDI is the backend execute set its own constants
    // with ([2260490h], 0x1A85C7), on the render thread, the composition's
    // program bound by the apply_pass before it; each value is 16 bytes, at
    // least what a host's binding reads.
    unsafe {
        let Some(backend) = raw::site::composition_constants::backend(ctx) else { return };
        for (host, value) in hosts.into_iter().zip(values.iter()) {
            raw::engine_set_ps_constant(Some(host), Some(backend), value.as_ptr());
        }
    }
}

/// stage_postprocess::execute's frame where it picks the TAA's input
/// (`postprocess.rewrite_target`, `postprocess.taa_input_copy`; renderer-026g.md
/// 10): whether temporal anti-aliasing is on, and whether the frame's last pass
/// (an aberration effect drawn into RT 32, then copied whole into
/// $user$present, 0x1B33D4..0x1B34E1) runs, by the test at 0x1B333F..0x1B3390.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Postprocess {
    pub taa: bool,
    pub last_pass: bool,
}

/// The last pass's test: its byte `c` alone, or `a` or `b` from post-process
/// quality 1 (the environment copy's bytes +208h, +214h, +224h).
fn last_pass(quality: u32, a: u8, b: u8, c: u8) -> bool {
    c != 0 || (quality >= 1 && (a != 0 || b != 0))
}

/// The render options the options menu sets, as the game runs with them
/// (each a render_cc_u32's value: menu Apply, the console and user.cfg all
/// write it; fields_026g.tsv names each's registration).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicsOptions {
    pub antialiasing: u32,
    pub ambient_occlusion: u32,
    pub shadows: u32,
    pub textures: u32,
    pub geometry: u32,
    pub decorations: u32,
    pub preset: u32,
    pub width: u32,
    pub height: u32,
}

/// The render options now; None before the game made them.
pub fn graphics_options() -> Option<GraphicsOptions> {
    // SAFETY: the render options' global, a pointer the game sets at its
    // start and keeps; each field a u32 the game reads (fields_026g.tsv), a
    // whole word written at once by the console's execute.
    unsafe {
        let options = raw::image::render_options_global().options()?;
        Some(GraphicsOptions {
            antialiasing: options.antialiasing_method().read(),
            ambient_occlusion: options.ambient_occlusion_quality().read(),
            shadows: options.shadow_quality().read(),
            textures: options.texture_quality().read(),
            geometry: options.geometry_quality().read(),
            decorations: options.decorations_quality().read(),
            preset: options.graphics_quality().read(),
            width: options.resolution_x().read(),
            height: options.resolution_y().read(),
        })
    }
}

fn post_process_quality() -> Option<u32> {
    // SAFETY: the render options' global, a pointer the game sets at its
    // start and keeps; the quality a u32 it reads at 0x1B3344.
    unsafe { Some(raw::image::render_options_global().options()?.post_process_quality().read()) }
}

/// The frame at `postprocess.rewrite_target` (the function's frame 8 bytes up).
pub fn postprocess_at_rewrite(ctx: &Context<'_>) -> Option<Postprocess> {
    // SAFETY: the site's ESP is stage_postprocess::execute's frame under the
    // two words pushed for get_rt; the bytes were written before the site
    // (0x1B2304, the environment copy at 0x1B23B6).
    let (taa, a, b, c) = unsafe {
        let frame = raw::site::postprocess_rewrite_target::frame(ctx)?;
        (frame.taa().read(), frame.final_a().read(), frame.final_b().read(), frame.final_c().read())
    };
    Some(Postprocess { taa: taa != 0, last_pass: last_pass(post_process_quality()?, a, b, c) })
}

/// The frame at `postprocess.taa_input_copy` (the function's own frame).
pub fn postprocess_at_taa_copy(ctx: &Context<'_>) -> Option<Postprocess> {
    // SAFETY: the site's ESP is stage_postprocess::execute's frame, its bytes
    // written before the site as above.
    let (taa, a, b, c) = unsafe {
        let frame = raw::site::postprocess_taa_input_copy::frame(ctx)?;
        (frame.taa().read(), frame.final_a().read(), frame.final_b().read(), frame.final_c().read())
    };
    Some(Postprocess { taa: taa != 0, last_pass: last_pass(post_process_quality()?, a, b, c) })
}

/// Select the input in ECX, the index for get_rt at rewrite_target
/// or get_t at history_source in the two-sample path. RT 32 is free
/// after lighting. Both draws need the original UNORM colour.
pub fn select_taa_input(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Ecx, 0x20);
}

#[cfg(test)]
mod postprocess_tests {
    use super::last_pass;

    #[test]
    fn the_last_pass_test_is_the_games() {
        assert!(last_pass(0, 0, 0, 1));
        assert!(!last_pass(0, 1, 1, 0));
        assert!(last_pass(1, 1, 0, 0));
        assert!(last_pass(2, 0, 1, 0));
        assert!(!last_pass(3, 0, 0, 0));
    }
}

/// `taa.jitter_offsets`: the frame's jitter, in pixels, whichever of the two
/// stock places (+-0.25) push_jittering picked: both pairs on its frame
/// ([esp+18h] and [esp+20h], EAX the one it reads next) are written.
pub fn set_jitter(ctx: &mut Context<'_>, offset: [f32; 2]) {
    // SAFETY: the site's ESP is push_jittering's frame, whose four floats at
    // +18h..+24h it wrote just before (0x1BE53E..0x1BE550) and reads through
    // EAX after the site, on this thread.
    unsafe {
        let Some(frame) = raw::site::taa_jitter_offsets::frame(ctx) else { return };
        for (x, y) in [(frame.even_x(), frame.even_y()), (frame.odd_x(), frame.odd_y())] {
            x.write(offset[0]);
            y.write(offset[1]);
        }
    }
}

/// Identity only. Recreating the targets can replace the GPU resource even
/// when the scene view and the output dimensions stay the same.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HistoryTexture(NonZeroU32);

#[cfg(test)]
impl HistoryTexture {
    pub fn test(id: u32) -> Self {
        Self(NonZeroU32::new(id).unwrap())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MotionSource {
    Camera,
    CameraAndObjects,
}

/// A scene view's frame: the view and its counter (+1DE08h, which
/// renderer::render advances at 0x13D2E4 before the stages run).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ViewFrame {
    view: SceneViewId,
    number: u32,
}

impl ViewFrame {
    /// Whether `next` is the same view's frame right after this one.
    pub fn followed_by(self, next: ViewFrame) -> bool {
        self.view == next.view && self.number.wrapping_add(1) == next.number
    }
}

/// The stage's renderer context, its scene view and the frame it draws.
///
/// # Safety
/// `stage` is the stage_postprocess executing on this thread, whose context
/// and scene view stay alive through its execute.
pub(super) unsafe fn view_frame(stage: raw::StagePostprocess) -> (raw::RendererContext, raw::SceneView, ViewFrame) {
    // SAFETY: as the caller says.
    unsafe {
        let context = stage.context().expect("the post-process stage's renderer context");
        let view = context.scene_view().expect("the renderer context's scene view");
        (context, view, ViewFrame { view: SceneViewId::of(view), number: view.render_frame().read() })
    }
}

/// The view and frame shared by the luminance reductions and post blend.
#[derive(Clone, Copy)]
pub enum ToneSite {
    Meter,
    Blend,
}

pub fn tone_frame(ctx: &Context<'_>, site: ToneSite) -> ViewFrame {
    // SAFETY: EBP at these two sites holds the stage_postprocess executing
    // on the render thread, from measure_per_pixel_luminance's first stack
    // argument or execute's own receiver, respectively.
    unsafe {
        let stage = match site {
            ToneSite::Meter => raw::site::luminance_apply::stage(ctx),
            ToneSite::Blend => raw::site::postprocess_blend_apply::stage(ctx),
        };
        view_frame(stage.expect("the post stage executing")).2
    }
}

/// `luminance.apply` only. Take the apply exit to skip the write of 1.
pub fn set_luminance_technique(ctx: &Context<'_>, technique: Technique) {
    // SAFETY: 0x1B127A has loaded EAX from this post stage's +78h effect.
    // The displaced store is to that effect's +5620h just before apply_pass.
    unsafe {
        let effect = raw::site::luminance_apply::effect(ctx).expect("the stage's luminance effect");
        effect.technique().write(technique.0);
    }
}

/// `motion_vectors.accumulate`: the frame whose objects' motion
/// accumulate_motion_vectors draws, as stage_postprocess::execute decided
/// (0x1B2334..0x1B236F).
pub fn object_motion_frame(ctx: &Context<'_>) -> ViewFrame {
    // SAFETY: [esp+4] at the function's start is its stage argument, the
    // post-process stage of the frame, on the render thread.
    unsafe {
        let stage = raw::site::motion_vectors_accumulate::frame(ctx).and_then(|frame| frame.stage());
        view_frame(stage.expect("accumulate_motion_vectors' stage")).2
    }
}

#[derive(Clone, Copy)]
pub struct TaaFrame {
    pub scene: RenderSceneId,
    pub view: SceneViewId,
    pub texture: HistoryTexture,
    pub resolution: [u32; 2],
    pub number: u32,
    pub focal: [f32; 2],
    pub eye: [f32; 3],
    pub forward: [f32; 3],
    pub motion: MotionSource,
}

/// Read what identifies the frame at the resolve, before the history copy.
/// The objects' motion is in it when the stage drew it for this very frame
/// (`objects`, the last [`object_motion_frame`]).
pub fn taa_frame(ctx: &Context<'_>, objects: Option<ViewFrame>) -> TaaFrame {
    use super::world::floats;

    // SAFETY: EBP still holds stage_postprocess. The stage uses this context,
    // scene view and target table through the draw and CopyResource below
    // (0x1B2EFC..0x1B2F85), CopyResource the history's texture as it is.
    // Only copy identities out of their owning handles.
    let (context, view, frame, scene, resource) = unsafe {
        let stage = raw::site::postprocess_taa_frame_index::stage(ctx).expect("the post-process stage");
        let (context, view, frame) = view_frame(stage);
        let resource = context.targets().expect("the renderer context's targets")
            .taa_history().expect("the TAA's history target")
            .hw_resource().expect("the TAA history's texture");
        (context, view, frame, context.scene().expect("the renderer context's scene"), resource)
    };
    // SAFETY: the render thread has set the eye, view and projection (3,
    // 16 and 16 floats) for this draw.
    let (eye, matrix, projection): (_, [f32; 16], [f32; 16]) =
        unsafe { (floats(context.eye()), floats(context.view()), floats(context.projection())) };
    // SAFETY: the engine owns these options for the renderer's lifetime.
    let resolution = unsafe {
        let options = raw::image::render_options_global().options().expect("the render options");
        [options.resolution_x().read(), options.resolution_y().read()]
    };
    TaaFrame {
        scene: RenderSceneId::of(scene),
        view: SceneViewId::of(view),
        texture: HistoryTexture(NonZeroU32::new(resource.address()).expect("a handle is never 0")),
        resolution, eye,
        number: frame.number,
        motion: if objects == Some(frame) { MotionSource::CameraAndObjects } else { MotionSource::Camera },
        focal: [projection[0], projection[5]],
        forward: [matrix[2], matrix[6], matrix[10]],
    }
}

/// `postprocess.taa_frame_index`: the TAA's `frame_index` constant (stock:
/// the scene view's frame parity), ECX the int the replayed span stores.
pub fn set_taa_frame_index(ctx: &mut Context<'_>, index: u32) {
    ctx.set_reg(Reg::Ecx, index);
}

/// `postprocess.history_source`'s `chosen` exit with the history's copy
/// taken from $user$present (render target 34h), the resolve's picture,
/// using ECX as the index get_t takes. The two-sample path uses RT 32.
pub fn history_from_resolve(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Ecx, 0x34);
}

/// The scaled frame time before the eye pass's own 1/30 s cap.
pub fn eye_frame_seconds(ctx: &Context<'_>) -> f32 {
    // SAFETY: ECX still holds the render thread's context at 0x1B1464.
    // The pass just read this same field at 0x1B142D.
    let renderer = unsafe { raw::site::postprocess_eye_time::context(ctx) }.expect("eye pass context");
    // SAFETY: the context is live through the draw. Only this thread writes its time.
    unsafe { renderer.frame_seconds().read() }
}

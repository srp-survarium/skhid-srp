//! The SSAO pass (renderer-026g.md 5.6) for patch 240 (ao_contact): its
//! effect's compile (effect_ssao_accumulation::compile 0x1CE5D0, two
//! techniques: 0 for r_ambient_occlusion_quality 1, 1 for 2 and 3) and the
//! pass in stage_ambient_occlusion::execute (0x17D880), which picks the
//! technique and sends the scene view's ao_saturation and ao_radius as
//! ao_parameters, after the stage's first pass, the half-resolution position
//! a pass reads only if a shader of it declares the texture. Every field is
//! fields_026g.tsv's, every site sites_026g.tsv's.

use core::ffi::CStr;
use core::num::NonZeroU32;

use super::context::{Context, Reg};
use super::effect_compile::CompilerId;
use crate::raw;

/// One of the effect's two techniques as the compile writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Technique 0 (`ssao_accumulation.begin_pass0`): quality 1.
    Quality1,
    /// Technique 1 (`ssao_accumulation.begin_pass1`): quality 2 and 3.
    Quality23,
}

/// The two effects at stage +20h and +24h.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Scalar,
    Bent,
}

/// The compile sites whose EBX is the compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileSite {
    Pass(Pass),
    FilterBegin(Filter),
    FilterTextures(Filter),
    FilterTemporal(Filter),
    FilterEnd(Filter),
    End,
}

fn compiler(ctx: &Context<'_>, site: CompileSite) -> raw::EffectCompiler {
    // SAFETY: the context is the site's own; EBX is the compile's
    // effect_compiler (loaded at 0x1CE5DA, 0x17E08A or 0x17EBFA),
    // alive while its compile runs.
    unsafe {
        match site {
            CompileSite::Pass(Pass::Quality1) => raw::site::ssao_accumulation_begin_pass0::compiler(ctx),
            CompileSite::Pass(Pass::Quality23) => raw::site::ssao_accumulation_begin_pass1::compiler(ctx),
            CompileSite::FilterBegin(Filter::Scalar) => raw::site::ssao_filter_scalar_begin::compiler(ctx),
            CompileSite::FilterBegin(Filter::Bent) => raw::site::ssao_filter_bent_begin::compiler(ctx),
            CompileSite::FilterTextures(Filter::Scalar) => raw::site::ssao_filter_scalar_textures::compiler(ctx),
            CompileSite::FilterTextures(Filter::Bent) => raw::site::ssao_filter_bent_textures::compiler(ctx),
            CompileSite::FilterTemporal(Filter::Scalar) => raw::site::ssao_filter_scalar_temporal::compiler(ctx),
            CompileSite::FilterTemporal(Filter::Bent) => raw::site::ssao_filter_bent_temporal::compiler(ctx),
            CompileSite::FilterEnd(Filter::Scalar) => raw::site::ssao_filter_scalar_compiled::compiler(ctx),
            CompileSite::FilterEnd(Filter::Bent) => raw::site::ssao_filter_bent_compiled::compiler(ctx),
            CompileSite::End => raw::site::ssao_accumulation_compiled::compiler(ctx),
        }
    }
    .expect("the compile's compiler")
}

/// The compiler of the compile at `site`.
pub fn compiler_id(ctx: &Context<'_>, site: CompileSite) -> CompilerId {
    CompilerId::of(NonZeroU32::new(compiler(ctx, site).address()).expect("a handle is never 0"))
}

/// The pixel shader family the pass's begin_pass compiles.
pub fn set_pixel_shader(ctx: &Context<'_>, pass: Pass, name: &'static CStr) {
    // SAFETY: the site's ESP: the PS name begin_pass's caller pushed
    // (0x1CE633, 0x1CE7B1), which only begin_pass reads.
    let frame = unsafe {
        match pass {
            Pass::Quality1 => raw::site::ssao_accumulation_begin_pass0::frame(ctx),
            Pass::Quality23 => raw::site::ssao_accumulation_begin_pass1::frame(ctx),
        }
    };
    // SAFETY: as above; the name is static, kept by name by the registries.
    unsafe { frame.expect("the site's ESP").set_pixel_shader(name.as_ptr().cast_mut().cast()) }
}

/// Whether the Ambient occlusion setting is not Off (r_ambient_occlusion_quality, what the stage tests at 0x17D8B6).
pub fn drawn() -> bool {
    // SAFETY: as `ssdo_drawn`.
    unsafe { raw::image::render_options_global().options().is_some_and(|options| options.ambient_occlusion_quality().read() != 0) }
}

/// Whether the stage draws its SSDO pass this frame: the game's own answer
/// (options::use_ssdo 0x3CD440, quality 3 with r_ssdo on), which the stage
/// asks for after its first two passes (0x17D9B6).
pub fn ssdo_drawn() -> bool {
    // SAFETY: the render options' global, a pointer the game sets at its
    // start and keeps (the stage read its fields before any pass, 0x17D8B6);
    // use_ssdo reads two of its fields and writes nothing.
    unsafe { raw::engine_use_ssdo(raw::image::render_options_global().options()) != 0 }
}

/// The texture the stage's first pass's target (render target 1,
/// `$user$frame_position_downsampled`) is offered as, to each technique of
/// the two effects below and to nothing else (0x1CE6F3, 0x1CE88C, 0x1CEA3A).
const HALF_POSITION: &CStr = c"t_frame_position_downsampled";

/// The stage's passes the target of its first pass is offered to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// The SSAO pass: any technique of effect_ssao_accumulation, 0.26g's two
    /// and the ones patch 240's compiles append. The stage applies one of
    /// them, chosen after its first pass (`ssao.technique`).
    Ssao,
    /// The SSDO pass: effect_ssdo's technique 0, applied in a frame with
    /// [`ssdo_drawn`].
    Ssdo,
}

/// Whether the pass the technique in `slot` applies has the target bound: a
/// shader of it declares [`HALF_POSITION`]. effect_compiler::set_texture
/// (0x3D98B0) binds a texture to a pass only then, asking use_texture
/// (0x3E31E0) of the pass's vertex, geometry and pixel shader
/// (0x3D99A5..0x3D9A17), and this asks the same of the same three.
///
/// # Safety
/// `slot` is a technique's slot of a compiled effect, alive: one whose pass
/// res_effect::apply_pass (0x3D7230) could apply now.
unsafe fn binds_half_position(slot: raw::TechniqueSlot) -> bool {
    let name = HALF_POSITION.as_ptr().cast();
    // SAFETY: the technique's first pass, as apply_pass takes it
    // (0x3D7240..0x3D7251); its three shaders are the res_xs end_pass made it
    // of, each holding its hardware shader (0 for no geometry shader), whose
    // texture records use_texture reads as it reads the compiler's copy of
    // them (the same offsets: 0x3E3190, 0x3E3350) and which nothing writes
    // after the shader is made. `name` is a C string.
    unsafe {
        let pass = slot.technique().and_then(|technique| technique.passes()).and_then(|first| first.pass());
        let pass = pass.expect("a technique's pass");
        let vertex = pass.vertex_shader().and_then(|shader| shader.hardware());
        let geometry = pass.geometry_shader().and_then(|shader| shader.hardware());
        let pixel = pass.pixel_shader().and_then(|shader| shader.hardware());
        vertex.is_some_and(|shader| raw::engine_vs_uses_texture(Some(shader), name) != 0)
            || geometry.is_some_and(|shader| raw::engine_gs_uses_texture(Some(shader), name) != 0)
            || pixel.is_some_and(|shader| raw::engine_ps_uses_texture(Some(shader), name) != 0)
    }
}

/// Whether `reader` has the first pass's target bound (`ssao.decode_position`):
/// asked of the compiled passes each frame, so a replaced program answers for
/// itself.
pub fn reads_half_position(ctx: &Context<'_>, reader: Reader) -> bool {
    // SAFETY: the site's EBP is the stage (0x17D88D), past execute's own
    // test that its effects are there (is_effects_ready 0x17D230, 0x17D8AC):
    // compiled effects it holds, and it applies a pass of each in this call
    // (0x17DA4A; 0x17D9DA with SSDO), on this thread.
    unsafe {
        let stage = raw::site::ssao_decode_position::stage(ctx).expect("the stage");
        match reader {
            Reader::Ssao => {
                let effect = stage.ssao_effect().expect("the SSAO effect");
                let first = effect.techniques().expect("its techniques");
                let count = effect.techniques_end().and_then(|end| end.index_from(first)).expect("their end");
                (0..count).any(|technique| binds_half_position(first.at(technique)))
            }
            Reader::Ssdo => {
                let effect = stage.ssdo_effect().expect("the SSDO effect");
                binds_half_position(effect.techniques().expect("its technique"))
            }
        }
    }
}

/// The technique the pass chose (`ssao.technique`, ECX: 0 or 1) and the
/// scene view's ao_radius.
pub fn technique_at(ctx: &Context<'_>) -> (u32, f32) {
    // SAFETY: the site's EDI is the frame's scene view (renderer context
    // +4170h), alive for the frame; its ao_radius is a float the environment
    // loader wrote.
    let radius = unsafe {
        let view = raw::site::ssao_technique::view(ctx).expect("the frame's scene view");
        view.ao_radius().read()
    };
    (ctx.reg(Reg::Ecx), radius)
}

/// The technique the pass applies (ECX, stored into the effect next).
pub fn set_technique(ctx: &mut Context<'_>, technique: u32) {
    ctx.set_reg(Reg::Ecx, technique);
}

/// ao_parameters.y as the pass is about to send it (`ssao.parameters`).
pub fn sent_radius(ctx: &Context<'_>) -> f32 {
    // SAFETY: the site's ESP+30h is the float4's y, the pass's own local,
    // written at 0x17DA6F and read only by the upload after the site.
    unsafe { raw::site::ssao_parameters::frame(ctx).expect("the site's ESP").radius().read() }
}

pub fn set_sent_radius(ctx: &Context<'_>, radius: f32) {
    // SAFETY: as `sent_radius`; the upload at 0x17DA91 copies it.
    unsafe { raw::site::ssao_parameters::frame(ctx).expect("the site's ESP").radius().write(radius) }
}

/// The duplicate of technique 2, using its original binding list.
pub fn set_filter_shader(ctx: &Context<'_>, filter: Filter, name: &'static CStr) {
    // SAFETY: ESP points to the pixel shader name just pushed at
    // 0x17E32F or 0x17EE9F. The compiler retains a static string.
    let frame = unsafe {
        match filter {
            Filter::Scalar => raw::site::ssao_filter_scalar_begin::frame(ctx),
            Filter::Bent => raw::site::ssao_filter_bent_begin::frame(ctx),
        }
    };
    // SAFETY: both sites hold the same begin_pass argument slot.
    unsafe { frame.expect("spatial pass").set_pixel_shader(name.as_ptr().cast_mut().cast()) }
}

/// The spatial technique's pass being compiled also gets the G-buffer's normal
/// as `t_normal`, for a program that names it (`ssao_filter_*.textures`).
pub fn bind_normal(ctx: &Context<'_>, filter: Filter) {
    let compiler = compiler(ctx, CompileSite::FilterTextures(filter));
    // SAFETY: the compile's effect_compiler with the technique's pass open
    // (begin_pass 0x17E340, 0x17EEB0), after the game's own set_texture
    // calls; both names live for the process, the other arguments are the
    // game's own for `t_position` (0x17E38F..0x17E3A7).
    unsafe {
        raw::engine_set_texture(Some(compiler), c"t_normal".as_ptr().cast(), c"$user$normal".as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0);
    }
}

/// Stage eligibility at ssao.decode_position, after the game's own AO
/// checks. Read the quality, filtering and map radius before any draw.
pub fn horizon_filter(ctx: &Context<'_>) -> Option<Filter> {
    // SAFETY: same options and stage as 0x17D8B6..0x17D925. The context
    // keeps this scene view alive across execute (0x17D8C7, 0x17DA1D).
    let (quality, filtering, radius) = unsafe {
        let options = raw::image::render_options_global().options()?;
        let view = raw::site::ssao_decode_position::stage(ctx)?.context()?.scene_view()?;
        (options.ambient_occlusion_quality().read(), options.ssao_filtering().read(), view.ao_radius().read())
    };
    if matches!(quality, 2 | 3) && filtering != 0 && radius >= 0.0 {
        Some(if ssdo_drawn() { Filter::Bent } else { Filter::Scalar })
    } else {
        None
    }
}

/// The game's temporal flag for this execution, before any override.
pub fn temporal(ctx: &Context<'_>) -> bool {
    // SAFETY: both paths to 0x17D92B initialized this stack local at
    // ESP+14h (0x17D912, 0x17D925). The game compares it to zero.
    unsafe { raw::site::ssao_decode_position::frame(ctx).expect("AO frame").temporal().read() != 0.0 }
}

/// Affect only the current invocation, including the mask and history copies.
pub fn spatial_only(ctx: &Context<'_>) {
    // SAFETY: the initialized float at ESP+14h belongs to this call of
    // execute (0x17D912, 0x17D925). Its consumers test against 0.0.
    unsafe { raw::site::ssao_decode_position::frame(ctx).expect("AO frame").temporal().write(0.0) }
}

/// Supply the second owned reference to the same quad as rt 20. The
/// native get_rt acquires it, fill_surface drops it after the draw.
pub fn add_directional_target(ctx: &Context<'_>) {
    // SAFETY: EBP still holds the live stage at 0x17DAAB. Its context
    // owns the table used for both get_rt calls.
    let context = unsafe { raw::site::ssao_targets::stage(ctx).and_then(|stage| stage.context()) }
        .expect("AO renderer context");
    // SAFETY: this is the site's own ESP. 0x17DAA9 initialized the
    // vacant second slot, which is consumed once at 0x17DAB9.
    let frame = unsafe { raw::site::ssao_targets::frame(ctx) }.expect("fill_surface arguments");
    let mut target = core::ptr::null_mut();
    // SAFETY: 28 is the half-resolution directional target used here
    // by the original SSDO pass. Its storage is one pointer wide.
    unsafe { raw::engine_render_target(Some(context), 28, &mut target) }
    // SAFETY: ownership passes to the vacant slot. The stage does not
    // branch or overwrite it before the native call.
    unsafe { frame.set_second(target.cast()) }
}

/// Technique 2 of effect_downsample, reserved for the AO call.
pub(crate) fn select_depth_pass(ctx: &Context<'_>) {
    // SAFETY: at ao_depth.draw the native call's last argument is on
    // this thread's stack. Both builds of the effect include technique 2.
    unsafe { raw::site::ao_depth_draw::frame(ctx).expect("AO call frame").technique().write(2) }
}

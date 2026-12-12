//! The SSAO pass (renderer-026g.md 5.6) for patch 240 (ao_contact): its
//! effect's compile (effect_ssao_accumulation::compile 0x1CE5D0, two
//! techniques: 0 for r_ambient_occlusion_quality 1, 1 for 2 and 3) and the
//! pass in stage_ambient_occlusion::execute (0x17D880), which picks the
//! technique and sends the scene view's ao_saturation and ao_radius as
//! ao_parameters, after the stage's first pass, the half-resolution position
//! 0.26g's own techniques and the SSDO pass bind. Every field is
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

/// The compile sites whose EBX is the compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileSite {
    Pass(Pass),
    End,
}

fn compiler(ctx: &Context<'_>, site: CompileSite) -> raw::EffectCompiler {
    // SAFETY: the context is the site's own; EBX is the compile's
    // effect_compiler there (loaded from its first argument at 0x1CE5DA),
    // alive while its compile runs.
    unsafe {
        match site {
            CompileSite::Pass(Pass::Quality1) => raw::site::ssao_accumulation_begin_pass0::compiler(ctx),
            CompileSite::Pass(Pass::Quality23) => raw::site::ssao_accumulation_begin_pass1::compiler(ctx),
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

/// The frame's ao_radius at `ssao.decode_position`, before the stage's first
/// pass: the one the SSAO pass picks its technique by (`technique_at`), the
/// same scene view's later in the same execute.
pub fn radius_at_decode_position(ctx: &Context<'_>) -> f32 {
    // SAFETY: the site's EBP is the stage executing (0x17D88D), on the render
    // thread, alive for its execute; +4 its renderer context, the renderer's
    // for its life, whose scene view renderer::render set for the frame
    // before it ran the stages; its ao_radius is a float the environment
    // loader wrote.
    unsafe {
        let stage = raw::site::ssao_decode_position::stage(ctx).expect("the stage executing");
        let view = stage.context().and_then(|context| context.scene_view()).expect("the frame's scene view");
        view.ao_radius().read()
    }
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

//! Patch 422. SMAA is the fourth choice in the existing AA list.
//! The stage already owns a spatial AA effect. Keep its FXAA technique
//! at index zero and append three compiled with the same vertex shader.
//!
//! One sample a pixel cannot hold a line thinner than the pixel: its
//! samples miss it where it passes between two rows, and no blend of the
//! samples puts it back. So SMAA takes two (SMAA T2x): the frame is jittered
//! by the stock pair of places, half a pixel apart on each axis, and the
//! engine's two-sample resolve averages it with the frame before, moved
//! with the camera (renderer-026g.md 10.1, "SMAA's two samples").

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::effect_compile::{self, CompileSite, End, PassSite, Rounds};
use crate::vostok::render_stage;
use crate::vostok::{self, Context, Flow, Lock, NoExit, Reg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Pass {
    Edges = 1,
    Weights,
    Blend,
}

use Pass::*;

impl Pass {
    fn next(self) -> Option<Pass> {
        match self {
            Edges => Some(Weights),
            Weights => Some(Blend),
            Blend => None,
        }
    }

    fn program(self) -> &'static CStr {
        match self {
            Edges => c"smaa_edge",
            Weights => c"smaa_weight",
            Blend => c"smaa_blend",
        }
    }

    /// The complex blend just wrote generic1. Leave it intact until the
    /// last read. The usual gamma copy overwrites present after that.
    pub(crate) fn target(self) -> u32 {
        match self {
            Edges | Blend => 55,
            Weights => 52,
        }
    }
}

static ROUNDS: Lock<Rounds<Pass>> = Lock::new(Rounds::new());

pub fn on_choices(ctx: &mut Context<'_>) -> Flow<NoExit> {
    render_stage::aa_choices(ctx);
    Flow::Continue
}

pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::SmaaOnCompiledExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::FxaaEnd);
    match ROUNDS.with(ctx.thread(), |r| r.end_rounds(compiler, Edges, Pass::next)) {
        End::Twins => Flow::Exit(vostok::SmaaOnCompiledExit::Begin),
        End::Return => Flow::Continue,
    }
}

fn current(ctx: &Context<'_>, site: CompileSite) -> Option<Pass> {
    let compiler = effect_compile::compiler_id(ctx, site);
    ROUNDS.with(ctx.thread(), |r| r.twins(compiler))
}

pub fn on_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(pass) = current(ctx, CompileSite::FxaaPass) {
        effect_compile::set_pixel_shader(ctx, PassSite::Fxaa, pass.program());
    }
    Flow::Continue
}

pub fn on_textures(ctx: &mut Context<'_>) -> Flow<vostok::SmaaOnTexturesExit> {
    if let Some(pass) = current(ctx, CompileSite::FxaaTextures) {
        effect_compile::bind_smaa(ctx, pass);
        Flow::Exit(vostok::SmaaOnTexturesExit::Bound)
    } else {
        Flow::Continue
    }
}

/// Read the method at the same time as the TAA decision (0x1B22F1).
/// The choice stays local to this invocation of the stage.
pub fn on_method(ctx: &mut Context<'_>) -> Flow<vostok::SmaaOnMethodExit> {
    if ctx.reg(Reg::Eax) == 3 {
        render_stage::select_smaa(ctx);
        Flow::Exit(vostok::SmaaOnMethodExit::Selected)
    } else {
        Flow::Continue
    }
}

/// `render.jitter_gate`: SMAA's frames are jittered as temporal AA's.
pub fn on_jitter_gate(_: &mut Context<'_>) -> Flow<vostok::SmaaOnJitterGateExit> {
    if render_stage::smaa_chosen() {
        Flow::Exit(vostok::SmaaOnJitterGateExit::Temporal)
    } else {
        Flow::Continue
    }
}

/// `motion_vectors.clear_gate`: the stage draws SMAA's object motion
/// as temporal AA's (BL, `select_smaa`), so it clears it as temporal AA's.
pub fn on_clear_gate(ctx: &mut Context<'_>) -> Flow<vostok::SmaaOnClearGateExit> {
    if render_stage::smaa_chosen() {
        ctx.set_reg8(Reg::Edx, 1);
        Flow::Exit(vostok::SmaaOnClearGateExit::Temporal)
    } else {
        Flow::Continue
    }
}

/// `postprocess.copy_source`: the gamma copy takes SMAA's picture, which
/// the temporal resolve then takes as this frame's sample.
pub fn on_copy_source(ctx: &mut Context<'_>) -> Flow<vostok::SmaaOnCopySourceExit> {
    if render_stage::smaa_drew(ctx) {
        Flow::Exit(vostok::SmaaOnCopySourceExit::Generic0)
    } else {
        Flow::Continue
    }
}

pub fn on_draw(ctx: &mut Context<'_>) -> Flow<vostok::SmaaOnDrawExit> {
    if render_stage::draw_smaa(ctx) {
        Flow::Exit(vostok::SmaaOnDrawExit::Copy)
    } else {
        Flow::Continue
    }
}

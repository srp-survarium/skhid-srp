//! Patch 425. The depth that feeds both AO filters goes through the
//! renderer's shared downsample effect. Give that call its own copy of
//! technique 1. Every other caller keeps its original shader.

#![forbid(unsafe_code)]

use crate::vostok::effect_compile::{self, CompileSite, End, PassSite, Rounds};
use crate::vostok::{self, Context, Flow, Lock, NoExit, Reg};

static ROUNDS: Lock<Rounds<()>> = Lock::new(Rounds::new());

pub fn on_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::DownsamplePass);
    if ROUNDS.with(ctx.thread(), |rounds| rounds.twins(compiler)).is_some() {
        effect_compile::set_pixel_shader(ctx, PassSite::Downsample, c"ao_depth");
    }
    Flow::Continue
}

pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::AoDepthOnCompiledExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::DownsampleEnd);
    match ROUNDS.with(ctx.thread(), |rounds| rounds.end(compiler, ())) {
        End::Twins => {
            // The first pass clears ESI at 0x139747. The second leaves
            // the blend enable in it. The repeated configuration needs 0.
            ctx.set_reg(Reg::Esi, 0);
            Flow::Exit(vostok::AoDepthOnCompiledExit::Begin)
        }
        End::Return => Flow::Continue,
    }
}

pub fn on_depth(ctx: &mut Context<'_>) -> Flow<NoExit> {
    vostok::ssao::select_depth_pass(ctx);
    Flow::Continue
}

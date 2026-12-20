//! Patch 423. Change only the opaque reflections path of Lighting High.
//! Its native MRT pass already has separate colour and confidence.
//! Append three single-target techniques to the same effect. The saved
//! setting is latched before either effect compiler round.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::hud_options;
use crate::vostok::effect_compile::{self, CompileSite, End, PassSite, Rounds};
use crate::vostok::render_stage;
use crate::vostok::{self, Context, Flow, Lock, NoExit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Level {
    Half = 4,
    Quarter,
    Eighth,
}

use Level::*;

impl Level {
    fn next(self) -> Option<Level> {
        match self {
            Half => Some(Quarter),
            Quarter => Some(Eighth),
            Eighth => None,
        }
    }

    fn program(self) -> &'static CStr {
        match self {
            Half => c"smooth_depth",
            Quarter | Eighth => c"smooth_reduce",
        }
    }

    pub(crate) fn source(self) -> &'static CStr {
        match self {
            Half => c"$user$position",
            Quarter => c"$user$bright_pixels_2x",
            Eighth => c"$user$bloom_4x",
        }
    }

    pub(crate) fn target(self) -> u32 {
        match self {
            Half => 38,
            Quarter => 40,
            Eighth => 41,
        }
    }
}

static ROUNDS: Lock<Rounds<Level>> = Lock::new(Rounds::new());

fn replace(ctx: &Context<'_>, site: PassSite, ps: &'static CStr) -> Flow<NoExit> {
    if hud_options::smooth_reflections(ctx.thread()) {
        effect_compile::set_pixel_shader(ctx, site, ps);
    }
    Flow::Continue
}

pub fn on_mask(ctx: &mut Context<'_>) -> Flow<NoExit> {
    replace(ctx, PassSite::ReflectionMask, c"smooth_mask")
}

pub fn on_trace(ctx: &mut Context<'_>) -> Flow<NoExit> {
    replace(ctx, PassSite::ReflectionTrace, c"smooth_trace")
}

pub fn on_resolve(ctx: &mut Context<'_>) -> Flow<NoExit> {
    replace(ctx, PassSite::ReflectionResolve, c"smooth_resolve")
}

pub fn on_trace_inputs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if hud_options::smooth_reflections(ctx.thread()) {
        effect_compile::bind_reflection_depths(ctx);
    }
    Flow::Continue
}

pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnCompiledExit> {
    if !hud_options::smooth_reflections(ctx.thread()) {
        return Flow::Continue;
    }
    let compiler = effect_compile::compiler_id(ctx, CompileSite::ReflectionEnd);
    match ROUNDS.with(ctx.thread(), |r| r.end_rounds(compiler, Half, Level::next)) {
        End::Twins => Flow::Exit(vostok::SmoothReflectionsOnCompiledExit::Begin),
        End::Return => Flow::Continue,
    }
}

fn current(ctx: &Context<'_>, site: CompileSite) -> Option<Level> {
    let compiler = effect_compile::compiler_id(ctx, site);
    ROUNDS.with(ctx.thread(), |r| r.twins(compiler))
}

pub fn on_compose(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(level) = current(ctx, CompileSite::ReflectionCompose) {
        effect_compile::set_pixel_shader(ctx, PassSite::ReflectionCompose, level.program());
    }
    Flow::Continue
}

pub fn on_compose_inputs(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnComposeInputsExit> {
    if let Some(level) = current(ctx, CompileSite::ReflectionInputs) {
        effect_compile::bind_depth_source(ctx, level.source());
        Flow::Exit(vostok::SmoothReflectionsOnComposeInputsExit::Bound)
    } else {
        Flow::Continue
    }
}

pub fn on_pyramid(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if hud_options::smooth_reflections(ctx.thread()) {
        render_stage::reflection_depths(ctx, [Half, Quarter, Eighth]);
    }
    Flow::Continue
}

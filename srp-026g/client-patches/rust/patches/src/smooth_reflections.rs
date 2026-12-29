//! Patch 440. Change only the opaque reflections path of Lighting High.
//! Its native MRT pass already has separate colour and confidence.
//! Prepare both the standard and the smooth techniques. The ambient
//! mask latches one choice until that view's resolve.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::hud_options;
use crate::vostok::effect_compile::{self, CompileSite, End, Pass, PassSite, Rounds};
use crate::vostok::render_stage::{self, ReflectionStage, ViewFrame};
use crate::vostok::{self, Context, Flow, Lock, NoExit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Level {
    Half = 4,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

use Level::*;

/// Compile, bind and draw the same chain, finest first.
pub(crate) fn levels() -> impl Iterator<Item = Level> {
    core::iter::successors(Some(Half), |level| level.next())
}

impl Level {
    fn next(self) -> Option<Level> {
        match self {
            Half => Some(Quarter),
            Quarter => Some(Eighth),
            Eighth => Some(Sixteenth),
            Sixteenth => Some(ThirtySecond),
            ThirtySecond => Some(SixtyFourth),
            SixtyFourth => None,
        }
    }

    fn program(self) -> &'static CStr {
        match self {
            Half => c"smooth_depth",
            Quarter | Eighth | Sixteenth | ThirtySecond | SixtyFourth => c"smooth_reduce",
        }
    }

    pub(crate) fn source(self) -> &'static CStr {
        match self {
            Half => c"$user$position",
            Quarter => Half.binding().1,
            Eighth => Quarter.binding().1,
            Sixteenth => Eighth.binding().1,
            ThirtySecond => Sixteenth.binding().1,
            SixtyFourth => ThirtySecond.binding().1,
        }
    }

    pub(crate) fn binding(self) -> (&'static CStr, &'static CStr) {
        match self {
            Half => (c"t_half", c"$user$bright_pixels_2x"),
            Quarter => (c"t_quarter", c"$user$bloom_4x"),
            Eighth => (c"t_eighth", c"$user$bloom_8x"),
            Sixteenth => (c"t_depth_16x", c"$user$bloom_16x"),
            ThirtySecond => (c"t_depth_32x", c"$user$bloom_32x"),
            SixtyFourth => (c"t_depth_64x", c"$user$bloom_64x"),
        }
    }

    pub(crate) fn target(self) -> u32 {
        match self {
            Half => 38,
            Quarter => 40,
            Eighth => 41,
            Sixteenth => 42,
            ThirtySecond => 43,
            SixtyFourth => 44,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    Mask,
    Depth(Level),
    Smooth,
}

impl Round {
    fn next(self) -> Option<Round> {
        match self {
            Round::Depth(level) => Some(level.next().map_or(Round::Smooth, Round::Depth)),
            Round::Mask | Round::Smooth => None,
        }
    }
}

static ROUNDS: Lock<Rounds<Round>> = Lock::new(Rounds::new());

fn current(ctx: &Context<'_>, site: CompileSite) -> Option<Round> {
    let compiler = effect_compile::compiler_id(ctx, site);
    ROUNDS.with(ctx.thread(), |r| r.twins(compiler))
}

pub fn on_mask(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if current(ctx, CompileSite::ReflectionMaskPass) == Some(Round::Mask) {
        effect_compile::set_pixel_shader(ctx, PassSite::ReflectionMask, c"smooth_mask");
    }
    Flow::Continue
}

pub fn on_after_mask(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnAfterMaskExit> {
    if current(ctx, CompileSite::ReflectionAfterMask) == Some(Round::Mask) {
        Flow::Exit(vostok::SmoothReflectionsOnAfterMaskExit::Done)
    } else {
        Flow::Continue
    }
}

pub fn on_mask_compiled(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnMaskCompiledExit> {
    use vostok::SmoothReflectionsOnMaskCompiledExit as Exit;
    let compiler = effect_compile::compiler_id(ctx, CompileSite::ReflectionMaskEnd);
    match ROUNDS.with(ctx.thread(), |r| r.end(compiler, Round::Mask)) {
        End::Return => Flow::Continue,
        End::Twins => Flow::Exit(match effect_compile::pass(ctx, CompileSite::ReflectionMaskEnd) {
            Pass::Building => Exit::Build,
            Pass::Caching => Exit::Cache,
        }),
    }
}

pub fn on_trace(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let shader = match current(ctx, CompileSite::ReflectionTracePass) {
        Some(Round::Smooth) => c"smooth_trace",
        _ => c"high_light_trace",
    };
    effect_compile::set_pixel_shader(ctx, PassSite::ReflectionTrace, shader);
    Flow::Continue
}

pub fn on_trace_inputs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if current(ctx, CompileSite::ReflectionTrace) == Some(Round::Smooth) {
        effect_compile::bind_reflection_depths(ctx);
    }
    Flow::Continue
}

pub fn on_after_trace(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnAfterTraceExit> {
    if current(ctx, CompileSite::ReflectionAfterTrace) == Some(Round::Smooth) {
        Flow::Exit(vostok::SmoothReflectionsOnAfterTraceExit::Resolve)
    } else {
        Flow::Continue
    }
}

pub fn on_resolve(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let shader = match current(ctx, CompileSite::ReflectionResolvePass) {
        Some(Round::Smooth) => c"smooth_resolve",
        _ => c"high_light_resolve",
    };
    effect_compile::set_pixel_shader(ctx, PassSite::ReflectionResolve, shader);
    Flow::Continue
}

pub fn on_after_resolve(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnAfterResolveExit> {
    if current(ctx, CompileSite::ReflectionAfterResolve) == Some(Round::Smooth) {
        Flow::Exit(vostok::SmoothReflectionsOnAfterResolveExit::Done)
    } else {
        Flow::Continue
    }
}

pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnCompiledExit> {
    use vostok::SmoothReflectionsOnCompiledExit as Exit;
    let compiler = effect_compile::compiler_id(ctx, CompileSite::ReflectionEnd);
    let next = ROUNDS.with(ctx.thread(), |r| {
        r.end_rounds(compiler, Round::Depth(Half), Round::next);
        r.twins(compiler)
    });
    match next {
        Some(Round::Depth(_)) => Flow::Exit(Exit::Begin),
        Some(Round::Smooth) => Flow::Exit(match effect_compile::pass(ctx, CompileSite::ReflectionEnd) {
            Pass::Building => Exit::TraceBuild,
            Pass::Caching => Exit::TraceCache,
        }),
        None | Some(Round::Mask) => Flow::Continue,
    }
}

pub fn on_compose(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let shader = match current(ctx, CompileSite::ReflectionCompose) {
        Some(Round::Depth(level)) => level.program(),
        _ => c"high_light_compose",
    };
    effect_compile::set_pixel_shader(ctx, PassSite::ReflectionCompose, shader);
    Flow::Continue
}

pub fn on_compose_inputs(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnComposeInputsExit> {
    if let Some(Round::Depth(level)) = current(ctx, CompileSite::ReflectionInputs) {
        effect_compile::bind_depth_source(ctx, level.source());
        Flow::Exit(vostok::SmoothReflectionsOnComposeInputsExit::Bound)
    } else {
        // Both reflection options finish here. The local specular target
        // still needs the receiving material's specular intensity.
        effect_compile::bind_local_specular_material(ctx);
        Flow::Continue
    }
}

// The last extra reduction is immediately followed by trace and resolve.
pub(crate) enum Draw {
    Mask,
    Trace,
    Resolve,
}

impl Draw {
    pub(crate) fn technique(self) -> u32 {
        match self {
            Draw::Mask => 2,
            Draw::Trace => SixtyFourth as u32 + 1,
            Draw::Resolve => SixtyFourth as u32 + 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Frame {
    Native,
    Masked(ViewFrame),
    Reduced,
    Traced,
}

enum Event {
    Mask(Option<ViewFrame>),
    Pyramid(Option<ViewFrame>),
    Trace,
    Resolve,
}

impl Frame {
    // One choice for a complete render. If composition was skipped, even
    // the same view has a new frame number on its next trip through here.
    fn step(self, event: Event) -> (Self, bool) {
        match (self, event) {
            (_, Event::Mask(Some(frame))) => (Frame::Masked(frame), true),
            (Frame::Masked(mask), Event::Pyramid(Some(frame))) if mask == frame => (Frame::Reduced, true),
            (Frame::Reduced, Event::Trace) => (Frame::Traced, true),
            (Frame::Traced, Event::Resolve) => (Frame::Native, true),
            _ => (Frame::Native, false),
        }
    }
}

fn smooth(ctx: &Context<'_>, event: Event) -> bool {
    static FRAME: Lock<Frame> = Lock::new(Frame::Native);
    FRAME.with(ctx.thread(), |frame| {
        let (next, selected) = frame.step(event);
        *frame = next;
        selected
    })
}

pub fn on_draw_mask(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnDrawMaskExit> {
    let choose = hud_options::smooth_reflections(ctx.thread());
    let frame = if choose { render_stage::reflection_frame(ctx, ReflectionStage::Mask) } else { None };
    if smooth(ctx, Event::Mask(frame)) {
        render_stage::select_reflection(ctx, Draw::Mask);
        Flow::Exit(vostok::SmoothReflectionsOnDrawMaskExit::Apply)
    } else {
        Flow::Continue
    }
}

pub fn on_pyramid(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let frame = render_stage::reflection_frame(ctx, ReflectionStage::Composition);
    if smooth(ctx, Event::Pyramid(frame)) {
        render_stage::reflection_depths(ctx);
    }
    Flow::Continue
}

pub fn on_draw_trace(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnDrawTraceExit> {
    if smooth(ctx, Event::Trace) {
        render_stage::select_reflection(ctx, Draw::Trace);
        Flow::Exit(vostok::SmoothReflectionsOnDrawTraceExit::Apply)
    } else {
        Flow::Continue
    }
}

pub fn on_draw_resolve(ctx: &mut Context<'_>) -> Flow<vostok::SmoothReflectionsOnDrawResolveExit> {
    if smooth(ctx, Event::Resolve) {
        render_stage::select_reflection(ctx, Draw::Resolve);
        Flow::Exit(vostok::SmoothReflectionsOnDrawResolveExit::Apply)
    } else {
        Flow::Continue
    }
}

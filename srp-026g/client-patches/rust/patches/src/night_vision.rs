//! Patch 630: the night-vision picture (`docs/notes/night_vision.md`), a third technique of the post blend beside
//! the game's and patch 350's, drawn in their place while patch 632 says the goggles give light. The picture itself
//! is `shaders/sm_4_0/night_vision.ps`.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::goggles::{Sight, View};

use crate::vostok::effect_compile::{self, CompileSite, CompilerId, PassSite};
use crate::vostok::render_stage::{self, ApplySite, Technique};
use crate::vostok::{self, Context, Flow, Lock, NoExit};

const PROGRAM: &CStr = c"night_vision";
const TECHNIQUE: Technique = Technique::new(2);

/// Where the picture settles, in the light of the scene's own exposure.
const TARGET: f32 = 0.22;
/// So many times the light is amplified at most.
const GAIN_MAX: f32 = 60.0;
/// The goggles' own infrared lamp: how strong, and how far in metres.
const LAMP: f32 = 1.5;
const LAMP_RANGE_M: f32 = 30.0;
/// Where the tube's dark rim begins, as a share of the way from the middle to a corner.
const RIM: f32 = 0.82;
/// The phosphor: 0 green, 1 white-green.
const WHITE: f32 = 0.0;

/// Where a compiler stands between the three rounds of a post blend.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    /// Its own technique ended: patch 350's twin is being compiled.
    Twin,
    /// The twin ended: this patch's technique is being compiled.
    Goggles,
}

static ROUNDS: Lock<[Option<(CompilerId, Round)>; 64]> = Lock::new([None; 64]);

/// Whether this end begins this patch's round.
fn end(ctx: &Context<'_>, site: CompileSite) -> bool {
    let compiler = effect_compile::compiler_id(ctx, site);
    ROUNDS.with(ctx.thread(), |rounds| {
        if let Some(slot) = rounds.iter_mut().find(|slot| slot.is_some_and(|(c, _)| c == compiler)) {
            let begins = matches!(slot, Some((_, Round::Twin)));
            *slot = begins.then_some((compiler, Round::Goggles));
            return begins;
        }
        // with no room the compiler gets no third technique, and no picture
        if let Some(free) = rounds.iter_mut().find(|slot| slot.is_none()) {
            *free = Some((compiler, Round::Twin));
        }
        false
    })
}

fn compiling(ctx: &Context<'_>, site: CompileSite) -> bool {
    let compiler = effect_compile::compiler_id(ctx, site);
    ROUNDS.with(ctx.thread(), |rounds| rounds.iter().flatten().any(|&(c, round)| c == compiler && round == Round::Goggles))
}

macro_rules! rounds {
    ($($compiled:ident $exit:ident $end:ident, $pass:ident $at:ident $slot:ident, $inputs:ident $grain:ident;)*) => {$(
        pub fn $compiled(ctx: &mut Context<'_>) -> Flow<vostok::$exit> {
            if end(ctx, CompileSite::$end) { Flow::Exit(vostok::$exit::Begin) } else { Flow::Continue }
        }
        pub fn $pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
            if compiling(ctx, CompileSite::$at) {
                effect_compile::set_pixel_shader(ctx, PassSite::$slot, PROGRAM);
            }
            Flow::Continue
        }
        pub fn $inputs(ctx: &mut Context<'_>) -> Flow<NoExit> {
            if compiling(ctx, CompileSite::$grain) {
                effect_compile::bind_gbuffer(ctx, CompileSite::$grain);
            }
            Flow::Continue
        }
    )*};
}

rounds! {
    on_compiled_00 NightVisionOnCompiled00Exit PostBlend00End, on_pass_00 PostBlend00Pass PostBlend00, on_inputs_00 PostBlend00Grain;
    on_compiled_10 NightVisionOnCompiled10Exit PostBlend10End, on_pass_10 PostBlend10Pass PostBlend10, on_inputs_10 PostBlend10Grain;
    on_compiled_11 NightVisionOnCompiled11Exit PostBlend11End, on_pass_11 PostBlend11Pass PostBlend11, on_inputs_11 PostBlend11Grain;
}

/// The shader's two constants: the tube's power, the grain's seed (1 more in a frame with sights' marks), the level it settles at and the most it
/// amplifies; the lamp's strength and range, the rim and the phosphor. A rim of 0 is a scope's view: the scope
/// has a dark edge of its own, so the goggles draw none and keep their lamp off the scope itself.
fn constants(view: View, frame: u32, marks: bool) -> [[f32; 4]; 2] {
    let tube = view.tube;
    let seed = (frame % 61) as f32 / 61.0 + if marks { 1.0 } else { 0.0 };
    let rim = match view.sight {
        Sight::Eyes => RIM,
        Sight::Scope => 0.0,
    };
    [[tube.power, seed, TARGET * (1.0 + tube.flash), GAIN_MAX], [LAMP, LAMP_RANGE_M, rim, WHITE]]
}

/// Whether this frame has sights' marks and was kept as it is without them.
static MARKS: AtomicBool = AtomicBool::new(false);

/// Called by patch 386 right before it draws the sights' marks, and by nothing else: a frame without marks is
/// never held against an older one.
pub fn before_marks(ctx: &Context<'_>) {
    if crate::goggles::drawn(ctx.thread()).is_some() {
        render_stage::keep_frame_before_marks(ctx);
        MARKS.store(true, Ordering::Relaxed);
    }
}

pub fn on_apply(ctx: &mut Context<'_>) -> Flow<vostok::NightVisionOnApplyExit> {
    if crate::goggles::drawn(ctx.thread()).is_some() {
        render_stage::apply_technique(ctx, ApplySite::PostBlend, TECHNIQUE);
        return Flow::Exit(vostok::NightVisionOnApplyExit::Apply);
    }
    Flow::Continue
}

pub fn on_constants(ctx: &mut Context<'_>) -> Flow<NoExit> {
    static FRAME: AtomicU32 = AtomicU32::new(0);
    if let Some(view) = crate::goggles::drawn(ctx.thread()) {
        let marks = MARKS.swap(false, Ordering::Relaxed);
        let [first, second] = constants(view, FRAME.fetch_add(1, Ordering::Relaxed), marks);
        render_stage::set_filmic(ctx, first, second);
    }
    Flow::Continue
}

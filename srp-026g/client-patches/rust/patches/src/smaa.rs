//! Patch 439. SMAA 1x and SMAA T2x are choices of the existing AA list.
//! The stage already owns a spatial AA effect. Keep its FXAA technique
//! at index zero and append three compiled with the same vertex shader.
//!
//! One sample a pixel cannot hold a line thinner than the pixel: its
//! samples miss it where it passes between two rows, and no blend of the
//! samples puts it back. SMAA T2x takes two: the frame is jittered by the
//! stock pair of places, half a pixel apart on each axis, and the engine's
//! two-sample resolve averages it with the frame before, moved with the
//! camera (renderer-026g.md 10.1, "SMAA's two samples").
//!
//! The list goes from the sharpest picture to the steadiest (the owner,
//! 2026-12-22). user.cfg keeps the method's value, as the console sets it;
//! the menu's row shows its place in the list.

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

/// `r_antialiasing_method` (render options +F0h): the stock 0, 1 and 2
/// (stage_postprocess::execute 0x1B22F1) and this patch's 3 and 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Method {
    Off = 0,
    Fxaa = 1,
    Taa = 2,
    Smaa = 3,
    SmaaT2x = 4,
}

impl Method {
    /// Any other value draws no anti-aliasing: the stage tests for 1 and 2,
    /// this patch for 3 and 4.
    fn of(value: u32) -> Method {
        match value {
            1 => Method::Fxaa,
            2 => Method::Taa,
            3 => Method::Smaa,
            4 => Method::SmaaT2x,
            _ => Method::Off,
        }
    }

    /// Its label's key, NUL-padded to one size: the table holds thin pointers.
    const fn key(self) -> &'static [u8; 20] {
        match self {
            Method::Off => b"st_options_off\0\0\0\0\0\0",
            Method::Fxaa => b"st_options_fxaa\0\0\0\0\0",
            Method::Taa => b"st_options_2taa\0\0\0\0\0",
            Method::Smaa => b"st_options_smaa\0\0\0\0\0",
            Method::SmaaT2x => b"st_options_smaa_t2x\0",
        }
    }

    /// The key of its "+" and "-" lines, which the row's hint shows under its
    /// own line (hud_options' `srp_hud_texts`).
    const fn hint(self) -> &'static CStr {
        match self {
            Method::Off => c"st_srp_aa_off_hint",
            Method::Fxaa => c"st_srp_aa_fxaa_hint",
            Method::Taa => c"st_srp_aa_taa_hint",
            Method::Smaa => c"st_srp_aa_smaa_hint",
            Method::SmaaT2x => c"st_srp_aa_smaa_t2x_hint",
        }
    }

    /// Its place in the list: the index of its label.
    fn place(self) -> u8 {
        LIST.iter().position(|&m| m == self).expect("every method is in the list") as u8
    }
}

/// The Antialiasing row's choices, the sharpest picture first, the
/// steadiest last.
const LIST: [Method; 5] = [Method::Off, Method::Smaa, Method::Fxaa, Method::SmaaT2x, Method::Taa];

/// The list's label keys, one thin pointer a choice, as the stock table at
/// 0xA742E8.
static LABELS: [&[u8; 20]; LIST.len()] = {
    let mut keys = [LIST[0].key(); LIST.len()];
    let mut i = 1;
    while i < LIST.len() {
        keys[i] = LIST[i].key();
        i += 1;
    }
    keys
};

/// The keys of the choices' lines in the row's hint, in the list's order: a
/// dictionary's text holds under 200h bytes, so each choice has its own.
pub(crate) static CHOICE_HINTS: [&CStr; LIST.len()] = {
    let mut keys = [LIST[0].hint(); LIST.len()];
    let mut i = 1;
    while i < LIST.len() {
        keys[i] = LIST[i].hint();
        i += 1;
    }
    keys
};

/// The method the player runs now; None before the game made its options.
fn chosen() -> Option<Method> {
    render_stage::graphics_options().map(|options| Method::of(options.antialiasing))
}

/// Whether the frames take SMAA's two samples: temporal AA's jitter, motion
/// and two-sample resolve, with `smaa_resolve` (v011w_render).
pub(crate) fn two_samples() -> bool {
    chosen() == Some(Method::SmaaT2x)
}

static ROUNDS: Lock<Rounds<Pass>> = Lock::new(Rounds::new());

pub fn on_choices(ctx: &mut Context<'_>) -> Flow<NoExit> {
    render_stage::aa_choices(ctx, &LABELS);
    Flow::Continue
}

/// `options.item_initialized`: the row shows the method the game runs, its
/// command's value, at its place (a value outside the list as Off, which it draws).
pub fn on_item_initialized(ctx: &mut Context<'_>) -> Flow<NoExit> {
    render_stage::place_aa_choice(ctx, || chosen().expect("the render options, made before the menu").place());
    Flow::Continue
}

/// `options.item_applied`: Apply writes the method at the row's place
/// (options_item_int::scaleform_call keeps the place below the count).
pub fn on_item_applied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    render_stage::apply_aa_choice(ctx, |place| LIST[usize::from(place)] as u8);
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
    match Method::of(ctx.reg(Reg::Eax)) {
        Method::Smaa => render_stage::select_smaa(ctx, false),
        Method::SmaaT2x => render_stage::select_smaa(ctx, true),
        Method::Off | Method::Fxaa | Method::Taa => return Flow::Continue,
    }
    Flow::Exit(vostok::SmaaOnMethodExit::Selected)
}

/// `render.jitter_gate`: SMAA T2x's frames are jittered as temporal AA's.
pub fn on_jitter_gate(_: &mut Context<'_>) -> Flow<vostok::SmaaOnJitterGateExit> {
    if two_samples() {
        Flow::Exit(vostok::SmaaOnJitterGateExit::Temporal)
    } else {
        Flow::Continue
    }
}

/// `motion_vectors.clear_gate`: the stage draws SMAA T2x's object motion
/// as temporal AA's (BL, `select_smaa`), so it clears it as temporal AA's.
pub fn on_clear_gate(ctx: &mut Context<'_>) -> Flow<vostok::SmaaOnClearGateExit> {
    if two_samples() {
        ctx.set_reg8(Reg::Edx, 1);
        Flow::Exit(vostok::SmaaOnClearGateExit::Temporal)
    } else {
        Flow::Continue
    }
}

/// `postprocess.copy_source`: the gamma copy takes SMAA's picture, which
/// SMAA T2x's resolve then takes as this frame's sample.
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

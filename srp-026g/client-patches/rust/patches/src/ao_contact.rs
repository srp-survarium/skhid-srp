//! Patch 240: the ambient occlusion draws 0.69d's contact occlusion instead of
//! 0.26g's screen-space programs (renderer-026g.md 5.6).
//!
//! 0.26g's two SSAO programs offset their samples in screen space and test
//! them against the depth ratio: every flat surface seen at a slant occludes
//! itself, a far object rings what is behind it, nothing fades with distance,
//! and quality 1 turns its kernel by a 4 x 4 texture tiled every 8 pixels, a
//! third of which the 3 x 3 filters after the pass leave on the screen: the
//! grid the owner saw on School (v0.69), on the old builds' maps and on native
//! ones. `ssao_contact.ps` (srp-026g/shaders) is 0.69d's ssao_generate.ps: samples within a
//! radius in metres, counted by their angle to the surface's normal (a flat
//! surface occludes nothing), faded out from 20 to 50 m, turned over a 3 x 3
//! tile the same filters take out whole.
//!
//! The effect (effect_ssao_accumulation) compiles its two techniques a second
//! time with the new program, as techniques 2 (8 samples, for quality 1) and 3
//! (16, for 2 and 3), like patch 203's tiers. The pass then applies 2 or 3
//! instead of 0 or 1 on a map whose environment's ao_radius is 0 or more: the
//! program's radius in metres, and ao_saturation x 4 its exponent (0.69d's
//! ssao_radius and ssao_intensity). A map with ao_radius below 0 keeps 0.26g's
//! programs (on the 0.21 ports, the lighting pack's guarded copy of quality 1),
//! which get the radius's magnitude: the per-map switch. Quality 0 runs no pass
//! at all, as before. Patch 350's scenes take a third pair (4 and 5), both
//! 0.11e's ssao_accumulation_hq (the hemisphere over the normal, occluders only
//! within half the depth), which 0.11e's stage applies at quality 2 and 3, with
//! the original weather's saturation and radius. At quality 1 0.11e draws its
//! depth comparison in screen-space rings, whose reach on the screen darkened a
//! wall in a hard band under the ceiling that slid with the camera (the owner,
//! 2026-12-14: "shadow from the roof", "it moves with camera"); the hemisphere
//! draws that corner by the radius in metres. Its light shaders decode 1.0 at
//! 102/255 in the R8 target.
//! Presentation only: nothing a match computes reads it.
//!
//! The stage's first pass (decode_position.ps into the half-resolution
//! `$user$frame_position_downsampled`, render target 1) is drawn only for a
//! frame that can read it. The target is offered, as
//! `t_frame_position_downsampled`, to the SSAO techniques and to the SSDO
//! pass and to nothing else, and the game binds it to a pass only when a
//! shader of that pass declares the texture. So the pass is drawn when a
//! shader of an SSAO technique declares it, or one of the SSDO pass in a
//! frame that draws SSDO: the game's own test, asked of the compiled passes
//! each frame. Of the players' programs only the stock ssdo.ps declares it,
//! which the pack `ssao-filter` replaced (its ssdo.ps reads the depth, as
//! 0.26g's two SSAO programs, the contact ones and 0.11e's do): with it the
//! pass is drawn in no frame (#3651, #4277).

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::effect_compile::{CompilerId, ROUNDS};
use crate::vostok::render_stage::{self, StageSite};
use crate::vostok::ssao::{self, CompileSite, Pass, Reader};
use crate::vostok::{self, Context, Flow, Lock, NoExit, Reg};

/// Each extra compile appends one pair of techniques in quality order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pair {
    Contact,
    V011w,
}

impl Pair {
    fn shader(self, pass: Pass) -> &'static CStr {
        match (self, pass) {
            (Self::Contact, Pass::Quality1) => c"ssao_contact",
            (Self::Contact, Pass::Quality23) => c"ssao_contact_hq",
            (Self::V011w, Pass::Quality1 | Pass::Quality23) => c"ssao_accumulation_hq_v011w",
        }
    }

    fn technique(self, stock: u32) -> u32 {
        match self {
            Self::Contact => stock + 2,
            Self::V011w => stock + 4,
        }
    }
}

/// One compile per resource thread. No entry during the native round.
struct Rounds([Option<(CompilerId, Pair)>; ROUNDS]);

impl Rounds {
    const fn new() -> Self {
        Self([None; ROUNDS])
    }

    fn pair(&self, compiler: CompilerId) -> Option<Pair> {
        self.0.iter().flatten().find(|(id, _)| *id == compiler).map(|&(_, pair)| pair)
    }

    /// Stock -> contact -> 0.11e -> return to the effect cook.
    fn end(&mut self, compiler: CompilerId) -> Option<Pair> {
        let index = self.0.iter().position(|slot| slot.is_some_and(|(id, _)| id == compiler))
            .or_else(|| self.0.iter().position(Option::is_none)).expect("one compile per resource thread");
        let next = match self.0[index] {
            None => Some(Pair::Contact),
            Some((_, Pair::Contact)) => Some(Pair::V011w),
            Some((_, Pair::V011w)) => None,
        };
        self.0[index] = next.map(|pair| (compiler, pair));
        next
    }
}

static ROUNDS_NOW: Lock<Rounds> = Lock::new(Rounds::new());

fn begin_pass(ctx: &mut Context<'_>, pass: Pass) -> Flow<NoExit> {
    let compiler = ssao::compiler_id(ctx, CompileSite::Pass(pass));
    if let Some(pair) = ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.pair(compiler)) {
        ssao::set_pixel_shader(ctx, pass, pair.shader(pass));
    }
    Flow::Continue
}

/// `ssao_accumulation.begin_pass0`: techniques 0, 2 and 4.
pub fn on_pass0(ctx: &mut Context<'_>) -> Flow<NoExit> {
    begin_pass(ctx, Pass::Quality1)
}

/// `ssao_accumulation.begin_pass1`: techniques 1, 3 and 5.
pub fn on_pass1(ctx: &mut Context<'_>) -> Flow<NoExit> {
    begin_pass(ctx, Pass::Quality23)
}

/// `ssao_accumulation.compiled`: after the stock round, back to technique 0's
/// start for each extra pair.
pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnCompiledExit> {
    let compiler = ssao::compiler_id(ctx, CompileSite::End);
    if ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.end(compiler)).is_some() {
        Flow::Exit(vostok::AoContactOnCompiledExit::Technique)
    } else {
        Flow::Continue
    }
}

// ---------------------------------------------------------------------------
// The pass.

/// `ssao.decode_position`: the stage's first pass, drawn only for a frame
/// with a pass that has its target bound. Every SSAO technique counts: the
/// one the frame applies is chosen after this.
pub fn on_decode_position(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnDecodePositionExit> {
    let read = ssao::reads_half_position(ctx, Reader::Ssao)
        || (ssao::ssdo_drawn() && ssao::reads_half_position(ctx, Reader::Ssdo));
    if read {
        Flow::Continue
    } else {
        Flow::Exit(vostok::AoContactOnDecodePositionExit::Downsample)
    }
}

fn alpha(ctx: &Context<'_>, site: StageSite) -> bool {
    crate::v011w_render::uses_alpha_lighting(ctx, render_stage::drawn_scene(ctx, site))
}

/// The 0.11e shaders read 2.5 * R8. Clear to its exact neutral value
/// when the stage skips SSAO, including when quality is set to off.
pub fn on_clear_full(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if alpha(ctx, StageSite::SsaoClear) {
        ctx.set_reg(Reg::Eax, 102);
    }
    Flow::Continue
}

fn technique(stock: u32, radius: f32, alpha: bool) -> u32 {
    if alpha {
        Pair::V011w.technique(stock)
    } else if radius >= 0.0 {
        Pair::Contact.technique(stock)
    } else {
        stock
    }
}

pub fn on_technique(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let (stock, radius) = ssao::technique_at(ctx);
    let selected = technique(stock, radius, alpha(ctx, StageSite::SsaoTechnique));
    ssao::set_technique(ctx, selected);
    Flow::Continue
}

/// `ssao.parameters`: the radius sent is its magnitude (a map switched off
/// keeps 0.26g's programs with its own radius).
pub fn on_parameters(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let radius = ssao::sent_radius(ctx);
    if radius < 0.0 {
        ssao::set_sent_radius(ctx, -radius);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_threads_progress_independently_and_release_their_compiler() {
        let mut rounds = Rounds::new();
        let (a, b) = (CompilerId::for_test(1), CompilerId::for_test(2));
        assert_eq!(rounds.pair(a), None);
        assert_eq!(rounds.end(a), Some(Pair::Contact));
        assert_eq!(rounds.end(b), Some(Pair::Contact));
        assert_eq!(rounds.end(a), Some(Pair::V011w));
        assert_eq!(rounds.pair(b), Some(Pair::Contact));
        assert_eq!(rounds.end(a), None);
        assert_eq!(rounds.pair(a), None);
        assert_eq!(rounds.end(b), Some(Pair::V011w));
        assert_eq!(rounds.end(b), None);
        assert_eq!(rounds.end(a), Some(Pair::Contact));
    }

    #[test]
    fn only_alpha_scenes_take_the_last_pair() {
        for stock in [0, 1] {
            assert_eq!(technique(stock, 1.5, true), stock + 4);
            assert_eq!(technique(stock, 1.5, false), stock + 2);
            assert_eq!(technique(stock, 0.0, false), stock + 2);
            assert_eq!(technique(stock, -0.5, false), stock);
            assert_eq!(technique(stock, f32::NAN, false), stock);
        }
    }

    #[test]
    fn each_quality_has_its_program() {
        assert_eq!(Pair::Contact.shader(Pass::Quality1), c"ssao_contact");
        assert_eq!(Pair::Contact.shader(Pass::Quality23), c"ssao_contact_hq");
        assert_eq!(Pair::V011w.shader(Pass::Quality1), c"ssao_accumulation_hq_v011w");
        assert_eq!(Pair::V011w.shader(Pass::Quality23), c"ssao_accumulation_hq_v011w");
    }
}

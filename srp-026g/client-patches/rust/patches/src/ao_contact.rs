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
//! at all, as before. Presentation only: nothing a match computes reads it.
//!
//! The stage's first pass (decode_position.ps into the half-resolution
//! `$user$frame_position_downsampled`, render target 1) is drawn only for a
//! frame that may read it. 0.26g's two SSAO techniques and the SSDO pass bind
//! the target, as `t_frame_position_downsampled`, to a program that declares
//! that texture; the contact program does not (it reads the full-resolution
//! depth), so on a map that takes it, without SSDO, the pass is not drawn:
//! nothing reads the target that frame or a later one (#3651).

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::effect_compile::CompilerId;
use crate::vostok::ssao::{self, CompileSite, Pass};
use crate::vostok::{self, Context, Flow, Lock, NoExit};

/// The program of a pass in the contact round.
fn contact_program(pass: Pass) -> &'static CStr {
    match pass {
        Pass::Quality1 => c"ssao_contact",
        Pass::Quality23 => c"ssao_contact_hq",
    }
}

/// The programs the SSAO pass draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Program {
    /// 0.26g's own (techniques 0 and 1).
    Stock,
    /// The contact twins (techniques 2 and 3).
    Contact,
}

/// The program of a map: the contact one when its ao_radius is 0 or more. A
/// radius that is no number keeps 0.26g's.
fn program(radius: f32) -> Program {
    if radius >= 0.0 { Program::Contact } else { Program::Stock }
}

/// The technique the pass applies: 0.26g's `stock` (0 or 1), or its contact
/// twin (2 or 3).
fn technique(stock: u32, program: Program) -> u32 {
    match program {
        Program::Stock => stock,
        Program::Contact => stock + 2,
    }
}

/// Whether a pass of the frame may read the half-resolution position: the
/// SSDO pass and 0.26g's SSAO techniques bind it, the contact program has no
/// texture of that name.
fn reads_downsampled_position(program: Program, ssdo: bool) -> bool {
    ssdo || program == Program::Stock
}

// ---------------------------------------------------------------------------
// The compile: the effect's two techniques once more with the new program.

/// Compiles at once: one per resource thread at most.
const ROUNDS: usize = 64;

/// The compilers in their contact round.
struct Rounds([Option<CompilerId>; ROUNDS]);

impl Rounds {
    const fn new() -> Rounds {
        Rounds([None; ROUNDS])
    }

    fn contact(&self, compiler: CompilerId) -> bool {
        self.0.contains(&Some(compiler))
    }

    /// The compile by `compiler` is at its end: true to compile the contact
    /// round next, false when it was the contact round.
    fn end(&mut self, compiler: CompilerId) -> bool {
        match self.0.iter().position(|slot| *slot == Some(compiler)) {
            Some(i) => {
                self.0[i] = None;
                false
            }
            None => {
                let free = self.0.iter_mut().find(|slot| slot.is_none()).expect("fewer compiles at once than ROUNDS");
                *free = Some(compiler);
                true
            }
        }
    }
}

static ROUNDS_NOW: Lock<Rounds> = Lock::new(Rounds::new());

fn begin_pass(ctx: &mut Context<'_>, pass: Pass) -> Flow<NoExit> {
    let compiler = ssao::compiler_id(ctx, CompileSite::Pass(pass));
    if ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.contact(compiler)) {
        ssao::set_pixel_shader(ctx, pass, contact_program(pass));
    }
    Flow::Continue
}

/// `ssao_accumulation.begin_pass0`: technique 0, or 2 in the contact round.
pub fn on_pass0(ctx: &mut Context<'_>) -> Flow<NoExit> {
    begin_pass(ctx, Pass::Quality1)
}

/// `ssao_accumulation.begin_pass1`: technique 1, or 3 in the contact round.
pub fn on_pass1(ctx: &mut Context<'_>) -> Flow<NoExit> {
    begin_pass(ctx, Pass::Quality23)
}

/// `ssao_accumulation.compiled`: after the stock round, back to technique 0's
/// start for the contact round.
pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnCompiledExit> {
    let compiler = ssao::compiler_id(ctx, CompileSite::End);
    if ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.end(compiler)) {
        Flow::Exit(vostok::AoContactOnCompiledExit::Technique)
    } else {
        Flow::Continue
    }
}

// ---------------------------------------------------------------------------
// The pass.

/// `ssao.decode_position`: the stage's first pass, drawn only for a frame
/// that may read its target.
pub fn on_decode_position(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnDecodePositionExit> {
    let program = program(ssao::radius_at_decode_position(ctx));
    if reads_downsampled_position(program, ssao::ssdo_drawn()) {
        Flow::Continue
    } else {
        Flow::Exit(vostok::AoContactOnDecodePositionExit::Downsample)
    }
}

/// `ssao.technique`: the contact twin on a map that takes it.
pub fn on_technique(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let (stock, radius) = ssao::technique_at(ctx);
    ssao::set_technique(ctx, technique(stock, program(radius)));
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
    fn a_compile_runs_the_contact_round_once() {
        let mut rounds = Rounds::new();
        let (a, b) = (CompilerId::for_test(1), CompilerId::for_test(2));
        assert!(!rounds.contact(a));
        assert!(rounds.end(a));
        assert!(rounds.contact(a));
        assert!(rounds.end(b));
        assert!(!rounds.end(a));
        assert!(!rounds.contact(a));
        assert!(rounds.contact(b));
    }

    #[test]
    fn a_map_takes_the_contact_program_unless_its_radius_is_below_0() {
        assert_eq!(technique(0, program(1.25)), 2);
        assert_eq!(technique(1, program(1.5)), 3);
        assert_eq!(technique(0, program(0.0)), 2);
        assert_eq!(technique(0, program(-1.25)), 0);
        assert_eq!(technique(1, program(-0.5)), 1);
        assert_eq!(technique(0, program(f32::NAN)), 0);
    }

    #[test]
    fn each_quality_has_its_program() {
        assert_eq!(contact_program(Pass::Quality1), c"ssao_contact");
        assert_eq!(contact_program(Pass::Quality23), c"ssao_contact_hq");
    }
}

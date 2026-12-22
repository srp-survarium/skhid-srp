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
//! Both compiler rounds append techniques 6 (scalar) and
//! 7 (directional), and on each filter effect technique 4 (the spatial
//! resolve) and 5 (the temporal one). A High or Ultra contact frame with
//! filtering enabled draws the search, then 5 where the game filters
//! over time (r_ssao_use_temporal_filtering and post-processing High),
//! else 4. It needs no separate SSDO draw. The temporal one keeps the
//! game's history targets and copies: near the edge of the view, where
//! the search sees less than it did in an earlier frame, it keeps what
//! that frame saw (horizon_temporal.ps).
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

use crate::vostok::effect_compile::{self, CompilerId, End, ROUNDS};
use crate::vostok::render_stage::{self, StageSite};
use crate::vostok::ssao::{self, CompileSite, Filter, Pass, Reader};
use crate::vostok::{self, Context, Flow, Lock, NoExit, Reg};

/// Each extra compile appends one pair of techniques.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pair {
    Contact,
    V011w,
    Horizon,
}

impl Pair {
    fn shader(self, pass: Pass) -> &'static CStr {
        match (self, pass) {
            (Self::Horizon, Pass::Quality1) => c"horizon_ao",
            (Self::Horizon, Pass::Quality23) => c"horizon_ao_bent",
            (Self::Contact, Pass::Quality1) => c"ssao_contact",
            (Self::Contact, Pass::Quality23) => c"ssao_contact_hq",
            (Self::V011w, Pass::Quality1 | Pass::Quality23) => c"ssao_accumulation_hq_v011w",
        }
    }

    fn technique(self, stock: u32) -> u32 {
        match self {
            Self::Contact => stock + 2,
            Self::V011w => stock + 4,
            Self::Horizon => stock + 6,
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

    /// Stock -> contact -> 0.11e -> horizon -> return to the effect cook.
    fn end(&mut self, compiler: CompilerId) -> Option<Pair> {
        let index = self.0.iter().position(|slot| slot.is_some_and(|(id, _)| id == compiler))
            .or_else(|| self.0.iter().position(Option::is_none)).expect("one compile per resource thread");
        let next = match self.0[index] {
            None => Some(Pair::Contact),
            Some((_, Pair::Contact)) => Some(Pair::V011w),
            Some((_, Pair::V011w)) => Some(Pair::Horizon),
            Some((_, Pair::Horizon)) => None,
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

/// `ssao_accumulation.begin_pass0`: techniques 0, 2, 4 and 6.
pub fn on_pass0(ctx: &mut Context<'_>) -> Flow<NoExit> {
    begin_pass(ctx, Pass::Quality1)
}

/// `ssao_accumulation.begin_pass1`: techniques 1, 3, 5 and 7.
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

// Each effect's second round repeats the spatial and the temporal
// technique (4 and 5), for the shader request and the build. No change
// to native indices 0..3.
static FILTERS: Lock<effect_compile::Rounds<Filter>> = Lock::new(effect_compile::Rounds::new());

fn repeat_filter(ctx: &mut Context<'_>, filter: Filter) -> bool {
    let id = ssao::compiler_id(ctx, CompileSite::FilterEnd(filter));
    if FILTERS.with(ctx.thread(), |rounds| rounds.end(id, filter)) == End::Return {
        return false;
    }
    // Restore the two constants live on entry to technique 2.
    ctx.set_reg(Reg::Esi, 0);
    ctx.set_reg(Reg::Edi, 1);
    true
}

fn extra_filter(ctx: &Context<'_>, site: CompileSite) -> Option<Filter> {
    let id = ssao::compiler_id(ctx, site);
    FILTERS.with(ctx.thread(), |rounds| rounds.twins(id))
}

fn filter_name(ctx: &Context<'_>, filter: Filter) -> Flow<NoExit> {
    if let Some(extra) = extra_filter(ctx, CompileSite::FilterBegin(filter)) {
        let name = match extra {
            Filter::Scalar => c"horizon_filter",
            Filter::Bent => c"horizon_filter_bent",
        };
        ssao::set_filter_shader(ctx, filter, name);
    }
    Flow::Continue
}

pub fn on_begin_scalar(ctx: &mut Context<'_>) -> Flow<NoExit> {
    filter_name(ctx, Filter::Scalar)
}

fn temporal_name(ctx: &Context<'_>, filter: Filter) -> Flow<NoExit> {
    if let Some(extra) = extra_filter(ctx, CompileSite::FilterTemporalBegin(filter)) {
        let name = match extra {
            Filter::Scalar => c"horizon_temporal",
            Filter::Bent => c"horizon_temporal_bent",
        };
        ssao::set_temporal_filter_shader(ctx, filter, name);
    }
    Flow::Continue
}

pub fn on_temporal_begin_scalar(ctx: &mut Context<'_>) -> Flow<NoExit> {
    temporal_name(ctx, Filter::Scalar)
}

pub fn on_end_scalar(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnEndScalarExit> {
    if repeat_filter(ctx, Filter::Scalar) {
        Flow::Exit(vostok::AoContactOnEndScalarExit::Again)
    } else {
        Flow::Continue
    }
}

pub fn on_begin_bent(ctx: &mut Context<'_>) -> Flow<NoExit> {
    filter_name(ctx, Filter::Bent)
}

pub fn on_temporal_begin_bent(ctx: &mut Context<'_>) -> Flow<NoExit> {
    temporal_name(ctx, Filter::Bent)
}

pub fn on_end_bent(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnEndBentExit> {
    if repeat_filter(ctx, Filter::Bent) {
        Flow::Exit(vostok::AoContactOnEndBentExit::Again)
    } else {
        Flow::Continue
    }
}

// The render thread selects one path per execute. A horizon draw
// writes the temporal history in its own terms (the seen share in the
// count target). The first native draw that would read it instead runs
// the native spatial filter and primes history.
// Preserve this obligation through any intervening spatial-only draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    Native,
    Horizon(Filter),
    AwaitTemporal,
    Prime,
}

impl Frame {
    fn next(self, selected: Option<Filter>, temporal: bool) -> Self {
        match (self, selected, temporal) {
            (_, Some(filter), _) => Self::Horizon(filter),
            (Self::Horizon(_) | Self::AwaitTemporal, None, true) => Self::Prime,
            (Self::Horizon(_) | Self::AwaitTemporal, None, false) => Self::AwaitTemporal,
            (Self::Native | Self::Prime, None, _) => Self::Native,
        }
    }
}

static FRAME: Lock<Frame> = Lock::new(Frame::Native);

/// The window's targets were made again (render_size.rs): the history
/// targets are new and hold nothing. The first native draw that would read
/// them primes them, as after a horizon draw.
pub(crate) fn targets_replaced(thread: &vostok::Thread) {
    FRAME.with(thread, |frame| *frame = Frame::AwaitTemporal);
}

fn horizon(ctx: &Context<'_>) -> Option<Filter> {
    FRAME.with(ctx.thread(), |frame| match *frame {
        Frame::Horizon(filter) => Some(filter),
        _ => None,
    })
}

pub fn on_history(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnHistoryExit> {
    if FRAME.with(ctx.thread(), |frame| *frame == Frame::Prime) {
        Flow::Exit(vostok::AoContactOnHistoryExit::Copy)
    } else {
        Flow::Continue
    }
}

pub fn on_directional(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnDirectionalExit> {
    if horizon(ctx) == Some(Filter::Bent) {
        Flow::Exit(vostok::AoContactOnDirectionalExit::End)
    } else {
        Flow::Continue
    }
}

pub fn on_targets(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if horizon(ctx) == Some(Filter::Bent) {
        ssao::add_directional_target(ctx);
    }
    Flow::Continue
}

pub fn on_spatial(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnSpatialExit> {
    if horizon(ctx).is_some() {
        ssao::set_technique(ctx, 4);
        Flow::Exit(vostok::AoContactOnSpatialExit::Apply)
    } else {
        Flow::Continue
    }
}

/// `ssao.temporal_filter`: the temporal resolve's twin, after the game's
/// own temporal mask pass.
pub fn on_temporal_filter(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnTemporalFilterExit> {
    if horizon(ctx).is_some() {
        ssao::set_technique(ctx, 5);
        Flow::Exit(vostok::AoContactOnTemporalFilterExit::Apply)
    } else {
        Flow::Continue
    }
}

/// `ssao.decode_position`: the stage's first pass, drawn only for a frame
/// with a pass that has its target bound. Every SSAO technique counts: the
/// one the frame applies is chosen after this.
pub fn on_decode_position(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnDecodePositionExit> {
    let plan = if crate::hud_options::horizon_ao(ctx.thread()) && !alpha(ctx, StageSite::SsaoDecode) {
        ssao::horizon_filter(ctx)
    } else {
        None
    };
    let temporal = ssao::temporal(ctx);
    let frame = FRAME.with(ctx.thread(), |current| {
        *current = current.next(plan, temporal);
        *current
    });
    if frame == Frame::Prime {
        ssao::spatial_only(ctx);
    }
    let read = ssao::reads_half_position(ctx, Reader::Ssao)
        || (plan != Some(Filter::Bent) && ssao::ssdo_drawn() && ssao::reads_half_position(ctx, Reader::Ssdo));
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
    let selected = match horizon(ctx) {
        Some(Filter::Scalar) => Pair::Horizon.technique(0),
        Some(Filter::Bent) => Pair::Horizon.technique(1),
        None => technique(stock, radius, alpha(ctx, StageSite::SsaoTechnique)),
    };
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
        assert_eq!(rounds.end(a), Some(Pair::Horizon));
        assert_eq!(rounds.end(a), None);
        assert_eq!(rounds.pair(a), None);
        assert_eq!(rounds.end(b), Some(Pair::V011w));
        assert_eq!(rounds.end(b), Some(Pair::Horizon));
        assert_eq!(rounds.end(b), None);
        assert_eq!(rounds.end(a), Some(Pair::Contact));
    }

    #[test]
    fn appended_round_releases_the_compiler_after_both_programs() {
        let mut rounds = Rounds::new();
        let id = CompilerId::for_test(1);
        for pair in [Some(Pair::Contact), Some(Pair::V011w), Some(Pair::Horizon), None] {
            assert_eq!(rounds.end(id), pair);
            assert_eq!(rounds.pair(id), pair);
        }
        assert_eq!(Pair::Horizon.shader(Pass::Quality1), c"horizon_ao");
        assert_eq!(Pair::Horizon.shader(Pass::Quality23), c"horizon_ao_bent");
    }

    #[test]
    fn rebuild_history_once_before_returning_to_temporal_ao() {
        let start = Frame::Native;
        assert_eq!(start.next(None, true), start);
        for filter in [Filter::Scalar, Filter::Bent] {
            let on = start.next(Some(filter), true);
            assert_eq!(on.next(Some(filter), true), on);
            assert_eq!(on.next(None, true), Frame::Prime);
            let waiting = on.next(None, false);
            assert_eq!(waiting.next(None, false), waiting);
            assert_eq!(waiting.next(None, true), Frame::Prime);
            assert_eq!(Frame::Prime.next(None, true), start);
            assert_eq!(Frame::Prime.next(Some(filter), true), on);
        }
    }

    #[test]
    fn only_alpha_scenes_take_the_011_pair() {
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

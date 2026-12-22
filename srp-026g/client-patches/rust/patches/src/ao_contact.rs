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
//! 7 (directional) and technique 4 on each spatial filter. A High or
//! Ultra contact frame with filtering enabled uses that pair of passes.
//! It needs neither a separate SSDO draw nor any temporal pass.
//! A third round appends technique 5 on each spatial filter: the draw of a
//! frame whose scene has baked occlusion (patch 446, baked_ao.rs). Such a
//! frame draws no SSDO and no temporal pass at any quality, with or without
//! r_ssao_use_filtering, and its search (techniques 8 and 9) looks only for
//! what is not in the bake.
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
    /// The search of a baked frame, for what is not in the bake (baked_ao.rs).
    Movers,
}

impl Pair {
    fn shader(self, pass: Pass) -> &'static CStr {
        match (self, pass) {
            (Self::Horizon, Pass::Quality1) => c"horizon_ao",
            (Self::Horizon, Pass::Quality23) => c"horizon_ao_bent",
            (Self::Contact, Pass::Quality1) => c"ssao_contact",
            (Self::Contact, Pass::Quality23) => c"ssao_contact_hq",
            (Self::V011w, Pass::Quality1 | Pass::Quality23) => c"ssao_accumulation_hq_v011w",
            (Self::Movers, Pass::Quality1) => c"baked_ao_movers",
            (Self::Movers, Pass::Quality23) => c"baked_ao_movers_bent",
        }
    }

    fn technique(self, stock: u32) -> u32 {
        match self {
            Self::Contact => stock + 2,
            Self::V011w => stock + 4,
            Self::Horizon => stock + 6,
            Self::Movers => stock + 8,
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

    /// Stock -> contact -> 0.11e -> horizon -> movers -> return to the effect cook.
    fn end(&mut self, compiler: CompilerId) -> Option<Pair> {
        let index = self.0.iter().position(|slot| slot.is_some_and(|(id, _)| id == compiler))
            .or_else(|| self.0.iter().position(Option::is_none)).expect("one compile per resource thread");
        let next = match self.0[index] {
            None => Some(Pair::Contact),
            Some((_, Pair::Contact)) => Some(Pair::V011w),
            Some((_, Pair::V011w)) => Some(Pair::Horizon),
            Some((_, Pair::Horizon)) => Some(Pair::Movers),
            Some((_, Pair::Movers)) => None,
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

/// `ssao_accumulation.begin_pass0`: techniques 0, 2, 4, 6 and 8.
pub fn on_pass0(ctx: &mut Context<'_>) -> Flow<NoExit> {
    begin_pass(ctx, Pass::Quality1)
}

/// `ssao_accumulation.begin_pass1`: techniques 1, 3, 5, 7 and 9.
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

/// The spatial technique compiled again with another program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extra {
    /// Technique 4: the horizon search's resolve.
    Horizon,
    /// Technique 5: the baked occlusion's draw.
    Baked,
}

impl Extra {
    fn technique(self) -> u32 {
        match self {
            Self::Horizon => 4,
            Self::Baked => 5,
        }
    }

    fn shader(self, filter: Filter) -> &'static CStr {
        match (self, filter) {
            (Self::Horizon, Filter::Scalar) => c"horizon_filter",
            (Self::Horizon, Filter::Bent) => c"horizon_filter_bent",
            (Self::Baked, Filter::Scalar) => c"baked_ao_resolve",
            (Self::Baked, Filter::Bent) => c"baked_ao_resolve_bent",
        }
    }
}

// Each effect's extra rounds repeat only the spatial technique, for
// the shader request and the build. No change to native indices 0..3.
static FILTERS: Lock<effect_compile::Rounds<(Filter, Extra)>> = Lock::new(effect_compile::Rounds::new());

fn repeat_filter(ctx: &mut Context<'_>, filter: Filter) -> bool {
    let id = ssao::compiler_id(ctx, CompileSite::FilterEnd(filter));
    let end = FILTERS.with(ctx.thread(), |rounds| {
        rounds.end_rounds(id, (filter, Extra::Horizon), |(filter, extra)| match extra {
            Extra::Horizon => Some((filter, Extra::Baked)),
            Extra::Baked => None,
        })
    });
    if end == End::Return {
        return false;
    }
    // Restore the two constants live on entry to technique 2.
    ctx.set_reg(Reg::Esi, 0);
    ctx.set_reg(Reg::Edi, 1);
    true
}

fn extra_filter(ctx: &Context<'_>, site: CompileSite) -> Option<Extra> {
    let id = ssao::compiler_id(ctx, site);
    FILTERS.with(ctx.thread(), |rounds| rounds.twins(id)).map(|(_, extra)| extra)
}

fn filter_name(ctx: &Context<'_>, filter: Filter) -> Flow<NoExit> {
    if let Some(extra) = extra_filter(ctx, CompileSite::FilterBegin(filter)) {
        ssao::set_filter_shader(ctx, filter, extra.shader(filter));
    }
    Flow::Continue
}

/// The baked occlusion's program reads the surface's normal too.
fn filter_textures(ctx: &Context<'_>, filter: Filter) -> Flow<NoExit> {
    if extra_filter(ctx, CompileSite::FilterTextures(filter)) == Some(Extra::Baked) {
        ssao::bind_normal(ctx, filter);
    }
    Flow::Continue
}

pub fn on_textures_scalar(ctx: &mut Context<'_>) -> Flow<NoExit> {
    filter_textures(ctx, Filter::Scalar)
}

pub fn on_textures_bent(ctx: &mut Context<'_>) -> Flow<NoExit> {
    filter_textures(ctx, Filter::Bent)
}

pub fn on_begin_scalar(ctx: &mut Context<'_>) -> Flow<NoExit> {
    filter_name(ctx, Filter::Scalar)
}

pub fn on_temporal_scalar(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnTemporalScalarExit> {
    if extra_filter(ctx, CompileSite::FilterTemporal(Filter::Scalar)).is_some() {
        Flow::Exit(vostok::AoContactOnTemporalScalarExit::Done)
    } else {
        Flow::Continue
    }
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

pub fn on_temporal_bent(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnTemporalBentExit> {
    if extra_filter(ctx, CompileSite::FilterTemporal(Filter::Bent)).is_some() {
        Flow::Exit(vostok::AoContactOnTemporalBentExit::Done)
    } else {
        Flow::Continue
    }
}

pub fn on_end_bent(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnEndBentExit> {
    if repeat_filter(ctx, Filter::Bent) {
        Flow::Exit(vostok::AoContactOnEndBentExit::Again)
    } else {
        Flow::Continue
    }
}

/// A frame that draws the stage's targets with a technique of ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    /// The horizon search and its resolve.
    Horizon(Filter),
    /// The map's baked occlusion, and a search for what is not in it.
    Baked(Filter),
}

// The render thread selects one path per execute. A horizon or baked draw
// leaves the temporal history untouched. The first draw that would
// read it instead runs the native spatial filter and primes history.
// Preserve this obligation through any intervening spatial-only draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    Native,
    Horizon(Filter),
    Baked(Filter),
    AwaitTemporal,
    Prime,
}

impl Frame {
    fn next(self, selected: Option<Plan>, temporal: bool) -> Self {
        match (self, selected, temporal) {
            (_, Some(Plan::Horizon(filter)), _) => Self::Horizon(filter),
            (_, Some(Plan::Baked(filter)), _) => Self::Baked(filter),
            (Self::Horizon(_) | Self::Baked(_) | Self::AwaitTemporal, None, true) => Self::Prime,
            (Self::Horizon(_) | Self::Baked(_) | Self::AwaitTemporal, None, false) => Self::AwaitTemporal,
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

fn frame(ctx: &Context<'_>) -> Frame {
    FRAME.with(ctx.thread(), |frame| *frame)
}

fn baked(ctx: &Context<'_>) -> bool {
    matches!(frame(ctx), Frame::Baked(_))
}

/// `ssao.history`: after the stage's draws.
pub fn on_history(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnHistoryExit> {
    match frame(ctx) {
        Frame::Prime => Flow::Exit(vostok::AoContactOnHistoryExit::Copy),
        Frame::Baked(_) => {
            crate::baked_ao::drawn(ctx);
            Flow::Continue
        }
        Frame::Native | Frame::Horizon(_) | Frame::AwaitTemporal => Flow::Continue,
    }
}

/// `ssao.directional`, reached in a frame with SSDO: the horizon search and
/// the baked draw write the direction themselves.
pub fn on_directional(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnDirectionalExit> {
    if matches!(frame(ctx), Frame::Horizon(Filter::Bent) | Frame::Baked(_)) {
        Flow::Exit(vostok::AoContactOnDirectionalExit::End)
    } else {
        Flow::Continue
    }
}

/// `ssao.filtering`: a baked frame's draw is the spatial filter's technique,
/// whatever r_ssao_use_filtering says of the search's filters.
pub fn on_filtering(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnFilteringExit> {
    if baked(ctx) {
        Flow::Exit(vostok::AoContactOnFilteringExit::Filter)
    } else {
        Flow::Continue
    }
}

/// `ssao.filter_applied`: the baked draw's program is bound; it gets its
/// grids and constants.
pub fn on_filter_applied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if baked(ctx) {
        crate::baked_ao::shade(ctx);
    }
    Flow::Continue
}

pub fn on_targets(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if matches!(frame(ctx), Frame::Horizon(Filter::Bent) | Frame::Baked(Filter::Bent)) {
        ssao::add_directional_target(ctx);
    }
    Flow::Continue
}

pub fn on_spatial(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnSpatialExit> {
    let extra = match frame(ctx) {
        Frame::Horizon(_) => Extra::Horizon,
        Frame::Baked(_) => Extra::Baked,
        Frame::Native | Frame::AwaitTemporal | Frame::Prime => return Flow::Continue,
    };
    ssao::set_technique(ctx, extra.technique());
    Flow::Exit(vostok::AoContactOnSpatialExit::Apply)
}

/// `ssao.decode_position`: the stage's first pass, drawn only for a frame
/// with a pass that has its target bound. Every SSAO technique counts: the
/// one the frame applies is chosen after this.
pub fn on_decode_position(ctx: &mut Context<'_>) -> Flow<vostok::AoContactOnDecodePositionExit> {
    let scene = render_stage::drawn_scene(ctx, StageSite::SsaoDecode);
    let alpha = crate::v011w_render::uses_alpha_lighting(ctx, scene);
    let plan = if crate::baked_ao::frame(ctx, scene, alpha) {
        Some(Plan::Baked(if ssao::ssdo_drawn() { Filter::Bent } else { Filter::Scalar }))
    } else if crate::hud_options::horizon_ao(ctx.thread()) && !alpha {
        ssao::horizon_filter(ctx).map(Plan::Horizon)
    } else {
        None
    };
    let temporal = ssao::temporal(ctx);
    let frame = FRAME.with(ctx.thread(), |current| {
        *current = current.next(plan, temporal);
        *current
    });
    if matches!(frame, Frame::Horizon(_) | Frame::Baked(_) | Frame::Prime) {
        ssao::spatial_only(ctx);
    }
    // A baked frame's one program reads the full-resolution depth.
    let read = !matches!(frame, Frame::Baked(_))
        && (ssao::reads_half_position(ctx, Reader::Ssao)
            || (plan != Some(Plan::Horizon(Filter::Bent)) && ssao::ssdo_drawn() && ssao::reads_half_position(ctx, Reader::Ssdo)));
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
    let index = |filter| match filter {
        Filter::Scalar => 0,
        Filter::Bent => 1,
    };
    let selected = match frame(ctx) {
        Frame::Horizon(filter) => Pair::Horizon.technique(index(filter)),
        Frame::Baked(filter) => Pair::Movers.technique(index(filter)),
        Frame::Native | Frame::AwaitTemporal | Frame::Prime => technique(stock, radius, alpha(ctx, StageSite::SsaoTechnique)),
    };
    ssao::set_technique(ctx, selected);
    Flow::Continue
}

/// `ssao.parameters`: the radius sent is its magnitude (a map switched off
/// keeps 0.26g's programs with its own radius). A baked frame's search has a
/// constant of its own.
pub fn on_parameters(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if baked(ctx) {
        crate::baked_ao::search(ctx);
    }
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
        assert_eq!(rounds.end(a), Some(Pair::Movers));
        assert_eq!(rounds.end(a), None);
        assert_eq!(rounds.pair(a), None);
        assert_eq!(rounds.end(b), Some(Pair::V011w));
        assert_eq!(rounds.end(b), Some(Pair::Horizon));
        assert_eq!(rounds.end(b), Some(Pair::Movers));
        assert_eq!(rounds.end(b), None);
        assert_eq!(rounds.end(a), Some(Pair::Contact));
    }

    #[test]
    fn appended_round_releases_the_compiler_after_both_programs() {
        let mut rounds = Rounds::new();
        let id = CompilerId::for_test(1);
        for pair in [Some(Pair::Contact), Some(Pair::V011w), Some(Pair::Horizon), Some(Pair::Movers), None] {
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
            for plan in [Plan::Horizon(filter), Plan::Baked(filter)] {
                let on = start.next(Some(plan), true);
                assert_eq!(on.next(Some(plan), true), on);
                assert_eq!(on.next(None, true), Frame::Prime);
                let waiting = on.next(None, false);
                assert_eq!(waiting.next(None, false), waiting);
                assert_eq!(waiting.next(None, true), Frame::Prime);
                assert_eq!(Frame::Prime.next(None, true), start);
                assert_eq!(Frame::Prime.next(Some(plan), true), on);
            }
            assert_eq!(start.next(Some(Plan::Baked(filter)), true), Frame::Baked(filter));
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

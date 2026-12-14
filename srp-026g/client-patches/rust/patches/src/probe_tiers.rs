//! Patch 203: a 0.69d scene's local environment probes are composed as
//! 0.69d composes them (docs/notes/probe-tiers-069d.md).
//!
//! 0.69d draws its probes in tiers: in a tier each probe adds its light
//! times its weight and the weight, the tier's light is the sum over
//! max(W, 1), and the tier below shows only where 1 - W remains. 0.26g lerps
//! every probe over the ones before it, largest first, so between two local
//! probes that meet with their falloff bands the light under both (the
//! global probes, outdoor light) shows through.
//!
//! The 0.69d converter writes a local probe's radius below 0 (its whole
//! part's magnitude the shape: 1 a box, 2 a cylinder), and a 0.69d scene
//! carries its exposure profile's marker (33000 + its 0.69d level, 33100 the
//! lobby room) in its environment's mie_fog_base_height. A local probe is one
//! with a radius below 0 in a scene so marked: stock level_07 has a probe of
//! radius -0.4 in 18 projects, which stays 0.26g's. The sort (largest first)
//! puts the locals after every global probe, so the loop
//! draws the globals as ever and then, from the first local probe on, runs
//! the locals three times with techniques the four box effects compile in
//! addition (programs of the lighting pack, `environment_probe_tier_*`):
//!
//! - Weight: rt 32 (accum_ambient_lights, cleared to 1 by the stage's own
//!   clear) minus w/4 each, alone bound (ONE/ONE, reverse subtract);
//! - Damp: the light so far times (1 - min(W, 1))^(w/W) (ZERO/SRC_ALPHA):
//!   the product over the probes at a pixel is 1 - min(W, 1);
//! - Light: each probe's own light times w/max(W, 1) (ONE/ONE).
//!
//! 0.69d's detail tier (layer 2) is composed over the local one: the converter
//! writes a detail probe's radius below -1024, the sort puts those after every
//! local probe, and the draw runs the detail tier's three runs after the local
//! tier's light, from its first probe on, with rt 32 cleared to 1 between: its
//! damp scales the light so far by 1 - min(W_detail, 1). The programs
//! (`environment_probe_tier_falloff_*`) draw 0.69d's whole falloff: each
//! tiered pass sends them the shape, power and gradient the converter packs
//! into the radius's fraction as light_range, and the side width as
//! inner_radius, read here from the probe with the engine's tie-breaker (0 to
//! 0.1, added to the radius) taken off.
//!
//! Then the stage's clear puts rt 32 back to 1 for the ambient lights and the
//! loop's targets are bound again. A scene with no local probe never leaves
//! the native draw. Presentation only: nothing a match computes reads it.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::effect_compile::CompilerId;
use crate::vostok::probe_tiers_gate_Draw as DRAW;
use crate::vostok::render_stage::{self, StageSite};
use crate::vostok::probe_tiers::{self, Blend, CompileSite, LoopSite, ProbeEffect, ProbeRadii, Side, Targets};
use crate::vostok::{self, Context, Flow, Lock, NoExit};

/// A 0.69d scene's marker: an exposure profile's, 33000 + the 0.69d level
/// (the lobby room 33100), a whole number (three-maps-021-lighting's
/// `exposure_profiles`).
fn marks_069d_scene(marker: f32) -> bool {
    (33000.0..34000.0).contains(&marker) && marker == (marker as i32) as f32
}

/// A probe the tiers draw: below 0 in a 0.69d scene.
fn is_local(marker: f32, radius: f32) -> bool {
    marks_069d_scene(marker) && radius < 0.0
}

/// The converter's radius of a detail probe (0.69d's layer 2) is -(1024 + n +
/// a fraction); a local one's (layer 1) is above -1024. The sort (largest
/// first) puts every detail probe after every local one.
const DETAIL_RADIUS: f32 = -1024.0;

/// The tier a probe the tiers draw is in: 0.69d's local tier (layer 1), or
/// its detail tier (layer 2), which 0.69d composes over the local one
/// (`compose_local_probe_lighting.ps` scales the local tier by
/// saturate(1 - W_detail)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Local,
    Detail,
}

impl Group {
    /// The group of a probe below 0 (the sort's next probe after a tiered one is one).
    fn of(radius: f32) -> Group {
        if radius <= DETAIL_RADIUS { Group::Detail } else { Group::Local }
    }

    /// The group of a probe at the loop's head: None for one drawn natively.
    fn of_probe(marker: f32, radius: f32) -> Option<Group> {
        is_local(marker, radius).then(|| Group::of(radius))
    }
}

/// A tiered probe's shape, each drawn on the box around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Box,
    /// About its local y.
    Cylinder,
    Sphere,
}

/// A tiered probe's falloff as 0.69d draws it: `(1 - t)^power` over the side
/// width (per axis for a box), with `gradient_attenuation` times
/// `saturate(0.5 - 0.5 y)^power` along its local y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Falloff {
    shape: Shape,
    gradient: bool,
    /// attenuation_power in twentieths, 1 to 127.
    twentieths: u8,
}

impl Falloff {
    /// The falloff the 0.69d converter packs into a tiered probe's radius,
    /// `-(1024 detail + 1 + K + (c + 0.5) / 1024)` with `c = shape + 4
    /// gradient + 8 twentieths` (resource-porter `tiered_probe_radius`):
    /// `radius` is the converter's own, the tie-breaker taken off. None for a
    /// code no converter writes.
    fn of_radius(radius: f64) -> Option<Falloff> {
        let units = -radius * 1024.0;
        if !(1024.0..4096.0 * 1024.0).contains(&units) {
            return None;
        }
        // c + 0.5 in 1024ths: the whole 1024ths are c (the radius is within
        // 1/8 of one of the converter's)
        let code = (units as u32) % 1024;
        let shape = match code & 3 {
            0 => Shape::Box,
            1 => Shape::Cylinder,
            2 => Shape::Sphere,
            _ => return None,
        };
        let twentieths = (code >> 3) as u8;
        (twentieths > 0).then_some(Falloff { shape, gradient: code & 4 != 0, twentieths })
    }

    /// `shape + 4 gradient + 8 twentieths`, what the programs decode.
    fn code(self) -> u32 {
        let shape = match self.shape {
            Shape::Box => 0,
            Shape::Cylinder => 1,
            Shape::Sphere => 2,
        };
        shape + 4 * u32::from(self.gradient) + 8 * u32::from(self.twentieths)
    }
}

/// What a tiered probe's passes send its program
/// (`environment_probe_tier_falloff_*`, three-maps-021-lighting@28): the
/// falloff's code as light_range and the side width as inner_radius, each
/// exact. The engine adds a tie-breaker of 0 to 0.1 to the radius (a hash of
/// the probe's address, the constructor's +380h) and sends 0.98 x it as
/// light_range: the fraction the converter packs is lost in it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TierConstants {
    falloff: Falloff,
    side_width: f32,
}

impl TierConstants {
    fn of(radii: ProbeRadii) -> Option<TierConstants> {
        let falloff = Falloff::of_radius(f64::from(radii.radius) - f64::from(radii.tie))?;
        // both radii carry the same tie
        let side_width = (f64::from(radii.radius) - f64::from(radii.inner)) as f32;
        (0.0..1000.0).contains(&side_width).then_some(TierConstants { falloff, side_width })
    }

    fn light_range(self) -> f32 {
        self.falloff.code() as f32
    }

    fn inner_radius(self) -> f32 {
        self.side_width
    }
}

/// rt 32's name and the slot the tier programs read it by.
const WEIGHTS_SLOT: &CStr = c"t_probe_weights";
const WEIGHTS_TARGET: &CStr = c"$user$accum_ambient_lights";

/// One of the three runs of a scene's local probes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tier {
    Weight,
    Damp,
    Light,
}

impl Tier {
    const FIRST: Tier = Tier::Weight;

    fn next(self) -> Option<Tier> {
        match self {
            Tier::Weight => Some(Tier::Damp),
            Tier::Damp => Some(Tier::Light),
            Tier::Light => None,
        }
    }

    /// Its techniques after the effect's own 0 and 1: 2/3, 4/5, 6/7.
    fn technique(self, pass: u32) -> u32 {
        let first = match self {
            Tier::Weight => 2,
            Tier::Damp => 4,
            Tier::Light => 6,
        };
        first + pass
    }

    /// The lighting pack's `environment_probe_tier_falloff_*` programs: a
    /// tiered probe's whole 0.69d falloff (its power and gradient, from its
    /// radius) for either tier.
    fn pixel_shader(self) -> &'static CStr {
        match self {
            Tier::Weight => c"environment_probe_tier_falloff_weight",
            Tier::Damp => c"environment_probe_tier_falloff_damp",
            Tier::Light => c"environment_probe_tier_falloff_light",
        }
    }

    fn blend(self) -> Blend {
        match self {
            Tier::Weight => Blend { source: Blend::ONE, destination: Blend::ONE, operation: Blend::REVERSE_SUBTRACT },
            Tier::Damp => Blend { source: Blend::ZERO, destination: Blend::SOURCE_ALPHA, operation: Blend::ADD },
            Tier::Light => Blend { source: Blend::ONE, destination: Blend::ONE, operation: Blend::ADD },
        }
    }
}

// ---------------------------------------------------------------------------
// The compiles: each of the four box effects compiles its two techniques three
// more times after its own, one round a tier. The non-blending box with
// diffuse lighting also compiles Vostok's two regular alpha-blended passes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    Local(Tier),
    Vostok,
}

impl Round {
    fn next(self, effect: ProbeEffect) -> Option<Round> {
        match self {
            Round::Local(Tier::Light) if effect == ProbeEffect::P1001 => Some(Round::Vostok),
            Round::Local(tier) => tier.next().map(Round::Local),
            Round::Vostok => None,
        }
    }

    fn pixel_shader(self) -> &'static CStr {
        match self {
            Round::Local(tier) => tier.pixel_shader(),
            Round::Vostok => c"environment_probe_box_v011w",
        }
    }
}

/// Compiles at once: one per resource thread at most; past this many the
/// game stops (a round lost would leave an effect without its tiers).
const ROUNDS: usize = 64;

/// The compilers in a tier round, and which.
struct Rounds([Option<(CompilerId, Round)>; ROUNDS]);

impl Rounds {
    const fn new() -> Rounds {
        Rounds([None; ROUNDS])
    }

    fn current(&self, compiler: CompilerId) -> Option<Round> {
        self.0.iter().flatten().find(|(c, _)| *c == compiler).map(|(_, t)| *t)
    }

    /// The compile by `compiler` is at its end: the round to compile next, or
    /// None when the last is done.
    fn end(&mut self, compiler: CompilerId, effect: ProbeEffect) -> Option<Round> {
        match self.0.iter().position(|slot| matches!(slot, Some((c, _)) if *c == compiler)) {
            None => {
                let free = self.0.iter_mut().find(|slot| slot.is_none()).expect("fewer compiles at once than ROUNDS");
                *free = Some((compiler, Round::Local(Tier::FIRST)));
                Some(Round::Local(Tier::FIRST))
            }
            Some(i) => {
                let (_, round) = self.0[i].expect("a round");
                let next = round.next(effect);
                self.0[i] = next.map(|t| (compiler, t));
                next
            }
        }
    }
}

static ROUNDS_NOW: Lock<Rounds> = Lock::new(Rounds::new());

fn round(ctx: &Context<'_>, site: CompileSite) -> Option<Round> {
    let compiler = probe_tiers::compiler_id(ctx, site);
    ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.current(compiler))
}

fn begin_pass(ctx: &mut Context<'_>, effect: ProbeEffect, side: Side) -> Flow<NoExit> {
    if let Some(pass) = round(ctx, CompileSite::Pass(effect, side)) {
        probe_tiers::set_pixel_shader(ctx, effect, side, pass.pixel_shader());
    }
    Flow::Continue
}

fn blend(ctx: &mut Context<'_>, effect: ProbeEffect, side: Side) -> Flow<NoExit> {
    if let Some(Round::Local(tier)) = round(ctx, CompileSite::Blend(effect, side)) {
        probe_tiers::set_blend(ctx, effect, side, tier.blend());
    }
    Flow::Continue
}

fn texture(ctx: &mut Context<'_>, effect: ProbeEffect, side: Side) -> Flow<NoExit> {
    if let Some(Round::Local(_)) = round(ctx, CompileSite::Texture(effect, side)) {
        probe_tiers::bind_texture(ctx, effect, side, WEIGHTS_SLOT, WEIGHTS_TARGET);
    }
    Flow::Continue
}

/// True: back to technique 0's start for the next round.
fn compiled(ctx: &mut Context<'_>, effect: ProbeEffect) -> bool {
    let compiler = probe_tiers::compiler_id(ctx, CompileSite::End(effect));
    ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.end(compiler, effect)).is_some()
}

macro_rules! effect_hooks {
    ($($effect:ident: $p0:ident, $p1:ident, $b0:ident, $b1:ident, $t0:ident, $t1:ident, $end:ident, $exit:ident;)*) => {$(
        pub fn $p0(ctx: &mut Context<'_>) -> Flow<NoExit> {
            begin_pass(ctx, ProbeEffect::$effect, Side::Front)
        }
        pub fn $p1(ctx: &mut Context<'_>) -> Flow<NoExit> {
            begin_pass(ctx, ProbeEffect::$effect, Side::Back)
        }
        pub fn $b0(ctx: &mut Context<'_>) -> Flow<NoExit> {
            blend(ctx, ProbeEffect::$effect, Side::Front)
        }
        pub fn $b1(ctx: &mut Context<'_>) -> Flow<NoExit> {
            blend(ctx, ProbeEffect::$effect, Side::Back)
        }
        pub fn $t0(ctx: &mut Context<'_>) -> Flow<NoExit> {
            texture(ctx, ProbeEffect::$effect, Side::Front)
        }
        pub fn $t1(ctx: &mut Context<'_>) -> Flow<NoExit> {
            texture(ctx, ProbeEffect::$effect, Side::Back)
        }
        pub fn $end(ctx: &mut Context<'_>) -> Flow<vostok::$exit> {
            if compiled(ctx, ProbeEffect::$effect) { Flow::Exit(vostok::$exit::Technique) } else { Flow::Continue }
        }
    )*};
}

effect_hooks! {
    P1000: on_pass0_1000, on_pass1_1000, on_blend0_1000, on_blend1_1000, on_texture0_1000, on_texture1_1000, on_compiled_1000, ProbeTiersOnCompiled1000Exit;
    P1010: on_pass0_1010, on_pass1_1010, on_blend0_1010, on_blend1_1010, on_texture0_1010, on_texture1_1010, on_compiled_1010, ProbeTiersOnCompiled1010Exit;
    P1001: on_pass0_1001, on_pass1_1001, on_blend0_1001, on_blend1_1001, on_texture0_1001, on_texture1_1001, on_compiled_1001, ProbeTiersOnCompiled1001Exit;
    P1011: on_pass0_1011, on_pass1_1011, on_blend0_1011, on_blend1_1011, on_texture0_1011, on_texture1_1011, on_compiled_1011, ProbeTiersOnCompiled1011Exit;
}

// ---------------------------------------------------------------------------
// The draw.

/// The probe loop of the frame being drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Draw {
    /// The two passes of one alpha probe, with the original geometry and blend.
    Vostok,
    /// The globals, every probe of a scene without local ones.
    Native,
    /// The tier `group`, from the sorted list's probe number `first` to the
    /// group's last, the run `tier`; `targets` the loop's own, bound again
    /// after the weights.
    Tiers { tier: Tier, group: Group, first: u32, targets: Targets },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DrawEvent {
    Vostok,
    VostokDone,
    /// A native probe has no targets to save.
    Global { index: u32 },
    Probe { index: u32, group: Group, targets: Targets },
    /// The loop drew its probe number `index`; `next` the group of the probe
    /// after it, None at the list's last.
    Done { index: u32, next: Option<Group> },
}

/// What the draw does on a transition.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    None,
    /// The first local probe: rt 32 cleared to 1 and bound alone.
    StartWeights,
    /// After the weights: the loop's targets again, the loop back to the
    /// first local probe.
    EndWeights { first: u32, targets: Targets },
    /// Back to the first local probe.
    Rewind { first: u32 },
    /// The local tier's last run done and the detail tier next: rt 32
    /// cleared to 1 and bound alone for its weights, the loop going on.
    NextGroup,
    /// The last run done: rt 32 cleared to 1 again, the loop's targets bound.
    Finish { targets: Targets },
}

impl Draw {
    fn step(self, event: DrawEvent) -> (Draw, Action) {
        match (self, event) {
            (Draw::Native, DrawEvent::Vostok) => (Draw::Vostok, Action::None),
            (Draw::Vostok, DrawEvent::VostokDone) => (Draw::Native, Action::None),
            (_, DrawEvent::VostokDone) => panic!("no alpha probe in progress"),
            (Draw::Vostok, _) | (Draw::Tiers { .. }, DrawEvent::Vostok) => panic!("a probe draw is already in progress"),
            (Draw::Native, DrawEvent::Global { .. }) => (Draw::Native, Action::None),
            (Draw::Native, DrawEvent::Probe { index, group, targets }) => {
                (Draw::Tiers { tier: Tier::FIRST, group, first: index, targets }, Action::StartWeights)
            }
            (Draw::Tiers { .. }, DrawEvent::Global { index }) => {
                panic!("probe_tiers: probe {index} of the sorted list is global after a local one")
            }
            (Draw::Tiers { group, .. }, DrawEvent::Probe { group: other, index, .. }) if other != group => {
                panic!("probe_tiers: probe {index} of the sorted list starts the {other:?} tier inside the {group:?} tier's run")
            }
            (tiers @ Draw::Tiers { .. }, DrawEvent::Probe { .. }) => (tiers, Action::None),
            (Draw::Native, DrawEvent::Done { index, .. }) => {
                panic!("probe_tiers: probe {index}'s loop end with no tier drawn (the gate passes it only in a tier)")
            }
            (tiers @ Draw::Tiers { group, .. }, DrawEvent::Done { next: Some(next), .. }) if next == group => (tiers, Action::None),
            (Draw::Tiers { tier, group, first, targets }, DrawEvent::Done { index, next }) => match (tier.next(), next) {
                (Some(run), _) => {
                    let action = match tier {
                        Tier::Weight => Action::EndWeights { first, targets },
                        Tier::Damp | Tier::Light => Action::Rewind { first },
                    };
                    (Draw::Tiers { tier: run, group, first, targets }, action)
                }
                (None, Some(next)) => (Draw::Tiers { tier: Tier::FIRST, group: next, first: index + 1, targets }, Action::NextGroup),
                (None, None) => (Draw::Native, Action::Finish { targets }),
            },
        }
    }

    /// The technique of a probe's pass (0 front, 1 back).
    fn technique(self, effect: u32, pass: u32) -> u32 {
        match self {
            Draw::Native => pass,
            // 8 * geometry + 4 * smart attenuation + 2 * blend + diffuse.
            // The sphere compiles one extra pair, the box follows the three tiers.
            Draw::Vostok => match effect {
                1 => 2 + pass,
                9 => 8 + pass,
                _ => pass,
            },
            Draw::Tiers { tier, .. } => tier.technique(pass),
        }
    }
}

impl vostok::GateState for Draw {
    const INACTIVE: Self = Self::Native;
}

/// env_probes.next: the loop at a probe.
pub fn on_probe(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let scene = render_stage::drawn_scene(ctx, StageSite::ProbeNext);
    if crate::v011w_render::uses_alpha_lighting(ctx, scene) {
        DRAW.transition(ctx.thread(), |draw| draw.step(DrawEvent::Vostok));
        return Flow::Continue;
    }
    let probe = probe_tiers::probe_at_next(ctx);
    let index = probe.index;
    let event = match Group::of_probe(probe.marker, probe.radius) {
        None => DrawEvent::Global { index },
        Some(group) => DrawEvent::Probe { index, group, targets: probe_tiers::bound_targets() },
    };
    let action = DRAW.transition(ctx.thread(), |draw| draw.step(event));
    if action == Action::StartWeights {
        probe_tiers::clear_ambient_surfaces(ctx, LoopSite::Next);
        probe_tiers::bind_targets(probe_tiers::ambient_lights_target(ctx, LoopSite::Next));
    }
    Flow::Continue
}

/// env_probes.technique: a local probe's pass draws with its run's technique.
pub fn on_technique(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let draw = DRAW.read(ctx.thread());
    let index = probe_tiers::effect_index(ctx);
    if let Draw::Tiers { .. } = draw {
        let probe = probe_tiers::probe_at_technique(ctx);
        if ProbeEffect::of_index(index).is_none() {
            panic!(
                "probe_tiers: the local probe {:#x} (number {} of the sorted list, radius bits {:#x}) draws with effect {} of 16 (8 geometry + 4 smart_attenuation + 2 blend + affect_diffuse), which has no tiers: a 0.69d local probe is a box without smart attenuation",
                probe.address, probe.index, probe.radius.to_bits(), index
            );
        }
        let radii = probe_tiers::radii_at_technique(ctx);
        let Some(constants) = TierConstants::of(radii) else {
            panic!(
                "probe_tiers: the tiered probe {:#x} (number {} of the sorted list) has radius bits {:#x} (tie-breaker {:#x}, inner {:#x}): no falloff the 0.69d converter writes",
                probe.address,
                probe.index,
                radii.radius.to_bits(),
                radii.tie.to_bits(),
                radii.inner.to_bits()
            );
        };
        probe_tiers::send_light_range_and_inner_radius(ctx, constants.light_range(), constants.inner_radius());
    }
    let pass = probe_tiers::pass_at(ctx);
    probe_tiers::set_technique(ctx, draw.technique(index, pass));
    Flow::Continue
}

/// env_probes.done: after a probe's passes; at its tier's last probe, the
/// next run, or the next tier.
pub fn on_probe_done(ctx: &mut Context<'_>) -> Flow<vostok::ProbeTiersOnProbeDoneExit> {
    let event = match DRAW.read(ctx.thread()) {
        Draw::Native => unreachable!("probe_tiers: env_probes.done passes the gate only while a probe draw runs"),
        Draw::Vostok => DrawEvent::VostokDone,
        Draw::Tiers { .. } => {
            let at = probe_tiers::done_at(ctx);
            DrawEvent::Done { index: at.index, next: at.next_radius.map(Group::of) }
        }
    };
    let action = DRAW.transition(ctx.thread(), |draw| draw.step(event));
    match action {
        Action::None | Action::StartWeights => Flow::Continue,
        Action::NextGroup => {
            probe_tiers::clear_ambient_surfaces(ctx, LoopSite::Done);
            probe_tiers::bind_targets(probe_tiers::ambient_lights_target(ctx, LoopSite::Done));
            Flow::Continue
        }
        Action::EndWeights { first, targets } => {
            probe_tiers::bind_targets(targets);
            probe_tiers::rewind(ctx, first);
            Flow::Exit(vostok::ProbeTiersOnProbeDoneExit::Again)
        }
        Action::Rewind { first } => {
            probe_tiers::rewind(ctx, first);
            Flow::Exit(vostok::ProbeTiersOnProbeDoneExit::Again)
        }
        Action::Finish { targets } => {
            probe_tiers::clear_ambient_surfaces(ctx, LoopSite::Done);
            probe_tiers::bind_targets(targets);
            Flow::Continue
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn compiler(n: u32) -> CompilerId {
        CompilerId::for_test(n)
    }

    #[test]
    fn only_the_diffuse_box_compiles_an_alpha_pair_after_the_local_tiers() {
        let mut rounds = Rounds::new();
        let (a, b) = (compiler(1), compiler(2));
        for tier in [Tier::Weight, Tier::Damp, Tier::Light] {
            for (id, effect) in [(a, ProbeEffect::P1001), (b, ProbeEffect::P1011)] {
                assert_eq!(rounds.end(id, effect), Some(Round::Local(tier)));
                assert_eq!(rounds.current(id), Some(Round::Local(tier)));
            }
        }
        assert_eq!(rounds.end(a, ProbeEffect::P1001), Some(Round::Vostok));
        assert_eq!(rounds.end(b, ProbeEffect::P1011), None);
        assert_eq!(rounds.current(a), Some(Round::Vostok));
        assert_eq!(rounds.end(a, ProbeEffect::P1001), None);
        assert_eq!(rounds.current(a), None);
    }

    #[test]
    fn alpha_probes_use_one_pair_and_leave_the_next_probe_native() {
        let (draw, action) = Draw::Native.step(DrawEvent::Vostok);
        assert_eq!(action, Action::None);
        assert_eq!([0, 1].map(|p| draw.technique(1, p)), [2, 3]);
        assert_eq!([0, 1].map(|p| draw.technique(9, p)), [8, 9]);
        assert_eq!(draw.step(DrawEvent::VostokDone), (Draw::Native, Action::None));
    }

    #[test]
    fn the_runs_use_their_own_techniques() {
        assert_eq!([0, 1].map(|p| Tier::Weight.technique(p)), [2, 3]);
        assert_eq!([0, 1].map(|p| Tier::Damp.technique(p)), [4, 5]);
        assert_eq!([0, 1].map(|p| Tier::Light.technique(p)), [6, 7]);
        assert_eq!(Draw::Native.technique(9, 1), 1);
    }

    const LOCAL: Option<Group> = Some(Group::Local);
    const DETAIL: Option<Group> = Some(Group::Detail);

    fn probe(index: u32, group: Option<Group>, targets: Targets) -> DrawEvent {
        match group {
            Some(group) => DrawEvent::Probe { index, group, targets },
            None => DrawEvent::Global { index },
        }
    }

    fn done(index: u32, next: Option<Group>) -> DrawEvent {
        DrawEvent::Done { index, next }
    }

    /// A radius as the converter writes it (f32, `tiered_probe_radius`).
    fn converter_radius(detail: bool, rank: u32, code: u32) -> f32 {
        let base = if detail { 1024.0 } else { 0.0 };
        -(base + 1.0 + rank as f32 + (code as f32 + 0.5) / 1024.0)
    }

    /// The render probe's radii as set_properties makes them (single precision).
    fn radii(radius: f32, side_width: f32, tie: f32) -> ProbeRadii {
        ProbeRadii { radius: radius + tie, inner: (radius - side_width) + tie, tie }
    }

    #[test]
    fn every_code_the_converter_writes_reaches_the_programs_whatever_the_tie() {
        for detail in [false, true] {
            for rank in [0, 1, 17, 100, 255, 511] {
                for shape in 0..3 {
                    for gradient in 0..2 {
                        for twentieths in 1..128 {
                            let code = shape + 4 * gradient + 8 * twentieths;
                            let radius = converter_radius(detail, rank, code);
                            for tie in [0.0, 1e-7, 0.0189, 0.05, 0.0923, 0.099_999] {
                                for side_width in [0.0, 0.2, 0.3, 0.5, 2.0] {
                                    let constants = TierConstants::of(radii(radius, side_width, tie)).expect("a converter's falloff");
                                    assert_eq!(constants.light_range(), code as f32, "{radius} {tie}");
                                    assert!((constants.inner_radius() - side_width).abs() < 5e-4, "{radius} {tie} {side_width}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn school_s_probes_keep_their_falloff() {
        // projects/v069d_level_02: insidefloor2_3(7) (detail, gradient, power 1), floor3_2(18)
        // (detail, gradient, power 2), yard_podval_center (local sphere, power 6, side width 2)
        let falloff = |radius: f32, tie: f32| TierConstants::of(radii(radius, 0.2, tie)).map(|c| c.falloff);
        assert_eq!(falloff(-1_087.160_6, 0.0326), Some(Falloff { shape: Shape::Box, gradient: true, twentieths: 20 }));
        assert_eq!(falloff(-1_102.316_9, 0.006), Some(Falloff { shape: Shape::Box, gradient: true, twentieths: 40 }));
        assert_eq!(falloff(-72.939_94, 0.0858), Some(Falloff { shape: Shape::Sphere, gradient: false, twentieths: 120 }));
    }

    #[test]
    fn a_radius_no_converter_writes_is_refused() {
        // shape 3, power 0, above -1, the 0.69d lobby's way of rev 74 (-(shape + 0.25 + ...)) of a power 0
        assert_eq!(TierConstants::of(radii(converter_radius(false, 3, 3 + 8 * 20), 0.2, 0.01)), None);
        assert_eq!(TierConstants::of(radii(converter_radius(false, 3, 4), 0.2, 0.01)), None);
        assert_eq!(TierConstants::of(radii(-0.4, 0.2, 0.01)), None);
        assert_eq!(TierConstants::of(radii(-1.0 - 0.1 / 1024.0, 0.2, 0.0)), None);
        // a side width below 0
        assert_eq!(TierConstants::of(ProbeRadii { radius: -20.157, inner: -19.9, tie: 0.0 }), None);
    }

    #[test]
    fn only_a_069d_scenes_probes_below_0_are_local() {
        assert!(is_local(33001.0, -1.4));
        assert!(is_local(33100.0, -2.3));
        // stock level_07's indoor(28), radius -0.4, in a native scene
        assert!(!is_local(30.0, -0.4));
        assert!(!is_local(0.0, -0.4));
        // the 0.21 ports' and London's markers
        assert!(!is_local(-32281.0, -1.4));
        assert!(!is_local(32909.0, -1.4));
        assert!(!is_local(33001.0, 3.0));
        assert!(!is_local(33001.5, -1.4));
    }

    #[test]
    fn a_radius_below_minus_1024_is_a_detail_probe() {
        // the converter's: -(1024 detail + 1 + K + (c + 0.5) / 1024), with the tie-breaker (0 to 0.1) added
        assert_eq!(Group::of_probe(33002.0, -(17.0 + 0.4)), LOCAL);
        assert_eq!(Group::of_probe(33002.0, -(1024.0 + 19.0 + 0.3)), DETAIL);
        assert_eq!(Group::of_probe(33002.0, -(1024.0 + 0.26)), DETAIL);
        assert_eq!(Group::of_probe(30.0, -(1024.0 + 19.0 + 0.3)), None);
        assert_eq!(Group::of_probe(33002.0, 5.0), None);
    }

    #[test]
    fn a_scene_without_local_probes_draws_natively() {
        let targets = Targets::for_test([31, 34, 0, 0]);
        let mut draw = Draw::Native;
        for i in 0..3 {
            let (next, action) = draw.step(probe(i, None, targets));
            assert_eq!((next, action), (Draw::Native, Action::None));
            draw = next;
        }
        assert_eq!(draw.technique(9, 0), 0);
    }

    #[test]
    fn the_local_probes_run_three_times_then_the_draw_is_native() {
        let targets = Targets::for_test([31, 34, 0, 0]);
        let (draw, action) = Draw::Native.step(probe(2, LOCAL, targets));
        assert_eq!(action, Action::StartWeights);
        assert_eq!(draw.technique(9, 0), 2);
        let (draw, action) = draw.step(done(2, LOCAL));
        assert_eq!(action, Action::None);
        let (draw, action) = draw.step(probe(3, LOCAL, targets));
        assert_eq!(action, Action::None);
        let (draw, action) = draw.step(done(3, None));
        assert_eq!(action, Action::EndWeights { first: 2, targets });
        assert_eq!(draw.technique(9, 1), 5);
        let (draw, action) = draw.step(done(3, None));
        assert_eq!(action, Action::Rewind { first: 2 });
        assert_eq!(draw.technique(9, 0), 6);
        let (draw, action) = draw.step(done(3, None));
        assert_eq!((draw, action), (Draw::Native, Action::Finish { targets }));
    }

    #[test]
    fn the_detail_probes_run_three_times_after_the_local_ones() {
        let targets = Targets::for_test([31, 34, 0, 0]);
        let (draw, action) = Draw::Native.step(probe(1, LOCAL, targets));
        assert_eq!(action, Action::StartWeights);
        // the local tier's last (2) has a detail probe after it: each run goes back to 1
        let (draw, _) = draw.step(probe(2, LOCAL, targets));
        let (draw, action) = draw.step(done(2, DETAIL));
        assert_eq!(action, Action::EndWeights { first: 1, targets });
        let (draw, action) = draw.step(done(2, DETAIL));
        assert_eq!(action, Action::Rewind { first: 1 });
        assert_eq!(draw.technique(9, 0), 6);
        // after the local tier's light, the detail tier's weights from 3 on
        let (draw, action) = draw.step(done(2, DETAIL));
        assert_eq!(action, Action::NextGroup);
        assert_eq!(draw, Draw::Tiers { tier: Tier::Weight, group: Group::Detail, first: 3, targets });
        let (draw, action) = draw.step(probe(3, DETAIL, targets));
        assert_eq!(action, Action::None);
        let (draw, action) = draw.step(done(3, DETAIL));
        assert_eq!(action, Action::None);
        let (draw, _) = draw.step(probe(4, DETAIL, targets));
        let (draw, action) = draw.step(done(4, None));
        assert_eq!(action, Action::EndWeights { first: 3, targets });
        let (draw, action) = draw.step(done(4, None));
        assert_eq!(action, Action::Rewind { first: 3 });
        let (draw, action) = draw.step(done(4, None));
        assert_eq!((draw, action), (Draw::Native, Action::Finish { targets }));
    }

    #[test]
    fn a_scene_with_detail_probes_only_runs_them_alone() {
        let targets = Targets::for_test([31, 34, 0, 0]);
        let (draw, action) = Draw::Native.step(probe(4, DETAIL, targets));
        assert_eq!(action, Action::StartWeights);
        assert_eq!(draw, Draw::Tiers { tier: Tier::Weight, group: Group::Detail, first: 4, targets });
        let (draw, _) = draw.step(done(4, None));
        let (draw, _) = draw.step(done(4, None));
        assert_eq!(draw.step(done(4, None)), (Draw::Native, Action::Finish { targets }));
    }

    #[test]
    #[should_panic(expected = "starts the Local tier inside the Detail")]
    fn a_local_probe_after_a_detail_one_stops() {
        let targets = Targets::for_test([31, 34, 0, 0]);
        let (draw, _) = Draw::Native.step(probe(0, DETAIL, targets));
        let _ = draw.step(probe(1, LOCAL, targets));
    }

    #[test]
    #[should_panic(expected = "global after a local one")]
    fn a_global_probe_after_a_local_one_stops() {
        let targets = Targets::for_test([31, 34, 0, 0]);
        let (draw, _) = Draw::Native.step(probe(0, LOCAL, targets));
        let _ = draw.step(probe(1, None, targets));
    }
}

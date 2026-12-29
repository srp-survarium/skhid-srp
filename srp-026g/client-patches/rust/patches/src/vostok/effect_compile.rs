//! Effect compiles (patch 130, docs/notes/client_patch.md section 3.82): the
//! compiler a technique block runs with, the names a pass is made of, and a
//! material effect's config. Every field is fields_026g.tsv's, every site
//! sites_026g.tsv's.
//!
//! An effect compiles twice (0.10b effect_cook.cpp): once caching (the
//! compiler's +61F4Ch set: begin_pass only records the shaders it names), then
//! building, with the same inputs, on whichever resource thread cooks it. A
//! name given to begin_pass or set_texture is read there and kept by name
//! (the resource registries are keyed by it): one of our static strings
//! lives as long as the arena, the process.

use core::ffi::CStr;
use core::num::NonZeroU32;

use super::config::{ConfigTable, ConfigValue};
use super::context::{Context, Reg};
use crate::raw;

/// An effect_compiler as an id: compared, never read through. One compiles
/// one effect at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompilerId(NonZeroU32);

impl CompilerId {
    pub(in crate::vostok) fn of(id: NonZeroU32) -> CompilerId {
        CompilerId(id)
    }
}

/// A compiler between an effect's end and its second end: compiling the
/// twins `T` names (patches 130 and 350: an effect compiles its techniques
/// again, with a name changed, after its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Round<T> {
    compiler: CompilerId,
    twins: T,
}

/// What a compile does at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Compile the twins: back to the techniques' start.
    Twins,
    /// Return, the twins compiled.
    Return,
}

/// Compiles at once: one per resource thread at most; past this many the
/// game stops (a round lost would leave an effect without its twin).
pub const ROUNDS: usize = 64;

/// The compilers compiling twins.
pub struct Rounds<T>([Option<Round<T>>; ROUNDS]);

impl<T: Copy + Eq + core::fmt::Debug> Default for Rounds<T> {
    fn default() -> Rounds<T> {
        Rounds::new()
    }
}

impl<T: Copy + Eq + core::fmt::Debug> Rounds<T> {
    pub const fn new() -> Rounds<T> {
        Rounds([None; ROUNDS])
    }

    fn find(&self, compiler: CompilerId) -> Option<(usize, Round<T>)> {
        self.0.iter().enumerate().find_map(|(i, slot)| slot.filter(|round| round.compiler == compiler).map(|round| (i, round)))
    }

    /// The compile of `twins`'s effect by `compiler` is at its end.
    pub fn end(&mut self, compiler: CompilerId, twins: T) -> End {
        self.end_rounds(compiler, twins, |round| {
            assert_eq!(round, twins, "a compiler compiles one effect at a time");
            None
        })
    }

    /// The compile by `compiler` of an effect with several rounds of twins
    /// is at its end: `first` after its own techniques, then each round's
    /// `next`, until there is none.
    pub fn end_rounds(&mut self, compiler: CompilerId, first: T, next: impl Fn(T) -> Option<T>) -> End {
        match self.find(compiler) {
            None => {
                let free = self.0.iter_mut().find(|slot| slot.is_none()).expect("fewer compiles at once than ROUNDS");
                *free = Some(Round { compiler, twins: first });
                End::Twins
            }
            Some((i, round)) => {
                self.0[i] = next(round.twins).map(|twins| Round { compiler, twins });
                if self.0[i].is_some() { End::Twins } else { End::Return }
            }
        }
    }

    /// The twins `compiler` compiles now, if any.
    pub fn twins(&self, compiler: CompilerId) -> Option<T> {
        self.find(compiler).map(|(_, round)| round.twins)
    }
}

/// The compile sites whose EBX is the compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileSite {
    FxaaPass,
    FxaaTextures,
    FxaaEnd,
    ReflectionTrace,
    ReflectionCompose,
    ReflectionInputs,
    ReflectionEnd,
    ReflectionMaskPass,
    ReflectionMaskEnd,
    ReflectionAfterMask,
    ReflectionTracePass,
    ReflectionAfterTrace,
    ReflectionResolvePass,
    ReflectionAfterResolve,
    BloomGather,
    BloomGatherInputs,
    BloomAfterGather,
    BloomFlare,
    BloomFlareInputs,
    BloomCombine,
    BloomCompiled,
    MotionEnd,
    MotionPass,
    MotionAfterFirst,
    MotionFrame,
    SphereEnd,
    SphereFront,
    SphereBack,
    /// `wet_surface.compiled`: effect_wet_surface::compile's epilogue.
    WetSurfaceEnd,
    /// `wet_surface.begin_pass`: its technique 0's begin_pass.
    WetSurfacePass,
    /// `wet_surface.flow_textures`: its technique 0's four engine textures.
    WetSurfaceTextures,
    /// `rain.compiled`: effect_rain::compile's epilogue.
    RainEnd,
    /// `rain.drop_texture`: its technique 1's t_rain_drop.
    RainDropTexture,
    /// `water.normal_texture`: the forward water's t_normal_map.
    WaterTexture,
    /// `water.family`: its pass's family chosen.
    WaterFamily,
    /// `water.compiled`: effect_fstage_simpe_water_materials::compile's epilogue.
    WaterEnd,
    /// `scattering.compiled`: effect_atmospheric_scattering::compile's epilogue.
    ScatteringEnd,
    /// `scattering.tables_pass`: its technique 0's begin_pass.
    ScatteringTablesPass,
    /// `scattering.sky_pass`: its technique 1's begin_pass.
    ScatteringSkyPass,
    /// effect_aberration_and_sharpen<1,0,0>, before begin_pass and after end_technique.
    AberrationPass,
    AberrationEnd,
    /// `post_blend_<ab>.compiled`: effect_complex_post_process_blend<a,b>::compile's epilogue.
    PostBlend00End,
    LuminanceReduce,
    LuminanceReduced,
    LuminanceCompiled,
    PostBlend10End,
    PostBlend11End,
    /// `post_blend_<ab>.pass`: its one technique's begin_pass.
    PostBlend00Pass,
    PostBlend10Pass,
    PostBlend11Pass,
    /// `post_blend_<ab>.grain`: the open pass before t_frame_color.
    PostBlend00Grain,
    PostBlend10Grain,
    PostBlend11Grain,
    /// `skylight.compiled`: effect_skylight::compile's epilogue.
    SkylightEnd,
    /// `skylight.pass_<n>`: its technique n's begin_pass.
    SkylightPass0,
    SkylightPass1,
    /// `copy.compiled`: effect_copy_image::compile's epilogue.
    CopyEnd,
    /// `copy.pass_0`: its technique 0's (the gamma copy's) begin_pass.
    CopyPass0,
    /// `god_rays.compiled`: effect_god_rays::compile's epilogue.
    GodRaysEnd,
    /// `god_rays.pass_1`: its technique 1's (the rays') begin_pass.
    GodRaysPass1,
    /// `clouds_<ab>.compiled`: effect_atmosphere_clouds<a,b>::compile's ret.
    CloudsEnd(CloudEffect),
    /// `clouds_<ab>.pass_<n>`: its technique n's begin_pass.
    CloudsPass(CloudEffect, CloudPass),
    /// `composition_<abc>.compiled`: the composition effect's epilogue.
    CompositionEnd(Composition),
    /// `composition_<abc>.begin_pass`: its technique's begin_pass.
    CompositionPass(Composition),
    /// `composition_<abc>.sun_shadow`: its t_sun_shadow_and_scattering.
    CompositionSunShadow(Composition),
}

/// effect_atmosphere_clouds's four instances, `<a,b>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudEffect {
    C00,
    C10,
    C01,
    C11,
}

/// Its two cloud techniques (the third lights them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudPass {
    /// Technique 0: alpha blended.
    AlphaBlend,
    /// Technique 1: modulating.
    Modulate,
}

/// One of stage_composition's eight effects, effect_composition<a,b,c>
/// (0x1A9330..0x1AA590, one compile each, the same code at the same offsets
/// but for the configuration's bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Composition {
    C000,
    C100,
    C010,
    C110,
    C001,
    C101,
    C011,
    C111,
}

fn compiler(ctx: &Context<'_>, site: CompileSite) -> raw::EffectCompiler {
    // SAFETY: the context is the site's own; EBX (ESI in FXAA, bloom and post blends'
    // compiles; at a cloud compile's ret its first argument, ESP+4) is the
    // compile's effect_compiler there (each compile loads it from its first argument,
    // 0x1CE10A, 0x1D3B9A), alive while its compile runs.
    unsafe {
        match site {
            CompileSite::WetSurfaceEnd => raw::site::wet_surface_compiled::compiler(ctx),
            CompileSite::WetSurfacePass => raw::site::wet_surface_begin_pass::compiler(ctx),
            CompileSite::WetSurfaceTextures => raw::site::wet_surface_flow_textures::compiler(ctx),
            CompileSite::RainEnd => raw::site::rain_compiled::compiler(ctx),
            CompileSite::RainDropTexture => raw::site::rain_drop_texture::compiler(ctx),
            CompileSite::WaterTexture => raw::site::water_normal_texture::compiler(ctx),
            CompileSite::WaterFamily => raw::site::water_family::compiler(ctx),
            CompileSite::WaterEnd => raw::site::water_compiled::compiler(ctx),
            CompileSite::ScatteringEnd => raw::site::scattering_compiled::compiler(ctx),
            CompileSite::ScatteringTablesPass => raw::site::scattering_tables_pass::compiler(ctx),
            CompileSite::ScatteringSkyPass => raw::site::scattering_sky_pass::compiler(ctx),
            CompileSite::MotionFrame => raw::site::motion_blur_frame::compiler(ctx),
            CompileSite::FxaaPass => raw::site::fxaa_pass::compiler(ctx),
            CompileSite::FxaaTextures => raw::site::fxaa_textures::compiler(ctx),
            CompileSite::FxaaEnd => raw::site::fxaa_compiled::compiler(ctx),
            CompileSite::ReflectionTrace => raw::site::reflection_trace_inputs::compiler(ctx),
            CompileSite::ReflectionCompose => raw::site::reflection_compose::compiler(ctx),
            CompileSite::ReflectionInputs => raw::site::reflection_compose_inputs::compiler(ctx),
            CompileSite::ReflectionEnd => raw::site::reflection_compiled::compiler(ctx),
            CompileSite::ReflectionMaskPass => raw::site::reflection_mask::compiler(ctx),
            CompileSite::ReflectionMaskEnd => raw::site::reflection_mask_compiled::compiler(ctx),
            CompileSite::ReflectionAfterMask => raw::site::reflection_after_mask::compiler(ctx),
            CompileSite::ReflectionTracePass => raw::site::reflection_trace::compiler(ctx),
            CompileSite::ReflectionAfterTrace => raw::site::reflection_after_trace::compiler(ctx),
            CompileSite::ReflectionResolvePass => raw::site::reflection_resolve::compiler(ctx),
            CompileSite::ReflectionAfterResolve => raw::site::reflection_after_resolve::compiler(ctx),
            CompileSite::BloomGather => raw::site::bloom_gather::compiler(ctx),
            CompileSite::BloomAfterGather => raw::site::bloom_after_gather::compiler(ctx),
            CompileSite::BloomGatherInputs => raw::site::bloom_gather_inputs::compiler(ctx),
            CompileSite::BloomFlare => raw::site::bloom_flare::compiler(ctx),
            CompileSite::BloomFlareInputs => raw::site::bloom_flare_inputs::compiler(ctx),
            CompileSite::BloomCombine => raw::site::bloom_combine::compiler(ctx),
            CompileSite::BloomCompiled => raw::site::bloom_compiled::compiler(ctx),
            CompileSite::MotionEnd => raw::site::motion_blur_compiled::compiler(ctx),
            CompileSite::MotionPass => raw::site::motion_blur_pass_0::compiler(ctx),
            CompileSite::MotionAfterFirst => raw::site::motion_blur_after_first::compiler(ctx),
            CompileSite::SphereEnd => raw::site::probe_lighting_0001_compiled::compiler(ctx),
            CompileSite::SphereFront => raw::site::probe_lighting_0001_begin_pass0::compiler(ctx),
            CompileSite::SphereBack => raw::site::probe_lighting_0001_begin_pass1::compiler(ctx),
            CompileSite::AberrationPass => raw::site::aberration_pass::compiler(ctx),
            CompileSite::AberrationEnd => raw::site::aberration_compiled::compiler(ctx),
            CompileSite::LuminanceReduce => raw::site::luminance_reduce::compiler(ctx),
            CompileSite::LuminanceReduced => raw::site::luminance_reduced::compiler(ctx),
            CompileSite::LuminanceCompiled => raw::site::luminance_compiled::compiler(ctx),
            CompileSite::PostBlend00End => raw::site::post_blend_00_compiled::compiler(ctx),
            CompileSite::PostBlend10End => raw::site::post_blend_10_compiled::compiler(ctx),
            CompileSite::PostBlend11End => raw::site::post_blend_11_compiled::compiler(ctx),
            CompileSite::PostBlend00Pass => raw::site::post_blend_00_pass::compiler(ctx),
            CompileSite::PostBlend10Pass => raw::site::post_blend_10_pass::compiler(ctx),
            CompileSite::PostBlend11Pass => raw::site::post_blend_11_pass::compiler(ctx),
            CompileSite::PostBlend00Grain => raw::site::post_blend_00_grain::compiler(ctx),
            CompileSite::PostBlend10Grain => raw::site::post_blend_10_grain::compiler(ctx),
            CompileSite::PostBlend11Grain => raw::site::post_blend_11_grain::compiler(ctx),
            CompileSite::SkylightEnd => raw::site::skylight_compiled::compiler(ctx),
            CompileSite::SkylightPass0 => raw::site::skylight_pass_0::compiler(ctx),
            CompileSite::SkylightPass1 => raw::site::skylight_pass_1::compiler(ctx),
            CompileSite::CopyEnd => raw::site::copy_compiled::compiler(ctx),
            CompileSite::CopyPass0 => raw::site::copy_pass_0::compiler(ctx),
            CompileSite::GodRaysEnd => raw::site::god_rays_compiled::compiler(ctx),
            CompileSite::GodRaysPass1 => raw::site::god_rays_pass_1::compiler(ctx),
            CompileSite::CloudsEnd(effect) => match effect {
                CloudEffect::C00 => raw::site::clouds_00_compiled::frame(ctx),
                CloudEffect::C10 => raw::site::clouds_10_compiled::frame(ctx),
                CloudEffect::C01 => raw::site::clouds_01_compiled::frame(ctx),
                CloudEffect::C11 => raw::site::clouds_11_compiled::frame(ctx),
            }
            .and_then(|frame| frame.compiler()),
            CompileSite::CloudsPass(effect, pass) => match (effect, pass) {
                (CloudEffect::C00, CloudPass::AlphaBlend) => raw::site::clouds_00_pass_0::compiler(ctx),
                (CloudEffect::C00, CloudPass::Modulate) => raw::site::clouds_00_pass_1::compiler(ctx),
                (CloudEffect::C10, CloudPass::AlphaBlend) => raw::site::clouds_10_pass_0::compiler(ctx),
                (CloudEffect::C10, CloudPass::Modulate) => raw::site::clouds_10_pass_1::compiler(ctx),
                (CloudEffect::C01, CloudPass::AlphaBlend) => raw::site::clouds_01_pass_0::compiler(ctx),
                (CloudEffect::C01, CloudPass::Modulate) => raw::site::clouds_01_pass_1::compiler(ctx),
                (CloudEffect::C11, CloudPass::AlphaBlend) => raw::site::clouds_11_pass_0::compiler(ctx),
                (CloudEffect::C11, CloudPass::Modulate) => raw::site::clouds_11_pass_1::compiler(ctx),
            },
            CompileSite::CompositionEnd(composition) => composition_end_compiler(ctx, composition),
            CompileSite::CompositionPass(composition) => composition_pass_compiler(ctx, composition),
            CompileSite::CompositionSunShadow(composition) => composition_sun_shadow_compiler(ctx, composition),
        }
    }
    .expect("the compile's compiler")
}

/// # Safety
/// The context is the site's (`composition_<abc>.compiled`).
unsafe fn composition_end_compiler(ctx: &Context<'_>, composition: Composition) -> Option<raw::EffectCompiler> {
    use raw::site::*;
    unsafe {
        match composition {
            Composition::C000 => composition_000_compiled::compiler(ctx),
            Composition::C100 => composition_100_compiled::compiler(ctx),
            Composition::C010 => composition_010_compiled::compiler(ctx),
            Composition::C110 => composition_110_compiled::compiler(ctx),
            Composition::C001 => composition_001_compiled::compiler(ctx),
            Composition::C101 => composition_101_compiled::compiler(ctx),
            Composition::C011 => composition_011_compiled::compiler(ctx),
            Composition::C111 => composition_111_compiled::compiler(ctx),
        }
    }
}

/// # Safety
/// The context is the site's (`composition_<abc>.begin_pass`).
unsafe fn composition_pass_compiler(ctx: &Context<'_>, composition: Composition) -> Option<raw::EffectCompiler> {
    use raw::site::*;
    unsafe {
        match composition {
            Composition::C000 => composition_000_begin_pass::compiler(ctx),
            Composition::C100 => composition_100_begin_pass::compiler(ctx),
            Composition::C010 => composition_010_begin_pass::compiler(ctx),
            Composition::C110 => composition_110_begin_pass::compiler(ctx),
            Composition::C001 => composition_001_begin_pass::compiler(ctx),
            Composition::C101 => composition_101_begin_pass::compiler(ctx),
            Composition::C011 => composition_011_begin_pass::compiler(ctx),
            Composition::C111 => composition_111_begin_pass::compiler(ctx),
        }
    }
}

/// # Safety
/// The context is the site's (`composition_<abc>.sun_shadow`).
unsafe fn composition_sun_shadow_compiler(ctx: &Context<'_>, composition: Composition) -> Option<raw::EffectCompiler> {
    use raw::site::*;
    unsafe {
        match composition {
            Composition::C000 => composition_000_sun_shadow::compiler(ctx),
            Composition::C100 => composition_100_sun_shadow::compiler(ctx),
            Composition::C010 => composition_010_sun_shadow::compiler(ctx),
            Composition::C110 => composition_110_sun_shadow::compiler(ctx),
            Composition::C001 => composition_001_sun_shadow::compiler(ctx),
            Composition::C101 => composition_101_sun_shadow::compiler(ctx),
            Composition::C011 => composition_011_sun_shadow::compiler(ctx),
            Composition::C111 => composition_111_sun_shadow::compiler(ctx),
        }
    }
}

/// The compiler of the compile at `site`.
pub fn compiler_id(ctx: &Context<'_>, site: CompileSite) -> CompilerId {
    CompilerId(NonZeroU32::new(compiler(ctx, site).address()).expect("a handle is never 0"))
}

/// Which of its two compiles an effect is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Recording the shaders its passes name (begin_technique and the
    /// states skipped).
    Caching,
    /// Making the techniques.
    Building,
}

/// The compile pass of the compiler at `site`.
pub fn pass(ctx: &Context<'_>, site: CompileSite) -> Pass {
    // SAFETY: the compiler's cache byte (see `compiler`), the one every
    // technique block tests.
    if unsafe { compiler(ctx, site).caching().read() } == 0 { Pass::Building } else { Pass::Caching }
}

/// effect_rain's technique 1 starts with ESI 0 (0x1D3D34, its
/// configuration's zeros 0x1D3D44..0x1D3D5A); its epilogue has ESI as
/// set_alpha_blend's setup left it (1). Called before `rain.compiled`'s
/// `technique` exit.
pub fn enter_rain_technique(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Esi, 0);
}

/// The begin_pass sites a patch names its own pixel shader at: each is
/// while the pass's arguments are pushed, ESP the PS name's slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassSite {
    Fxaa,
    ReflectionMask,
    ReflectionTrace,
    ReflectionCompose,
    ReflectionResolve,
    LuminanceReduce,
    BloomGather,
    BloomFlare,
    BloomCombine,
    Motion,
    SphereFront,
    SphereBack,
    /// `wet_surface.begin_pass`: effect_wet_surface's technique 0.
    WetSurface,
    /// `scattering.tables_pass`: effect_atmospheric_scattering's technique 0.
    ScatteringTables,
    /// `scattering.sky_pass`: its technique 1.
    ScatteringSky,
    Aberration,
    /// `post_blend_<ab>.pass`: effect_complex_post_process_blend<a,b>'s technique.
    PostBlend00,
    PostBlend10,
    PostBlend11,
    /// `skylight.pass_<n>`: effect_skylight's technique n.
    Skylight0,
    Skylight1,
    /// `clouds_<ab>.pass_<n>`: effect_atmosphere_clouds<a,b>'s technique n.
    Clouds(CloudEffect, CloudPass),
    /// `copy.pass_0`: effect_copy_image's technique 0.
    Copy,
    /// `god_rays.pass_1`: effect_god_rays's technique 1.
    GodRays,
}

/// Makes `name` the pixel shader of the begin_pass at `site` (its pushed
/// argument; the VS and the configuration stay).
pub fn set_pixel_shader(ctx: &Context<'_>, site: PassSite, name: &'static CStr) {
    // SAFETY: the site's ESP: the PS name begin_pass's caller pushed (its
    // third argument once the gs name and the compiler follow), which only
    // begin_pass reads.
    unsafe {
        let frame = match site {
            PassSite::WetSurface => raw::site::wet_surface_begin_pass::frame(ctx),
            PassSite::ScatteringTables => raw::site::scattering_tables_pass::frame(ctx),
            PassSite::ScatteringSky => raw::site::scattering_sky_pass::frame(ctx),
            PassSite::Fxaa => raw::site::fxaa_pass::frame(ctx),
            PassSite::ReflectionMask => raw::site::reflection_mask::frame(ctx),
            PassSite::ReflectionTrace => raw::site::reflection_trace::frame(ctx),
            PassSite::ReflectionCompose => raw::site::reflection_compose::frame(ctx),
            PassSite::ReflectionResolve => raw::site::reflection_resolve::frame(ctx),
            PassSite::BloomGather => raw::site::bloom_gather::frame(ctx),
            PassSite::BloomFlare => raw::site::bloom_flare::frame(ctx),
            PassSite::BloomCombine => raw::site::bloom_combine::frame(ctx),
            PassSite::Motion => raw::site::motion_blur_pass_0::frame(ctx),
            PassSite::SphereFront => raw::site::probe_lighting_0001_begin_pass0::frame(ctx),
            PassSite::SphereBack => raw::site::probe_lighting_0001_begin_pass1::frame(ctx),
            PassSite::LuminanceReduce => raw::site::luminance_reduce::frame(ctx),
            PassSite::Aberration => raw::site::aberration_pass::frame(ctx),
            PassSite::PostBlend00 => raw::site::post_blend_00_pass::frame(ctx),
            PassSite::PostBlend10 => raw::site::post_blend_10_pass::frame(ctx),
            PassSite::PostBlend11 => raw::site::post_blend_11_pass::frame(ctx),
            PassSite::Skylight0 => raw::site::skylight_pass_0::frame(ctx),
            PassSite::Skylight1 => raw::site::skylight_pass_1::frame(ctx),
            PassSite::Copy => raw::site::copy_pass_0::frame(ctx),
            PassSite::GodRays => raw::site::god_rays_pass_1::frame(ctx),
            PassSite::Clouds(effect, pass) => match (effect, pass) {
                (CloudEffect::C00, CloudPass::AlphaBlend) => raw::site::clouds_00_pass_0::frame(ctx),
                (CloudEffect::C00, CloudPass::Modulate) => raw::site::clouds_00_pass_1::frame(ctx),
                (CloudEffect::C10, CloudPass::AlphaBlend) => raw::site::clouds_10_pass_0::frame(ctx),
                (CloudEffect::C10, CloudPass::Modulate) => raw::site::clouds_10_pass_1::frame(ctx),
                (CloudEffect::C01, CloudPass::AlphaBlend) => raw::site::clouds_01_pass_0::frame(ctx),
                (CloudEffect::C01, CloudPass::Modulate) => raw::site::clouds_01_pass_1::frame(ctx),
                (CloudEffect::C11, CloudPass::AlphaBlend) => raw::site::clouds_11_pass_0::frame(ctx),
                (CloudEffect::C11, CloudPass::Modulate) => raw::site::clouds_11_pass_1::frame(ctx),
            },
        };
        frame.expect("the site's ESP").set_pixel_shader(name.as_ptr().cast_mut().cast())
    }
}

/// Makes `name` the pixel shader of the composition technique's begin_pass
/// at `composition_<abc>.begin_pass` (its pushed argument; the VS, also
/// `composition`, and the configuration stay).
pub fn set_composition_pixel_shader(ctx: &Context<'_>, composition: Composition, name: &'static CStr) {
    use raw::site::*;
    // SAFETY: the site's ESP: the PS name begin_pass's caller pushed (0x1A939D
    // in effect_composition<0,0,0>, the same offset in each), which only
    // begin_pass reads.
    unsafe {
        let frame = match composition {
            Composition::C000 => composition_000_begin_pass::frame(ctx),
            Composition::C100 => composition_100_begin_pass::frame(ctx),
            Composition::C010 => composition_010_begin_pass::frame(ctx),
            Composition::C110 => composition_110_begin_pass::frame(ctx),
            Composition::C001 => composition_001_begin_pass::frame(ctx),
            Composition::C101 => composition_101_begin_pass::frame(ctx),
            Composition::C011 => composition_011_begin_pass::frame(ctx),
            Composition::C111 => composition_111_begin_pass::frame(ctx),
        };
        frame.expect("the site's ESP").set_pixel_shader(name.as_ptr().cast_mut().cast())
    }
}

/// Binds the composition's sun shadow under `slot` where its block at
/// `composition_<abc>.sun_shadow` binds it as t_sun_shadow_and_scattering:
/// the game's set_texture (0x3D98B0) with the block's arguments (its pushes:
/// ESI, 1.0, ESI, -1, ESI, $user$sun_shadow_and_scattering, the slot, the
/// compiler; ESI 0 there), the slot ours. The caller takes the site's `bound`
/// exit, which skips the block.
pub fn bind_composition_sun_shadow(ctx: &Context<'_>, composition: Composition, slot: &'static CStr) {
    let compiler = compiler(ctx, CompileSite::CompositionSunShadow(composition));
    let esi = ctx.reg(Reg::Esi);
    // SAFETY: set_texture (stdcall, its eight arguments on the stack), on the
    // compile's own thread and compiler, in the place of the game's call; it
    // reads the two names (ours and the game's own render target's, static)
    // and keeps them by name.
    unsafe {
        raw::engine_set_texture(Some(compiler), slot.as_ptr().cast(), c"$user$sun_shadow_and_scattering".as_ptr().cast(), esi, u32::MAX, esi, 1.0, esi)
    }
}

/// Bind the 0.11e noise tile before the post blend's first input.
pub fn bind_grain(ctx: &Context<'_>, site: CompileSite) {
    let compiler = compiler(ctx, site);
    // SAFETY: the live effect compiler has begun this pass on the resource
    // thread. Both names are static, with the same binding as engine/bokeh_image.
    unsafe {
        raw::engine_set_texture(Some(compiler), c"t_grain_noise".as_ptr().cast(), c"engine/noise_64x64_v011w".as_ptr().cast(), 0, u32::MAX, 0, 1.0, 1);
    }
}

/// At fxaa.textures the effect has an open pass. Engine textures use
/// the same last argument as t_grain_noise. Render targets use zero.
pub(crate) fn bind_smaa(ctx: &Context<'_>, pass: crate::smaa::Pass) {
    use crate::smaa::Pass::*;
    let compiler = compiler(ctx, CompileSite::FxaaTextures);
    let bind = |slot: &'static CStr, texture: &'static CStr, asset: u32| {
        // SAFETY: the live effect compiler and its resource thread.
        // Names live for the process. The other flags match 0x1D5ABD.
        unsafe {
            raw::engine_set_texture(Some(compiler), slot.as_ptr().cast(), texture.as_ptr().cast(), 0, u32::MAX, 0, 1.0, asset)
        }
    };
    match pass {
        Edges => {
            bind(c"t_frame_color", c"$user$generic1", 0);
            bind(c"t_position", c"$user$position", 0);
        }
        Weights => {
            bind(c"t_edges", c"$user$generic0", 0);
            bind(c"t_area", c"engine/smaa_area", 1);
            bind(c"t_search", c"engine/smaa_search", 1);
        }
        Blend => {
            bind(c"t_frame_color", c"$user$generic1", 0);
            bind(c"t_blend", c"$user$present", 0);
        }
    }
}

/// All three targets already exist at composition time. The frame's
/// bloom gather overwrites them later.
pub(crate) fn bind_reflection_depths(ctx: &Context<'_>) {
    let compiler = compiler(ctx, CompileSite::ReflectionTrace);
    for level in crate::smooth_reflections::levels() {
        let (slot, input) = level.binding();
        // SAFETY: reflection.trace_inputs has a live open pass with the
        // compiler in EBX. Static names and the flags at 0x1D2E23.
        unsafe {
            raw::engine_set_texture(Some(compiler), slot.as_ptr().cast(), input.as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0)
        }
    }
}

pub(crate) fn bind_local_specular_material(ctx: &Context<'_>) {
    let compiler = compiler(ctx, CompileSite::ReflectionInputs);
    // SAFETY: reflection.compose_inputs has the live compiler's pass open
    // in both compile modes. Use the same static names and flags as the
    // preceding resolve. The surface parameters are read-only here.
    unsafe {
        raw::engine_set_texture(
            Some(compiler),
            c"t_parameters".as_ptr().cast(),
            c"$user$surface_parameters".as_ptr().cast(),
            0, u32::MAX, 0, 1.0, 0,
        )
    }
}

pub(crate) fn bind_depth_source(ctx: &Context<'_>, source: &'static CStr) {
    let compiler = compiler(ctx, CompileSite::ReflectionInputs);
    // SAFETY: reflection.compose_inputs in an appended round, before
    // ending the pass. Both names outlive the compiler and resource.
    unsafe {
        raw::engine_set_texture(Some(compiler), c"t_source".as_ptr().cast(), source.as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0)
    }
}

/// The original gather reads the full HDR frame and its luminance. The
/// flare then reads the quarter-size scratch target after combining levels.
pub fn bind_bloom_gather(ctx: &Context<'_>) {
    let compiler = compiler(ctx, CompileSite::BloomGatherInputs);
    // SAFETY: the live gathering pass's compiler on its resource thread.
    // These are the post blend's named textures at 0x1B527C and 0x1B538A.
    unsafe {
        raw::engine_set_texture(Some(compiler), c"t_frame_color".as_ptr().cast(), c"$user$generic0".as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0);
        raw::engine_set_texture(Some(compiler), c"t_frame_luminance".as_ptr().cast(), c"$user$frame_luminance".as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0);
    }
}

/// At bloom.gather_inputs. Every technique has static names for all of
/// its inputs and draws to a different target.
pub(crate) fn bind_wide_bloom(ctx: &Context<'_>, pass: crate::wide_bloom::Pass) {
    let compiler = compiler(ctx, CompileSite::BloomGatherInputs);
    let (source, fine) = pass.inputs();
    let bind = |slot: &'static CStr, texture: &'static CStr| {
        // SAFETY: the live gathering pass's compiler on this resource
        // thread. Same flags as the binding at 0x1D4A18.
        unsafe {
            raw::engine_set_texture(Some(compiler), slot.as_ptr().cast(), texture.as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0)
        }
    };
    bind(c"t_frame_color", source);
    if let Some(texture) = fine {
        bind(c"t_fine", texture);
    }
}

/// Binds the night vision's inputs: the frame's G-buffer (linear depth, normals,
/// albedo) and the frame as it was before the sights' marks were drawn.
pub fn bind_gbuffer(ctx: &Context<'_>, site: CompileSite) {
    let compiler = compiler(ctx, site);
    // SAFETY: the live effect compiler has begun this pass on the resource
    // thread; every name is static.
    unsafe {
        for (slot, target) in [(c"t_position", c"$user$position"), (c"t_normal", c"$user$normal"), (c"t_diffuse", c"$user$albedo"), (c"t_before_marks", c"$user$accum_diffuse")] {
            raw::engine_set_texture(Some(compiler), slot.as_ptr().cast(), target.as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0);
        }
    }
}

pub fn bind_bloom_flare(ctx: &Context<'_>) {
    let compiler = compiler(ctx, CompileSite::BloomFlareInputs);
    // SAFETY: the flare pass is being built on this compiler. Target 2Eh
    // lives in the context. The stage binds the other input, t_lensdirt.
    unsafe {
        raw::engine_set_texture(Some(compiler), c"t_blurred_frame_bloom_only_color".as_ptr().cast(), c"$user$bloom_temp_4x".as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0);
    }
}

/// Technique 4 reads the copy made at the blur gate. Technique 5 reads
/// the full-size resolve saved before that gate. The native techniques
/// keep t_frame_color bound to $user$present_downsampled.
pub fn bind_motion_frame(ctx: &Context<'_>, source: &'static CStr) {
    let compiler = compiler(ctx, CompileSite::MotionFrame);
    // SAFETY: the live effect compiler on its resource thread, with the
    // arguments of 0x1D6283..0x1D629E and static names. ESI is zero here.
    unsafe {
        raw::engine_set_texture(Some(compiler), c"t_frame_color".as_ptr().cast(), source.as_ptr().cast(), 0, u32::MAX, 0, 1.0, 0)
    }
}

/// The set_texture blocks a patch binds its own texture at instead: each
/// site is before the block's pushes, its exit `bound` after its call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureSite {
    /// `rain.drop_texture`: effect_rain's t_rain_drop, engine/rain_drop.
    RainDrop,
    /// `water.normal_texture`: the forward water's t_normal_map, engine/water_waves2.
    WaterWaves,
    /// `wet_surface.flow_textures`: one of effect_wet_surface's four.
    WetSurface(WetTexture),
}

/// effect_wet_surface's technique 0 binds these four in this order, one
/// block each (0x1CE254..0x1CE2C0); `wet_surface.flow_textures` skips all
/// four, so a patch taking its `bound` exit binds each of [`WetTexture::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WetTexture {
    /// t_water_flowing_normals, engine/water_flowing_nmap.
    FlowingNormals,
    /// t_water_flowing_specular, engine/water_flowing_spec.
    FlowingSpecular,
    /// t_puddle_rings, engine/rain_puddle_rings.
    PuddleRings,
    /// t_rain_stream, engine/rain_stream.
    RainStream,
}

impl WetTexture {
    pub const ALL: [WetTexture; 4] =
        [WetTexture::FlowingNormals, WetTexture::FlowingSpecular, WetTexture::PuddleRings, WetTexture::RainStream];

    fn slot(self) -> &'static CStr {
        match self {
            WetTexture::FlowingNormals => c"t_water_flowing_normals",
            WetTexture::FlowingSpecular => c"t_water_flowing_specular",
            WetTexture::PuddleRings => c"t_puddle_rings",
            WetTexture::RainStream => c"t_rain_stream",
        }
    }
}

/// Binds `texture` where the block at `site` binds its own: the game's
/// set_texture (0x3D98B0) with the block's arguments (its pushes: 1, 1.0,
/// ESI, -1, ESI, the texture, the slot, the compiler), the texture ours.
/// The caller takes the site's `bound` exit, which skips the block (its
/// fld1 and its pushes the call pops: the stack and the x87 as after it).
pub fn bind_texture(ctx: &Context<'_>, site: TextureSite, texture: &'static CStr) {
    let (compiler, slot) = match site {
        TextureSite::RainDrop => (compiler(ctx, CompileSite::RainDropTexture), c"t_rain_drop"),
        TextureSite::WaterWaves => (compiler(ctx, CompileSite::WaterTexture), c"t_normal_map"),
        TextureSite::WetSurface(wet) => (compiler(ctx, CompileSite::WetSurfaceTextures), wet.slot()),
    };
    let esi = ctx.reg(Reg::Esi);
    // SAFETY: set_texture (stdcall, its eight arguments on the stack), on the
    // compile's own thread and compiler, in the place of the game's call; it
    // reads the two names (ours, static) and keeps them by name.
    unsafe {
        raw::engine_set_texture(Some(compiler), slot.as_ptr().cast(), texture.as_ptr().cast(), esi, u32::MAX, esi, 1.0, 1)
    }
}

/// The number of the technique the forward water's compile is at (`water.family`).
pub fn water_technique(ctx: &Context<'_>) -> u32 {
    // SAFETY: the site's ESP frame is the compile's loop's, its counter at +10h.
    unsafe { raw::site::water_family::frame(ctx).expect("the compile's frame").technique().read() }
}

/// The config tree of the material whose pass the forward water begins (`water.family`).
pub fn water_family_config<'c>(ctx: &'c Context<'_>) -> Option<ConfigTable<'c>> {
    // SAFETY: as `water_config`, at the compile's site before its begin_pass.
    unsafe { ConfigValue::read(raw::site::water_family::water(ctx)?.config()?).ok()?.table().ok() }
}

/// Makes `name` the pixel shader family of the pass the forward water is about to begin (`water.family`: EAX,
/// pushed after the site).
pub fn set_water_family(ctx: &mut Context<'_>, name: &'static CStr) {
    ctx.set_reg(Reg::Eax, name.as_ptr() as u32);
}

/// Before `water.compiled`'s `begin` exit: the loop again from technique 0, which it takes from EAX (its choice of
/// the family) and from its frame (its states).
pub fn restart_water_techniques(ctx: &mut Context<'_>) {
    // SAFETY: the site's ESP frame is the compile's loop's, its counter at +10h.
    unsafe { raw::site::water_compiled::frame(ctx).expect("the compile's frame").technique().write(0) }
    ctx.set_reg(Reg::Eax, 0);
}

/// The forward water's material config tree (`water.normal_texture`).
pub fn water_config<'c>(ctx: &'c Context<'_>) -> Option<ConfigTable<'c>> {
    // SAFETY: effect_fstage_simpe_water_materials::compile's EBP frame, its
    // config argument: the compile data's tree, immutable while it compiles.
    unsafe { ConfigValue::read(raw::site::water_normal_texture::water(ctx)?.config()?).ok()?.table().ok() }
}

/// A vertex input type (the shader configuration's byte 6, bits 0..5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexInput(u8);

impl VertexInput {
    /// grassmesh_vertex_input_type: the vegetation layers' instanced grass.
    pub const GRASSMESH: VertexInput = VertexInput(0x0B);

    pub fn parse(byte: u8) -> VertexInput {
        VertexInput(byte & 0x3F)
    }

    /// The type's number (CONFIG_VERTEX_INPUT_TYPE).
    pub fn number(self) -> u8 {
        self.0
    }
}

/// A material effect's pass at compile_begin's begin_pass
/// (`material.begin_pass`).
pub struct MaterialPass<'c> {
    frame: raw::CompileBeginFrame,
    configuration: raw::ShaderConfiguration,
    vertex_input: VertexInput,
    config: Option<ConfigTable<'c>>,
}

impl<'c> MaterialPass<'c> {
    pub fn at(ctx: &'c Context<'_>) -> Option<MaterialPass<'c>> {
        use raw::site::material_begin_pass as site;
        // SAFETY: the site's EBX is compile_begin's shader configuration,
        // its byte 6 written at 0x1CD0CD; the ESP frame holds compile_begin's
        // arguments, the config tree the compile data's, immutable while the
        // effect compiles.
        unsafe {
            let frame = site::frame(ctx)?;
            let configuration = site::config(ctx)?;
            let vertex_input = VertexInput::parse(configuration.vertex_input().read());
            let config = frame.config().and_then(|tree| ConfigValue::read(tree).ok()?.table().ok());
            Some(MaterialPass { frame, configuration, vertex_input, config })
        }
    }

    pub fn vertex_input(&self) -> VertexInput {
        self.vertex_input
    }

    /// The material effect's merged config (its <stage>.effect table), if a table.
    pub fn config(&self) -> Option<&ConfigTable<'c>> {
        self.config.as_ref()
    }

    /// Makes the pass's programs those of a vertex program that moves the
    /// mesh by the time: CONFIG_WIND_MOTION (the configuration's byte 7, bits
    /// 2..4) and CONFIG_USE_DISPLACEMENT (byte 0Dh, bit 7), as the G-buffer
    /// pass's own compile sets them from the material (0x1DE52C..0x1DE638).
    /// begin_pass, which the site is about to call, names the programs by
    /// the configuration.
    pub fn set_vertex_motion(&mut self, wind_motion: u8, displacement: bool) {
        // SAFETY: the 16-byte configuration of the compile in progress, on
        // its thread: a local of the compile that called compile_begin, read
        // next by begin_pass (0x1CD1BC).
        unsafe {
            let wind = self.configuration.switches_07();
            wind.write(wind.read() & !0x1C | (wind_motion << 2) & 0x1C);
            let switches = self.configuration.switches_0d();
            switches.write(Switches0d(switches.read()).with(Switches0d::DISPLACEMENT, displacement).bits());
        }
    }

    /// The VS family name the pass is about to begin with.
    pub fn vertex_shader(&self) -> Option<&'c CStr> {
        // SAFETY: compile_begin's first argument, a family name the effect's
        // compile passes (a C string of the exe's, or one of ours).
        unsafe { super::ui::c_string(self.frame.vertex_shader(), 128) }
    }

    /// Makes `name` the VS family of this pass (the argument slot the
    /// replayed mov reads; compile_begin reads it no more after).
    pub fn set_vertex_shader(&mut self, name: &'static CStr) {
        // SAFETY: compile_begin's own argument slot (see `at`).
        unsafe { self.frame.set_vertex_shader(name.as_ptr().cast_mut().cast()) }
    }

    /// The PS family name the pass is about to begin with.
    pub fn pixel_shader(&self) -> Option<&'c CStr> {
        // SAFETY: the PS name compile_begin pushed for begin_pass (its second
        // argument: a C string of the exe's, or one of ours).
        unsafe { super::ui::c_string(self.frame.pixel_shader(), 128) }
    }

    /// Makes `name` the PS family of this pass (the pushed slot begin_pass
    /// takes it from; nothing reads it after).
    pub fn set_pixel_shader(&mut self, name: &'static CStr) {
        // SAFETY: begin_pass's argument slot compile_begin pushed (see `at`).
        unsafe { self.frame.set_pixel_shader(name.as_ptr().cast_mut().cast()) }
    }
}

/// A material effect's pass at compile_begin's end (`material.begun`): its
/// pass begun and its states set, before the effect's own textures and
/// constants.
pub struct MaterialBegun<'c> {
    compiler: raw::EffectCompiler,
    config: Option<ConfigTable<'c>>,
}

impl<'c> MaterialBegun<'c> {
    pub fn at(ctx: &'c Context<'_>) -> MaterialBegun<'c> {
        use raw::site::material_begun as site;
        // SAFETY: the site's EBP is compile_begin's compiler (its third
        // argument, 0x1CD0B7); the ESP frame holds its arguments, the config
        // tree the compile data's, immutable while the effect compiles.
        unsafe {
            let compiler = site::compiler(ctx).expect("the compile's compiler");
            let config = site::frame(ctx).and_then(|frame| frame.config()).and_then(|tree| ConfigValue::read(tree).ok()?.table().ok());
            MaterialBegun { compiler, config }
        }
    }

    /// The material effect's merged config (its <stage>.effect table), if a table.
    pub fn config(&self) -> Option<&ConfigTable<'c>> {
        self.config.as_ref()
    }

    /// Sets a float4 constant of the pass: the game's set_constant<float4>,
    /// which binds it only while building and only when no binding has the
    /// name, and which a program without the name skips.
    pub fn send_float4(&self, name: &'static CStr, value: [f32; 4]) {
        // SAFETY: set_constant<float4> (thiscall: ECX the value, then the
        // compiler and the name), on the compile's own thread and compiler;
        // it copies the value and interns the name.
        unsafe { raw::engine_set_constant_float4(value.as_ptr(), Some(self.compiler), name.as_ptr().cast()) }
    }
}

/// The shader configuration's byte 0Dh, as fill_shader_configuration_macros
/// (0x3C9B80) makes macros of it. Its other bits (soft edges, terrain blend,
/// thickness, scattering) are the compile's own and stay as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches0d(u8);

impl Switches0d {
    /// Bit 0, CONFIG_USE_FUZZINESS: in the forward programs, the uv
    /// distortion moves the emissive map only.
    pub const FUZZINESS: u8 = 0x01;
    /// Bit 6, CONFIG_USE_OLTA: in the forward and particle lighting
    /// programs, the transparency map is a DXT1 image.
    pub const OLTA: u8 = 0x40;
    /// Bit 7, CONFIG_USE_DISPLACEMENT: in the forward programs (and their
    /// vertex shader), the two maps tile by constant_tile_uv.
    pub const DISPLACEMENT: u8 = 0x80;

    pub fn bits(self) -> u8 {
        self.0
    }

    /// The byte with `bit` (one of the constants) on or off.
    pub fn with(self, bit: u8, on: bool) -> Switches0d {
        Switches0d(if on { self.0 | bit } else { self.0 & !bit })
    }
}

/// The compiles a patch sees at their call of compile_begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeginSite {
    /// `forward.compile_begin`: forward_default's compile.
    Forward,
    /// `particle_lighting.compile_begin`: particle_lighting's compile.
    ParticleLighting,
}

/// A material effect's call of compile_begin: its shader configuration,
/// final there (compile_begin copies it for begin_pass), and its config tree.
pub struct CompileBegin<'c> {
    configuration: raw::ShaderConfiguration,
    tree: Option<ConfigTable<'c>>,
}

impl<'c> CompileBegin<'c> {
    pub fn at(ctx: &'c Context<'_>, site: BeginSite) -> Option<CompileBegin<'c>> {
        // SAFETY: the site's ESP holds the arguments the compile pushed for
        // compile_begin: the configuration is the compile's own local, the
        // tree the compile data's, immutable while the effect compiles.
        unsafe {
            let (configuration, tree) = match site {
                BeginSite::Forward => {
                    let frame = raw::site::forward_compile_begin::frame(ctx)?;
                    (frame.configuration()?, frame.tree())
                }
                BeginSite::ParticleLighting => {
                    let frame = raw::site::particle_lighting_compile_begin::frame(ctx)?;
                    (frame.configuration(), frame.tree())
                }
            };
            let tree = tree.and_then(|tree| ConfigValue::read(tree).ok()?.table().ok());
            Some(CompileBegin { configuration, tree })
        }
    }

    /// The material's merged config (its <stage>.effect table), if a table.
    pub fn tree(&self) -> Option<&ConfigTable<'c>> {
        self.tree.as_ref()
    }

    pub fn switches_0d(&self) -> Switches0d {
        // SAFETY: the compile's configuration (see `at`).
        Switches0d(unsafe { self.configuration.switches_0d().read() })
    }

    pub fn set_switches_0d(&mut self, switches: Switches0d) {
        // SAFETY: the compile's configuration (see `at`), read next by
        // compile_begin's copy for begin_pass.
        unsafe { self.configuration.switches_0d().write(switches.0) }
    }
}

/// A material's values as a compile reads them: a key's `value` child,
/// whatever its type.
pub trait MaterialFields {
    /// A switch: on when its value is not 0, as the compiles test it
    /// (`cmp dword [eax],0`); off when the key is missing.
    fn switch(&self, name: &CStr) -> bool;
    /// A number: a float, or an integer made a float (the compiles' test of
    /// the type word +14h); None when the key is missing.
    fn number(&self, name: &CStr) -> Option<f32>;
}

impl MaterialFields for ConfigTable<'_> {
    fn switch(&self, name: &CStr) -> bool {
        match value_of(self, name) {
            Some(ConfigValue::Boolean(on)) => on,
            Some(ConfigValue::Integer(n)) => n != 0,
            Some(ConfigValue::Number(x)) => x.to_bits() != 0,
            _ => false,
        }
    }

    fn number(&self, name: &CStr) -> Option<f32> {
        value_of(self, name)?.number().ok()
    }
}

fn value_of<'t>(table: &ConfigTable<'t>, name: &CStr) -> Option<ConfigValue<'t>> {
    table.get(name).ok()??.table().ok()?.get(c"value").ok()?
}

/// Both maps share one streaming policy in forward_default. Only change
/// it when both bindings name the requested atlas.
pub fn keep_forward_atlas(ctx: &Context<'_>, atlas: &CStr) {
    // SAFETY: forward.compile_begin has the three pushed arguments and
    // the compile's live locals. The material tree outlives the compile.
    let Some(frame) = (unsafe { raw::site::forward_compile_begin::frame(ctx) }) else { return };
    // SAFETY: the merged material config is immutable during compilation.
    let Some(tree) = (unsafe { frame.tree().and_then(|tree| ConfigValue::read(tree).ok()?.table().ok()) }) else { return };
    let map = |name| value_of(&tree, name).and_then(|v| v.text().ok());
    if map(c"texture_emissive") == Some(atlas) && map(c"texture_transparency") == Some(atlas) {
        // SAFETY: the compile owns these two locals. Use its non-streamed
        // pair from 0x1D8F76..0x1D8F8C before either set_texture call.
        unsafe {
            frame.stream_maps().write(0);
            frame.map_mips().write(u32::MAX);
        }
    }
}

/// The material config of the forward compile at `forward.tile_uv`.
pub fn tile_uv_tree<'c>(ctx: &'c Context<'_>) -> Option<ConfigTable<'c>> {
    // SAFETY: the site's EBX, the compile's config tree (its second
    // argument, 0x1D8F78), immutable while the effect compiles.
    unsafe { ConfigValue::read(raw::site::forward_tile_uv::tree(ctx)?).ok()?.table().ok() }
}

/// Sends constant_tile_uv as a float4 at `forward.tile_uv`, before the
/// forward compile's own block sends its float2: a set_constant keeps a
/// name's first value (the block's set of the name then adds nothing), so
/// the float4 is the constant.
pub fn send_tile_uv(ctx: &Context<'_>, value: [f32; 4]) {
    // SAFETY: the site's EDI, the compile's compiler, which both of the
    // block's calls are given.
    let compiler = unsafe { raw::site::forward_tile_uv::compiler(ctx) }.expect("the compile's compiler");
    // SAFETY: set_constant<float4> (thiscall: ECX the value, then the
    // compiler and the name), on the compile's own thread and compiler, in
    // the place of the game's set_constant<float2>; it copies the value and
    // interns the name.
    unsafe { raw::engine_set_constant_float4(value.as_ptr(), Some(compiler), c"constant_tile_uv".as_ptr().cast()) }
}

/// The g-buffer compile's parallax block (`gstage.parallax`): its material
/// config and its compiler.
pub struct GstageParallax<'c> {
    compiler: raw::EffectCompiler,
    tree: Option<ConfigTable<'c>>,
}

impl<'c> GstageParallax<'c> {
    pub fn at(ctx: &'c Context<'_>) -> GstageParallax<'c> {
        use raw::site::gstage_parallax as site;
        // SAFETY: the site's EBP is effect_gstage_default_materials::compile's
        // frame, [EBP+8] its compiler; EBX the compile's config tree,
        // immutable while the effect compiles.
        unsafe {
            let compiler = site::frame(ctx).and_then(|frame| frame.compiler()).expect("the compile's compiler");
            let tree = site::tree(ctx).and_then(|tree| ConfigValue::read(tree).ok()?.table().ok());
            GstageParallax { compiler, tree }
        }
    }

    /// The material's merged config (its g_stage effect table), if a table.
    pub fn tree(&self) -> Option<&ConfigTable<'c>> {
        self.tree.as_ref()
    }

    /// Sets a float2 constant of the compile: the game's set_constant<float2>,
    /// which binds it only while building and only when no binding has the name.
    pub fn send_float2(&self, name: &'static CStr, value: [f32; 2]) {
        // SAFETY: set_constant<float2> (thiscall: ECX the value, then the
        // compiler and the name), on the compile's own thread and compiler;
        // it copies the value and interns the name.
        unsafe { raw::engine_set_constant_float2(value.as_ptr(), Some(self.compiler), name.as_ptr().cast()) }
    }
}

#[cfg(test)]
impl Switches0d {
    pub fn default_for_test(byte: u8) -> Switches0d {
        Switches0d(byte)
    }
}

#[cfg(test)]
impl CompilerId {
    pub fn for_test(address: u32) -> CompilerId {
        CompilerId(NonZeroU32::new(address).expect("a test id is not 0"))
    }
}

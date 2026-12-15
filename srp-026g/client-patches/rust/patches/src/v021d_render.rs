//! Patch 130: the ported 0.21 maps render the 0.21 way (the owner,
//! 2026-11-09: "patch our own render specifically for those 0.21 maps"; the
//! native maps unchanged; docs/notes/client_patch.md section 3.82).
//!
//! The falling rain (the sprite drops) already runs 0.21's code in 0.26g. On
//! a 0.21 map's scene the patch makes the rest 0.21's:
//!
//! - the wet surfaces: stage_pre_rain's wet pass draws with 0.21's pixel
//!   shader (`wet_surface_v021d.ps`, the content pack's byte copy of 0.21d's
//!   `wet_sufrace.ps`), and at any shading quality (0.26g also wants it not
//!   0; 0.21d does not);
//! - the drops: rain_drops_parameters1.zw are 0.21d's half floats, and the
//!   drop texture is 0.21's (`textures/ported/v021d/engine/rain_drop`);
//! - the god rays: drawn once a frame, by the geometry's atmosphere stage.
//!   0.26g draws the whole pass for the sky's stage as well, adding the rays
//!   to the sky twice (a pale glow over the sun-facing half of an evening);
//!   0.21d draws them once.
//!
//! Each of the two effects compiles the twins of its techniques after its
//! own, the same code run again with the one name changed: effect_wet_surface
//! its three again (3 is technique 0's twin), effect_rain its technique 1
//! again (2). Every compile makes them, on every map, so the effects stay
//! whole through their life; a stage applies a twin only while the frame
//! draws the 0.21 map's scene. The map is a project whose config says so
//! ([`MAP_KEY`]); the lobby's projects stay loaded during a match, so the
//! map is that project's own scene, never a time.
//!
//! effect_wet_surface compiles a second round of twins, 0.11e's (6 is its
//! technique 0's: 0.11e's wet program, `wet_sufrace_normal_modify_v011w.ps`,
//! with 0.11e's puddle rings, rain streams and flowing water normals), which
//! the wet pass applies on a 0.11 weather's scene (patch 350's map).
//!
//! Two of the ported materials say so themselves, so it holds wherever they
//! are compiled (material effects compile asynchronously and again on an
//! options change, the map aside): grass ([`GRASS_KEY`], instanced grassmesh
//! passes take 0.21's vertex shader family, [`GRASS_SHADERS`]) and water
//! ([`WATER_KEY`], the forward water's wave normals are 0.21's 1024^2
//! `engine/water_waves2`).
//!
//! Presentation only: nothing a match computes reads any of it.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::config::{ConfigTable, ConfigValue};
use crate::vostok::effect_compile::{self, CompileSite, End, MaterialPass, Pass, Rounds, TextureSite, VertexInput, WetTexture};
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::project::{ProjectId, ProjectView};
use crate::vostok::render_stage::{self, ApplySite, AtmosphereStage, RenderSceneId, StageSite, Technique};
use crate::vostok::{self, Context, Flow, Lock, NoExit};

/// The key of a project config's root that makes its map a 0.21 one: a
/// boolean (the content pack's v021d projects).
pub const MAP_KEY: &CStr = c"srp_renderer_v021d";
/// The key of a material's effect config (`material/g_stage/effect`) whose
/// grass takes 0.21's vertex shaders; only its presence counts.
pub const GRASS_KEY: &CStr = c"srp_grass_v021d";
/// The key of a forward water material's effect config whose waves are
/// 0.21's; only its presence counts.
pub const WATER_KEY: &CStr = c"srp_water_v021d";

/// 0.21d's wet pixel shader (shaders/sm_4_0/wet_surface_v021d.ps/ + 67 `_`).
const WET_SURFACE_PS: &CStr = c"wet_surface_v021d";
/// 0.21d's drop texture (textures/ported/v021d/engine/rain_drop).
const RAIN_DROP: &CStr = c"ported/v021d/engine/rain_drop";
/// 0.21d's wave normals (textures/ported/v021d/engine/water_waves2).
const WATER_WAVES: &CStr = c"ported/v021d/engine/water_waves2";

/// The rounds of effect_wet_surface's twins: it compiles techniques 0 wet,
/// 1 write_normal, 2 copy, then the three again for each round, 0's with
/// the round's pixel shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WetTwin {
    /// 3..5: 0.21d's wet program.
    V021d,
    /// 6..8: 0.11e's wet program and its three textures ([`v011w_texture`]).
    V011w,
}

impl WetTwin {
    fn next(self) -> Option<WetTwin> {
        match self {
            WetTwin::V021d => Some(WetTwin::V011w),
            WetTwin::V011w => None,
        }
    }

    fn pixel_shader(self) -> &'static CStr {
        match self {
            WetTwin::V021d => WET_SURFACE_PS,
            WetTwin::V011w => WET_SURFACE_V011W_PS,
        }
    }

    /// The round's wet pass.
    fn technique(self) -> Technique {
        match self {
            WetTwin::V021d => Technique::new(3),
            WetTwin::V011w => Technique::new(6),
        }
    }
}

/// 0.11e's wet program on 0.26g's targets (shaders/sm_4_0/<name>.ps/ + 67 `_`,
/// the pack v011e-radar-fog's build of srp-026g/shaders/v011w).
const WET_SURFACE_V011W_PS: &CStr = c"wet_sufrace_normal_modify_v011w";

/// The texture 0.11e's round binds where technique 0 binds `texture`:
/// 0.11e's own for the three its program reads (the pack's copies), the
/// game's for the specular one nothing reads.
fn v011w_texture(texture: WetTexture) -> &'static CStr {
    match texture {
        WetTexture::FlowingNormals => c"ported/v011w/engine/water_flowing_nmap",
        WetTexture::FlowingSpecular => c"engine/water_flowing_spec",
        WetTexture::PuddleRings => c"ported/v011w/engine/rain_puddle_rings",
        WetTexture::RainStream => c"ported/v011w/engine/rain_stream",
    }
}
/// The drops' twin: effect_rain compiles 0 rain (never drawn), 1 the sprite
/// drops, then 1 again with 0.21's texture.
const DROPS_TWIN: Technique = Technique::new(2);

/// The grass vertex shader families and their 0.21 twins (each
/// shaders/sm_4_0/<twin>.vs/ + 67 `_`, the content pack's byte copy of
/// 0.21d's grass permutation of the family). A grass pass of a family not
/// here keeps its shader; a twin here the pack does not ship would leave a
/// pass without one.
pub const GRASS_SHADERS: [(&CStr, &CStr); 7] = [
    (c"vertex_base", c"vertex_base_v021d"),
    (c"vertex_base_shadow", c"vertex_base_shadow_v021d"),
    (c"vertex_base_shadow_batched", c"vertex_base_shadow_batched_v021d"),
    (c"vertex_base_lpv", c"vertex_base_lpv_v021d"),
    (c"vertex_base_unwrap", c"vertex_base_unwrap_v021d"),
    (c"vertex_base_bake_decal_occlusion", c"vertex_base_bake_decal_occlusion_v021d"),
    (c"vertex_base_z_shifted", c"vertex_base_z_shifted_v021d"),
];

/// How a frame's scene is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Native,
    V021d,
}

/// The map whose scene is drawn the 0.21 way, if one is loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Map {
    Native,
    V021d { project: ProjectId, scene: RenderSceneId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MapEvent {
    /// A project whose config has the key on was inserted, with its scene.
    Inserted { project: ProjectId, scene: RenderSceneId },
    /// A project was removed or is being destroyed.
    Gone(ProjectId),
}

impl Map {
    fn step(self, event: MapEvent) -> Map {
        match (self, event) {
            (_, MapEvent::Inserted { project, scene }) => Map::V021d { project, scene },
            (Map::V021d { project, .. }, MapEvent::Gone(gone)) if project == gone => Map::Native,
            (map, MapEvent::Gone(_)) => map,
        }
    }

    fn look(self, drawn: Option<RenderSceneId>) -> Look {
        match self {
            Map::V021d { scene, .. } if Some(scene) == drawn => Look::V021d,
            Map::V021d { .. } | Map::Native => Look::Native,
        }
    }
}

static MAP: Lock<Map> = Lock::new(Map::Native);

/// An effect this patch compiles twins for, and its round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Twins {
    WetSurface(WetTwin),
    RainDrops,
}

static ROUNDS_NOW: Lock<Rounds<Twins>> = Lock::new(Rounds::new());

/// A float's mantissa bits, and its implicit leading one.
const MANTISSA: u32 = (1 << 23) - 1;
const IMPLICIT: i32 = 1 << 23;

/// vostok::math::half::half (0.21d 0x3E9CE), bit for bit: a float to a half
/// float, its mantissa rounded half up (+1000h), an overflow to infinity; a
/// value below the half's range shifted by the count's low five bits, as
/// x86's sar does.
fn half_of(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16) & 0x8000;
    let mut exponent = ((bits >> 23) & 0xFF) as i32 - 0x70;
    let mut mantissa = (bits & MANTISSA) as i32;
    let half = if exponent <= 0 {
        let shifted = (mantissa | IMPLICIT).wrapping_shr((1 - exponent) as u32);
        (shifted.wrapping_add(0x1000) >> 13) as u32 | sign
    } else if exponent == 0x8F {
        let top = sign | 0x7C00;
        let kept = mantissa >> 13;
        if mantissa == 0 { top } else { u32::from(kept == 0) | top | kept as u32 }
    } else {
        mantissa += 0x1000;
        if mantissa & IMPLICIT != 0 {
            mantissa = 0;
            exponent += 1;
        }
        if exponent >= 0x1F { sign | 0x7C00 } else { (mantissa >> 13) as u32 | ((exponent as u32) << 10) | sign }
    };
    half as u16
}

/// vostok::math::half_pod::operator float (0.21d 0x3E966), bit for bit.
fn float_of(half: u16) -> f32 {
    let h = u32::from(half);
    let sign = (h & 0x8000) << 16;
    let exponent = (h >> 10) & 0x1F;
    let mut mantissa = h & 0x3FF;
    let bits = match exponent {
        0 if mantissa == 0 => sign,
        0 => {
            let mut e: i32 = 0;
            while mantissa & 0x400 == 0 {
                mantissa += mantissa;
                e -= 1;
            }
            e += 1;
            mantissa &= !0x400;
            sign | (((e + 0x70) as u32) << 23) | (mantissa << 13)
        }
        0x1F => sign | ((mantissa | (0xFF << 10)) << 13),
        _ => sign | ((exponent + 0x70) << 23) | (mantissa << 13),
    };
    f32::from_bits(bits)
}

/// A float through a half and back.
fn halved(value: f32) -> f32 {
    float_of(half_of(value))
}

/// rain_drops_parameters1.z and .w as 0.21d's stage_rain::execute makes
/// them (0x12339C..0x123434): the scales and the factors (0.05, 0.4) as
/// half2s, each product of their floats a half again (0.26g: the plain
/// products).
fn drop_parameters(u_scale: f32, v_scale: f32) -> (f32, f32) {
    (halved(halved(u_scale) * halved(0.05)), halved(halved(v_scale) * halved(0.4)))
}

/// The 0.21 twin of a grass pass's vertex shader family, if it has one.
fn grass_twin(input: VertexInput, family: &CStr, marked: bool) -> Option<&'static CStr> {
    if input != VertexInput::GRASSMESH || !marked {
        return None;
    }
    GRASS_SHADERS.iter().find(|(native, _)| *native == family).map(|(_, twin)| *twin)
}

fn has(config: Option<&ConfigTable<'_>>, key: &CStr) -> bool {
    config.is_some_and(|table| matches!(table.get(key), Ok(Some(_))))
}

fn look(ctx: &Context<'_>, site: StageSite) -> Look {
    let drawn = render_stage::drawn_scene(ctx, site);
    MAP.with(ctx.thread(), |map| map.look(drawn))
}

/// project.insert (after the lamps'): a project whose config has the key on
/// makes its scene the 0.21 map's.
pub fn on_project_insert(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let project = ProjectView::at_insert(ctx).expect("project.insert's project");
    let root = project.root().ok().and_then(|root| root.table().ok()).expect("a project's config has a root table");
    let marked = match root.get(MAP_KEY).expect("a project's config reads") {
        None => false,
        Some(ConfigValue::Boolean(on)) => on,
        Some(_) => panic!("srp_renderer_v021d is a boolean"),
    };
    if marked {
        let scene = project.render_scene().expect("a project being inserted has its scene");
        MAP.with(ctx.thread(), |map| *map = map.step(MapEvent::Inserted { project: project.id(), scene }));
        log::line(&[Text("v021d_render: a 0.21 map; its scene's wet surfaces and rain drops drawn the 0.21 way")]);
    }
    Flow::Continue
}

fn gone(ctx: &Context<'_>, project: Option<ProjectId>) {
    if let Some(project) = project {
        MAP.with(ctx.thread(), |map| *map = map.step(MapEvent::Gone(project)));
    }
}

/// project.removed: the map's project removed, its scene is no longer it.
pub fn on_project_removed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::removed(ctx));
    Flow::Continue
}

/// project.destroy: as removed (a project destroyed without its removal).
pub fn on_project_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::destroyed(ctx));
    Flow::Continue
}

/// The round after `twins` of effect_wet_surface's compile.
fn next_wet_round(twins: Twins) -> Option<Twins> {
    match twins {
        Twins::WetSurface(round) => round.next().map(Twins::WetSurface),
        Twins::RainDrops => panic!("a compiler compiles one effect at a time"),
    }
}

/// effect_wet_surface::compile's end: back to technique 0 for each round of
/// twins; after the last, its return.
pub fn on_wet_surface_compiled(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnWetSurfaceCompiledExit> {
    use vostok::V021DRenderOnWetSurfaceCompiledExit as Exit;
    let compiler = effect_compile::compiler_id(ctx, CompileSite::WetSurfaceEnd);
    let first = Twins::WetSurface(WetTwin::V021d);
    match ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.end_rounds(compiler, first, next_wet_round)) {
        End::Return => Flow::Continue,
        End::Twins => Flow::Exit(match effect_compile::pass(ctx, CompileSite::WetSurfaceEnd) {
            Pass::Building => Exit::Begin,
            Pass::Caching => Exit::Cached,
        }),
    }
}

/// effect_wet_surface's technique 0 (wet) begins its pass: a twin's with
/// its round's pixel shader.
pub fn on_wet_surface_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::WetSurfacePass);
    if let Some(Twins::WetSurface(round)) = ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.twins(compiler)) {
        effect_compile::set_pixel_shader(ctx, effect_compile::PassSite::WetSurface, round.pixel_shader());
    }
    Flow::Continue
}

/// effect_wet_surface's technique 0 binds its engine textures: 0.11e's
/// twin's are 0.11e's.
pub fn on_wet_surface_textures(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnWetSurfaceTexturesExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::WetSurfaceTextures);
    if ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.twins(compiler)) == Some(Twins::WetSurface(WetTwin::V011w)) {
        for texture in WetTexture::ALL {
            effect_compile::bind_texture(ctx, TextureSite::WetSurface(texture), v011w_texture(texture));
        }
        return Flow::Exit(vostok::V021DRenderOnWetSurfaceTexturesExit::Bound);
    }
    Flow::Continue
}

/// effect_rain::compile's end: the first time back to technique 1, for its
/// twin; the second time its return.
pub fn on_rain_compiled(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnRainCompiledExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::RainEnd);
    match ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.end(compiler, Twins::RainDrops)) {
        End::Return => Flow::Continue,
        End::Twins => {
            effect_compile::enter_rain_technique(ctx);
            Flow::Exit(vostok::V021DRenderOnRainCompiledExit::Technique)
        }
    }
}

/// effect_rain's technique 1 (the drops) binds t_rain_drop: the twin's to
/// 0.21's texture.
pub fn on_rain_drop_texture(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnRainDropTextureExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::RainDropTexture);
    if ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.twins(compiler)) == Some(Twins::RainDrops) {
        effect_compile::bind_texture(ctx, TextureSite::RainDrop, RAIN_DROP);
        return Flow::Exit(vostok::V021DRenderOnRainDropTextureExit::Bound);
    }
    Flow::Continue
}

/// stage_pre_rain's shading-quality gate: none on the 0.21 map's scene.
pub fn on_wet_gate(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnWetGateExit> {
    match look(ctx, StageSite::WetGate) {
        Look::V021d => Flow::Exit(vostok::V021DRenderOnWetGateExit::Wet),
        Look::Native => Flow::Continue,
    }
}

/// stage_pre_rain's wet pass: 0.21d's twin on the 0.21 map's scene, 0.11e's
/// on a 0.11 weather's.
pub fn on_wet_apply(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnWetApplyExit> {
    let twin = match look(ctx, StageSite::WetApply) {
        Look::V021d => Some(WetTwin::V021d),
        Look::Native if crate::v011w_render::draws_weather(ctx, StageSite::WetApply) => Some(WetTwin::V011w),
        Look::Native => None,
    };
    match twin {
        Some(round) => {
            render_stage::apply_technique(ctx, ApplySite::Wet, round.technique());
            Flow::Exit(vostok::V021DRenderOnWetApplyExit::Apply)
        }
        None => Flow::Continue,
    }
}

/// stage_rain's rain_drops_parameters1.zw: 0.21d's on the 0.21 map's scene.
pub fn on_drop_scales(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if look(ctx, StageSite::DropScales) == Look::V021d
        && let Some((u_scale, v_scale)) = render_stage::rain_scales(ctx)
    {
        let (z, w) = drop_parameters(u_scale, v_scale);
        render_stage::set_drop_parameters(ctx, z, w);
    }
    Flow::Continue
}

/// stage_rain's drops: the twin on the 0.21 map's scene.
pub fn on_drops_apply(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnDropsApplyExit> {
    match look(ctx, StageSite::DropsApply) {
        Look::V021d => {
            render_stage::apply_technique(ctx, ApplySite::Drops, DROPS_TWIN);
            Flow::Exit(vostok::V021DRenderOnDropsApplyExit::Apply)
        }
        Look::Native => Flow::Continue,
    }
}

/// The god-rays pass: on the 0.21 map's scene, not for the sky's stage.
pub fn on_god_rays(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnGodRaysExit> {
    if render_stage::god_rays_stage(ctx) == Some(AtmosphereStage::Sky) && look(ctx, StageSite::GodRays) == Look::V021d {
        return Flow::Exit(vostok::V021DRenderOnGodRaysExit::Skipped);
    }
    Flow::Continue
}

/// A material effect's pass: a marked material's grass takes 0.21's
/// vertex shader.
pub fn on_material_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(mut pass) = MaterialPass::at(ctx)
        && let Some(family) = pass.vertex_shader()
        && let Some(twin) = grass_twin(pass.vertex_input(), family, has(pass.config(), GRASS_KEY))
    {
        pass.set_vertex_shader(twin);
    }
    Flow::Continue
}

/// The forward water's wave normals: a marked material's are 0.21's.
pub fn on_water_texture(ctx: &mut Context<'_>) -> Flow<vostok::V021DRenderOnWaterTextureExit> {
    if has(effect_compile::water_config(ctx).as_ref(), WATER_KEY) {
        effect_compile::bind_texture(ctx, TextureSite::WaterWaves, WATER_WAVES);
        return Flow::Exit(vostok::V021DRenderOnWaterTextureExit::Bound);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::effect_compile::CompilerId;

    fn project(n: u32) -> ProjectId {
        ProjectId::for_test(n)
    }

    fn scene(n: u32) -> RenderSceneId {
        RenderSceneId::for_test(n)
    }

    #[test]
    fn the_map_is_its_project_scene_until_it_goes() {
        let map = Map::Native.step(MapEvent::Inserted { project: project(1), scene: scene(10) });
        assert_eq!(map.look(Some(scene(10))), Look::V021d);
        // the lobby's scene, drawn while the match's project is loaded
        assert_eq!(map.look(Some(scene(20))), Look::Native);
        assert_eq!(map.look(None), Look::Native);
        // another project going leaves it
        assert_eq!(map.step(MapEvent::Gone(project(2))), map);
        let gone = map.step(MapEvent::Gone(project(1)));
        assert_eq!(gone, Map::Native);
        assert_eq!(gone.look(Some(scene(10))), Look::Native);
        assert_eq!(Map::Native.step(MapEvent::Gone(project(1))), Map::Native);
    }

    #[test]
    fn a_later_map_takes_over() {
        let first = Map::Native.step(MapEvent::Inserted { project: project(1), scene: scene(10) });
        let second = first.step(MapEvent::Inserted { project: project(2), scene: scene(30) });
        assert_eq!(second.look(Some(scene(10))), Look::Native);
        assert_eq!(second.look(Some(scene(30))), Look::V021d);
        // the first one's removal, late, changes nothing
        assert_eq!(second.step(MapEvent::Gone(project(1))), second);
    }

    #[test]
    fn a_compile_ends_once_more_for_each_round() {
        let mut rounds = Rounds::<Twins>::new();
        let (a, b) = (CompilerId::for_test(0x100), CompilerId::for_test(0x200));
        assert_eq!(rounds.twins(a), None);
        let wet = |rounds: &mut Rounds<Twins>, compiler| {
            rounds.end_rounds(compiler, Twins::WetSurface(WetTwin::V021d), next_wet_round)
        };
        assert_eq!(wet(&mut rounds, a), End::Twins);
        assert_eq!(rounds.twins(a), Some(Twins::WetSurface(WetTwin::V021d)));
        // another thread's compile meanwhile
        assert_eq!(rounds.end(b, Twins::RainDrops), End::Twins);
        assert_eq!(rounds.twins(b), Some(Twins::RainDrops));
        assert_eq!(wet(&mut rounds, a), End::Twins);
        assert_eq!(rounds.twins(a), Some(Twins::WetSurface(WetTwin::V011w)));
        assert_eq!(rounds.end(b, Twins::RainDrops), End::Return);
        assert_eq!(wet(&mut rounds, a), End::Return);
        assert_eq!(rounds.twins(a), None);
        // the next compile of the same compiler starts over
        assert_eq!(rounds.end(a, Twins::RainDrops), End::Twins);
        assert_eq!(rounds.end(a, Twins::RainDrops), End::Return);
        assert_eq!(wet(&mut rounds, a), End::Twins);
        assert_eq!(rounds.twins(a), Some(Twins::WetSurface(WetTwin::V021d)));
    }

    #[test]
    fn the_wet_rounds_are_0_21ds_then_0_11es() {
        assert_eq!(WetTwin::V021d.technique(), Technique::new(3));
        assert_eq!(WetTwin::V011w.technique(), Technique::new(6));
        assert_eq!(WetTwin::V021d.next(), Some(WetTwin::V011w));
        assert_eq!(WetTwin::V011w.next(), None);
    }

    #[test]
    #[should_panic(expected = "fewer compiles at once")]
    fn too_many_compiles_at_once_stop() {
        let mut rounds = Rounds::<Twins>::new();
        for i in 1..=effect_compile::ROUNDS as u32 + 1 {
            rounds.end(CompilerId::for_test(i), Twins::RainDrops);
        }
    }

    #[test]
    fn halves_are_0_21ds() {
        // exact halves stay
        for v in [0.0f32, -0.0, 1.0, 0.5, 2.0, -3.25, 65504.0, 6.103_515_6e-5] {
            assert_eq!(halved(v).to_bits(), v.to_bits(), "{v}");
        }
        // 10 bits of mantissa, rounded half up
        assert_eq!(half_of(0.05), 0x2A66);
        assert_eq!(half_of(0.4), 0x3666);
        assert_eq!(half_of(1.0 + 1.0 / 2048.0), 0x3C01);
        assert_eq!(half_of(70000.0), 0x7C00);
        assert_eq!(half_of(f32::INFINITY), 0x7C00);
        assert_eq!(half_of(f32::NEG_INFINITY), 0xFC00);
        assert_eq!(half_of(f32::NAN) & 0x7C00, 0x7C00);
        assert!(halved(f32::NAN).is_nan());
        // a half denormal and back
        assert_eq!(half_of(5.960_464_5e-8), 0x0001);
        assert_eq!(float_of(0x0001), 5.960_464_5e-8);
        assert_eq!(float_of(0x03FF).to_bits(), 0x387F_C000);
    }

    #[test]
    fn drop_parameters_are_halves_of_half_products() {
        let (z, w) = drop_parameters(0.77, 1.0);
        assert_eq!(halved(z), z);
        assert_eq!(halved(w), w);
        assert_eq!(w, halved(halved(1.0) * halved(0.4)));
        assert_ne!(z, 0.77 * 0.05);
        assert!((z - 0.77 * 0.05).abs() < 0.0001);
    }

    #[test]
    fn grass_twins_need_the_grass_input_and_the_mark() {
        for (native, twin) in GRASS_SHADERS {
            assert_eq!(grass_twin(VertexInput::GRASSMESH, native, true), Some(twin));
            assert_eq!(grass_twin(VertexInput::GRASSMESH, native, false), None);
            assert_eq!(grass_twin(VertexInput::parse(0x02), native, true), None);
            let mut name = std::string::String::from(native.to_str().unwrap());
            name.push_str("_v021d");
            assert_eq!(twin.to_str().unwrap(), name);
        }
        // the type's two top bits are not the input's
        assert_eq!(grass_twin(VertexInput::parse(0xCB), c"vertex_base", true), Some(c"vertex_base_v021d"));
        assert_eq!(grass_twin(VertexInput::GRASSMESH, c"vertex_base_tree", true), None);
        assert_eq!(grass_twin(VertexInput::GRASSMESH, c"vertex_base_v021d", true), None);
    }
}

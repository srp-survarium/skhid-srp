//! Patch 635: water in a mission's light (docs/notes/client_patch.md). The forward water reflects a picture of the
//! map's day and tints by the map's `water_fog_color`, so a pond would shine by night as by day. The water's effect
//! compiles its two techniques again, the pass's program named [`TWIN`] (the shipped one with three multiplications
//! by the constant `srp_water_light`, shaders/water_light_pack.py): technique 2 is the lit water. While the frame has
//! a mission's sky the water is drawn with it and the constant says how much of the map's light the hour has
//! (`mission_rule::water_light`). Otherwise the game's technique 0 draws, its program as shipped.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::material_shaders;
use crate::vostok::effect_compile::{self, CompileSite, End, Rounds};
use crate::vostok::render_stage::Technique;
use crate::vostok::{self, Context, Flow, Lock, NoExit, water_draw};

const SHIPPED: &CStr = c"forward_water";
const TWIN: &CStr = c"forward_water_srp_light";
const LIT: Technique = Technique::new(2);

/// The water's effect has one round of twins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LitWater;

static ROUNDS_NOW: Lock<Rounds<LitWater>> = Lock::new(Rounds::new());

/// What the water of this frame is drawn with: none without a mission's sky. The game thread says it, the render
/// thread draws by it.
static LIGHT: Lock<Option<[f32; 4]>> = Lock::new(None);

/// The frame's light on water, from patch 628's site.
pub(crate) fn follow(ctx: &Context<'_>, light: Option<[f32; 4]>) {
    LIGHT.with(ctx.thread(), |slot| *slot = light);
}

/// The stage that draws the sun's shadows is made.
pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    water_draw::register(ctx);
    Flow::Continue
}

/// The water's effect begins a pass: the twins' technique 0 with the lit program. A material that draws with a
/// program of its own keeps it.
pub fn on_family(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::WaterFamily);
    let twin = ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.twins(compiler)).is_some();
    if twin && effect_compile::water_technique(ctx) == 0 {
        let own = material_shaders::replaces(effect_compile::water_family_config(ctx).as_ref(), SHIPPED);
        if !own {
            effect_compile::set_water_family(ctx, TWIN);
        }
    }
    Flow::Continue
}

/// The water's effect at its end: the first time back to technique 0 for the twins, the second time its return.
pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::WaterLightOnCompiledExit> {
    let compiler = effect_compile::compiler_id(ctx, CompileSite::WaterEnd);
    match ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.end(compiler, LitWater)) {
        End::Return => Flow::Continue,
        End::Twins => {
            effect_compile::restart_water_techniques(ctx);
            Flow::Exit(vostok::WaterLightOnCompiledExit::Begin)
        }
    }
}

/// A water surface is about to have its effect applied.
pub fn on_technique(ctx: &mut Context<'_>) -> Flow<vostok::WaterLightOnTechniqueExit> {
    if LIGHT.with(ctx.thread(), |light| light.is_none()) {
        return Flow::Continue;
    }
    water_draw::set_technique(ctx, LIT);
    Flow::Exit(vostok::WaterLightOnTechniqueExit::Apply)
}

/// Its programs are bound.
pub fn on_applied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(light) = LIGHT.with(ctx.thread(), |light| *light) {
        water_draw::set_light(ctx, light);
    }
    Flow::Continue
}

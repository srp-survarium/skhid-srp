//! Patch 628: the light of a mission's sky (docs/notes/client_patch.md). Which light the world is turned to, over how
//! long and since when stands in the rule's state, patch 600's part of the world, and the crate says what the sky is at
//! a time (`mission_rule::State::sky`). So every game shows the same, one that comes back or plays a replay too.
//!
//! The sky is reckoned after the simulation's move. The frame's environment, which the game builds anew each frame out
//! of the map's, then takes its values on the way to the renderer; the map's own data stays as it is. A match that is no
//! mission, or a mission that names no light, changes nothing.

use mission_rule::{Knob, Sky};

use crate::mission_light_indoors;
use crate::mission_rule::with_rule;
use crate::this_match::ThisMatch;
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, NoExit, Reg};

/// The floats of `environment_properties` that a knob sets, by their offsets (read in
/// `load_environment_properties_impl`, 0x34E1E0).
const FLOATS: [(Knob, usize); 28] = [
    (Knob::MoonTurn, 0x40),
    (Knob::MoonHeight, 0x44),
    (Knob::MoonStrength, 0x48),
    (Knob::MoonRed, 0x4C),
    (Knob::MoonGreen, 0x50),
    (Knob::MoonBlue, 0x54),
    (Knob::MoonSize, 0x6C),
    (Knob::MoonDisc, 0x70),
    (Knob::GodRays, 0x98),
    (Knob::Air, 0xB8),
    (Knob::Haze, 0xBC),
    (Knob::AirAround, 0xC0),
    (Knob::HazeAround, 0xC4),
    (Knob::Stars, 0xDC),
    (Knob::CloudRed, 0xEC),
    (Knob::CloudGreen, 0xF0),
    (Knob::CloudBlue, 0xF4),
    (Knob::CloudSkylight, 0xFC),
    (Knob::CloudMoonlight, 0x104),
    (Knob::FogRed, 0x140),
    (Knob::FogGreen, 0x144),
    (Knob::FogBlue, 0x148),
    (Knob::FogFar, 0x150),
    (Knob::FogNear, 0x154),
    (Knob::FogDensity, 0x158),
    (Knob::Probes, 0x178),
    (Knob::Shine, 0x17C),
    (Knob::Blueshift, 0x1F8),
];
const BLOOM: usize = 0x22C;
/// The switches: whether there is a sun or moon, whether it casts shadows, whether its disc is drawn, whether the
/// stars are, the ambient light by height and the lens flare of the sun, which a night has not.
const USE_SUN: usize = 0x3C;
const USE_SUN_SHADOWS: usize = 0x5D;
const USE_MOON_DISC: usize = 0x68;
const USE_STARS: usize = 0xD4;
const USE_HEIGHT_AMBIENT: usize = 0x180;
const USE_LENS_FLARE: usize = 0x200;
/// The size of `environment_properties`.
const SIZE: usize = 0x26C;

/// The sky of this frame, of the match that goes on.
static SKY: GameCell<ThisMatch<Option<Sky>>> = GameCell::new(ThisMatch::NONE);

/// Every frame after the simulation's move, a replay's too.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let sky = world.newest_time().and_then(|now| with_rule(thread, |rule, tables| rule.sky(tables, now.0))?);
    SKY.set(thread, ThisMatch::now(thread, sky));
    Flow::Continue
}

/// The presenter hands the frame's environment to the renderer.
pub fn on_environment(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let sky = SKY.get(ctx.thread()).of(ctx.thread()).flatten();
    mission_light_indoors::scale(sky.map_or(1.0, |sky| sky.get(Knob::Indoors)));
    let Some(sky) = sky else { return Flow::Continue };
    let properties = ctx.reg(Reg::Ebp) as *mut u8;
    if properties.is_null() {
        return Flow::Continue;
    }
    // SAFETY: at this site EBP is the presenter's own `environment_properties` of this frame, `SIZE` bytes that it has
    // built and not yet handed on, and every offset written is inside them (checked at compile time below).
    unsafe {
        for (knob, at) in FLOATS {
            properties.add(at).cast::<f32>().write_unaligned(sky.get(knob));
        }
        properties.add(BLOOM).cast::<f32>().write_unaligned(sky.get(Knob::Bloom));
        let moon = [Knob::MoonRed, Knob::MoonGreen, Knob::MoonBlue].iter().any(|&knob| sky.get(knob) > 0.0);
        for (at, on) in [
            (USE_SUN, true),
            (USE_SUN_SHADOWS, moon),
            (USE_MOON_DISC, sky.get(Knob::MoonDisc) > 0.0),
            (USE_STARS, sky.get(Knob::Stars) > 0.0),
            (USE_HEIGHT_AMBIENT, false),
            (USE_LENS_FLARE, false),
        ] {
            properties.add(at).write(u8::from(on));
        }
    }
    Flow::Continue
}

const _: () = {
    let mut at = 0;
    while at < FLOATS.len() {
        assert!(FLOATS[at].1 + 4 <= SIZE);
        at += 1;
    }
    assert!(BLOOM + 4 <= SIZE && USE_LENS_FLARE < SIZE);
};

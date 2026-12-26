//! Patch 628: the light of a mission's sky (docs/notes/client_patch.md). Which light the world is turned to, over how
//! long and since when stands in the rule's state, patch 600's part of the world, and the crate says what the sky is at
//! a time (`mission_rule::State::sky`). So every game shows the same, one that comes back or plays a replay too.
//!
//! The sky is reckoned after the simulation's move. The frame's environment, which the game builds anew each frame out
//! of the map's, then takes its values on the way to the renderer; the map's own data stays as it is. A match that is no
//! mission, or a mission that names no light, changes nothing.

#![forbid(unsafe_code)]

use mission_rule::{Around, Knob, Sky, water_light};

use crate::mission_light_indoors;
use crate::mission_light_mist;
use crate::mist_sheets;
pub use crate::mission_light_mist::on_mist;
use crate::mission_rule::with_rule;
use crate::this_match::ThisMatch;
use crate::water_light as water;
use crate::vostok::frame_environment::{ByteAt, FloatAt, FrameEnvironment};
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, NoExit};

/// The floats of `environment_properties` that a knob sets, by their offsets (read in
/// `load_environment_properties_impl`, 0x34E1E0).
const FLOATS: [(Knob, FloatAt); 29] = [
    (Knob::MoonTurn, FloatAt::new(0x40)),
    (Knob::MoonHeight, FloatAt::new(0x44)),
    (Knob::MoonStrength, FloatAt::new(0x48)),
    (Knob::MoonRed, FloatAt::new(0x4C)),
    (Knob::MoonGreen, FloatAt::new(0x50)),
    (Knob::MoonBlue, FloatAt::new(0x54)),
    (Knob::MoonSize, FloatAt::new(0x6C)),
    (Knob::MoonDisc, FloatAt::new(0x70)),
    (Knob::MoonSky, FloatAt::new(0x100)),
    (Knob::GodRays, FloatAt::new(0x98)),
    (Knob::Air, FloatAt::new(0xB8)),
    (Knob::Haze, FloatAt::new(0xBC)),
    (Knob::AirAround, FloatAt::new(0xC0)),
    (Knob::HazeAround, FloatAt::new(0xC4)),
    (Knob::Stars, FloatAt::new(0xDC)),
    (Knob::CloudRed, FloatAt::new(0xEC)),
    (Knob::CloudGreen, FloatAt::new(0xF0)),
    (Knob::CloudBlue, FloatAt::new(0xF4)),
    (Knob::CloudSkylight, FloatAt::new(0xFC)),
    (Knob::CloudMoonlight, FloatAt::new(0x104)),
    (Knob::FogRed, FloatAt::new(0x140)),
    (Knob::FogGreen, FloatAt::new(0x144)),
    (Knob::FogBlue, FloatAt::new(0x148)),
    (Knob::FogFar, FloatAt::new(0x150)),
    (Knob::FogNear, FloatAt::new(0x154)),
    (Knob::FogDensity, FloatAt::new(0x158)),
    (Knob::Probes, FloatAt::new(0x178)),
    (Knob::Shine, FloatAt::new(0x17C)),
    (Knob::Blueshift, FloatAt::new(0x1F8)),
];
/// The light from all around, on shining things and on matt ones.
const SHINE: FloatAt = FloatAt::new(0x17C);
const PROBES: FloatAt = FloatAt::new(0x178);
const BLOOM: FloatAt = FloatAt::new(0x22C);
const MOON_SIZE: FloatAt = FloatAt::new(0x6C);
/// The switches: whether there is a sun or moon, whether it casts shadows, whether its disc is drawn, whether the
/// stars are, the ambient light by height and the lens flare of the sun, which a night has not.
const USE_SUN: ByteAt = ByteAt::new(0x3C);
const USE_SUN_SHADOWS: ByteAt = ByteAt::new(0x5D);
const USE_MOON_DISC: ByteAt = ByteAt::new(0x68);
const USE_STARS: ByteAt = ByteAt::new(0xD4);
const USE_HEIGHT_AMBIENT: ByteAt = ByteAt::new(0x180);
const USE_LENS_FLARE: ByteAt = ByteAt::new(0x200);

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
    mission_light_mist::follow(sky.as_ref());
    mist_sheets::follow(ctx.thread(), sky.as_ref());
    let environment = FrameEnvironment::at(ctx);
    // The map's own values, read before the sky's take their place.
    water::follow(ctx, sky.zip(environment.as_ref()).map(|(sky, map)| {
        water_light(
            Around { shine: map.get(SHINE), probes: map.get(PROBES) },
            Around { shine: sky.get(Knob::Shine), probes: sky.get(Knob::Probes) },
        )
    }));
    let (Some(sky), Some(mut environment)) = (sky, environment) else { return Flow::Continue };
    for (knob, at) in FLOATS {
        environment.set(at, sky.get(knob));
    }
    environment.set(BLOOM, sky.get(Knob::Bloom));
    // The disc is drawn without its texture too, as a black circle: a sky with no moon in it has a disc of no size.
    if sky.get(Knob::MoonDisc) <= 0.0 {
        environment.set(MOON_SIZE, 0.0);
    }
    let moon = [Knob::MoonRed, Knob::MoonGreen, Knob::MoonBlue].iter().any(|&knob| sky.get(knob) > 0.0);
    for (at, on) in [
        (USE_SUN, true),
        (USE_SUN_SHADOWS, moon),
        (USE_MOON_DISC, sky.get(Knob::MoonDisc) > 0.0),
        (USE_STARS, sky.get(Knob::Stars) > 0.0),
        (USE_HEIGHT_AMBIENT, false),
        (USE_LENS_FLARE, false),
    ] {
        environment.switch(at, on);
    }
    Flow::Continue
}

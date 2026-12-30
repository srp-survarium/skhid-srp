//! The world's events as the hud walks them (patch 191,
//! docs/notes/kill-marker.md): nodes of the core's list (+12744h), each
//! made by game_world_core::new_world_event (0x2D43B0) in the simulation
//! and dropped by a world load after its time (0x2D3700); and the death a
//! kill event names (patch 281, docs/notes/kill-feed-icons.md "One line a
//! death").

use super::context::Context;
use super::types::{GameTime, Place};
use super::world::read;
use crate::raw;

/// A world event's type (+18h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Kind {
    /// A player died (player_events.rs).
    Kill = 0,
    /// Somebody did something with a battery (battery.rs).
    VictoryItemUser = 1,
    /// A player was hit (player_events.rs).
    Hit = 2,
}

impl Kind {
    fn parse(raw: u32) -> Option<Kind> {
        match raw {
            0 => Some(Kind::Kill),
            1 => Some(Kind::VictoryItemUser),
            2 => Some(Kind::Hit),
            _ => None,
        }
    }
}

/// The type of the event on_kill_cross_event just handled
/// (`kill_cross.walked`).
pub fn walked(ctx: &Context<'_>) -> Option<Kind> {
    // SAFETY: the context is this site's: EDI the world event the walker
    // gave the handler, a node of the world's list, alive while it walks.
    unsafe { Kind::parse(read(raw::site::kill_cross_walked::event(ctx)?.kind())) }
}

/// A life of a place: its spawn time, ms (the player's +328h). Two lives of
/// a place never share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life(u32);

impl Life {
    pub fn spawned_at(ms: u32) -> Life {
        Life(ms)
    }
}

/// A death as the world names it: the place and the life that ended. A
/// death made again (a frame's re-step, a re-simulation) names the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Death {
    pub place: Place,
    pub life: Life,
}

/// Files what happened in `core`'s world at `now`: `tell` writes what is its kind's own.
///
/// # Safety
/// `core` is a live match's, on its own thread.
pub(super) unsafe fn file(core: raw::CoreWorld, now: engine_math::GameTime, kind: Kind, tell: impl FnOnce(raw::WorldEvent)) {
    // SAFETY: the caller's; the event is the world's own, new, and is filed once.
    unsafe {
        let event = raw::engine_world_event_new(Some(core.world_events())).expect("world event: room for one");
        event.time().write(now.0);
        event.kind().write(kind as u32);
        tell(event);
        raw::engine_world_event_file(Some(event), Some(core));
    }
}

/// The death the kill event at the kill feed's line names (`kill_feed.line`);
/// None for an event that is not a kill or a place past the roster.
pub fn line_death(ctx: &Context<'_>) -> Option<Death> {
    // SAFETY: the site's EDI, the kill event on_world_event hands the line, a
    // node of the world's list, alive while the walker walks it.
    let event = unsafe { raw::site::kill_feed_line::event(ctx) }?;
    // SAFETY: as above: its type, its victim's place and the life that
    // ended (player_events.rs).
    let (kind, place, life) = unsafe { (read(event.kind()), read(event.victim()), read(event.life())) };
    if Kind::parse(kind) != Some(Kind::Kill) {
        return None;
    }
    Some(Death { place: Place::new(u32::from(place))?, life: Life(life) })
}

/// A shown line that changes the local player's headshot count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalLine {
    Death,
    Headshot(Life),
}

pub fn local_line(ctx: &Context<'_>, death: Death) -> Option<LocalLine> {
    use raw::site::kill_feed_line as site;
    // SAFETY: on_player_killed's arguments and the UI passed by the walker
    // are live through this hook.
    let frame = unsafe { site::frame(ctx) }?;
    // SAFETY: the live HUD's world, as above.
    let world = unsafe { frame.ui()?.world()? };
    let player = super::world::GameWorld::of(world, ctx.thread()).network_client()?.local_player()?;
    let local = Place::new(u32::from(player.place()))?;
    // A suicide or a death without a killer still ends this run.
    if local == death.place {
        return Some(LocalLine::Death);
    }
    // SAFETY: as above. The cause is the low byte, separate from the
    // other icons carried in the same argument.
    let (killer, cause) = unsafe { (read(frame.killer()), read(frame.cause())) };
    if cause != 1 || Place::new(u32::from(killer))? != local || !player.alive() {
        return None;
    }
    // The HUD waits for a sealed event. A fast respawn can precede its line.
    // SAFETY: the walker still owns this same kill event while adding its line.
    let time = GameTime(unsafe { read(site::event(ctx)?.time()) });
    let spawn = GameTime(player.spawned());
    spawn.not_after(time).then_some(LocalLine::Headshot(Life(spawn.0)))
}

/// A hit event the hud's walker handed sealed (`hud.world_event_hit`): the
/// world past the event horizon has it, so no late input can take it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SealedHit {
    pub shooter: Place,
    pub victim: Place,
    pub time: u32,
}

/// The hit event at `hud.world_event_hit`, when the walker handed it sealed
/// and both places are places (a hit without a shooter has 0FFh).
pub fn sealed_hit(ctx: &Context<'_>) -> Option<SealedHit> {
    use raw::site::hud_world_event_hit as site;
    // SAFETY: the context is this site's: EDI the event the walker handed
    // on_world_event, a node of the world's list alive while it walks; the
    // frame's sealed byte the function's own argument.
    unsafe {
        if read(site::frame(ctx)?.sealed()) == 0 {
            return None;
        }
        let event = site::event(ctx)?;
        Some(SealedHit {
            shooter: Place::new(u32::from(read(event.hit_shooter())))?,
            victim: Place::new(u32::from(read(event.hit_victim())))?,
            time: read(event.time()),
        })
    }
}

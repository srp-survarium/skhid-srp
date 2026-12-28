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
pub enum Kind {
    /// generate_killed_event (0x2DA3A8).
    Kill,
    /// A victory item's (a battery's) user (0x300B4A, 0x301004).
    VictoryItemUser,
    /// generate_hit_event (0x2DA054).
    Hit,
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
/// a place never share it. One who was helped up (patch 609) counts as having
/// a new one, a millisecond on for each time: no spawn follows another so soon.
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

/// Writes the victim's life into the kill event generate_killed_event is
/// filling (`kill_feed.weapon_icon`), for the kill feed's line to name its
/// death. `helped_up`: how often he was in it.
pub fn note_life(ctx: &Context<'_>, helped_up: impl FnOnce(u8) -> u8) {
    use raw::site::kill_feed_weapon_icon as site;
    // SAFETY: the site's EAX, the event new_world_event just made (its +8
    // zeroed, nothing of the game's reads it), and ESI, its victim, both
    // alive while generate_killed_event runs, on its thread.
    let (Some(event), Some(victim)) = (unsafe { site::event(ctx) }, unsafe { site::victim(ctx) }) else { return };
    // SAFETY: as above: the victim's spawn time and place.
    let (spawned, place) = unsafe { (read(victim.spawned()), read(victim.place())) };
    let life = spawned.wrapping_add(u32::from(helped_up(place)));
    // SAFETY: as above: the event's own +8, ours.
    unsafe { event.life().write_volatile(life) };
}

/// The death the kill event at the kill feed's line names (`kill_feed.line`);
/// None for an event that is not a kill or a place past the roster.
pub fn line_death(ctx: &Context<'_>) -> Option<Death> {
    // SAFETY: the site's EDI, the kill event on_world_event hands the line, a
    // node of the world's list, alive while the walker walks it.
    let event = unsafe { raw::site::kill_feed_line::event(ctx) }?;
    // SAFETY: as above: its type, its victim's place and the life
    // note_life wrote with it.
    let (kind, place, life) = unsafe { (read(event.kind()), read(event.victim()), read(event.life())) };
    if Kind::parse(kind) != Some(Kind::Kill) {
        return None;
    }
    Some(Death { place: Place::new(u32::from(place))?, life: Life(life) })
}

/// Writes `marks` of the victim's place and the killer's (a place or 0xFF) into the kill event that
/// generate_killed_event is filling (`kill_feed.weapon_icon`); None writes nothing.
pub fn note_men(ctx: &Context<'_>, marks: impl FnOnce(u8, u8) -> Option<[u8; 2]>) {
    use raw::site::kill_feed_weapon_icon as site;
    // SAFETY: the site's EAX, the event new_world_event just made, and the function's frame, both alive while
    // generate_killed_event runs, on its thread.
    let (Some(event), Some(frame)) = (unsafe { site::event(ctx) }, unsafe { site::frame(ctx) }) else { return };
    // SAFETY: as above: the event's victim, written already, and the function's second argument.
    let (victim, killer) = unsafe { (read(event.victim()), read(frame.killer())) };
    let Some([victim, killer]) = marks(victim, killer) else { return };
    // SAFETY: as above: the event's own +6 and +7, ours.
    unsafe {
        event.victim_man().write_volatile(victim);
        event.killer_man().write_volatile(killer);
    }
}

/// The death of the kill feed's line: its places (the killer's a place or 0xFF) and what [`note_men`] wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineKill {
    pub victim: u8,
    pub killer: u8,
    pub marks: [u8; 2],
}

/// The death that the kill feed's line is about to tell of (`kill_feed.line`).
pub fn line_kill(ctx: &Context<'_>) -> Option<LineKill> {
    // SAFETY: the site's EDI, the kill event on_world_event hands the line, a node of the world's list, alive while
    // the walker walks it.
    let event = unsafe { raw::site::kill_feed_line::event(ctx) }?;
    // SAFETY: as above.
    let (kind, victim, killer, marks) = unsafe {
        let marks = [read(event.victim_man()), read(event.killer_man())];
        (read(event.kind()), read(event.victim()), read(event.killer()), marks)
    };
    (Kind::parse(kind) == Some(Kind::Kill)).then_some(LineKill { victim, killer, marks })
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

//! Patch 279, Arms Race (docs/notes/arms-race.md, "The rule in the world"): the game's side of a
//! kill as the rule hears it. What generate_killed_event's frame says at `player.killed_event`
//! (0x2DA3DF): the victim's and the killer's places and what killed (the bullet's gun by its dict
//! id, or a battery strike). Nothing here keeps state.

use super::context::Context;
use super::world::read;
use crate::raw;

/// The killer byte of a kill with no killer (an anomaly, a fall's own).
const NO_PLACE: u8 = 0xFF;

/// What made a kill, as the frame shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Killing {
    /// A bullet of a gun (a shot or a stock strike), by the gun's dict id.
    Gun(u16),
    /// A battery strike (patch 143's melee bullet of a battery's carrier).
    BatteryStrike,
    /// No bullet (a grenade, a trap, an anomaly, a fall), or one of no gun.
    Other,
}

/// A kill at `player.killed_event`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kill {
    pub killer: u8,
    pub victim: u8,
    pub killing: Killing,
    /// The hit's time (the world's ms).
    pub time: u32,
}

/// The kill generate_killed_event is reporting, if it has a killer.
pub fn kill(ctx: &Context<'_>) -> Option<Kill> {
    use raw::site::player_killed_event as site;
    // SAFETY: generate_killed_event's live victim and frame, on its thread; the frame's bullet
    // (0 when none) alive while the function runs, its gun item and dictionary entry too.
    unsafe {
        let (victim, frame) = (site::victim(ctx)?, site::frame(ctx)?);
        let killer = read(frame.killer());
        if killer == NO_PLACE {
            return None;
        }
        let killing = match frame.bullet() {
            None => Killing::Other,
            Some(bullet) if super::battery::struck_by_battery(bullet) => Killing::BatteryStrike,
            Some(bullet) => bullet
                .weapon_item()
                .and_then(|item| item.entry())
                .map_or(Killing::Other, |entry| Killing::Gun(read(entry.dict_id()))),
        };
        Some(Kill { killer, victim: read(victim.place()), killing, time: read(frame.time()) })
    }
}

//! The native side of a bear trap that belongs to nobody. What is read of the game stands in
//! docs/notes/bear_traps.md, "Nobody's traps".

use mission_rule::Place;

use super::context::Context;
use super::technical;
use super::world::read;
use crate::raw;

/// Whether the set belongs to nobody. A pocket's does not: its inventory has its holder.
///
/// # Safety
/// `set` is a live set of traps.
unsafe fn nobodys(set: raw::BoobyTrapSet) -> bool {
    // SAFETY: the caller's: the set's item, its inventory and that one's holder.
    unsafe { set.item().inventory().and_then(|inventory| inventory.holder()).is_none() }
}

/// At `trap.stepped_on`: whether it is a trap of nobody's, whose hit then has no cause.
pub fn stepped_on(ctx: &Context<'_>) -> bool {
    // SAFETY: on_enter's frame: its live sensor, that one's trap and set, and its own local.
    unsafe {
        let Some(frame) = raw::site::trap_stepped_on::frame(ctx) else { return false };
        let set = frame.sensor().and_then(|sensor| sensor.trap().set());
        if !set.is_some_and(|set| nobodys(set)) {
            return false;
        }
        *frame.cause() = 0;
        true
    }
}

/// A player who meets a trap of nobody's.
pub struct Step {
    pub(super) trap: raw::BoobyTrapCore,
    /// The player's place.
    pub victim: Option<Place>,
}

impl Step {
    /// At `artefact.trap_contact`, where every sensor's new contacts pass before the sensor is asked
    /// who is nearest; none for another sensor's, for a trap with an owner and for what is no player.
    pub fn at(ctx: &Context<'_>) -> Option<Step> {
        use raw::site::artefact_trap_contact as site;
        // SAFETY: query_overlapping_objects keeps its sensor and this contact alive until its loop is
        // over; a trap's sensor is a part of its trap; the owner's cast is the one the trap measures
        // distance by.
        unsafe {
            let sensor = site::sensor(ctx)?;
            if *sensor.vtable() != raw::image::TRAP_SENSOR_VTABLE {
                return None;
            }
            let trap = sensor.trap();
            if !nobodys(trap.set()?) {
                return None;
            }
            let owner = site::contact(ctx)?.holder()?.object()?.owner()?;
            let player = raw::engine_collision_owner(Some(owner))?;
            Some(Step { trap, victim: Place::new(read(player.place())) })
        }
    }
}

/// At `trap.victim_side`: whether the trap that a player has stepped on is nobody's.
pub fn nobodys_step(ctx: &Context<'_>) -> bool {
    // SAFETY: on_enter's live sensor, its trap and set.
    unsafe {
        raw::site::trap_victim_side::sensor(ctx).and_then(|sensor| sensor.trap().set()).is_some_and(|set| nobodys(set))
    }
}

/// At `trap.hit_amount`: the damage of a hit by a trap of nobody's, which no one's skill changes.
pub fn plain_amount(ctx: &Context<'_>) -> Option<f32> {
    use raw::site::trap_hit_amount as site;
    // SAFETY: apply_damage's live set and the hit of it that it is at.
    unsafe {
        let (set, part) = (site::set(ctx)?, site::part(ctx)?);
        nobodys(set).then(|| read(part.amount()))
    }
}

/// At `trap.hit_counted`: whether nobody's trap has caught someone, a catch of no one's.
pub fn uncounted(ctx: &Context<'_>) -> bool {
    // SAFETY: apply_damage's live trap and its set.
    unsafe { raw::site::trap_hit_counted::trap(ctx).and_then(|trap| trap.set()).is_some_and(|set| nobodys(set)) }
}

/// At `trap.defuse_end`: whether the trap is nobody's.
pub fn defused(ctx: &Context<'_>) -> bool {
    // SAFETY: use_execute's live set.
    unsafe { raw::site::trap_defuse_end::set(ctx).is_some_and(|set| nobodys(set)) }
}

/// At `trap.mark`: whether the trap is nobody's.
pub fn unmarked(ctx: &Context<'_>) -> bool {
    // SAFETY: the live set of a trap in the world.
    unsafe { raw::site::trap_mark::set(ctx).is_some_and(|set| nobodys(set)) }
}

/// The mark of a kill whose killer is a trap of nobody's (kill_feed_026g.asm, NOBODYS_TRAP).
const NOBODYS_TRAP: u8 = 8;

/// At `kill_feed.weapon_icon`: a kill by a trap of nobody's is marked, for its row in the kill list.
pub fn mark_kill(ctx: &Context<'_>) {
    use raw::site::kill_feed_weapon_icon as site;
    // SAFETY: the event that generate_killed_event fills; its frame's live source, none for a death
    // that no item made.
    unsafe {
        let source = site::frame(ctx).and_then(|frame| frame.source()).and_then(|item| technical::trap_set(item));
        if let (Some(event), Some(set)) = (site::event(ctx), source)
            && nobodys(set)
        {
            *event.marks() = read(event.marks()) | NOBODYS_TRAP;
        }
    }
}

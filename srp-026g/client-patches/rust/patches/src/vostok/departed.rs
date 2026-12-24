//! A place leaves the match and enters it again (patch 425): the two points
//! of a tick's events where the game takes a place out of its world and
//! puts it in, and what of the place outlives that, beside its world state:
//! the kit it is in, its profile's items, with what is left of each, and its
//! kits' guns.
//!
//! A leave runs the rules first (the respawn rule's takes the place's
//! player out of the world, whose removal adds what the kit still has back
//! onto the profile's items, `unload_to_profile` 0x2FD2D0), then clears the
//! place's bit (`world_core.place_left`). An entry sets the bit
//! (`world_core.place_entered`) before the rules hear of it, and the tick's
//! spawn, which takes the kit from the profile (`setup_from_profile`
//! 0x2FCB70), comes after the events.
//!
//! Every field is fields_026g.tsv's.

use srp_validate::Place;
use srp_validate::world::Stored;
use weapon_pickup::Kit;

use super::context::Context;
use super::hook::Thread;
use super::weapon_stats::Statistics;
use super::world::{read, Player, WorldKey};
use crate::raw;

/// A place's kits.
const KITS: usize = 3;
/// The inventory's grenade slot of none (m_grenade_slot 17h, the
/// constructor's 0x2FC53D; its 23 slots).
const NO_GRENADE: u32 = 0x17;

/// A place at its leave or its entry: every kit it has is there, none of
/// them in the world.
pub struct Turn<'t> {
    core: raw::CoreWorld,
    place: Place,
    entry: raw::CorePlace,
    thread: &'t Thread,
}

/// At `world_core.place_left`: the place, taken out of the world.
pub fn left<'t>(ctx: &'t Context<'_>) -> Option<Turn<'t>> {
    use raw::site::world_core_place_left as site;
    // SAFETY: the context is this site's: the live core and its place.
    unsafe { Turn::of(ctx.thread(), site::core(ctx)?, site::place(ctx)) }
}

/// At `world_core.place_entered`: the place, about to be put in.
pub fn entered<'t>(ctx: &'t Context<'_>) -> Option<Turn<'t>> {
    use raw::site::world_core_place_entered as site;
    // SAFETY: the context is this site's: the live core and its place.
    unsafe { Turn::of(ctx.thread(), site::core(ctx)?, site::place(ctx)) }
}

impl<'t> Turn<'t> {
    /// None for a place the match has none of.
    ///
    /// # Safety
    /// `core` is the live world core of the hook the caller is in.
    unsafe fn of(thread: &'t Thread, core: raw::CoreWorld, place: u32) -> Option<Turn<'t>> {
        let place = Place::new(u8::try_from(place).ok()?)?;
        // SAFETY: the caller's: the core's places vector, the place bounded
        // by its end before its entry is reached.
        unsafe {
            let (first, end) = (core.places()?, core.places_end()?);
            (place.index() < end.index_from(first)?)
                .then(|| Turn { core, place, entry: first.at(place.index()), thread })
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// The match, as the weapon-pickup records know it.
    pub fn world(&self) -> WorldKey {
        WorldKey::of(self.core)
    }

    /// The match's statistics, whose section of a world the notes are in.
    pub fn statistics(&self) -> Option<Statistics> {
        // SAFETY: the live core's statistics handler (0 outside a match).
        unsafe { Some(Statistics::of(self.core.statistics()?.shared())) }
    }

    /// The players of the kits the place has.
    fn players(&self) -> impl Iterator<Item = raw::Player> {
        let entry = self.entry;
        // SAFETY: the live entry's three kits' players, each alive with the
        // core or 0 (a kit the match did not send).
        (0..KITS).filter_map(move |kit| unsafe { entry.kits().at(kit).player() })
    }

    /// The kit the place is in (the spawn's `[place + 0Ch]`, 0x316DCF).
    pub fn kit(&self) -> Option<Kit> {
        // SAFETY: the live entry's kit byte.
        Kit::new(unsafe { read(self.entry.kit()) })
    }

    /// The place's player of `kit`, if it has one.
    fn player_of(&self, kit: Kit) -> Option<raw::Player> {
        // SAFETY: the live entry's three kits, as in `players`.
        unsafe { self.entry.kits().at(usize::from(kit.get())).player() }
    }

    /// The items of the place's profile, one for its three kits, and their
    /// count.
    fn items(&self) -> Option<(raw::ItemRecord, usize)> {
        // SAFETY: a live player's match profile; its count of items in use.
        unsafe {
            let profile = self.players().next()?.profile()?;
            Some((profile.items(), usize::from(read(profile.item_count()))))
        }
    }

    /// What each item of the place's profile has in store: a stack's amount
    /// or a condition.
    pub fn stored(&self) -> Option<Stored> {
        let (items, count) = self.items()?;
        // SAFETY: `at` is under the profile's count.
        Stored::of((0..count).map(|at| unsafe { read(items.at(at).condition_or_stack()) }))
    }

    /// Puts the place in `kit`, what its next spawn is a change from, with
    /// `stored` in its profile's items: its player of that kit then. None, and
    /// nothing put, where the place has no such kit or its profile another
    /// count of items.
    pub fn give_back(&self, kit: Kit, stored: &Stored) -> Option<Player<'t>> {
        let values = stored.items();
        // The spawn takes the player of the kit unasked (0x316DD7).
        let this = self.player_of(kit)?;
        let (items, _) = self.items().filter(|&(_, count)| count == values.len())?;
        // SAFETY: the live entry, out of the world, so no player of it is in
        // use; each `at` is under the profile's count.
        unsafe {
            self.entry.kit().write(kit.get());
            for (at, &value) in values.iter().enumerate() {
                items.at(at).condition_or_stack().write(value);
            }
        }
        Some(Player { this, thread: self.thread })
    }

    /// The place's kits as new ones: every gun as a spawn into another kit
    /// leaves one (patch 10) and a pickup's is (its pressure and heat), what a
    /// gun keeps through its player's lives, gone; and no grenade chosen. A
    /// player who went with the grenade key held left it chosen: only the
    /// key's release (0x309DFD) and a death (0x2FCA50) let go of it, and a
    /// removal is neither.
    pub fn renew_kits(&self) {
        for player in self.players() {
            // SAFETY: a live player's inventory; the place is out of the
            // world, so nothing of it is in use.
            unsafe {
                if let Some(inventory) = player.inventory() {
                    super::pickup::renew_guns(self.thread, inventory);
                    inventory.grenade_slot().write(NO_GRENADE);
                }
            }
        }
    }
}

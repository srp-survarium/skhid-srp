//! Courier's part of a spawn (patch 109, crate::artefact_courier): at its end, the new
//! kit's player and its place's kits. The move is the inventory's (`Inventory::take_from_kit`).
use super::inventory::Inventory;
use super::world::read;
use super::{Thread, artefact_skills};
use crate::artefact_courier::{Carried, Kit};
use crate::artefact_skills::Skills;
use crate::raw;

/// The spawn's end: the new kit's player, initialised and in the world.
pub struct Spawned<'t> {
    player: raw::Player,
    world: raw::CoreWorld,
    entry: raw::CorePlace,
    place: u8,
    kit: Kit,
    thread: &'t Thread,
}

impl<'t> Spawned<'t> {
    /// # Safety
    /// `player` is live, on the match's thread, and just spawned at `place`.
    pub(super) unsafe fn of(player: raw::Player, place: u8, thread: &'t Thread) -> Option<Spawned<'t>> {
        // SAFETY: the live player's world core; its places vector, bounded by its end.
        let (world, entry) = unsafe {
            let world = player.world_core()?;
            let (first, end) = world.places().zip(world.places_end())?;
            (world, (usize::from(place) < end.index_from(first)?).then(|| first.at(usize::from(place)))?)
        };
        // SAFETY: the live entry's kit, the spawn's new one (0x316DE3).
        let kit = Kit::parse(unsafe { read(entry.kit()) })?;
        // The spawn's player is its place's current kit's.
        (Self::kit_player(entry, kit)? == player).then_some(Spawned { player, world, entry, place, kit, thread })
    }

    fn kit_player(entry: raw::CorePlace, kit: Kit) -> Option<raw::Player> {
        // SAFETY: the live entry's three kit players, kept while the match lasts.
        unsafe {
            match kit.get() {
                0 => entry.kit0(),
                1 => entry.kit1(),
                _ => entry.kit2(),
            }
        }
    }

    pub fn place(&self) -> u8 {
        self.place
    }

    pub fn kit(&self) -> Kit {
        self.kit
    }

    /// The new kit's packed artefact skills.
    pub fn skills(&self) -> Skills {
        artefact_skills::skills(self.player)
    }

    /// The artefacts the death left in kit `from` into this kit's empty containers.
    pub fn carry_from(&self, from: Kit) -> Carried {
        let Some(donor) = Self::kit_player(self.entry, from).filter(|&donor| donor != self.player) else {
            return Carried::default();
        };
        match (Inventory::of_player(self.player, self.thread), Inventory::of_player(donor, self.thread)) {
            (Some(mut recipient), Some(mut donor)) => recipient.take_from_kit(&mut donor, self.world),
            _ => Carried::default(),
        }
    }
}

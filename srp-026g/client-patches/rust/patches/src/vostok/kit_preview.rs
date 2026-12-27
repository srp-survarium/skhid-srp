//! The local player's three kits as the kit screen's panel shows them (patch 530,
//! crate::kit_preview): the match's own kit players, which it keeps from its start to its end.
use super::inventory::{Inventory, SLOTS};
use super::ui::GameWorldUi;
use super::world::read;
use super::{HudCall, Thread, artefact_skills, technical};
use crate::artefact_courier::Kit;
use crate::artefact_skills::Skills;
use crate::kit_preview::POSITIONS;
use crate::medical_skills::MAX_POCKETS;
use crate::raw;

/// The first quick position (slots 13..18).
const FIRST_POCKET: u8 = 13;

pub struct LocalKits<'c> {
    entry: raw::CorePlace,
    world: raw::CoreWorld,
    place: u8,
    thread: &'c Thread,
}

impl<'c> LocalKits<'c> {
    /// The kits of the player whose hud called; none without a match.
    pub fn of(call: &'c HudCall<'_>) -> Option<LocalKits<'c>> {
        let ui = call.hud().raw();
        let place = GameWorldUi::of(ui, call.thread()).game_world(call.thread())?.network_client()?.local_profile()?;
        // SAFETY: the calling hud's world, its match and the match's core live for the call, on the
        // game's thread; the place is checked against the places' end.
        unsafe {
            let world = ui.world()?.pvp_match()?.core();
            let (first, end) = world.places().zip(world.places_end())?;
            let entry = (usize::from(place) < end.index_from(first)?).then(|| first.at(usize::from(place)))?;
            Some(LocalKits { entry, world, place, thread: call.thread() })
        }
    }

    pub fn place(&self) -> u8 {
        self.place
    }

    /// The kit the player is in, or died in: the one its next spawn leaves.
    pub fn current(&self) -> u8 {
        // SAFETY: the live entry's kit byte.
        unsafe { read(self.entry.kit()) }
    }

    fn player(&self, kit: Kit) -> Option<raw::Player> {
        // SAFETY: the live entry's three kit players, kept while the match lasts.
        unsafe { self.entry.kits().at(usize::from(kit.get())).player() }
    }

    /// The kit's modifiers as srp sent them: its skills and its set's bonus.
    fn modifiers(&self, kit: Kit) -> Option<raw::PlayerParamsModifiersContainer> {
        // SAFETY: the kit player's match profile, which has three kits.
        unsafe { Some(self.player(kit)?.profile()?.kits().at(usize::from(kit.get())).modifiers()) }
    }

    /// The kit's packed artefact skills.
    pub fn skills(&self, kit: Kit) -> Skills {
        self.modifiers(kit).map(artefact_skills::packed).unwrap_or_default()
    }

    /// The artefacts the kit holds, in container order: their dictionary ids.
    pub fn artefacts(&self, kit: Kit) -> impl Iterator<Item = u16> {
        let inventory = self.player(kit).and_then(|player| Inventory::of_player(player, self.thread));
        inventory.into_iter().flat_map(|inventory| inventory.kit_artefact_ids(self.world))
    }

    /// What the kit's worn items (slots 0..6) add to a modifier: the values the match links into the
    /// kit's lists when the kit is worn (armor::add_modifiers 0x33F3A0), whether it is now or not.
    fn worn(&self, kit: Kit, modifier: usize) -> f32 {
        let Some(inventory) = self.player(kit).and_then(|player| Inventory::of_player(player, self.thread)) else {
            return 0.0;
        };
        technical::WORN.map(|slot| inventory.modifier(slot, modifier)).sum()
    }

    /// The kit's pockets, as the lobby counts them (apply_kit_parameter of `pocket_slots` with its
    /// epilogue's patches): the player's one, the skills', the worn items', the tank skills'.
    pub fn pockets(&self, kit: Kit) -> u8 {
        let (Some(player), Some(modifiers)) = (self.player(kit), self.modifiers(kit)) else { return 0 };
        // SAFETY: the kit's live modifiers.
        let skills = unsafe { read(modifiers.pocket_slots()) };
        let tank = technical::tank_pockets(player, modifiers);
        (1.0 + skills + self.worn(kit, 15) + f32::from(tank)).clamp(0.0, MAX_POCKETS) as u8
    }

    /// The kit's artefact containers, as its spawn lays them (setup_from_profile 0x2FD1C3..0x2FD2A5):
    /// `artefact_slots`, from the first quick position no pocket's item takes, up to slot 18.
    pub fn containers(&self, kit: Kit) -> u8 {
        let (Some(player), Some(modifiers)) = (self.player(kit), self.modifiers(kit)) else { return 0 };
        let Some(inventory) = Inventory::of_player(player, self.thread) else { return 0 };
        // SAFETY: the kit's live modifiers.
        let skills = unsafe { read(modifiers.artefact_slots()) };
        let filled = (FIRST_POCKET..FIRST_POCKET + POSITIONS as u8)
            .take_while(|&slot| slot < SLOTS && inventory.holds_kit_item(slot, self.world))
            .count();
        (skills + self.worn(kit, 14)).clamp(0.0, (POSITIONS - filled) as f32) as u8
    }
}

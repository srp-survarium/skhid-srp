//! What a profile's kits hold in their pockets, read once: the one reader of the pockets (slots 13..=18) for the bots'
//! drug count ([`super::stock::Pantry::of_profile`]) and for the live grenade list
//! (`live_grenades::KitPockets::of_profile`), so both go by the same store the profile was built with
//! (`loadouts::PocketStore`) and a team that plays the other store has the right prior.
//!
//! The client keeps a stack twice (`inventory::setup_from_profile` 0x2FCB70, PROVEN): the slot (`units`, what a
//! life starts with) and the item's storage (`stored`, the profile item's `condition_or_stack`), a spawn fills the
//! slot with `min(units, stored)` and the storage loses it, a death gives back what is left.

use super::live_grenades::Pocketed;
use survarium::quick_order::{Index, KEYS, Order, Place};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::POCKET_SLOTS;
use survarium::v026g::match_msgs::players::Supplies;
use survarium::v026g::match_msgs::static_info::MatchProfile;

/// [Gap 11] A world's word on one pocket's stack: the units in the slot (the item header's `m_amount`, the typed walk's
/// `Left::Amount`, `inventory_item::deserialize` 0x2FFF10) and in the item's storage (the profile item's
/// `amount_in_storage`, `player_profile::serialize_dynamic` 0x2F7CC0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WorldStack {
    pub(super) in_hand: u16,
    pub(super) stored: u32,
}

/// [Gap 11] The stacks a world shows in the pockets of the kit in use: by position in [`POCKET_SLOTS`], the item's
/// dictionary name and its stack. Only a living body's whose items were read (`Supplies::alive`,
/// `Supplies::inventory_read`): a dead one's stacks are back in storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WorldPockets {
    /// The kit in use (`current_index`).
    pub(super) kit: usize,
    pub(super) slots: [Option<(&'static str, WorldStack)>; POCKET_SLOTS.len()],
}

impl WorldPockets {
    /// The pockets of the kit in use in `supplies` (a world's typed walk, `Supplies::of_world`), by the profile's kit
    /// slots. `None` for a dead body, a world whose items were not read, or a kit the profile does not have.
    pub(crate) fn of(supplies: &Supplies, profile: &MatchProfile) -> Option<Self> {
        if !(supplies.alive && supplies.inventory_read) {
            return None;
        }
        let kit = usize::from(supplies.kit);
        let slots = &profile.kits.get(kit)?.slots;
        let dictionary = Dictionary::shared();
        Some(Self {
            kit,
            slots: std::array::from_fn(|i| {
                let (index, _) = slots.get(usize::from(POCKET_SLOTS[i])).copied().flatten()?;
                let item = profile.items.get(usize::from(index))?;
                let name = dictionary.item(item.dict_id)?.name.as_str();
                let left = supplies.items.get(usize::from(index))?;
                Some((name, WorldStack { in_hand: left.in_hand?, stored: left.stored }))
            }),
        })
    }
}

/// A kit's six pockets, by position in [`POCKET_SLOTS`].
type KitSlots = [Option<ProfilePocket>; POCKET_SLOTS.len()];

/// One filled pocket of a kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProfilePocket {
    /// The kit slot it is in (one of [`POCKET_SLOTS`]).
    pub(super) slot: u8,
    /// The dictionary's name of the item.
    pub(super) name: &'static str,
    /// An equipped booster takes pocket space without receiving a quick key.
    pub(super) passive: bool,
    /// Units the slot starts a life with.
    pub(crate) units: u16,
    /// The item's storage behind the slot, for a stack (a unit item has none).
    pub(crate) stored: Option<u32>,
}

/// The pockets (by position in [`POCKET_SLOTS`]) the quick-use keys number, in order: those `present` says hold an item.
/// The one home of the numbering rule: [`QUICK_USE_ORDER`] begins with the six pockets in position order (PROVEN, table
/// 0x925FD8) and the six keys reach the pockets first; the client counts the **items present in the slots**, not their units
/// (`inventory::quick_use_slot` 0x2FE7F0 never reads the stack count, PROVEN), and takes an item out of its slot only when an
/// artefact's stack runs out (`inventory::remove_item` 0x2FC680 has that one direct caller, LIKELY). So a pocket the kit
/// fills at the spawn keeps its number for the whole life however many units are left; every caller passes "the profile
/// fills the slot" (the heal count: [`quick_use_of`]; the live grenade list: `live_grenades::Pockets`). The client step P6-1
/// settles the LIKELY link (`fx-gear-client-tests.md`).
pub(super) fn quick_use_order(present: impl Fn(usize) -> bool) -> impl Iterator<Item = usize> {
    (0..POCKET_SLOTS.len()).filter(move |&i| present(i))
}

/// The quick-use key (0 on) of the pocket in `slot` of `kit`, numbering the pockets the profile fills ([`quick_use_order`]
/// with a pocket holding units at the spawn as present).
pub(super) fn quick_use_of(kit: &KitSlots, slot: u8) -> Option<usize> {
    let at = POCKET_SLOTS.iter().position(|&s| s == slot)?;
    quick_use_order(|i| kit[i].is_some_and(|pocket| pocket.units > 0 && !pocket.passive)).position(|i| i == at)
}

/// Maps each of the six quick-use keys (`key::QUICK[0..6]`) to the pocket index (`0..6` in [`POCKET_SLOTS`]) it
/// activates under a kit's custom [`Order`] (`#2886`), accounting for artefact containers (a worn oxygen tank has no
/// quick key, exe patch 254). Keys bound to an artefact container, or nothing, map to `None`.
pub(super) fn quick_key_pockets(
    order: Order,
    pockets: [Option<Pocketed>; KEYS],
    artefact_containers: usize,
) -> [Option<usize>; KEYS] {
    quick_key_places(order, pockets, artefact_containers).map(|place| match place {
        Some(Place::Pocket(index)) => Some(usize::from(index.get())),
        _ => None,
    })
}

/// The quick key, by its number, that fires the artefact in the kit's first container: the container into which a match
/// puts the one artefact that a man brings (`Artefact::Keeper`). None without a container, or with no key left for it.
pub(super) fn first_artefact_key(order: Order, pockets: [Option<Pocketed>; KEYS], artefact_containers: usize) -> Option<usize> {
    let first = Index::parse(0).map(Place::Container);
    quick_key_places(order, pockets, artefact_containers).iter().position(|&place| place.is_some() && place == first)
}

/// What each quick key uses, in the kit's order: the pockets that take a key and the artefact containers.
fn quick_key_places(order: Order, pockets: [Option<Pocketed>; KEYS], artefact_containers: usize) -> [Option<Place>; KEYS] {
    let mut present = Vec::with_capacity(KEYS);
    for (i, item) in pockets.iter().enumerate() {
        if item.is_some_and(|kind| kind != Pocketed::Booster) && let Some(index) = Index::parse(i as u8) {
            present.push(Some(Place::Pocket(index)));
        }
    }
    let held = pockets.iter().flatten().count();
    for c in 0..artefact_containers.min(KEYS - held) {
        if let Some(index) = Index::parse(c as u8) {
            present.push(Some(Place::Container(index)));
        }
    }
    order.keys(&present).map(|at| at.and_then(|at| present.get(at).copied().flatten()))
}

/// The pockets of every kit of a profile (the first kit's only, when asked).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProfilePockets {
    kits: Vec<KitSlots>,
}

impl ProfilePockets {
    /// The pockets of `profile`'s kits; `all_kits` off reads the first kit only. `None` for a profile with no kit.
    pub(crate) fn of_profile(profile: &MatchProfile, all_kits: bool) -> Option<Self> {
        let dictionary = Dictionary::shared();
        let kits: Vec<KitSlots> = profile
            .kits
            .iter()
            .take(if all_kits { usize::MAX } else { 1 })
            .map(|kit| {
                std::array::from_fn(|i| {
                    let slot = POCKET_SLOTS[i];
                    let (index, units) = kit.slots[usize::from(slot)]?;
                    let item = profile.items.get(usize::from(index))?;
                    let name = dictionary.item(item.dict_id)?.name.as_str();
                    Some(ProfilePocket {
                        passive: survarium::v026g::item_params::item_params(item.dict_id)
                            .is_some_and(|p| p.class == survarium::v026g::item_params::ItemClass::Booster),
                        slot,
                        name,
                        units,
                        stored: dictionary.is_stack(item.dict_id).then_some(item.condition_or_stack),
                    })
                })
            })
            .collect();
        (!kits.is_empty()).then_some(Self { kits })
    }

    /// The kits' pockets, in the profile's order.
    pub(crate) fn kits(&self) -> &[KitSlots] {
        &self.kits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use survarium::v026g::loadouts::{
        BotEquipment, BotMask, BotRole, BotTier, PocketStore, RusherKit, bot_profile_stored,
    };

    fn support(store: PocketStore) -> MatchProfile {
        let equipment = BotEquipment { tier: BotTier::Mid, rusher: RusherKit::ALL[0], mask: BotMask::Table };
        bot_profile_stored(1, 0, BotRole::Support, equipment, store)
    }

    /// A profile's pockets carry the store it was built with: the slot's units and the storage behind it.
    #[test]
    fn the_pockets_of_a_profile_carry_its_store() {
        for (store, expect) in [(PocketStore::PerMatch, None), (PocketStore::PerLife, Some(100))] {
            let pockets = ProfilePockets::of_profile(&support(store), true).expect("a bot has kits");
            assert_eq!(pockets.kits().len(), 3);
            let held: Vec<&ProfilePocket> = pockets.kits()[0].iter().flatten().collect();
            assert!(!held.is_empty(), "the first kit has pockets");
            for pocket in held {
                let stored = pocket.stored.expect("a pocket stack has a storage");
                // The stack of two medkits: 2 in the slot, 100 behind it (or 2: the old kit).
                assert_eq!(stored, expect.unwrap_or_else(|| u32::from(pocket.units)), "{pocket:?}");
            }
        }
        let one = ProfilePockets::of_profile(&support(PocketStore::PerLife), false).unwrap();
        assert_eq!(one.kits().len(), 1);
        let mut none = support(PocketStore::PerLife);
        none.kits.clear();
        assert_eq!(ProfilePockets::of_profile(&none, true), None);
    }

    #[test]
    fn quick_key_pockets_respects_custom_order_and_containers() {
        let p = |n: u8| Some(Place::Pocket(Index::parse(n).unwrap()));
        let c = |n: u8| Some(Place::Container(Index::parse(n).unwrap()));
        let filled = [Some(Pocketed::Other), Some(Pocketed::Other), None, None, None, None];
        // Default order: pockets 0 and 1 on keys 0 and 1, container 0 on key 2 (None).
        assert_eq!(quick_key_pockets(Order::DEFAULT, filled, 1), [Some(0), Some(1), None, None, None, None]);
        // Custom order: container 0 on key 1, pocket 1 on key 5; pocket 0 takes the first free key (0).
        let custom = Order::new([None, c(0), None, None, None, p(1)]).unwrap();
        assert_eq!(quick_key_pockets(custom, filled, 1), [Some(0), None, None, None, None, Some(1)]);
        assert_eq!(first_artefact_key(Order::DEFAULT, filled, 1), Some(2));
        assert_eq!(first_artefact_key(custom, filled, 1), Some(1));
        assert_eq!(first_artefact_key(Order::DEFAULT, filled, 0), None);
        // A booster fills its pocket and takes no key.
        let full = [Some(Pocketed::Booster), Some(Pocketed::Other), Some(Pocketed::Other),
                    Some(Pocketed::Other), Some(Pocketed::Other), None];
        assert_eq!(quick_key_pockets(Order::DEFAULT, full, 1), [Some(1), Some(2), Some(3), Some(4), None, None]);
    }
}

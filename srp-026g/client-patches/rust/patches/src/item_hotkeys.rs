//! Patch 149: a key per item type uses it (the rules: docs/notes/item-hotkeys.md;
//! client_patch.md section 3.105).
//!
//! Sixteen actions of the moved action table (item_hotkeys_026g.asm), one per
//! item type and two for a group (the next artefact, the next medkit: the
//! first of the group a press would use now), unbound until a player binds
//! them in Options, Controls. A key of them is a press of the quick-use key of
//! the quick slot that holds its item:
//! at the input builder's end, before patch 78's chord reads the mask (the
//! chain's order 0), each of them the builder would find (the test it makes
//! for every bit: action_present, whatever the state) sets the quick-use bit
//! of the first quick slot whose item is of its type, in the game's order of
//! the quick slots (the hud's). An item's type is in its data: its config's
//! `srp_hotkey` names its key, a medicine's influences say whether it heals,
//! its class whether it is an oxygen pack, an artefact or a grenade; no
//! dictionary id is in the code. Nothing of that type: nothing. Only the input a
//! key makes changes: a game without the patch plays the bits it relays.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use artefact_carry::carry::QuickSlot;

use crate::vostok::drug::Effect;
use crate::vostok::inventory::{ItemClass, QuickItem, Readiness};
use crate::vostok::{Action, ActionMask, Context, Flow, InputHandler, NoExit};

/// A key of an item type: the items whose data names it, the oxygen packs'
/// class, or a group's first ready item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKey {
    Onyx,
    Spring,
    Lifebone,
    Bandages,
    Medikit,
    MilitaryMedkit,
    BlackMarketMedkit,
    ScienceMedkit,
    Antitoxin,
    Painkiller,
    Rgd5,
    RdgM,
    Trap,
    OxygenTank,
    NextArtefact,
    NextMedkit,
}

/// The keys an item's data names: its config's `srp_hotkey` is the key's
/// action name, as `actions` (item_hotkeys_026g.asm) and user.cfg have it
/// (scripts/content-edit/item-hotkeys-1.json gives today's items theirs).
const NAMED: [(ItemKey, &CStr); 13] = [
    (ItemKey::Onyx, c"use_onyx"),
    (ItemKey::Spring, c"use_spring"),
    (ItemKey::Lifebone, c"use_lifebone"),
    (ItemKey::Bandages, c"use_bandages"),
    (ItemKey::Medikit, c"use_medkit"),
    (ItemKey::MilitaryMedkit, c"use_military_medkit"),
    (ItemKey::BlackMarketMedkit, c"use_blackmarket_medkit"),
    (ItemKey::ScienceMedkit, c"use_science_medkit"),
    (ItemKey::Antitoxin, c"use_antitoxin"),
    (ItemKey::Painkiller, c"use_painkiller"),
    (ItemKey::Rgd5, c"use_rgd5"),
    (ItemKey::RdgM, c"use_rdgm"),
    (ItemKey::Trap, c"use_trap"),
];

impl ItemKey {
    pub const ALL: [ItemKey; 16] = [
        ItemKey::Onyx,
        ItemKey::Spring,
        ItemKey::Lifebone,
        ItemKey::Bandages,
        ItemKey::Medikit,
        ItemKey::MilitaryMedkit,
        ItemKey::BlackMarketMedkit,
        ItemKey::ScienceMedkit,
        ItemKey::Antitoxin,
        ItemKey::Painkiller,
        ItemKey::Rgd5,
        ItemKey::RdgM,
        ItemKey::Trap,
        ItemKey::OxygenTank,
        ItemKey::NextArtefact,
        ItemKey::NextMedkit,
    ];

    /// The key an item's `srp_hotkey` names; none for a name of no item key.
    pub fn named(name: &CStr) -> Option<ItemKey> {
        NAMED.iter().find(|(_, named)| *named == name).map(|&(key, _)| key)
    }

    /// Its action: its row of `actions` (item_hotkeys_026g.asm) and of the
    /// options' `controls` (hide_ui_026g.asm), 4Ah..59h: bindings the patch
    /// adds to the key binder's (60h, not the game's 48h).
    pub const fn action(self) -> Action {
        Action(match self {
            ItemKey::Onyx => 0x4A,
            ItemKey::Spring => 0x4B,
            ItemKey::Lifebone => 0x4C,
            ItemKey::Bandages => 0x4D,
            ItemKey::Medikit => 0x4E,
            ItemKey::MilitaryMedkit => 0x4F,
            ItemKey::BlackMarketMedkit => 0x50,
            ItemKey::ScienceMedkit => 0x51,
            ItemKey::Antitoxin => 0x52,
            ItemKey::Painkiller => 0x53,
            ItemKey::Rgd5 => 0x54,
            ItemKey::RdgM => 0x55,
            ItemKey::Trap => 0x56,
            ItemKey::OxygenTank => 0x57,
            ItemKey::NextArtefact => 0x58,
            ItemKey::NextMedkit => 0x59,
        })
    }

    /// Whether a press of it uses `item`: any oxygen pack (a kit has one back),
    /// a ready artefact, a ready medicine that heals (the medkits and the
    /// bandages: not the antitoxin or the painkiller), or an item whose data
    /// names it.
    fn uses(self, item: QuickItem) -> bool {
        match self {
            ItemKey::OxygenTank => matches!(item.class, ItemClass::OxygenTank(_)),
            ItemKey::NextArtefact => item.class == ItemClass::Artefact(Readiness::Ready),
            ItemKey::NextMedkit => item.class == ItemClass::Medicine(Readiness::Ready, Effect::Heals),
            named => item.key == Some(named),
        }
    }
}

/// The first of the six quick slots whose item `wanted` (`holds`: what a
/// quick slot holds), none when no quick slot of the six holds one.
fn first(holds: impl Fn(QuickSlot) -> Option<QuickItem>, wanted: impl Fn(QuickItem) -> bool) -> Option<QuickSlot> {
    (0..6).filter_map(QuickSlot::parse).find(|&slot| holds(slot).is_some_and(&wanted))
}

/// The quick slot a key uses.
pub fn quick_slot(key: ItemKey, holds: impl Fn(QuickSlot) -> Option<QuickItem>) -> Option<QuickSlot> {
    first(holds, |item| key.uses(item))
}

/// The quick slot the grenade key throws from: the first holding a grenade.
pub fn grenade_slot(holds: impl Fn(QuickSlot) -> Option<QuickItem>) -> Option<QuickSlot> {
    first(holds, |item| item.class == ItemClass::Grenade)
}

/// The quick-use bits the keys of `pressed` make: each its item's first quick
/// slot's (`holds`: what a quick slot holds), none for an item no quick slot
/// of the six holds.
fn quick_bits(pressed: impl Iterator<Item = ItemKey>, holds: impl Fn(QuickSlot) -> Option<QuickItem>) -> ActionMask {
    pressed
        .filter_map(|key| quick_slot(key, &holds))
        .fold(ActionMask::NONE, |bits, slot| bits.union(ActionMask::quick_use(slot)))
}

/// The input builder's end (process_first_person_mode's epilogue, its early
/// exit too), before patch 78's chord.
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return Flow::Continue };
    let mut pressed = ItemKey::ALL.into_iter().filter(|key| handler.action_present(key.action())).peekable();
    if pressed.peek().is_none() {
        return Flow::Continue;
    }
    let Some(inventory) = handler.local_inventory() else { return Flow::Continue };
    let bits = quick_bits(pressed, |slot| inventory.quick_item(slot));
    handler.add_actions(bits);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const OXYGEN: &str = "an oxygen pack";

    /// A kit's quick slots: an item by its key's action name (or OXYGEN), none for an empty one.
    fn kit<'a>(items: &'a [Option<&'a str>]) -> impl Fn(QuickSlot) -> Option<QuickItem> + 'a {
        |slot| {
            let name = items.get(usize::from(slot.get())).copied().flatten()?;
            let class = if name == OXYGEN { ItemClass::OxygenTank(Readiness::Ready) } else { ItemClass::Other };
            let key = NAMED.iter().find(|(_, n)| n.to_bytes() == name.as_bytes()).map(|&(key, _)| key);
            Some(QuickItem { class, key })
        }
    }

    fn ready(items: &[Option<ItemClass>]) -> impl Fn(QuickSlot) -> Option<QuickItem> + '_ {
        |slot| items.get(usize::from(slot.get())).copied().flatten().map(|class| QuickItem { class, key: None })
    }

    #[test]
    fn a_group_key_is_its_first_ready_item() {
        use Effect::{Antitoxin, Heals, ProtectsOnly};
        use ItemClass::{Artefact, Medicine};
        use Readiness::{Busy, Ready};
        let items = [
            Some(Medicine(Ready, Antitoxin)), // no medkit
            Some(Medicine(Busy, Heals)),      // a medkit in use
            Some(Medicine(Ready, Heals)),     // bandages
            Some(Artefact(Busy)),             // a cooling Onyx
            Some(Artefact(Ready)),            // a ready Spring
            Some(Medicine(Ready, Heals)),
        ];
        assert_eq!(quick_bits([ItemKey::NextMedkit].into_iter(), ready(&items)).bits(), bit(2));
        assert_eq!(quick_bits([ItemKey::NextArtefact].into_iter(), ready(&items)).bits(), bit(4));
        let busy = [Some(Artefact(Busy)), Some(Medicine(Busy, Heals)), Some(Medicine(Ready, ProtectsOnly))];
        assert_eq!(quick_bits([ItemKey::NextArtefact, ItemKey::NextMedkit].into_iter(), ready(&busy)), ActionMask::NONE);
    }

    fn bit(n: u32) -> u32 {
        1 << (14 + n)
    }

    #[test]
    fn a_key_is_its_items_quick_slot() {
        // bandages, an RGD-5, an oxygen pack (the back), Onyx, an empty container, Onyx again
        let items = [Some("use_bandages"), Some("use_rgd5"), Some(OXYGEN), Some("use_onyx"), None, Some("use_onyx")];
        assert_eq!(quick_bits([ItemKey::Bandages].into_iter(), kit(&items)).bits(), bit(0));
        assert_eq!(quick_bits([ItemKey::Rgd5].into_iter(), kit(&items)).bits(), bit(1));
        assert_eq!(quick_bits([ItemKey::OxygenTank].into_iter(), kit(&items)).bits(), bit(2));
        assert_eq!(quick_bits([ItemKey::Onyx].into_iter(), kit(&items)).bits(), bit(3), "the first Onyx's slot");
        assert_eq!(quick_bits([ItemKey::Onyx, ItemKey::Bandages].into_iter(), kit(&items)).bits(), bit(3) | bit(0));
    }

    #[test]
    fn nothing_of_its_type_is_nothing() {
        let items = [Some("use_bandages"), Some("use_medkit")];
        assert_eq!(quick_bits([ItemKey::Spring, ItemKey::RdgM, ItemKey::OxygenTank].into_iter(), kit(&items)),
                   ActionMask::NONE);
        assert_eq!(quick_bits(core::iter::empty(), kit(&items)), ActionMask::NONE);
        // a seventh quick slot has no key
        let far = [None, None, None, None, None, None, Some("use_painkiller")];
        assert_eq!(quick_bits([ItemKey::Painkiller].into_iter(), kit(&far)), ActionMask::NONE);
    }

    #[test]
    fn a_name_is_its_keys_and_only_an_item_keys() {
        assert_eq!(ItemKey::named(c"use_science_medkit"), Some(ItemKey::ScienceMedkit));
        for name in [c"use_oxygen_tank", c"use_next_medkit", c"use_onyx ", c""] {
            assert_eq!(ItemKey::named(name), None, "{name:?}");
        }
    }

    #[test]
    fn the_actions_and_names_are_distinct_and_free() {
        // past the game's ids (0..47h) and its two "none"s (48h the options', 49h the binder's),
        // within the patch's 60h bindings (patch_026g.py's ITEM_HOTKEYS_BINDINGS)
        for (i, a) in ItemKey::ALL.iter().enumerate() {
            assert!((0x4A..0x60).contains(&a.action().0), "{a:?}");
            for b in &ItemKey::ALL[i + 1..] {
                assert_ne!(a.action(), b.action());
            }
        }
        for (i, (a, name)) in NAMED.iter().enumerate() {
            assert!(NAMED[i + 1..].iter().all(|(b, other)| a != b && name != other), "{a:?}");
        }
    }
}

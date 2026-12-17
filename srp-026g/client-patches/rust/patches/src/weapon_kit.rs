//! Patch 68: a weapon's upgrades in at most three records, the weapon kit
//! (`docs/notes/weapon-kit.md`). srp sends a weapon's decals as records of
//! their own and one kit record (record slot 3) that holds the first of its
//! scope, camouflage, muzzle device and grip and names the others by dict id
//! (the `weapon-kit` crate, srp's own encoding). Here the client reads it:
//!
//! - `on_query` (translate_query, `weapon_kit.query_records`): the item
//!   config cook applies the records and each dict id the kit names, as
//!   records of their own (the kit's own valued 0, as its record was before
//!   the kit), from patch 68's room on the cook's stack; the item's records
//!   stay as they are. No kit, or a malformed one: the stock way;
//! - `on_flash_upgrade` (the lobby's upgrades to Flash): a kit record's
//!   object gets `kit_own` (its own slot) and `kit_camo`, `kit_muzzle`,
//!   `kit_grip`, `kit_second` (the dict ids it names, 0 none) and
//!   `kit_side` (the second sight's side, 0 left, 1 right), which the lobby
//!   movie's UpgradeWindow.kitUpgrades makes slots of;
//! - `on_attached_pair` (setup_inventory_data): each dict id a kit names
//!   marks the inventory's item of that dict id (the lowest item id not
//!   marked for the weapon already: a scope and a second sight of one optic
//!   are two items) as on the kit's weapon, as a record of its own would
//!   (its is_attached_to);
//! - `on_preview_apply` (patch 48's queue of a window's changes, the entry
//!   `weapon_kit.preview_apply`): applied on the logical slots as srp applies
//!   them, packed again.
//!
//! What a match computes does not change: the cook applies the same
//! modifications with the same values as from the records srp sent before
//! the kit (`docs/notes/weapon-kit.md`, "The simulation").

#![forbid(unsafe_code)]

use weapon_kit::{Kit, KitSlot, Logical, Slot};

use crate::vostok::{AttachedPairs, Context, CookQuery, Flow, FlashUpgrade, NoExit, PreviewApply, PreviewChange};

/// translate_query after it copied its query (0x2F1776).
pub fn on_query(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(mut query) = CookQuery::at_records(ctx) {
        query.apply_kit();
    }
    Flow::Continue
}

/// The members a kit record's object gets: its own slot, then the dict id
/// it names for each of the camouflage, the muzzle device, the grip and the
/// second sight, and the second sight's side.
pub fn kit_members(kit: &Kit) -> [(&'static core::ffi::CStr, u32); 6] {
    let named = |slot| kit.named().find(|(named, _)| *named == slot).map_or(0, |(_, dict)| u32::from(dict.get()));
    let side = u32::from(kit.side() == weapon_kit::Side::Right);
    [
        (c"kit_own", u32::from(kit.own().slot().byte())),
        (c"kit_camo", named(KitSlot::Camo)),
        (c"kit_muzzle", named(KitSlot::Muzzle)),
        (c"kit_grip", named(KitSlot::Grip)),
        (c"kit_second", named(KitSlot::SecondSight)),
        (c"kit_side", side),
    ]
}

/// The lobby's upgrades to Flash, after a record's object has its `param`
/// (0x2882E3).
pub fn on_flash_upgrade(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(upgrade) = FlashUpgrade::at(ctx) else { return Flow::Continue };
    let Some(record) = upgrade.record() else { return Flow::Continue };
    if let Ok(Some(kit)) = Kit::of(&record) {
        for (name, value) in kit_members(&kit) {
            upgrade.set_uint(name, value);
        }
    }
    Flow::Continue
}

/// setup_inventory_data after a record's {item id, host} pair (0x2885CE).
pub fn on_attached_pair(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut pairs) = AttachedPairs::at(ctx) else { return Flow::Continue };
    let Some(record) = pairs.record() else { return Flow::Continue };
    if let Ok(Some(kit)) = Kit::of(&record) {
        // One optic can be the scope and the second sight: each name marks
        // an item of its dict id the weapon's records have not marked yet,
        // the kit's own item first among them.
        let mut taken = [record.id, 0, 0, 0, 0];
        for (n, (_, dict)) in kit.named().enumerate() {
            if let Some(item) = pairs.item_of(dict.get(), &taken) {
                pairs.push(item);
                if let Some(place) = taken.get_mut(n + 1) {
                    *place = item;
                }
            }
        }
    }
    Flow::Continue
}

/// Patch 48's apply (the entry `weapon_kit.preview_apply`): its queue applied
/// to the window's weapon's record, each change as srp applies it
/// (`items_rules::attach_upgrade_in`, `detach_upgrade`) on the logical slots,
/// the result packed as srp packs it. Records that are no weapon's
/// (malformed) stay as they are.
pub fn on_preview_apply(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut preview) = PreviewApply::at(ctx) else { return Flow::Continue };
    let Some(records) = preview.records() else { return Flow::Continue };
    if let Ok(mut logical) = Logical::unpack(records.as_slice()) {
        let model = preview.changes().fold(preview.model(), |model, change| {
            model_after(model, change).unwrap_or(model)
        });
        apply(&mut logical, preview.changes().filter(|&change| model_after(preview.model(), change).is_none()));
        preview.set_model(model);
        preview.set(&logical.pack());
    }
    Flow::Continue
}

/// Preview equivalents of the movie's slots. Only the server decides
/// ownership and accepts a change. Both directions use the same edge.
struct Fit {
    part: u32,
    slot: u8,
    bare: u16,
    fitted: u16,
}

// The index is the movie's moduleFit mask. The RPD shares the bipod
// slot and has its own part; the A-545 takes the AK-74's paired magazine.
// A preview is always a single-bit change.
const AK_MODELS: [u16; 16] = [
    2296, 2297, 2298, 2299, 2301, 2302, 2303, 2304,
    2305, 2306, 2307, 2308, 2309, 2310, 2311, 2312,
];
const AK_PARTS: [(u32, u8); 4] = [(2682, 7), (2683, 8), (2685, 9), (2686, 10)];

fn fits(current: u16) -> impl Iterator<Item = Fit> {
    let ak = AK_MODELS.iter().position(|&id| id == current);
    let rpd = matches!(current, 77 | 2300).then_some(Fit { part: 2684, slot: 9, bare: 77, fitted: 2300 });
    let a545 = matches!(current, 220 | 2313).then_some(Fit { part: 2682, slot: 7, bare: 220, fitted: 2313 });
    rpd.into_iter().chain(a545).chain(ak.into_iter().flat_map(|mask| {
        AK_PARTS.into_iter().enumerate().map(move |(axis, (part, slot))| {
            let bit = 1 << axis;
            Fit { part, slot, bare: AK_MODELS[mask & !bit], fitted: AK_MODELS[mask | bit] }
        })
    }))
}

/// Clicking an already predicted change again on confirmation is idempotent.
pub(crate) fn model_after(current: u16, change: PreviewChange) -> Option<u16> {
    fits(current).find_map(|fit| match change {
        PreviewChange::Put { dict, slot, .. } if dict == fit.part && slot == fit.slot => Some(fit.fitted),
        PreviewChange::TakeOff { dict, .. } if dict == fit.part => Some(fit.bare),
        _ => None,
    })
}

/// The models one click away, even if the shop's filter hides the part.
pub(crate) fn alternate_models(current: u16) -> impl Iterator<Item = u16> {
    fits(current).map(move |fit| if current == fit.bare { fit.fitted } else { fit.bare })
}

fn apply(logical: &mut Logical, changes: impl Iterator<Item = PreviewChange>) {
    for change in changes {
        match change {
            PreviewChange::TakeOff { upgrade, dict } => logical.take_off(upgrade, dict),
            PreviewChange::Put { upgrade, dict, slot } => {
                if let Some(slot) = Slot::from_byte(slot) {
                    logical.put(slot, upgrade, dict);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weapon_kit::Record;

    const MAGIC: u64 = 0xA7 << 56;

    #[test]
    fn preview_models_preserve_the_other_slot_and_repeat_on_confirmation() {
        let put = |dict, slot| PreviewChange::Put { dict, slot, upgrade: 8 };
        let off = |dict| PreviewChange::TakeOff { dict, upgrade: 8 };
        let models = AK_MODELS.into_iter().chain([77, 2300, 220, 2313]);
        for Fit { bare: start, fitted: end, part, slot } in models.flat_map(fits) {
            for id in [start, end] {
                assert_eq!(model_after(id, put(part, slot)), Some(end));
                assert_eq!(model_after(id, off(part)), Some(start));
                assert_eq!(model_after(id, put(part, 3)), None);
            }
            assert_eq!(model_after(3, put(part, slot)), None);
        }
    }

    fn record(id: u32, dict: u32, value: u64, slot: u8) -> Record {
        Record { id, dict, value, slot }
    }

    #[test]
    fn a_camouflage_dropped_on_a_scoped_weapon_with_two_decals() {
        let sent = [record(1, 601, 0x11, 0), record(2, 602, 0x22, 1), record(3, 362, MAGIC | 3 << 48, 3)];
        let mut logical = Logical::unpack(&sent).unwrap();
        apply(&mut logical, [PreviewChange::Put { upgrade: 4, dict: 900, slot: 2 }].into_iter());
        assert_eq!(
            logical.pack().as_slice(),
            [record(1, 601, 0x11, 0), record(2, 602, 0x22, 1), record(3, 362, MAGIC | 3 << 48 | 900, 3)]
        );
        // taken off again; a slot of no weapon is left out
        apply(
            &mut logical,
            [PreviewChange::TakeOff { upgrade: 4, dict: 900 }, PreviewChange::Put { upgrade: 5, dict: 1, slot: 9 }]
                .into_iter(),
        );
        assert_eq!(logical.pack().as_slice(), sent);
    }

    #[test]
    fn the_movie_gets_the_kits_fields() {
        let kit = Kit::of(&record(3, 362, MAGIC | 3 << 48 | 2301 << 32 | 900, 3)).unwrap().unwrap();
        assert_eq!(
            kit_members(&kit).map(|(name, value)| (name.to_str().unwrap(), value)),
            [("kit_own", 3), ("kit_camo", 900), ("kit_muzzle", 0), ("kit_grip", 2301), ("kit_second", 0), ("kit_side", 0)]
        );
        // a wide kit: the second sight on the right
        let wide = Kit::of(&record(3, 362, 0xA8 << 56 | 1 << 55 | 3 << 48 | 2112 << 36 | 900, 3)).unwrap().unwrap();
        assert_eq!(
            kit_members(&wide).map(|(name, value)| (name.to_str().unwrap(), value)),
            [("kit_own", 3), ("kit_camo", 900), ("kit_muzzle", 0), ("kit_grip", 0), ("kit_second", 2112), ("kit_side", 1)]
        );
    }
}

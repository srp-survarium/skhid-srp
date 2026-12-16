//! The lobby's inventory scan while changing weapons (0x289D58..0x289FDD).
use super::context::{Context, Reg};
use super::world::read;
use crate::kit_ammo::{Candidate, Level};
use crate::raw;

pub(crate) enum Slot {
    Primary,
    Secondary,
}

pub(crate) fn candidate(ctx: &Context<'_>, slot: Slot) -> Option<Candidate> {
    use raw::site::{relocate_ammo_primary as first, relocate_ammo_secondary as second};
    // SAFETY: both sites hold the current inventory record, its dictionary
    // entry and the live relocation frame. Only BL holds the clip count.
    let (frame, item, entry, clip) = unsafe {
        match slot {
            Slot::Primary => (first::frame(ctx)?, first::item(ctx)?, first::entry(ctx)?, first::clip(ctx)),
            Slot::Secondary => (second::frame(ctx)?, second::item(ctx)?, second::entry(ctx)?, second::clip(ctx)),
        }
    };
    // SAFETY: this is a compatible stack in the lobby's inventory vector.
    let owned = unsafe { read(item.condition_or_stack()) };
    if owned < u32::from(clip as u8) {
        // The native check clears the old winner before noticing the shortage.
        return Some(Candidate::Short);
    }
    // SAFETY: the inventory scan retains the dictionary and menu throughout.
    let (menu, weapons, grade, ammo) = unsafe {
        (frame.menu()?, [read(frame.primary()), read(frame.secondary())],
         read(entry.item_grade()), Level::from_grade(read(entry.match_grade())))
    };
    if grade >= 32 {
        return None;
    }
    // SAFETY: the menu owns this account profile and game on the lobby thread.
    let (profile, dictionary) = unsafe { (menu.account_profile()?, menu.game()?.dictionary()?) };
    // SAFETY: the profile has at most three kits and 69 item records.
    let (kit, count, items) = unsafe {
        let index = read(profile.chosen_kit());
        if index >= read(profile.kit_count()).min(3) {
            return None;
        }
        (profile.kit_slots().at(usize::from(index)).slots(), read(profile.item_count()).min(69), profile.items())
    };
    // SAFETY: the two post-move ids and the profile records are from this
    // loaded dictionary. As in 0x2F7A21, a lookup borrows it for the call.
    let lookup = |id| unsafe { raw::engine_item_by_id(Some(dictionary), id) };
    let mut level = Level::One;
    for id in weapons.into_iter().filter(|&id| id != 0) {
        let weapon = lookup(id)?;
        // SAFETY: the game's dictionary retains the entry during relocation.
        level = level.max(Level::from_grade(unsafe { read(weapon.match_grade()) }));
    }
    // The scan replaces all eight ammo slots. Both weapons above already
    // reflect the move, leaving armour and pockets in the active profile.
    for slot in (0..7).chain(13..19) {
        // SAFETY: fixed slots within the selected kit's 23 words.
        let (index, amount) = unsafe {
            let word = kit.at(slot);
            (read(word.item()), read(word.allowance()))
        };
        if index == u16::MAX {
            continue;
        }
        if index >= u16::from(count) {
            return None;
        }
        // SAFETY: the item index is inside the profile's live records.
        let (id, units) = unsafe {
            let record = items.at(usize::from(index));
            (read(record.dict()), read(record.condition_or_stack()))
        };
        let worn = lookup(u32::from(id))?;
        // SAFETY: the entry belongs to the loaded dictionary. Match the
        // kit level's empty-stack rule at 0x2F7A26..0x2F7A3A.
        let (stack, grade) = unsafe { (read(worn.stack()) != 0, read(worn.match_grade())) };
        if !stack || (amount != 0 && units != 0) {
            level = level.max(Level::from_grade(grade));
        }
    }
    Some(Candidate::Owned { kit: level, ammo, grade })
}

pub(crate) fn rank(ctx: &mut Context<'_>, rank: u8) {
    ctx.set_reg(Reg::Edi, u32::from(rank));
}

//! The two comparisons in lobby_menu::process_default_relocate_item.
//! The menu holds the kit before equipping. Its two new weapon ids are
//! locals the compatibility loop already uses for the automatic fill.

use super::{Context, Reg};
use crate::raw;

pub enum Place {
    Primary,
    Secondary,
}

pub enum Candidate {
    Short,
    Available { kit: u8, ammo: u8 },
}

pub fn candidate(ctx: &Context<'_>, place: Place) -> Option<Candidate> {
    use raw::site::{ammo_choice_primary as first, ammo_choice_secondary as second};
    // SAFETY: both sites run inside the same inventory loop. ESI names
    // its live inventory record, ECX its dictionary lookup, ESP the frame.
    let (frame, ammo, stack) = unsafe {
        match place {
            Place::Primary => (first::frame(ctx)?, first::ammo(ctx)?, first::stack(ctx)?),
            Place::Secondary => (second::frame(ctx)?, second::ammo(ctx)?, second::stack(ctx)?),
        }
    };
    let clip = ctx.reg(Reg::Ebx) & 0xff;
    // SAFETY: the live records above. The original loop checks the clip
    // after overwriting the previous winner. Exclude short stacks first.
    if unsafe { *stack.units() } < clip {
        return Some(Candidate::Short);
    }
    // SAFETY: the lobby and its account and dictionary live for this
    // synchronous call. The frame holds the two ids used at 0x289E3F/86.
    let (profile, dictionary, weapons, level) = unsafe {
        let menu = frame.menu()?;
        (menu.account_profile()?, menu.game()?.dictionary()?, [*frame.primary(), *frame.secondary()], *ammo.match_making_level())
    };
    // SAFETY: the live profile above has three kits and 69 item records.
    let (chosen, count) = unsafe { (usize::from(*profile.chosen_kit()), usize::from(*profile.item_count())) };
    if chosen >= 3 || count > 69 {
        return None;
    }
    // SAFETY: chosen is in the kit array. The game's own lookups accept
    // dictionary ids and return entries owned by this live dictionary.
    let slots = unsafe { profile.kit_slots().at(chosen).slots() };
    // SAFETY: the live dictionary accepts each id and owns the returned entry.
    let lookup = |id| unsafe { raw::engine_item_by_id(Some(dictionary), id) };
    let mut kit = 0;
    for id in weapons.into_iter().filter(|&id| id != 0) {
        let entry = lookup(id)?;
        // SAFETY: the dictionary owns the entry for this whole call.
        kit = kit.max(unsafe { *entry.match_making_level() });
    }
    // All slot weights are one. Exclude the outgoing weapons and their
    // ammo so moving down a level cannot keep its own old level alive.
    for slot in (0..7).chain(13..19) {
        // SAFETY: these are in the kit's 23 slots, at +40h in the kit.
        let (index, allowance) = unsafe {
            let held = slots.at(slot);
            (usize::from(*held.item()), *held.allowance())
        };
        if index >= count {
            continue;
        }
        // SAFETY: the index is in the checked profile table.
        let (id, units) = unsafe {
            let record = profile.items().at(index);
            (u32::from(*record.dict()), *record.units())
        };
        let entry = lookup(id)?;
        // SAFETY: both fields are in the dictionary's live entry.
        let (stack, level) = unsafe { (*entry.stack(), *entry.match_making_level()) };
        if stack == 0 || (allowance != 0 && units != 0) {
            kit = kit.max(level);
        }
    }
    Some(Candidate::Available { kit, ammo: level })
}

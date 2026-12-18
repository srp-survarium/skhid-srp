//! The dictionary's part sets (`srp_module_sets`, [`crate::part_sets`]),
//! read at the dictionary cook (`attachments.dictionary_configs`) as the
//! second sights' views are, and kept for the lobby's preview.

use crate::part_sets::{MAX_CHOICES, MAX_SLOTS, Parts, Sets};
use crate::raw;

use super::config::{ConfigTable, ConfigValue};
use super::context::Context;
use super::gun_cook::allocator;
use super::log::{Piece, line};
use super::world::read;
use super::Lock;

/// The sets, in memory of the game's allocator (the arena keeps a pointer:
/// its own room is the game's address space, `ARENA_LIMIT`), made at the
/// first dictionary and written again at each.
static SETS: Lock<Option<&'static mut Sets>> = Lock::new(None);
const LABEL: &core::ffi::CStr = c"srp part sets";

/// Replace the entire table for each dictionary. No partial table survives a
/// rejected row or a dictionary without weapon parts.
pub fn load(ctx: &Context<'_>) {
    let sets = sets(ctx).unwrap_or(Sets::NONE);
    SETS.with(ctx.thread(), |kept| match kept {
        Some(kept) => **kept = sets,
        None => *kept = room().map(|room| {
            *room = sets;
            room
        }),
    });
}

/// Room for the sets, never freed: the game's allocator's, alive from before any cook.
fn room() -> Option<&'static mut Sets> {
    // SAFETY: a fresh block of the size and alignment of Sets (the allocator's blocks are 16-byte
    // aligned), written once before it is read; nothing frees it.
    unsafe {
        let memory = raw::engine_malloc(allocator()?, core::mem::size_of::<Sets>() as u32, LABEL.as_ptr().cast());
        let room = core::ptr::NonNull::new(memory.cast::<Sets>())?;
        room.write(Sets::NONE);
        Some(&mut *room.as_ptr())
    }
}

/// Available to both the workbench and the native weapon cook. Do not call
/// back into the engine with the table locked.
pub fn with<R>(f: impl FnOnce(&Sets) -> R) -> R {
    SETS.with_current(|sets| match sets {
        Some(sets) => f(sets),
        None => f(&Sets::NONE),
    })
}

/// The sets as a dictionary would give them, for the tests of their readers (one set of sets for
/// the whole test run).
#[cfg(test)]
pub fn kept_for_tests(sets: Sets) {
    SETS.with_current(|kept| *kept = Some(std::boxed::Box::leak(std::boxed::Box::new(sets))));
}

fn sets(ctx: &Context<'_>) -> Option<Sets> {
    // SAFETY: the site's ESP, on_configs_loaded's entry: [esp+4] its
    // queries_result, alive while the callback runs on this thread; the
    // results' count, which the callback reads too (0x2C8AF5); the first,
    // the static dictionary, a binary config (class 1Fh) whose root its
    // loader relocated; the views of it do not outlive this call.
    let root = unsafe {
        let results = raw::site::attachments_dictionary_configs::frame(ctx)?.results()?;
        if read(results.count()) == 0 {
            return None;
        }
        let root = results.results().binary_config()?.root()?;
        ConfigValue::read(root).and_then(ConfigValue::table).ok()?
    };
    let Ok(Some(sets)) = root.get(c"srp_module_sets") else { return None };
    let Ok(entries) = sets.entries() else {
        line(&[Piece::Text("part sets: srp_module_sets is not a table of sets")]);
        return None;
    };
    let mut out = Sets::NONE;
    for (index, value) in entries.iter().enumerate() {
        if value.ok().and_then(|row| append(&mut out, row)).is_none() {
            line(&[Piece::Text("part sets: invalid or oversized set "), Piece::Dec(index as u32)]);
            return None;
        }
    }
    if read_paints(&mut out, root).is_none() {
        line(&[Piece::Text("part sets: invalid camouflage compatibility")]);
        return None;
    }
    Some(out)
}

/// Same ownership as the server's OwnCamouflages. Index category 25 once
/// so the compatibility list needs a single pass, in either pair order.
fn read_paints(out: &mut Sets, root: ConfigTable<'_>) -> Option<()> {
    let Some(items) = root.get(c"items_dict").ok()? else { return Some(()) };
    let Some(pairs) = root.get(c"items_compatibility").ok()? else { return Some(()) };
    let mut paints = [0u8; (u16::MAX as usize + 1) / 8];
    for item in items.entries().ok()?.iter() {
        let item = item.ok()?.table().ok()?;
        if item.required(c"item_category").ok()?.integer().ok()? == 25 {
            let paint = id(item.required(c"dict_id").ok()?)?;
            paints[usize::from(paint / 8)] |= 1 << (paint % 8);
        }
    }
    for pair in pairs.entries().ok()?.iter() {
        let pair = pair.ok()?.table().ok()?;
        let a = id(pair.required(c"first_item").ok()?)?;
        let b = id(pair.required(c"second_item").ok()?)?;
        for (paint, host) in [(a, b), (b, a)] {
            if paints[usize::from(paint / 8)] & (1 << (paint % 8)) != 0 {
                out.add_paint(paint, host)?;
            }
        }
    }
    Some(())
}

fn id(value: ConfigValue<'_>) -> Option<u16> {
    u16::try_from(value.integer().ok()?).ok()
}

/// Link each part in slots to exactly one weapon-specific modification.
/// The legacy inventory IDs are only for the server to migrate old data.
fn append(out: &mut Sets, value: ConfigValue<'_>) -> Option<()> {
    let row = value.table().ok()?;
    let gun = id(row.required(c"base").ok()?)?;
    let slots = row.required(c"slots").ok()?.entries().ok()?;
    if !(1..=MAX_SLOTS).contains(&slots.len()) || out.fits(gun).next().is_some() {
        return None;
    }
    let mut places = [None; MAX_CHOICES];
    let mut free = places.iter_mut();
    let mut seen = 0u16;
    for slot in slots.iter() {
        let slot = slot.ok()?.table().ok()?;
        let byte = u8::try_from(slot.required(c"slot").ok()?.integer().ok()?).ok()?;
        let parts = slot.required(c"parts").ok()?.entries().ok()?;
        if !(7..=13).contains(&byte) || seen & (1 << byte) != 0 || parts.is_empty() {
            return None;
        }
        seen |= 1 << byte;
        for part in parts.iter() {
            *free.next()? = Some((id(part.ok()?)?, byte));
        }
    }
    for link in row.required(c"modifications").ok()?.entries().ok()?.iter() {
        let link = link.ok()?.table().ok()?;
        let part = id(link.required(c"part").ok()?)?;
        let modification = link.required(c"id").ok()?.integer().ok()?;
        let (_, slot) = places.iter_mut().find(|p| p.is_some_and(|(id, _)| id == part))?.take()?;
        out.add_fit(gun, part, slot, modification)?;
    }
    if places.iter().any(Option::is_some) {
        return None;
    }
    if let Some(bodies) = row.get(c"bodies").ok()? {
        for body in bodies.entries().ok()?.iter() {
            let body = body.ok()?.table().ok()?;
            let mut selected = Parts::default();
            for part in body.required(c"parts").ok()?.entries().ok()?.iter() {
                selected.insert(out.fit(gun, id(part.ok()?)?)?)?;
            }
            out.add_body(gun, selected, id(body.required(c"gun").ok()?)?)?;
        }
    }
    Some(())
}

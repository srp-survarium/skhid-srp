//! The dictionary's part sets (`srp_module_sets`, [`crate::part_sets`]),
//! read at the dictionary cook (`attachments.dictionary_configs`) as the
//! second sights' views are, and kept for the lobby's preview.

use crate::part_sets::{BadSet, MAX_SLOTS, Set, SetSlot, Sets};
use crate::raw;

use super::config::{ConfigEntries, ConfigError, ConfigValue};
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

/// `attachments.dictionary_configs`: the sets of the dictionary being made,
/// in place of the last one's (a game without them: none).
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

/// `f` of the sets (none before a dictionary was made), from the lobby's thread inside a hook
/// (patch 48's apply, the lobby dress's step): the sets are written once a dictionary, and nothing
/// reads them while it holds another lock of its own.
pub fn with<R>(f: impl FnOnce(&Sets) -> R) -> R {
    SETS.with_current(|sets| match sets {
        Some(sets) => f(sets),
        None => f(&Sets::NONE),
    })
}

/// `f` of the sets of the dictionary being made, at `attachments.dictionary_configs` after [`load`].
pub fn with_made<R>(ctx: &Context<'_>, f: impl FnOnce(&Sets) -> R) -> R {
    SETS.with(ctx.thread(), |sets| match sets {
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
        let why = match value.map_err(|_| BadSet::Size).and_then(set) {
            Ok(set) if out.push(set) => continue,
            Ok(_) => "part sets: no room for set ",
            Err(BadSet::Size) => "part sets: a set of no slot, or of more slots, parts or forms than kept, ",
            Err(BadSet::Forms) => "part sets: not one form a choice, set ",
        };
        line(&[Piece::Text(why), Piece::Dec(index as u32)]);
    }
    Some(out)
}

/// A set: `slots` (`{slot, label, parts}`) and `forms`, lists of numbers.
fn set(value: ConfigValue<'_>) -> Result<Set, BadSet> {
    let shape = |_: ConfigError| BadSet::Size;
    let row = value.table().map_err(shape)?;
    let id = |value: Result<ConfigValue<'_>, ConfigError>| u16::try_from(value.ok()?.integer().ok()?).ok();
    // every entry a dict id, or the set is none
    let ids = |list: &ConfigEntries<'_>| list.iter().all(|value| id(value).is_some()).then_some(()).ok_or(BadSet::Size);
    let slots = row.required(c"slots").and_then(ConfigValue::entries).map_err(shape)?;
    let mut made = [None; MAX_SLOTS];
    if slots.len() > MAX_SLOTS {
        return Err(BadSet::Size);
    }
    for (place, slot) in made.iter_mut().zip(slots.iter()) {
        let slot = slot.and_then(ConfigValue::table).map_err(shape)?;
        let byte = slot.required(c"slot").and_then(ConfigValue::integer).map_err(shape)?;
        let parts = slot.required(c"parts").and_then(ConfigValue::entries).map_err(shape)?;
        ids(&parts)?;
        let byte = u8::try_from(byte).map_err(|_| BadSet::Size)?;
        *place = Some(SetSlot::new(byte, parts.iter().filter_map(id)).ok_or(BadSet::Size)?);
    }
    let forms = row.required(c"forms").and_then(ConfigValue::entries).map_err(shape)?;
    ids(&forms)?;
    Set::new(made.into_iter().flatten(), forms.iter().filter_map(id))
}

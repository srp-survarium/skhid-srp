//! item_config_cook::translate_query (0x2F1750) at its assertion of a second
//! replace on one key (`item_cook.second_replace`, 0x2F1C25): the cooked item,
//! the key, and every modification the query carried, read once into a
//! [`Clash`].
//!
//! The cook applies, in this order, one modification each (0x2F2100 pushes
//! them into the list at [ebp+8h]): the item entry's `default_modifications`
//! (table A), the item's own records (a roll or a part: table A, a defect
//! table B) and its upgrade records (each upgrade item's
//! `parameters/modification`, table C). Its map of keys keeps no origin of
//! the first modifier, so which earlier modification set the key is told by
//! its own modifiers: the one with a modifier of the same path (a path is
//! read from the item config's root, so one path is one node).

use core::ffi::CStr;

use super::config::ConfigValue;
use super::context::Context;
use super::ui::c_string;
use crate::raw;

/// The modifications told (a query carries a dozen: the defaults, eight
/// records of its own, the upgrades of patch 68's room).
pub const TOLD: usize = 24;
/// A key path's steps (the game's have two to five).
pub const STEPS: usize = 8;
/// The longest name read.
const NAME: usize = 96;

/// A step of a modifier's path: a table's child by name, or an array's by
/// index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step<'t> {
    Name(&'t CStr),
    Index(u32),
}

/// A modifier's path from the item config's root.
#[derive(Clone, Copy, Debug)]
pub struct Path<'t> {
    steps: [Step<'t>; STEPS],
    len: usize,
}

impl<'t> Path<'t> {
    pub fn steps(&self) -> &[Step<'t>] {
        self.steps.get(..self.len).unwrap_or(&[])
    }

    fn same(&self, other: &Path<'_>) -> bool {
        self.len == other.len
            && self.steps().iter().zip(other.steps()).all(|(a, b)| match (a, b) {
                (Step::Name(a), Step::Name(b)) => a.to_bytes() == b.to_bytes(),
                (Step::Index(a), Step::Index(b)) => a == b,
                _ => false,
            })
    }

    /// The path of a modifier's table (its `path`, an array of names and
    /// indices); None when it has none, or a step of another kind.
    fn of(modifier: &ConfigValue<'t>) -> Option<Path<'t>> {
        let ConfigValue::Table(table) = modifier else { return None };
        let ConfigValue::Array(steps) = table.get(c"path").ok()?? else { return None };
        let mut path = Path { steps: [Step::Index(0); STEPS], len: 0 };
        for step in steps.iter() {
            let step = match step.ok()? {
                ConfigValue::Text(name) => Step::Name(name),
                ConfigValue::Integer(index) => Step::Index(index),
                _ => return None,
            };
            *path.steps.get_mut(path.len)? = step;
            path.len += 1;
        }
        Some(path)
    }
}

/// Where the cook took a modification from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin<'t> {
    /// The item entry's `default_modifications`: this id.
    Default { id: u32 },
    /// One of the item's own records (a roll or a part; its state 0, a
    /// defect else): this id.
    Own { id: u32, state: u8 },
    /// An upgrade record (the item's, or patch 68's room): the upgrade's
    /// item id, its dict id and name, its slot.
    Upgrade { item: u32, dict: u32, name: Option<&'t CStr>, slot: u8 },
    /// Past the counts the query's lists give (they do not add up to the
    /// cook's list).
    Unplaced,
}

/// What the cook found for a modification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// No modification of its id in the table (the cook pushed 0).
    Missing,
    /// This modification; `sets` whether a modifier of it has the key's path.
    Modification { id: u32, sets: bool },
}

/// A modification the cook applies, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Applied<'t> {
    pub origin: Origin<'t>,
    pub found: Found,
}

/// The cook's second replace of one key: the item, the key, the
/// modifications it applies (the first [`TOLD`]) and which one it is applying.
#[derive(Clone, Copy, Debug)]
pub struct Clash<'t> {
    pub item: u32,
    pub name: Option<&'t CStr>,
    pub key: Path<'t>,
    applied: [Applied<'t>; TOLD],
    told: usize,
    /// All of them, told or not.
    pub count: usize,
    /// The index of the modification applied, when it is in the list.
    pub applying: Option<usize>,
}

impl<'t> Clash<'t> {
    pub fn applied(&self) -> &[Applied<'t>] {
        self.applied.get(..self.told).unwrap_or(&[])
    }

    /// At `item_cook.second_replace`; None when the frame or the modifier's
    /// path cannot be read.
    pub fn at(ctx: &'t Context<'_>) -> Option<Clash<'t>> {
        use raw::site::item_cook_second_replace as site;
        // SAFETY: the context is this site's: EBP translate_query's frame,
        // ESI the modifier's node of a modification's config, both alive
        // while the cook runs on this thread (it reads ESI again at
        // 0x2F1C98).
        let (frame, modifier) = unsafe { (site::frame(ctx)?, site::modifier(ctx)?) };
        // SAFETY: a node of a binary config the dictionary keeps loaded.
        let key = Path::of(&unsafe { ConfigValue::read(modifier) }.ok()?)?;
        let mut clash = Clash {
            item: 0,
            name: None,
            key,
            applied: [Applied { origin: Origin::Unplaced, found: Found::Missing }; TOLD],
            told: 0,
            count: 0,
            applying: None,
        };
        // SAFETY: the frame's own words: the item's dict id and its
        // dictionary, the game's, alive for the cook (0x2F177D reads them).
        let (item, dictionary) = unsafe { (*frame.dict(), frame.dictionary()) };
        clash.item = item;
        let entry = entry(dictionary, item);
        clash.name = entry.and_then(name);
        let defaults = entry.map_or(Ids::default(), defaults);
        // SAFETY: the frame's [ebp+3Ch] and [ebp+40h], the item's records
        // (or patch 68's room on the cook's stack), alive for the cook.
        let (own, upgrades) = unsafe { (own(frame.own()), upgrades(frame.upgrades(), dictionary)) };
        // SAFETY: the cook's list at [ebp+8h..0Ch] and its loop's place
        // [ebp+6Ch], its own locals while it applies them.
        let (begin, end, applying) = unsafe { (frame.applied_begin(), frame.applied_end(), frame.applying()) };
        let (Some(begin), Some(end)) = (begin, end) else { return Some(clash) };
        clash.count = end.index_from(begin)?;
        clash.applying = applying.and_then(|at| at.index_from(begin)).filter(|&at| at < clash.count);
        let placed = defaults.len + own.len + upgrades.len == clash.count;
        for i in 0..clash.count.min(TOLD) {
            let origin = match i {
                _ if !placed => Origin::Unplaced,
                i if i < defaults.len => Origin::Default { id: defaults.ids[i] },
                i if i < defaults.len + own.len => {
                    let (id, state) = own.records[i - defaults.len];
                    Origin::Own { id, state }
                }
                i => upgrades.records[i - defaults.len - own.len],
            };
            // SAFETY: `i` is before the list's end; the entry and its
            // modification are the cook's, alive while it runs.
            let found = unsafe { found(begin.at(i), &clash.key) };
            clash.applied[i] = Applied { origin, found };
            clash.told = i + 1;
        }
        Some(clash)
    }
}

/// The dictionary's entry of `dict`.
fn entry(dictionary: Option<raw::ItemsDictionary>, dict: u32) -> Option<raw::ItemEntry> {
    // SAFETY: item_by_id only looks the id up (0x1F0090), in the game's
    // dictionary alive for the cook.
    u16::try_from(dict).ok().and_then(|_| unsafe { raw::engine_item_by_id(dictionary, dict) })
}

/// An entry's name.
fn name<'t>(entry: raw::ItemEntry) -> Option<&'t CStr> {
    // SAFETY: the entry's name, the dictionary's C string, alive for the
    // cook.
    unsafe { c_string(entry.name(), NAME) }
}

/// Some ids, at most [`TOLD`].
#[derive(Clone, Copy, Default)]
struct Ids {
    ids: [u32; TOLD],
    len: usize,
}

/// An entry's `default_modifications`.
fn defaults(entry: raw::ItemEntry) -> Ids {
    let mut out = Ids::default();
    // SAFETY: the entry's buffer_vector of ids, the dictionary's.
    let (Some(begin), Some(end)) = (unsafe { (entry.defaults_begin(), entry.defaults_end()) }) else { return out };
    out.len = end.index_from(begin).unwrap_or(0).min(TOLD);
    for (i, id) in out.ids.iter_mut().take(out.len).enumerate() {
        // SAFETY: `i` before the vector's end.
        *id = unsafe { *begin.at(i).id() };
    }
    out
}

/// The item's own records: their ids and states.
struct Own {
    records: [(u32, u8); TOLD],
    len: usize,
}

/// # Safety
/// `list` is a live buffer_vector of an item's modification records.
unsafe fn own(list: Option<raw::ItemModifiers>) -> Own {
    let mut out = Own { records: [(0, 0); TOLD], len: 0 };
    // SAFETY: the caller's.
    let Some((Some(begin), Some(end))) = list.map(|list| unsafe { (list.begin(), list.end()) }) else { return out };
    out.len = end.index_from(begin).unwrap_or(0).min(TOLD);
    for (i, record) in out.records.iter_mut().take(out.len).enumerate() {
        // SAFETY: `i` before the vector's end.
        *record = unsafe {
            let at = begin.at(i);
            (*at.id(), *at.state())
        };
    }
    out
}

/// The upgrade records the cook applies, as origins.
struct Upgrades<'t> {
    records: [Origin<'t>; TOLD],
    len: usize,
}

/// # Safety
/// `list` is a live buffer_vector of upgrade records.
unsafe fn upgrades<'t>(list: Option<raw::UpgradeRecords>, dictionary: Option<raw::ItemsDictionary>) -> Upgrades<'t> {
    let mut out = Upgrades { records: [Origin::Unplaced; TOLD], len: 0 };
    // SAFETY: the caller's.
    let Some((Some(begin), Some(end))) = list.map(|list| unsafe { (list.begin(), list.end()) }) else { return out };
    out.len = end.index_from(begin).unwrap_or(0).min(TOLD);
    for (i, origin) in out.records.iter_mut().take(out.len).enumerate() {
        // SAFETY: `i` before the vector's end.
        let (item, dict, slot) = unsafe {
            let at = begin.at(i);
            (*at.id(), *at.dict(), *at.slot())
        };
        *origin = Origin::Upgrade { item, dict, name: entry(dictionary, dict).and_then(name), slot };
    }
    out
}

/// What the cook found for the list's `entry`: its modification, and
/// whether a modifier of it has `key`'s path.
///
/// # Safety
/// `entry` is a live entry of the cook's list.
unsafe fn found(entry: raw::AppliedModification, key: &Path<'_>) -> Found {
    // SAFETY: the caller's; the modification is the dictionary's.
    let Some(modification) = (unsafe { entry.modification() }) else { return Found::Missing };
    // SAFETY: the modification's id and config, the dictionary's.
    let (id, config) = unsafe { (*modification.id(), modification.config()) };
    // SAFETY: a binary config the dictionary keeps loaded.
    let sets = config.and_then(|config| unsafe { ConfigValue::read(config) }.ok()).is_some_and(|config| {
        let ConfigValue::Table(table) = config else { return false };
        let Ok(Some(ConfigValue::Array(modifiers))) = table.get(c"modifiers") else { return false };
        modifiers.iter().filter_map(Result::ok).any(|modifier| Path::of(&modifier).is_some_and(|path| path.same(key)))
    });
    Found::Modification { id, sets }
}

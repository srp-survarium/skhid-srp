//! An item's upgrade records, where patch 68 (the weapon kit,
//! `docs/notes/weapon-kit.md`) meets them:
//!
//! - [`CookQuery`]: item_config_cook::translate_query after it copied its
//!   query (`weapon_kit.query_records`, 0x2F1776), the frame's [ebp+40h]
//!   the item's records, ESP patch 68's room below the frame
//!   (`weapon_kit.query_room` made it);
//! - [`FlashUpgrade`]: the lobby's upgrades to Flash after a record's object
//!   has its `param` (`weapon_kit.flash_upgrade`, 0x2882E3);
//! - [`AttachedPairs`]: setup_inventory_data after it pushed a record's
//!   {item id, host id} pair (`weapon_kit.attached_pair`, 0x2885CE);
//! - [`PreviewApply`]: patch 48's apply of its queue to the window's
//!   weapon (the entry `weapon_kit.preview_apply`, a generated one patch
//!   48's NASM calls through the dword the build writes,
//!   `UPGRADE_PREVIEW_KIT_APPLY`).
//!
//! Records are read once into `weapon_kit::Record`s; a list of more than
//! three (no item of the game's holds one) is not read.

use core::ffi::CStr;

use weapon_kit::{Expanded, Logical, RECORDS, Record, Wire};

use super::context::Context;
use super::hook::Thread;
use super::ui::set_uint_member;
use crate::part_sets::Parts;
use crate::raw;

/// Patch 48's "taken off" (its queue's slot).
pub const TAKE_OFF: u32 = 0xFF;
/// Patch 48's queue holds at most this many (its MAX_OPS).
const MAX_CHANGES: usize = 5;

/// An item's upgrade records as read: at most [`RECORDS`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Records {
    records: [Record; RECORDS],
    len: usize,
}

impl Records {
    pub fn as_slice(&self) -> &[Record] {
        self.records.get(..self.len).unwrap_or(&[])
    }

    /// `records` as an item's (None for more than three).
    pub fn of(records: &[Record]) -> Option<Records> {
        let mut out = Records { len: records.len(), ..Records::default() };
        out.records.get_mut(..records.len())?.copy_from_slice(records);
        Some(out)
    }
}

/// The records of `list` (None when it is broken or holds more than three).
///
/// # Safety
/// `list` is a live buffer_vector of upgrade records.
pub(super) unsafe fn read(list: raw::UpgradeRecords) -> Option<Records> {
    // SAFETY: the caller's.
    let (begin, end) = unsafe { (list.begin(), list.end()) };
    let mut out = Records::default();
    let (begin, end) = match (begin, end) {
        (None, None) => return Some(out),
        (Some(begin), Some(end)) => (begin, end),
        _ => return None,
    };
    out.len = end.index_from(begin)?;
    if out.len > RECORDS {
        return None;
    }
    for (i, place) in out.records.iter_mut().take(out.len).enumerate() {
        // SAFETY: begin..end are the vector's records, `i` before end.
        *place = unsafe { record_at(begin.at(i)) };
    }
    Some(out)
}

/// # Safety
/// `record` is a live upgrade record.
unsafe fn record_at(record: raw::UpgradeRecord) -> Record {
    // SAFETY: the caller's.
    unsafe {
        Record {
            id: *record.id(),
            dict: *record.dict(),
            value: u64::from(*record.value_high()) << 32 | u64::from(*record.value_low()),
            slot: *record.slot(),
        }
    }
}

/// # Safety
/// `place` is an upgrade record's room, ours or the item's.
pub(super) unsafe fn write(place: raw::UpgradeRecord, record: &Record) {
    // SAFETY: the caller's.
    unsafe {
        *place.id() = record.id;
        *place.dict() = record.dict;
        *place.value_low() = record.value as u32;
        *place.value_high() = (record.value >> 32) as u32;
        *place.slot() = record.slot;
    }
}

/// translate_query at `weapon_kit.query_records`: the item's records, the
/// items dictionary, and patch 68's room on the cook's stack.
pub struct CookQuery<'t> {
    room: raw::WeaponKitRoom,
    frame: raw::TranslateQueryFrame,
    _thread: &'t Thread,
}

/// The records the room holds ([`weapon_kit::EXPANDED`]).
const ROOM: usize = weapon_kit::EXPANDED;

impl<'t> CookQuery<'t> {
    /// None also when 0x2F2060 did not copy the query (AL 0): the frame's
    /// [ebp+40h] is not the item's then.
    pub fn at_records(ctx: &'t Context<'_>) -> Option<CookQuery<'t>> {
        use raw::site::weapon_kit_query_records as site;
        // SAFETY: the context is this site's: AL 0x2F2060's answer,
        // translate_query's frame (EBP), and ESP patch 68's room, which
        // weapon_kit.query_room took on the cook's stack just before; both
        // alive while the cook runs on this thread.
        let (room, frame) = unsafe {
            if site::copied(ctx) & 0xFF == 0 {
                return None;
            }
            (site::room(ctx)?, site::frame(ctx)?)
        };
        Some(CookQuery { room, frame, _thread: ctx.thread() })
    }

    /// The item's records (the query's), None when not readable.
    fn records(&self) -> Option<Records> {
        // SAFETY: the frame's [ebp+40h], the item record's own vector, alive
        // for the cook (0x2F2060 copied it from the query).
        unsafe { read(self.frame.upgrades()?) }
    }

    /// The items dictionary has an entry of `dict` (a record of a dict id
    /// it lacks is read from a null entry, 0x2F18E3).
    fn knows(&self, dict: u32) -> bool {
        // SAFETY: the frame's dictionary, the game's, alive for the cook;
        // item_by_id only looks the id up (0x1F0090).
        u16::try_from(dict).is_ok_and(|_| unsafe {
            raw::engine_item_by_id(self.frame.dictionary(), dict).is_some()
        })
    }

    /// The cook applies the item's records with what their kit names
    /// (`weapon_kit::expand`, each name the dictionary has): written into
    /// the room, [ebp+40h] pointed at it (the cook reads it at 0x2F1799 and
    /// 0x2F18D0 alone); the item's own records stay as they are. Whether it
    /// did: not for records without a kit, a malformed one, or a list with
    /// a dict id the dictionary lacks (the stock way then, as the original).
    pub fn apply_kit(&mut self) -> bool {
        let Some(records) = self.records() else { return false };
        let Ok(Some(expanded)) = weapon_kit::expand(records.as_slice(), |dict| self.knows(u32::from(dict))) else {
            return false;
        };
        self.give(&expanded)
    }

    /// `expanded` into the room, when the dictionary has every dict id of
    /// it (the room holds [`ROOM`], every expansion fits).
    fn give(&mut self, expanded: &Expanded) -> bool {
        let records = expanded.as_slice();
        if records.len() > ROOM || !records.iter().all(|record| self.knows(record.dict)) {
            return false;
        }
        // SAFETY: the room is ours (ROOM records and their vector), on the
        // cook's stack below its frame until it returns; the frame's
        // [ebp+40h] is its own local.
        unsafe {
            let first = self.room.records();
            for (i, record) in records.iter().enumerate() {
                write(first.at(i), record);
            }
            let list = self.room.list();
            list.set_begin(Some(first));
            list.set_end(Some(first.at(records.len())));
            list.set_capacity(Some(first.at(records.len())));
            self.frame.set_upgrades(Some(list));
        }
        true
    }
}

/// The lobby's upgrades to Flash at `weapon_kit.flash_upgrade`: an item's
/// record, and the object made for it.
pub struct FlashUpgrade<'t> {
    item: raw::ItemRecord,
    frame: raw::UpgradesFlashFrame,
    _thread: &'t Thread,
}

impl<'t> FlashUpgrade<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<FlashUpgrade<'t>> {
        use raw::site::weapon_kit_flash_upgrade as site;
        // SAFETY: the context is this site's: the item record (ESI) and the
        // function's stack (ESP), alive while it runs on the lobby's thread.
        let (item, frame) = unsafe { (site::item(ctx)?, site::frame(ctx)?) };
        Some(FlashUpgrade { item, frame, _thread: ctx.thread() })
    }

    /// The record the object is made of.
    pub fn record(&self) -> Option<Record> {
        // SAFETY: the item's live records; the index the loop's.
        unsafe {
            let index = usize::from(*self.frame.index());
            read(self.item.upgrades())?.as_slice().get(index).copied()
        }
    }

    /// The object's member `name` is the uint `value` (SetMember of the AS3
    /// object interface, as the site's own `id` and `param`); false when the
    /// object is no AS3 movie's (nothing set) or the movie refused.
    pub fn set_uint(&self, name: &CStr, value: u32) -> bool {
        // SAFETY: the object is the site's live GFx value, on the lobby's thread.
        unsafe { set_uint_member(self.frame.object(), name, value) }
    }
}

/// setup_inventory_data at `weapon_kit.attached_pair`: the host item, the
/// record whose pair was just pushed, the inventory and the pairs.
pub struct AttachedPairs<'t> {
    host: raw::ItemRecord,
    frame: raw::SetupInventoryFrame,
    _thread: &'t Thread,
}

impl<'t> AttachedPairs<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<AttachedPairs<'t>> {
        use raw::site::weapon_kit_attached_pair as site;
        // SAFETY: the context is this site's: the host item (EBX) and the
        // function's frame (EBP), alive while it runs on the lobby's thread.
        let (host, frame) = unsafe { (site::host(ctx)?, site::frame(ctx)?) };
        Some(AttachedPairs { host, frame, _thread: ctx.thread() })
    }

    /// The record whose pair was just pushed.
    pub fn record(&self) -> Option<Record> {
        // SAFETY: the host's live records; the frame's index of the loop.
        unsafe {
            let index = usize::from(*self.frame.index());
            read(self.host.upgrades())?.as_slice().get(index).copied()
        }
    }

    /// The inventory's item of `dict` with the lowest item id that `taken`
    /// does not hold (as the lobby movie's InventoryList.getInventoryItemOf,
    /// past the weapon's own items of it), None when it holds none.
    pub fn item_of(&self, dict: u16, taken: &[u32]) -> Option<u32> {
        // SAFETY: the inventory's vector and its end, the frame's, alive for
        // the function; begin..end are its item records.
        unsafe {
            let begin = self.frame.inventory()?.begin()?;
            let count = self.frame.inventory_end()?.index_from(begin)?;
            (0..count)
                .map(|i| begin.at(i))
                .filter(|item| *item.dict() == dict && *item.id() != 0 && !taken.contains(&*item.id()))
                .map(|item| *item.id())
                .min()
        }
    }

    /// One more pair, {`item`, the host}, when the pairs have room (the
    /// game's push asserts without); whether it went in.
    pub fn push(&mut self, item: u32) -> bool {
        // SAFETY: the frame's pairs vector (its alloca, ten pairs an
        // inventory item); a pair is written only before its capacity end.
        unsafe {
            let pairs = self.frame.pairs();
            let (Some(end), Some(capacity)) = (pairs.end(), pairs.capacity()) else { return false };
            if capacity.index_from(end).is_none_or(|room| room == 0) {
                return false;
            }
            *end.item() = item;
            *end.host() = *self.frame.host();
            pairs.set_end(Some(end.at(1)));
            true
        }
    }
}

/// A change patch 48 queued for the window's weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewChange {
    /// The upgrade goes into the slot.
    Put { upgrade: u32, dict: u32, slot: u8 },
    /// The upgrade comes off.
    TakeOff { upgrade: u32, dict: u32 },
}

impl PreviewChange {
    fn dict(&self) -> u32 {
        match *self {
            PreviewChange::Put { dict, .. } | PreviewChange::TakeOff { dict, .. } => dict,
        }
    }
}

/// Patch 48's apply at `weapon_kit.preview_apply` (upgrade_preview_026g.asm
/// `apply`, through its dword +23h, which the build writes with this
/// entry): the window's weapon's record, which patch 48 builds the lobby's
/// character from, and the changes it queued, read once.
pub struct PreviewApply<'t> {
    frame: raw::PreviewApplyFrame,
    item: raw::ItemRecord,
    changes: [Option<PreviewChange>; MAX_CHANGES],
    _thread: &'t Thread,
}

impl<'t> PreviewApply<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<PreviewApply<'t>> {
        // SAFETY: the context is this entry's: its arguments by the site's
        // ESP, patch 48's scratch record and its state's queue of `count`
        // changes (at most five, 0Ch each), alive for the call on the lobby's
        // thread.
        let (frame, item, changes) = unsafe {
            let frame = raw::site::weapon_kit_preview_apply::frame(ctx)?;
            let item = frame.item()?;
            let count = (*frame.count() as usize).min(MAX_CHANGES);
            let mut changes = [None; MAX_CHANGES];
            if let Some(first) = frame.changes() {
                for (i, place) in changes.iter_mut().take(count).enumerate() {
                    let change = first.at(i);
                    let (upgrade, dict, slot) = (*change.upgrade(), *change.dict(), *change.slot());
                    *place = Some(match slot {
                        TAKE_OFF => PreviewChange::TakeOff { upgrade, dict },
                        slot => PreviewChange::Put { upgrade, dict, slot: u8::try_from(slot).unwrap_or(u8::MAX) },
                    });
                }
            }
            (frame, item, changes)
        };
        Some(PreviewApply { frame, item, changes, _thread: ctx.thread() })
    }

    /// The record's upgrade records.
    pub fn records(&self) -> Option<Records> {
        // SAFETY: patch 48's live scratch record.
        unsafe { read(self.item.upgrades()) }
    }

    pub fn model(&self) -> u16 {
        // SAFETY: the live scratch item for this invocation.
        unsafe { *self.item.dict() }
    }

    pub fn parts(&self) -> Option<Parts> {
        // SAFETY: the live scratch item for this invocation.
        unsafe { parts_of(self.item) }
    }

    pub fn set_parts(&mut self, parts: Parts) {
        // SAFETY: the scratch copy is exclusive during apply. Its account
        // dictionary stays live until the preview has been made.
        let shown = unsafe {
            if set_parts(self.item, self.frame.dictionary(), parts) {
                Some(parts)
            } else {
                parts_of(self.item)
            }
        };
        // Patch 48 compares the kit, gun and upgrade bytes in same(). Its
        // separate modifiers also affect appearance. Invalidate once per
        // change, including rollback, without recooking on confirmation.
        static LAST: super::Lock<Option<Parts>> = super::Lock::new(None);
        LAST.with(self._thread, |last| {
            if *last != shown {
                *last = shown;
                // SAFETY: patch 48's preview state, on the lobby thread in
                // apply, immediately before same(). FFFFh is its reset kit.
                unsafe { *raw::image::upgrade_preview().last_kit() = u16::MAX };
            }
        });
    }

    /// The queued changes, oldest first.
    pub fn changes(&self) -> impl Iterator<Item = PreviewChange> + '_ {
        self.changes.iter().flatten().copied()
    }

    /// The record holds `wire` (packed by `weapon_kit::Logical::pack`, at
    /// most three). Only dict ids the record held (its records and what its
    /// kit names) or a queued change named
    /// go in (the game's own, which patch 48 found: a dict id the items
    /// dictionary lacks would be read from a null entry by the cook,
    /// 0x2F18E3); else nothing is written. Whether it was.
    pub fn set(&mut self, wire: &Wire) -> bool {
        let records = wire.as_slice();
        let held = self.records().and_then(|held| Logical::unpack(held.as_slice()).ok());
        let given = |dict: u32| {
            held.is_some_and(|held| held.iter().any(|(_, held)| held.dict() == dict))
                || self.changes().any(|change| change.dict() == dict)
        };
        if !records.iter().all(|record| given(record.dict)) {
            return false;
        }
        // SAFETY: patch 48's live scratch record.
        unsafe { set_records(self.item, records) }
    }
}

/// `item`'s upgrade records become `records`, written in its vector's own room (up to its
/// capacity end, at most [`RECORDS`]). False, and nothing written, when they do not fit.
///
/// # Safety
/// `item` is a live item record nothing else writes meanwhile; each dict id of `records` is an
/// entry of the items dictionary (the cook reads a null entry for one that is not, 0x2F18E3).
pub(super) unsafe fn set_records(item: raw::ItemRecord, records: &[Record]) -> bool {
    // SAFETY: the caller's record: its own vector and inline room.
    unsafe {
        let list = item.upgrades();
        let Some(begin) = list.begin() else { return false };
        let room = list.capacity().and_then(|end| end.index_from(begin)).unwrap_or(0).min(RECORDS);
        if records.len() > room {
            return false;
        }
        for (i, record) in records.iter().enumerate() {
            write(begin.at(i), record);
        }
        list.set_end(Some(begin.at(records.len())));
    }
    true
}

/// A gun's visual modifiers follow its rolls. Require a contiguous suffix
/// so a malformed prediction cannot overwrite or reorder a roll or defect.
///
/// # Safety
/// `item` is a live inventory record, including its inline modifier vector.
unsafe fn split_parts(item: raw::ItemRecord) -> Option<(usize, Parts)> {
    // SAFETY: the caller's live record and its own vector.
    let (gun, begin, end) = unsafe {
        let list = item.modifications();
        (*item.dict(), list.begin(), list.end())
    };
    let (begin, end) = match (begin, end) {
        (None, None) => return Some((0, Parts::default())),
        (Some(begin), Some(end)) => (begin, end),
        _ => return None,
    };
    let count = end.index_from(begin)?;
    if count > 8 {
        return None;
    }
    super::part_sets::with(|sets| {
        let mut parts = Parts::default();
        let mut rolls = 0;
        for i in 0..count {
            // SAFETY: record i is inside the live vector.
            let (id, state) = unsafe {
                let entry = begin.at(i);
                (*entry.id(), *entry.state())
            };
            if state == 0 && let Some(fit) = sets.modification(gun, id) {
                parts.insert(fit)?;
            } else if rolls == i {
                rolls += 1;
            } else {
                return None;
            }
        }
        Some((rolls, parts))
    })
}

/// # Safety
/// `item` is a live inventory record.
pub(super) unsafe fn parts_of(item: raw::ItemRecord) -> Option<Parts> {
    // SAFETY: the caller's live record.
    unsafe { split_parts(item) }.map(|(_, parts)| parts)
}

/// `item`'s rolled modifications (the modifier vector's prefix) and its visual parts (the
/// suffix), None when the vector is not a gun's rolls followed by its parts.
///
/// # Safety
/// `item` is a live inventory record.
pub(super) unsafe fn rolls_and_parts(item: raw::ItemRecord) -> Option<(usize, Parts)> {
    // SAFETY: the caller's live record.
    unsafe { split_parts(item) }
}

/// Every modification `parts` gives `gun` is in `dictionary`'s normal table (translate_query
/// looks each up there, 0x2F1802, and reads a null row for one it lacks); [`set_parts`]'s own
/// test, before anything is written.
///
/// # Safety
/// `dictionary` is the live items dictionary.
pub(super) unsafe fn parts_known(dictionary: raw::ItemsDictionary, gun: u16, parts: Parts) -> bool {
    // SAFETY: the caller's dictionary: its normal modifications and their count.
    let (first, count) = unsafe { (dictionary.modifications(), *dictionary.modification_count() as usize) };
    let Some(first) = first else { return parts.is_empty() };
    let Some(ids) = super::part_sets::with(|sets| sets.ids(gun, parts)) else { return false };
    // SAFETY: first..first+count are the live dictionary's normal modifications.
    ids[..parts.len()].iter().all(|id| (0..count).any(|i| unsafe { *first.at(i).id() == *id }))
}

/// Rewrite only the scratch copy's modifier suffix, after verifying the
/// complete replacement fits and the cook can resolve every ID.
///
/// # Safety
/// `item` is an exclusive scratch record. `dictionary`, if present, is its
/// live items dictionary, including its normal modification table.
pub(super) unsafe fn set_parts(item: raw::ItemRecord, dictionary: Option<raw::ItemsDictionary>, parts: Parts) -> bool {
    // SAFETY: the caller's exclusive record.
    let Some((rolls, held)) = (unsafe { split_parts(item) }) else { return false };
    if parts == held {
        return true;
    }
    let Some(dictionary) = dictionary else { return false };
    // SAFETY: the caller's live record and dictionary and their own arrays.
    let (gun, list, first, count) = unsafe {
        (*item.dict(), item.modifications(), dictionary.modifications(), *dictionary.modification_count() as usize)
    };
    let Some(first) = first else { return false };
    // SAFETY: the caller's exclusive vector, its inline capacity.
    let (Some(begin), Some(end)) = (unsafe { (list.begin(), list.capacity()) }) else { return false };
    let room = end.index_from(begin).unwrap_or(0).min(8);
    let len = parts.len();
    if rolls + len > room {
        return false;
    }
    let Some(ids) = super::part_sets::with(|sets| sets.ids(gun, parts)) else { return false };
    // SAFETY: first..first+count are the live dictionary's normal
    // modifications. translate_query consults this table at 0x2F1802.
    if !ids[..len].iter().all(|id| (0..count).any(|i| unsafe { *first.at(i).id() == *id })) {
        return false;
    }
    // SAFETY: rolls+len fits the inline room, exclusively ours. Leave
    // the prefix untouched. State zero selects the normal table.
    unsafe {
        for (i, &id) in ids[..len].iter().enumerate() {
            let entry = begin.at(rolls + i);
            *entry.id() = id;
            *entry.state() = 0;
        }
        list.set_end(Some(begin.at(rolls + len)));
    }
    true
}

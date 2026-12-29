//! The character's look (patch 123, docs/notes/face-choice.md):
//! profile_skin_visual_cook::on_configs_loaded (0x204560) fills a
//! skeleton_combined_cook_data with a part record per model of the kit's
//! armour (record 1 on, each tagged by its slot), then the head's record 0,
//! names the combined skin by the kit (the resources' cache key) and asks for
//! it. At `skin_cook.head` (0x205662) the head is still to be made (no item's
//! `remove_head_model` took record 0); its handler makes it and goes on at
//! the join `made` (0x2056F0), the native head's end. At
//! `skin_cook.item_data` (0x204B36) a worn item's entry is still to be read
//! from its config: its handler may choose another key than `data` for a
//! helmet or a mask. At `skin_cook.item_done` (0x20563D, patch 217) a kit
//! slot is done: its item's record and its additional models' are made, and
//! an additional model may take the item's camouflage ([`ItemDone`]).
//!
//! The cook runs for the lobby's characters and a match's players alike, the
//! profile its query's (a lobby profile or a match place: the player's name
//! at +8h either way).

use core::ffi::CStr;

use super::config::{ConfigError, ConfigTable, ConfigValue};
use super::context::{Context, Reg};
use super::hook::Thread;
use super::ui::c_string;
use super::world::read;
use crate::raw;

/// A player's name: 64 bytes with its zero.
const NAME_LIMIT: usize = 64;
/// The cook data's records (0x127C30 constructs 20; on_configs_loaded never
/// checks its count against them).
const PARTS: usize = 20;
/// A part record's tag ([`raw::SkeletonCombinedPart::tag`]): the head's, and
/// 1 + the slot table's index (0xA79870) of the helmet's (profile slot 0, the
/// table's fifth) and the mask's (slot 1, its sixth).
const HEAD: u32 = 0;
const HELMET: u32 = 5;
const MASK: u32 = 6;

/// A worn item that covers the head, by its profile slot (the slot table's
/// first column, 0xA79870): the items whose entry may be a face's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadWear {
    /// Profile slot 0.
    Helmet,
    /// Profile slot 1.
    Mask,
}

impl HeadWear {
    fn of_slot(slot: u32) -> Option<HeadWear> {
        match slot {
            0 => Some(HeadWear::Helmet),
            1 => Some(HeadWear::Mask),
            _ => None,
        }
    }
}

/// What the kit's models cover of the head, by its records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// A mask's model (a mask wins over a helmet, as 0.69's cook).
    Mask,
    /// A helmet's model, no mask's.
    Helmet,
    Bare,
}

impl Cover {
    /// The cover of these records' tags.
    pub fn of_tags(tags: impl Iterator<Item = u32>) -> Cover {
        tags.fold(Cover::Bare, |cover, tag| match (cover, tag) {
            (_, MASK) | (Cover::Mask, _) => Cover::Mask,
            (_, HELMET) => Cover::Helmet,
            (cover, _) => cover,
        })
    }
}

/// A model as a part's config gives it (an item's `data`, a head's
/// variant, an entry of `additional_models`): its path and part, and the
/// optional material.
#[derive(Clone, Copy, Debug)]
pub struct Model<'c> {
    pub base_model: &'c CStr,
    pub part_name: &'c CStr,
    pub material: Option<&'c CStr>,
}

impl<'c> Model<'c> {
    /// The model of `table`: `base_model` and `part_name` texts, `material`
    /// one when there.
    pub fn of(table: &ConfigTable<'c>) -> Result<Model<'c>, ConfigError> {
        Ok(Model {
            base_model: table.required(c"base_model")?.text()?,
            part_name: table.required(c"part_name")?.text()?,
            material: table.get(c"material")?.map(ConfigValue::text).transpose()?,
        })
    }
}

/// The cook data holds 20 records: no room for another model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

/// The skin's name has no room for more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameFull;

/// The head to make, at `skin_cook.head`.
pub struct HeadCook<'t> {
    frame: raw::SkinCookFrame,
    data: raw::SkeletonCombinedCookData,
    profile: raw::PlayerProfile,
    thread: &'t Thread,
}

impl<'t> HeadCook<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<HeadCook<'t>> {
        use raw::site::skin_cook_head as site;
        // SAFETY: the context is this site's: on_configs_loaded's frame (by
        // ESP and EBP) while it runs, its cook data and profile alive for it.
        let (frame, profile) = unsafe { (site::frame(ctx)?, site::args(ctx)?.profile()?) };
        // SAFETY: the frame's slot, written at 0x2045B4 (0 when the
        // allocation failed, which this refuses).
        let data = unsafe { frame.cook_data()? };
        Some(HeadCook { frame, data, profile, thread: ctx.thread() })
    }

    /// Where the cook's profile is: a place of a match's options
    /// ([`super::options::Places::place_of`]) or a profile of the lobby's.
    pub fn profile_address(&self) -> u32 {
        self.profile.address()
    }

    /// The player's name, the profile's.
    pub fn player_name(&self) -> Option<&'t CStr> {
        // SAFETY: the query's profile, alive while the cook runs; its name a
        // C string in its 64 bytes.
        unsafe { c_string(self.profile.name(), NAME_LIMIT) }
    }

    /// gameplay/bodyparts/default's `body_parts`, as the cook read it.
    pub fn body_parts(&self) -> Option<ConfigTable<'t>> {
        let _ = self.thread;
        body_parts(self.frame)
    }

    fn count(&self) -> usize {
        // SAFETY: the cook data's own count, for the hook.
        usize::from(unsafe { read(self.data.part_count()) })
    }

    /// What the records made so far (from 1) cover of the head.
    pub fn cover(&self) -> Cover {
        let parts = self.count().min(PARTS);
        // SAFETY: records 1 to the count, made; each its own tag.
        Cover::of_tags((1..parts).map(|i| unsafe { read(self.data.parts().at(i).tag()) }))
    }

    /// Record `index` made as `model`, tagged the head's.
    fn write(&mut self, index: usize, model: &Model<'_>) {
        // SAFETY: a record of the 20, the cook data the hook's; each
        // buffer_string its record's own room.
        unsafe {
            let part = self.data.parts().at(index);
            assign(part.base_model(), model.base_model.to_bytes());
            assign(part.part_name(), model.part_name.to_bytes());
            if let Some(material) = model.material {
                assign(part.material(), material.to_bytes());
            }
            *part.tag() = HEAD;
        }
    }

    /// The head's record (0) made as `model`, as the native head's
    /// (0x205659..0x2056E6).
    pub fn make_head(&mut self, model: &Model<'_>) {
        self.write(0, model);
    }

    /// Another record of the head (its hair), as an item's additional model
    /// (0x205520..0x205607).
    pub fn add_head_part(&mut self, model: &Model<'_>) -> Result<(), Full> {
        let index = self.count();
        if index >= PARTS {
            return Err(Full);
        }
        self.write(index, model);
        // SAFETY: the cook data's count, below the 20.
        unsafe { *self.data.part_count() = (index + 1) as u8 };
        Ok(())
    }

    /// `text` added to the skin's name (its cache key), as the slots' `0_`
    /// (0x204A7A), when its room takes it all; nothing when the name has it
    /// (a worn item's entry for the face put it there).
    pub fn name_skin(&mut self, text: &[u8]) -> Result<(), NameFull> {
        name_skin(self.frame, text)
    }
}

/// A worn helmet or mask whose entry is to be read, at
/// `skin_cook.item_data`: by default its config's `data`.
pub struct ItemCook<'c, 'm> {
    ctx: &'c mut Context<'m>,
    frame: raw::SkinCookFrame,
    profile: raw::PlayerProfile,
    wear: HeadWear,
    item: raw::EngineCfg,
}

impl<'c, 'm> ItemCook<'c, 'm> {
    /// The cook at a helmet or a mask; none at another item.
    pub fn at(ctx: &'c mut Context<'m>) -> Option<ItemCook<'c, 'm>> {
        use raw::site::skin_cook_item_data as site;
        // SAFETY: the context is this site's: on_configs_loaded's frame (by
        // ESP and EBP) while it runs, its profile alive for it; the slot
        // the loop's (0x204A60), the item's config held by the frame
        // (0x204B02), its root the one the native reads next (0x204B3A).
        let (frame, profile, slot, item) = unsafe {
            let frame = site::frame(&*ctx)?;
            (frame, site::args(&*ctx)?.profile()?, read(frame.slot()), frame.item()?.root()?)
        };
        let wear = HeadWear::of_slot(slot)?;
        Some(ItemCook { ctx, frame, profile, wear, item })
    }

    pub fn wear(&self) -> HeadWear {
        self.wear
    }

    pub fn thread(&self) -> &Thread {
        self.ctx.thread()
    }

    /// Where the cook's profile is (as [`HeadCook::profile_address`]).
    pub fn profile_address(&self) -> u32 {
        self.profile.address()
    }

    /// The player's name, the profile's.
    pub fn player_name(&self) -> Option<&CStr> {
        // SAFETY: the query's profile, alive while the cook runs; its name a
        // C string in its 64 bytes.
        unsafe { c_string(self.profile.name(), NAME_LIMIT) }
    }

    /// gameplay/bodyparts/default's `body_parts`, as the cook read it.
    pub fn body_parts(&self) -> Option<ConfigTable<'_>> {
        body_parts(self.frame)
    }

    /// The item's config, its root table.
    pub fn item(&self) -> Option<ConfigTable<'_>> {
        // SAFETY: the item's config, held by the cook while it runs (its
        // reference taken at 0x204B02); relocated and immutable.
        unsafe { ConfigValue::read(self.item) }.ok()?.table().ok()
    }

    /// The item's entry read from `key` instead of `data` (EDI, the key
    /// cfg_child is given at 0x204B40): the records' models, part, material,
    /// `remove_head_model` and `additional_models` are that entry's; `face`
    /// added to the skin's name, which the head's then does not repeat. The
    /// key is a static's: the native reads it after the hook.
    pub fn read_entry(self, key: &'static CStr, face: &[u8]) -> Result<(), NameFull> {
        self.ctx.set_reg(Reg::Edi, key.as_ptr() as usize as u32);
        name_skin(self.frame, face)
    }
}

/// A named pair of secondary surfaces of one jacket. Each destination is
/// a complete model reference. Neither the jacket nor the pack is replaced.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SurfaceName(pub &'static CStr, pub &'static CStr);

pub struct Carrier {
    pub jackets: &'static [SurfaceName],
    pub fitted: [SurfaceName; 2],
    pub stowed: [SurfaceName; 2],
}

/// A read-only view over one *made* record. Never includes the reserved head.
#[derive(Clone, Copy)]
struct WornPart<'a> {
    tag: u32,
    base: &'a [u8],
    part: &'a [u8],
    material: &'a [u8],
    bake: u8,
    room: [usize; 2],
}

impl WornPart<'_> {
    fn is(&self, name: SurfaceName) -> bool {
        (self.base, self.part) == (name.0.to_bytes(), name.1.to_bytes())
    }

    fn accepts(&self, from: SurfaceName, to: SurfaceName) -> bool {
        self.is(from) && self.material.is_empty() && self.bake == 0
            && self.room[0] > to.0.to_bytes().len() && self.room[1] > to.1.to_bytes().len()
    }
}

impl Carrier {
    /// Record zero is the reserved head. A jacket is one run of tag 2.
    /// A rendered back (tag 7) comes last, possibly with its own attachments.
    /// Return the native index of the first of exactly two replaceable models.
    fn mounts(&self, worn: &[WornPart<'_>], pack: usize) -> Option<usize> {
        let (before, back) = worn.split_at_checked(pack.checked_sub(1)?)?;
        if back.is_empty() || back.iter().any(|r| r.tag != 7 || r.base.is_empty() || r.part.is_empty()) {
            return None;
        }
        let start = before.iter().position(|r| r.tag == 2)?;
        let [coat, left, right, tail @ ..] = &before[start..] else { return None };
        if left.tag != 2 || right.tag != 2 || tail.iter().any(|r| r.tag == 2)
            || !self.jackets.iter().any(|&name| coat.is(name))
            || !left.accepts(self.fitted[0], self.stowed[0])
            || !right.accepts(self.fitted[1], self.stowed[1])
        {
            return None;
        }
        Some(start + 2)
    }
}

/// A kit slot done, at `skin_cook.item_done` (0x20563D), whose item made a
/// record: its own (`item`, the bake name complete) and its additional
/// models' after it, to the count.
///
/// The native gives an additional model's record no camouflage, no decals,
/// no bake flag and no bake name (0x205520..0x205607): bake_decals (0x129830)
/// bakes only records whose flag is set, so only the item's first surface is
/// ever painted.
pub struct ItemDone<'t> {
    frame: raw::SkinCookFrame,
    data: raw::SkeletonCombinedCookData,
    /// The item's record, below `count`.
    item: usize,
    /// The records in use, at most the 20.
    count: usize,
    thread: &'t Thread,
}

impl<'t> ItemDone<'t> {
    /// The slot's item; none when the slot made no record (no item, or an
    /// item without a model: the count is still the loop's record).
    pub fn at(ctx: &'t Context<'_>) -> Option<ItemDone<'t>> {
        use raw::site::skin_cook_item_done as site;
        // SAFETY: the context is this site's: on_configs_loaded's frame (by
        // ESP) while it runs, EBX the record its slot's loop began at
        // (0x204A3A), a record of the frame's cook data.
        let (frame, record) = unsafe { (site::frame(ctx)?, site::record(ctx)?) };
        // SAFETY: the frame's slot, written at 0x2045B4 (0 when the
        // allocation failed, which this refuses); its records and count the
        // cook's own.
        let (data, count) = unsafe {
            let data = frame.cook_data()?;
            (data, usize::from(read(data.part_count())))
        };
        // SAFETY: the cook data's records: only their address is compared.
        let item = record.index_from(unsafe { data.parts() })?;
        (item < count && count <= PARTS).then_some(ItemDone { frame, data, item, count, thread: ctx.thread() })
    }

    /// Fit a rendered backpack to a compatible jacket. Both supports must
    /// fit before any write. The count, slots, skin indices and bakes survive.
    pub fn fit_pack(&mut self, carrier: &Carrier) -> bool {
        // SAFETY: ItemDone holds this hook's frame through the call. A made
        // slot has its profile slot field set before its records were built.
        if unsafe { read(self.frame.slot()) } != 3 || self.item < 4 {
            return false;
        }
        let first = {
            // SAFETY: 1..count are constructed model records in this cook.
            // Their inline strings are live until the cook ends. The read
            // views stay in this block and expire before the first write.
            let parts = unsafe { self.data.parts() };
            let view = |i: usize| {
                // SAFETY: the two calls below use only the completed range.
                unsafe {
                    let part = parts.at(i);
                    let base = part.base_model();
                    let name = part.part_name();
                    let room = |s: raw::BufferString| (s.capacity_end() as usize).saturating_sub(s.begin() as usize);
                    WornPart {
                        tag: read(part.tag()), base: text_of(base), part: text_of(name),
                        material: text_of(part.material()), bake: read(part.bake()), room: [room(base), room(name)],
                    }
                }
            };
            let mut rows = [view(1); PARTS - 1];
            for i in 2..self.count {
                rows[i - 1] = view(i);
            }
            carrier.mounts(&rows[..self.count - 1], self.item)
        };
        let Some(first) = first else { return false };
        for (index, surface) in carrier.stowed.iter().enumerate() {
            // SAFETY: mounts has matched two adjacent, unpainted torso
            // records below item and checked the four string capacities.
            // The input strings are static and disjoint from the records.
            unsafe {
                let part = self.data.parts().at(first + index);
                assign(part.base_model(), surface.0.to_bytes());
                assign(part.part_name(), surface.1.to_bytes());
            }
        }
        true
    }

    /// The profile slot that is done (0 helmet, 1 mask, 2 torso).
    pub fn slot(&self) -> u32 {
        // SAFETY: the frame's slot, the loop's own word.
        unsafe { read(self.frame.slot()) }
    }

    /// The skin's name as it stands.
    pub fn skin_name(&self) -> &[u8] {
        // SAFETY: the frame's name buffer, alive and unchanged while `self` is borrowed.
        unsafe { text_of(self.frame.skin_name()) }
    }

    /// The records its additional models made, after its own.
    pub fn additional(&self) -> usize {
        self.count - self.item - 1
    }

    /// `text` added at the end of the skin's name (its cache key), after the
    /// slot's dict id (`%d_`, 0x2051AC), when its room takes it all.
    pub fn name_skin(&mut self, text: &[u8]) -> Result<(), NameFull> {
        // SAFETY: the frame's name buffer, alive while the cook runs.
        unsafe { append(self.frame.skin_name(), text) }
    }

    /// The item's entry, the records' models were read from (`data`, or the
    /// key `skin_cook.item_data` chose).
    pub fn entry(&self) -> Option<ConfigTable<'t>> {
        let _ = self.thread;
        // SAFETY: the frame's copy of the entry's node (0x204B45..0x204B7F),
        // its children the item config's, which the cook holds (0x204B02),
        // relocated and immutable while it runs.
        unsafe { ConfigValue::read(self.frame.entry()) }.ok()?.table().ok()
    }

    /// Whether the item's record bakes a camouflage of the item's: its bake
    /// flag set and its camouflage's layer named (data/camouflage, 0x204BEC;
    /// a flag with no name bakes the surface's own `_camo` maps, which an
    /// additional model does not take).
    pub fn has_camouflage(&self) -> bool {
        // SAFETY: the item's record, below the count; its flag and its
        // camouflage's name its own.
        unsafe {
            let item = self.data.parts().at(self.item);
            read(item.bake()) != 0 && !text_of(item.parameters().camouflage().diffuse()).is_empty()
        }
    }

    /// The `index`th of its additional models' records takes the item's
    /// camouflage: the layer's four names and the two matrices after the
    /// decals' (the names the native fill gave the item's, 0x204BEC..
    /// 0x204D54), the bake flag, and the bake's name: the camouflage's file
    /// name and the model's, as the item's (without its decals: the record
    /// has none). Nothing is written when the name has no room.
    pub fn paint(&mut self, index: usize) -> Result<(), Unpainted> {
        if index >= self.additional() {
            return Err(Unpainted::NoRecord);
        }
        // SAFETY: two records of the cook data below its count, the item's
        // and one after it (never the same); every buffer_string its own
        // record's, over its own room, which is all that is written.
        unsafe {
            let parts = self.data.parts();
            let (item, part) = (parts.at(self.item), parts.at(self.item + 1 + index));
            let (from, to) = (item.parameters(), part.parameters());
            let (source, target) = (from.camouflage(), to.camouflage());
            let name = to.name();
            assign(name, file_name(text_of(source.diffuse())));
            if append(name, file_name(text_of(part.base_model()))).is_err() {
                assign(name, b"");
                return Err(Unpainted::NameFull);
            }
            for (from, to) in [(source.diffuse(), target.diffuse()), (source.normal(), target.normal()),
                               (source.fresnel(), target.fresnel()), (source.smoothness(), target.smoothness())]
            {
                assign(to, text_of(from));
            }
            core::ptr::copy_nonoverlapping(source.matrix(), target.matrix(), 16);
            core::ptr::copy_nonoverlapping(from.camouflage_matrix(), to.camouflage_matrix(), 16);
            *part.bake() = 1;
        }
        Ok(())
    }
}

/// Why an additional model's record was not given its item's camouflage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpainted {
    /// The item's additional models made no record of that index.
    NoRecord,
    /// The bake's name has no room for the two file names.
    NameFull,
}

/// A path's file name: what follows its last `/`, all of it without one, as
/// the cook's 0x204500 takes a model's and a camouflage's for a bake's name.
pub fn file_name(path: &[u8]) -> &[u8] {
    path.rsplit(|&byte| byte == b'/').next().unwrap_or(path)
}

/// `string`'s text, its begin to its end.
///
/// # Safety
/// `string` is a live buffer_string; the text is read while no one writes it.
unsafe fn text_of<'s>(string: raw::BufferString) -> &'s [u8] {
    // SAFETY: the caller's.
    unsafe {
        let (begin, end) = (string.begin(), string.end());
        core::slice::from_raw_parts(begin, (end as usize).saturating_sub(begin as usize))
    }
}

/// The frame's copy of gameplay/bodyparts/default's `body_parts` node.
fn body_parts<'t>(frame: raw::SkinCookFrame) -> Option<ConfigTable<'t>> {
    // SAFETY: the frame's copy of the node (0x2046E2..0x20472C, before the
    // items); its children are the config resource's, alive and immutable
    // while the cook runs.
    unsafe { ConfigValue::read(frame.body_parts()) }.ok()?.table().ok()
}

/// `text` added once to the frame's skin name.
fn name_skin(frame: raw::SkinCookFrame, text: &[u8]) -> Result<(), NameFull> {
    // SAFETY: the frame's name buffer, alive while the cook runs.
    unsafe {
        let name = frame.skin_name();
        if contains(name, text) { Ok(()) } else { append(name, text) }
    }
}

/// `text` into `string`, as buffer_string::assign_config_text (0x129BB0): from its
/// start, while its room lasts, then its zero (always inside the room: the
/// native's of a full one is at its capacity, past it; a string with no room
/// at all is left as it is).
///
/// # Safety
/// `string` is a live buffer_string over its own room.
unsafe fn assign(string: raw::BufferString, text: &[u8]) {
    // SAFETY: the caller's.
    unsafe {
        let (begin, capacity) = (string.begin(), string.capacity_end());
        let room = (capacity as usize).saturating_sub(begin as usize);
        if room == 0 {
            return;
        }
        let len = text.len().min(room.saturating_sub(1));
        core::ptr::copy_nonoverlapping(text.as_ptr(), begin, len);
        *begin.add(len) = 0;
        string.set_end(begin.add(len));
    }
}

/// Whether `string`'s text has `text` in it.
///
/// # Safety
/// `string` is a live buffer_string over its own room.
unsafe fn contains(string: raw::BufferString, text: &[u8]) -> bool {
    // SAFETY: the caller's: its text from its begin to its end.
    let have = unsafe { text_of(string) };
    text.is_empty() || have.windows(text.len()).any(|window| window == text)
}

/// `text` at `string`'s end, its zero after, when the room takes it all.
///
/// # Safety
/// `string` is a live buffer_string over its own room.
unsafe fn append(string: raw::BufferString, text: &[u8]) -> Result<(), NameFull> {
    // SAFETY: the caller's.
    unsafe {
        let (end, capacity) = (string.end(), string.capacity_end());
        if (capacity as usize).saturating_sub(end as usize) <= text.len() {
            return Err(NameFull);
        }
        core::ptr::copy_nonoverlapping(text.as_ptr(), end, text.len());
        *end.add(text.len()) = 0;
        string.set_end(end.add(text.len()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST: Carrier = Carrier {
        jackets: &[SurfaceName(c"coat", c"coat_s")],
        fitted: [SurfaceName(c"case", c"case_s"), SurfaceName(c"bags", c"bags_s")],
        stowed: [SurfaceName(c"ladder", c"ladder_s"), SurfaceName(c"tabs", c"tabs_s")],
    };

    fn sample(tag: u32, name: SurfaceName) -> WornPart<'static> {
        WornPart { tag, base: name.0.to_bytes(), part: name.1.to_bytes(), material: b"", bake: 0, room: [256, 256] }
    }

    fn dressed() -> [WornPart<'static>; 7] {
        let other = SurfaceName(c"other", c"other_s");
        [sample(1, other), sample(2, TEST.jackets[0]), sample(2, TEST.fitted[0]), sample(2, TEST.fitted[1]),
         sample(3, other), sample(4, other), sample(7, other)]
    }

    #[test]
    fn only_a_rendered_pack_replaces_both_secondary_models() {
        let mut rows = dressed();
        rows[1].bake = 1;
        rows[6].bake = 1;
        assert_eq!(TEST.mounts(&rows, 7), Some(3));
        assert_eq!(TEST.mounts(&rows[1..], 6), Some(2));
        let mut full = [rows[6]; PARTS-1];
        full[..rows.len()].copy_from_slice(&rows);
        assert_eq!(TEST.mounts(&full, 7), Some(3));
        full[PARTS-2].tag = 3;
        assert_eq!(TEST.mounts(&full, 7), None);
        for position in [0, 1, 4, 6, 8, 9] {
            assert_eq!(TEST.mounts(&rows, position), None);
        }
        let mut duplicate = rows;
        duplicate[4].tag = 2;
        assert_eq!(TEST.mounts(&duplicate, 7), None);
        let mut reversed = rows;
        reversed.swap(2, 3);
        assert_eq!(TEST.mounts(&reversed, 7), None);
        for i in [1, 2, 3, 6] {
            let mut changed = rows;
            changed[i].tag = 0;
            assert_eq!(TEST.mounts(&changed, 7), None);
            changed = rows;
            changed[i].base = b"";
            assert_eq!(TEST.mounts(&changed, 7), None);
            changed = rows;
            changed[i].part = b"";
            assert_eq!(TEST.mounts(&changed, 7), None);
        }
    }

    #[test]
    fn both_mounts_need_full_room_in_all_four_strings_including_the_zero() {
        let mut rows = dressed();
        for (i, dst) in TEST.stowed.iter().enumerate() {
            rows[i+2].room = [dst.0.to_bytes_with_nul().len(), dst.1.to_bytes_with_nul().len()];
        }
        assert_eq!(TEST.mounts(&rows, 7), Some(3));
        for i in 2..4 {
            for j in 0..2 {
                let mut short = rows;
                short[i].room[j] -= 1;
                assert_eq!(TEST.mounts(&short, 7), None);
            }
            let mut other = rows;
            other[i].bake = 1;
            assert_eq!(TEST.mounts(&other, 7), None);
            other = rows;
            other[i].material = b"paint";
            assert_eq!(TEST.mounts(&other, 7), None);
            other[i] = sample(2, TEST.stowed[i-2]);
            assert_eq!(TEST.mounts(&other, 7), None);
        }
    }

    #[test]
    fn a_mask_wins_over_a_helmet() {
        assert_eq!(Cover::of_tags([2, 5, 6, 1].into_iter()), Cover::Mask);
        assert_eq!(Cover::of_tags([6, 5].into_iter()), Cover::Mask);
        assert_eq!(Cover::of_tags([2, 5, 7].into_iter()), Cover::Helmet);
        assert_eq!(Cover::of_tags([1, 2, 3, 4, 7].into_iter()), Cover::Bare);
        assert_eq!(Cover::of_tags(core::iter::empty()), Cover::Bare);
    }

    #[test]
    fn a_file_name_is_after_the_last_slash() {
        assert_eq!(file_name(b"ported/duty_026/duty_03_legs_s1"), b"duty_03_legs_s1");
        assert_eq!(file_name(b"camo_atlas/camo_atlas_m81_woodland"), b"camo_atlas_m81_woodland");
        assert_eq!(file_name(b"no_folder"), b"no_folder");
        assert_eq!(file_name(b"folder/"), b"");
        assert_eq!(file_name(b""), b"");
    }
}

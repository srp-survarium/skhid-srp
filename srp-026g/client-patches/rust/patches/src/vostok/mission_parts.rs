//! The loaded project config composed with a part (`map-part`): new records of ours, in one block of
//! the game's allocator, that share every node the part leaves as it is. Only the config's root
//! pointer is moved, and moved back.

use core::ptr::NonNull;

use ::map_part::{Kind, Miss, Tally, Tree, Unfit, Value};

use crate::raw;

use super::Context;
use super::gun_cook;
use super::ui::{TEXT_LIMIT, c_string};

/// A record's node_type (fields_026g.tsv).
const TABLE: u16 = 3;
const LIST: u16 = 4;
const BOOLEAN: u16 = 0;
const INTEGER: u16 = 1;
const NUMBER: u16 = 2;
const TEXT: u16 = 5;
/// Their records hold where the floats lie, not the floats.
const FLOAT2: u16 = 6;
const FLOAT3: u16 = 7;
const FLOAT4: u16 = 8;

/// The name the allocator books a composition's block under.
const LABEL: &core::ffi::CStr = c"srp mission part";

/// The room of one composed config: `map-part`'s slots are records.
struct Records<'a> {
    first: Option<raw::EngineCfg>,
    count: usize,
    room: core::marker::PhantomData<&'a mut [raw::EngineCfgStorage]>,
}

impl<'a> Records<'a> {
    fn of(slots: &'a mut [raw::EngineCfgStorage]) -> Self {
        let count = slots.len();
        Records { first: raw::EngineCfgStorage::first(slots), count, room: core::marker::PhantomData }
    }

    fn slot(&self, at: usize) -> raw::EngineCfg {
        self.first.map_or_else(|| panic!("a slot of no room"), |first| {
            assert!(at < self.count);
            // SAFETY: below the room's length, as just checked.
            unsafe { first.at(at) }
        })
    }
}

/// The `N` floats of a float2, float3 or float4 record; `Unread` of a record without them.
///
/// # Safety
/// The record is of a loaded config or made as one: its offset is relocated to the floats' address.
unsafe fn floats<const N: usize>(node: raw::EngineCfg, kind: u16, of: fn([f32; N]) -> Value<'static>) -> Value<'static> {
    // SAFETY: the caller's; a record's floats need not be aligned.
    unsafe {
        let at = node.vector();
        if at.is_null() { Value::Unread(kind) } else { of(super::world::floats(at)) }
    }
}

/// `from`'s whole record into `to`'s.
///
/// # Safety
/// Both are records; `to` is ours.
unsafe fn copy_record(from: raw::EngineCfg, to: raw::EngineCfg) {
    // SAFETY: the caller's two records, of the stride the format has.
    unsafe {
        core::ptr::copy(from.address() as usize as *const u8, to.address() as usize as *mut u8, raw::EngineCfg::SIZE);
    }
}

// SAFETY, for every read below: a node is a record of a loaded config, whose loader relocated its
// name, text and children, or a copy of one in the room; both live as long as the composed config.
impl Tree for Records<'_> {
    type Node = raw::EngineCfg;

    fn kind(&self, node: raw::EngineCfg) -> Kind {
        // SAFETY: above.
        match unsafe { node.node_type().read() } {
            TABLE => Kind::Table,
            LIST => Kind::List,
            _ => Kind::Value,
        }
    }

    fn len(&self, node: raw::EngineCfg) -> usize {
        if self.kind(node) == Kind::Value {
            return 0;
        }
        // SAFETY: above; a table's or list's count is its children's.
        unsafe { node.children().map_or(0, |_| usize::from(node.count().read())) }
    }

    fn child(&self, node: raw::EngineCfg, at: usize) -> raw::EngineCfg {
        assert!(at < self.len(node));
        // SAFETY: above; below the count, so there are children.
        unsafe { node.children().map_or(node, |first| first.at(at)) }
    }

    fn name(&self, node: raw::EngineCfg) -> &[u8] {
        // SAFETY: above; asked of a table's entries alone, which have their names.
        unsafe { c_string(node.key().cast_const().cast(), TEXT_LIMIT) }.map_or(&[], core::ffi::CStr::to_bytes)
    }

    fn rank(&self, node: raw::EngineCfg) -> u32 {
        // SAFETY: above.
        unsafe { node.name_crc().read() }
    }

    fn value(&self, node: raw::EngineCfg) -> Value<'_> {
        // SAFETY: above; a text's count is its bytes with the zero.
        unsafe {
            match node.node_type().read() {
                BOOLEAN => Value::Boolean(node.data().read() != 0),
                INTEGER => Value::Integer(node.data().read()),
                NUMBER => Value::Number(f32::from_bits(node.data().read())),
                TEXT => {
                    let bytes = core::slice::from_raw_parts(node.text().cast_const(), usize::from(node.count().read()));
                    Value::Text(bytes.strip_suffix(&[0]).unwrap_or(bytes))
                }
                kind @ FLOAT2 => floats(node, kind, Value::Float2),
                kind @ FLOAT3 => floats(node, kind, Value::Float3),
                kind @ FLOAT4 => floats(node, kind, Value::Float4),
                kind => Value::Unread(kind),
            }
        }
    }

    fn put(&mut self, at: usize, node: raw::EngineCfg) {
        // SAFETY: a record, and a slot of ours.
        unsafe { copy_record(node, self.slot(at)) };
    }

    fn make(&mut self, at: usize, node: raw::EngineCfg, first: usize, count: usize) -> bool {
        let Ok(short) = u16::try_from(count) else { return false };
        let made = self.slot(at);
        // an empty table's or list's children are never read, but the pointer to them is not null
        let children = if count == 0 { made } else { self.slot(first) };
        // SAFETY: a record and a slot of ours; `count` slots from `first` are filled.
        unsafe {
            copy_record(node, made);
            made.set_children(Some(children));
            made.count().write(short);
        }
        true
    }

    fn rank_at(&self, at: usize) -> u32 {
        self.rank(self.slot(at))
    }

    fn move_back(&mut self, at: usize, last: usize) {
        assert!(at <= last);
        let (start, end) = (self.slot(at).address(), self.slot(last).address());
        let length = (end - start) as usize + raw::EngineCfg::SIZE;
        // SAFETY: the run's bytes, records of ours side by side with no padding between them.
        let bytes = unsafe { core::slice::from_raw_parts_mut(start as usize as *mut u8, length) };
        bytes.rotate_right(raw::EngineCfg::SIZE);
    }
}

/// A block of the game's allocator that holds a composed config's records; given back on drop.
struct Block {
    first: NonNull<raw::EngineCfgStorage>,
    slots: usize,
}

impl Block {
    /// A zeroed block of `slots` records, or `None` if the allocator has no room.
    fn take(slots: usize) -> Option<Block> {
        let allocator = gun_cook::allocator()?;
        let bytes = u32::try_from(slots.checked_mul(raw::EngineCfg::SIZE)?).ok()?;
        // SAFETY: the game's allocator, a size, a C string for its log.
        let memory = unsafe { raw::engine_malloc(allocator, bytes, LABEL.as_ptr().cast()) };
        let first = NonNull::new(memory.cast::<raw::EngineCfgStorage>())?;
        // SAFETY: `slots` records were just given.
        unsafe { first.as_ptr().write_bytes(0, slots) };
        Some(Block { first, slots })
    }

    fn records(&mut self) -> &mut [raw::EngineCfgStorage] {
        // SAFETY: the block's `slots` records, zeroed by `take`, this value's alone.
        unsafe { core::slice::from_raw_parts_mut(self.first.as_ptr(), self.slots) }
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        gun_cook::free(self.first.as_ptr() as usize as u32);
    }
}

/// A composed root, and the loaded one it stands for.
pub struct Root {
    loaded: raw::EngineCfg,
    _block: Block,
}

// SAFETY: the records are plain memory of ours; the two handles are read and written only by the
// hooks of the project that holds their config, which the game runs for one project at a time.
unsafe impl Send for Root {}

/// Why a project is built without the part it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unfit(Unfit),
    NoRoom,
}

/// A matcher of the part that drops nothing, in words for the log.
pub struct Missed<'a> {
    pub list: &'a str,
    pub at: u32,
    /// The `lib_name` or `full_name` it asks for.
    pub called: &'a str,
    /// A type among its values that is not compared.
    pub unread: Option<u16>,
}

/// The config of the project that project.create is about to build.
pub struct Creating {
    config: raw::BinaryConfig,
}

impl Creating {
    pub fn at(ctx: &Context<'_>) -> Option<Self> {
        // SAFETY: the site's ESP at create_game_objects' start, its arguments on the stack.
        let config = unsafe { raw::site::project_create::frame(ctx)?.config() }?;
        Some(Self { config })
    }

    pub fn config(&self) -> u32 {
        self.config.address()
    }

    /// Gives the config its loaded root back, under a composition that another project holds.
    pub fn uncomposed(&self, held: &Root) {
        // SAFETY: the config is alive and nothing of it is being read: its project is not yet made.
        unsafe { self.config.set_root(Some(held.loaded)) };
    }

    /// Composes `part` into the config's project; `None` if the project has no such part. `missed` is told
    /// of each of the part's matchers that drops nothing, and the tally says how many there were.
    pub fn compose(&self, part: &str, mut missed: impl FnMut(Missed<'_>)) -> Result<Option<(Root, Tally)>, Refusal> {
        // SAFETY: the config is loaded, its root relocated, and nothing reads it yet.
        let Some(loaded) = (unsafe { self.config.root() }) else { return Ok(None) };
        let none = Records::of(&mut []);
        let Some(plan) = ::map_part::plan(&none, loaded, part).map_err(Refusal::Unfit)? else { return Ok(None) };
        let mut block = Block::take(plan.slots()).ok_or(Refusal::NoRoom)?;
        let mut records = Records::of(block.records());
        plan.fill(&mut records).map_err(Refusal::Unfit)?;
        fn word(bytes: &[u8]) -> &str {
            core::str::from_utf8(bytes).unwrap_or("?")
        }
        let tally = ::map_part::check(&none, loaded, part, |miss: Miss<'_, raw::EngineCfg>| {
            let called = ::map_part::called(&none, miss.matcher).map_or("?", word);
            missed(Missed { list: word(miss.list), at: miss.at, called, unread: miss.unread });
        });
        let composed = records.slot(0);
        // SAFETY: as above; the composed root lives in the block that the caller holds.
        unsafe { self.config.set_root(Some(composed)) };
        Ok(Some((Root { loaded, _block: block }, tally)))
    }
}

/// The config of the project that project.destroy is at.
pub struct Destroying {
    config: raw::BinaryConfig,
}

impl Destroying {
    pub fn at(ctx: &Context<'_>) -> Option<Self> {
        // SAFETY: the site's ECX is the project whose destructor starts, nothing of it released yet.
        let config = unsafe { raw::site::project_destroy::project(ctx)?.config() }?;
        Some(Self { config })
    }

    pub fn config(&self) -> u32 {
        self.config.address()
    }

    pub fn uncomposed(&self, held: &Root) {
        // SAFETY: the project holds its config until after this hook.
        unsafe { self.config.set_root(Some(held.loaded)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes into the slot `at` a record named `name`, of `node_type`, with `value` in it.
    fn record(records: &Records<'_>, at: usize, name: &'static core::ffi::CStr, node_type: u16, value: u32) {
        let node = records.slot(at);
        // SAFETY: a record of ours; the name lives for ever.
        unsafe {
            node.node_type().write(node_type);
            node.data().write(value);
            node.name_crc().write(u32::from(name.to_bytes().first().copied().unwrap_or(0)));
            node.set_key(name.as_ptr().cast_mut().cast());
        }
    }

    #[test]
    fn a_position_is_matched_by_its_floats_wherever_they_lie() {
        let mut room: [raw::EngineCfgStorage; 4] = core::array::from_fn(|_| raw::EngineCfgStorage::zeroed());
        let records = Records::of(&mut room);
        let mut floats = [[0.0_f32, 19.302, 16.32], [-0.0, 19.302, 16.32], [0.0, 19.302, 16.33]];
        for (at, three) in floats.iter_mut().enumerate() {
            record(&records, at, c"position", FLOAT3, 0);
            // SAFETY: a record of ours, and floats that outlive its use.
            unsafe { records.slot(at).set_vector(three.as_mut_ptr()) };
        }
        record(&records, 3, c"position", 9, 0);
        let value = |at| records.value(records.slot(at));
        assert_eq!(value(0), value(1));
        assert_ne!(value(0), value(2));
        assert_eq!(value(3), Value::Unread(9));
    }

    #[test]
    fn a_part_is_composed_into_records_and_the_loaded_ones_stay_as_they_were() {
        let mut room: [raw::EngineCfgStorage; 12] = core::array::from_fn(|_| raw::EngineCfgStorage::zeroed());
        let mut r = Records::of(&mut room);
        // {boxes: [1, 2], srp_parts: {mission: {add: {boxes: [3], apples: 4}}}}, children before parents
        record(&r, 0, c"", 1, 1);
        record(&r, 1, c"", 1, 2);
        record(&r, 2, c"", 1, 3);
        let list = |r: &mut Records<'_>, at, first, count| {
            record(r, at, c"boxes", LIST, 0);
            let node = r.slot(at);
            assert!(r.make(at, node, first, count));
        };
        let table = |r: &mut Records<'_>, at, name, first, count| {
            record(r, at, name, TABLE, 0);
            let node = r.slot(at);
            assert!(r.make(at, node, first, count));
        };
        list(&mut r, 3, 2, 1);
        record(&r, 4, c"apples", 1, 4);
        table(&mut r, 5, c"add", 3, 2);
        table(&mut r, 6, c"mission", 5, 1);
        list(&mut r, 7, 0, 2);
        table(&mut r, 8, c"srp_parts", 6, 1);
        table(&mut r, 9, c"", 7, 2);
        let loaded = r.slot(9);

        let plan = ::map_part::plan(&r, loaded, "mission").unwrap().unwrap();
        // the root, its three entries, the list's three items
        assert_eq!(plan.slots(), 7);
        let mut made: [raw::EngineCfgStorage; 7] = core::array::from_fn(|_| raw::EngineCfgStorage::zeroed());
        let mut made = Records::of(&mut made);
        plan.fill(&mut made).unwrap();

        let composed = made.slot(0);
        let names: Vec<_> = (0..made.len(composed)).map(|at| made.name(made.child(composed, at))).collect();
        assert_eq!(names, [&b"apples"[..], b"boxes", b"srp_parts"]);
        let values = |r: &Records<'_>, table: raw::EngineCfg, at| {
            let boxes = r.child(table, at);
            // SAFETY: records of ours.
            (0..r.len(boxes)).map(|item| unsafe { r.child(boxes, item).data().read() }).collect::<Vec<_>>()
        };
        assert_eq!(values(&made, composed, 1), [1, 2, 3]);
        assert_eq!(values(&r, loaded, 0), [1, 2]);
    }
}

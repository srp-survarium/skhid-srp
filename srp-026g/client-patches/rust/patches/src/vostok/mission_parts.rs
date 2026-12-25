//! The loaded project config composed with a part (`map-part`): new records of ours that share every
//! node the part leaves as it is. Only the config's root pointer is moved, and moved back.

use ::map_part::{Kind, Tree, Unfit};

use crate::raw;

use super::Context;

/// A record's node_type (fields_026g.tsv).
const TABLE: u16 = 3;
const LIST: u16 = 4;
const TEXT: u16 = 5;
/// The types whose value is in the record itself: boolean, integer, float.
const PLAIN: core::ops::RangeInclusive<u16> = 0..=2;

/// The records of one composed config, alive while it is in its project.
struct Records {
    made: Vec<Box<[raw::EngineCfgStorage]>>,
}

impl Records {
    /// Room for `count` records of ours, which stay where they are.
    fn room(&mut self, count: usize) -> Option<raw::EngineCfg> {
        let room: Vec<_> = (0..count.max(1)).map(|_| raw::EngineCfgStorage::zeroed()).collect();
        self.made.push(room.into_boxed_slice());
        raw::EngineCfgStorage::first(self.made.last_mut()?)
    }
}

/// `from`'s whole record into `to`'s.
///
/// # Safety
/// Both are records; `to` is ours.
unsafe fn copy_record(from: raw::EngineCfg, to: raw::EngineCfg) {
    // SAFETY: the caller's two records, of the stride the format has.
    unsafe {
        core::ptr::copy_nonoverlapping(from.address() as usize as *const u8, to.address() as usize as *mut u8,
                                       raw::EngineCfg::SIZE);
    }
}

// SAFETY, for every read below: a node is a record of a loaded config, whose loader relocated its
// name, text and children, or a copy of one in `made`; both live as long as the composed config.
impl Tree for Records {
    type Node = raw::EngineCfg;

    fn kind(&self, node: &raw::EngineCfg) -> Kind {
        // SAFETY: above.
        match unsafe { node.node_type().read() } {
            TABLE => Kind::Table,
            LIST => Kind::List,
            _ => Kind::Value,
        }
    }

    fn children(&self, node: &raw::EngineCfg) -> Vec<raw::EngineCfg> {
        // SAFETY: above; a table's or list's count is its children's.
        unsafe {
            let Some(first) = node.children().filter(|_| self.kind(node) != Kind::Value) else { return Vec::new() };
            (0..usize::from(node.count().read())).map(|at| first.at(at)).collect()
        }
    }

    fn name<'a>(&'a self, node: &'a raw::EngineCfg) -> &'a [u8] {
        // SAFETY: above; asked of a table's entries alone, which have their names.
        unsafe {
            let name = node.key();
            if name.is_null() { &[] } else { core::ffi::CStr::from_ptr(name.cast_const().cast()).to_bytes() }
        }
    }

    fn rank(&self, node: &raw::EngineCfg) -> u32 {
        // SAFETY: above.
        unsafe { node.name_crc().read() }
    }

    fn same(&self, a: &raw::EngineCfg, b: &raw::EngineCfg) -> bool {
        // SAFETY: above; a text's count is its bytes.
        unsafe {
            let kind = a.node_type().read();
            if kind != b.node_type().read() {
                return false;
            }
            if kind == TEXT {
                let bytes = |node: &raw::EngineCfg| {
                    core::slice::from_raw_parts(node.text().cast_const(), usize::from(node.count().read()))
                };
                return bytes(a) == bytes(b);
            }
            PLAIN.contains(&kind) && a.data().read() == b.data().read()
        }
    }

    fn with_children(&mut self, node: &raw::EngineCfg, children: Vec<raw::EngineCfg>) -> Option<raw::EngineCfg> {
        let count = u16::try_from(children.len()).ok()?;
        let items = self.room(children.len())?;
        let made = self.room(1)?;
        // SAFETY: `items` has room for every child, `made` for one record; all are copied from records.
        unsafe {
            for (at, child) in children.into_iter().enumerate() {
                copy_record(child, items.at(at));
            }
            copy_record(*node, made);
            made.set_children(Some(items));
            made.count().write(count);
        }
        Some(made)
    }
}

/// A composed root, and the loaded one it stands for.
pub struct Root {
    loaded: raw::EngineCfg,
    _records: Records,
}

// SAFETY: the records are plain memory of ours; the two handles are read and written only by the
// hooks of the project that holds their config, which the game runs for one project at a time.
unsafe impl Send for Root {}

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

    /// Composes `part` into the config's project; `None` if the project has no such part.
    pub fn compose(&self, part: &str) -> Result<Option<Root>, Unfit> {
        // SAFETY: the config is loaded, its root relocated, and nothing reads it yet.
        unsafe {
            let Some(loaded) = self.config.root() else { return Ok(None) };
            let mut records = Records { made: Vec::new() };
            let Some(composed) = ::map_part::compose(&mut records, &loaded, part)? else { return Ok(None) };
            self.config.set_root(Some(composed));
            Ok(Some(Root { loaded, _records: records }))
        }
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

    /// A record of ours named `name`, of `node_type`, with `value` in it.
    fn record(records: &mut Records, name: &'static core::ffi::CStr, node_type: u16, value: u32) -> raw::EngineCfg {
        let node = records.room(1).unwrap();
        // SAFETY: a record of ours; the name lives for ever.
        unsafe {
            node.node_type().write(node_type);
            node.data().write(value);
            node.name_crc().write(u32::from(name.to_bytes().first().copied().unwrap_or(0)));
            node.set_key(name.as_ptr().cast_mut().cast());
        }
        node
    }

    #[test]
    fn a_part_is_composed_into_records_and_the_loaded_ones_stay_as_they_were() {
        let mut records = Records { made: Vec::new() };
        let r = &mut records;
        let table = |r: &mut Records, name, entries: Vec<raw::EngineCfg>| {
            let node = record(r, name, TABLE, 0);
            r.with_children(&node, entries).unwrap()
        };
        let list = |r: &mut Records, name, values: &[u32]| {
            let items = values.iter().map(|&value| record(r, c"", 1, value)).collect();
            let node = record(r, name, LIST, 0);
            r.with_children(&node, items).unwrap()
        };
        let old = list(r, c"boxes", &[1, 2]);
        let new = list(r, c"boxes", &[3]);
        let add = table(r, c"add", vec![new]);
        let mission = table(r, c"mission", vec![add]);
        let parts = table(r, c"srp_parts", vec![mission]);
        let root = table(r, c"", vec![old, parts]);

        let composed = ::map_part::compose(r, &root, "mission").unwrap().unwrap();
        let values = |r: &Records, table: &raw::EngineCfg| {
            let boxes = r.children(table)[0];
            // SAFETY: records of ours.
            r.children(&boxes).iter().map(|item| unsafe { item.data().read() }).collect::<Vec<_>>()
        };
        assert_eq!(values(&*r, &composed), [1, 2, 3]);
        assert_eq!(values(&*r, &root), [1, 2]);
    }
}

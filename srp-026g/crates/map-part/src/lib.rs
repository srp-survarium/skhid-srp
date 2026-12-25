//! A part of a map: what a map's project (`client_project`) holds under [`PARTS`] and only the
//! matches that switch the part on build into the map. Every other reader looks its lists up by name
//! and never sees it, so their map stays as it is.
//!
//! A part has two tables, both mirroring the project's own: `drop`, whose lists name what leaves the
//! project's (an item goes when it has every value of one of the list's matchers), and `add`, whose
//! lists go at the end of the project's and whose new keys join its tables.
//!
//! The game composes its loaded config and the server its parsed one, each through [`Tree`], so that
//! both build one map. The game's side has no heap of Rust's, so composing allocates nothing: [`plan`]
//! counts the slots of the room, the caller takes it, and [`Plan::fill`] writes the new nodes into it.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

/// The project's table of parts, by part.
pub const PARTS: &str = "srp_parts";
/// The part that a mission's match switches on.
pub const MISSION: &str = "mission";
/// Between a project and its part in the server's name of the composed map (its bots' files').
pub const WITH: char = '-';

/// The project of a composed map's name or of a plain one, and its part.
pub fn split(name: &str) -> (&str, Option<&str>) {
    match name.split_once(WITH) {
        Some((project, part)) => (project, Some(part)),
        None => (name, None),
    }
}

/// What a node of a config is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Entries by name.
    Table,
    /// Items in their order.
    List,
    /// A number, a text, a vector.
    Value,
}

/// A config as composing reads it, and the room it makes the new nodes in: numbered slots, of which a
/// new table's or list's children are a run. A node that does not change is put there as it is.
pub trait Tree {
    type Node: Copy;

    fn kind(&self, node: Self::Node) -> Kind;
    /// How many entries a table or items a list has; 0 for a value.
    fn len(&self, node: Self::Node) -> usize;
    /// The `at`th of them.
    fn child(&self, node: Self::Node, at: usize) -> Self::Node;
    /// A table's entry's name.
    fn name(&self, node: Self::Node) -> &[u8];
    /// Where an entry stands among a table's: one that is added goes before the first of a higher rank.
    fn rank(&self, node: Self::Node) -> u32;
    /// Whether two values are the same.
    fn same(&self, a: Self::Node, b: Self::Node) -> bool;

    /// Puts `node` as it is into the slot `at`.
    fn put(&mut self, at: usize, node: Self::Node);
    /// Puts into the slot `at` a table or list like `node` whose children are the `count` slots from
    /// `first`; `false` if a config cannot hold so many.
    fn make(&mut self, at: usize, node: Self::Node, first: usize, count: usize) -> bool;
    /// The rank of the entry in the slot `at`.
    fn rank_at(&self, at: usize) -> u32;
    /// Moves the slot `last` to `at`, and those from `at` up to it one on.
    fn move_back(&mut self, at: usize, last: usize);
}

/// Why a part does not compose with its project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// The part adds to or drops from a node of another kind.
    Kind,
    /// More entries than a config can hold.
    TooLong,
}

/// A node of the project with what the part drops from it and adds to it.
#[derive(Clone, Copy)]
struct Change<N> {
    node: N,
    drop: Option<N>,
    add: Option<N>,
}

/// A project's part, found and fit, and not yet composed.
pub struct Plan<N> {
    project: Change<N>,
    slots: usize,
}

/// How `project` composes with its `part`, or `None` if it has no such part.
pub fn plan<T: Tree>(tree: &T, project: T::Node, part: &str) -> Result<Option<Plan<T::Node>>, Unfit> {
    let Some(part) = entry(tree, project, PARTS).and_then(|parts| entry(tree, parts, part)) else {
        return Ok(None);
    };
    let project = Change { node: project, drop: entry(tree, part, "drop"), add: entry(tree, part, "add") };
    // one slot for the composed project itself
    Ok(Some(Plan { project, slots: 1 + slots_under(tree, project)? }))
}

impl<N: Copy> Plan<N> {
    /// The slots that [`fill`](Self::fill) writes.
    pub fn slots(&self) -> usize {
        self.slots
    }

    /// Composes the project into `tree`'s room of at least [`slots`](Self::slots) slots; the composed
    /// project is in the slot 0.
    pub fn fill<T: Tree<Node = N>>(&self, tree: &mut T) -> Result<(), Unfit> {
        compose_into(tree, 0, self.project, &mut 1)
    }
}

/// The entry `name` of `table`.
fn entry<T: Tree>(tree: &T, table: T::Node, name: &str) -> Option<T::Node> {
    find(tree, table, name.as_bytes())
}

fn find<T: Tree>(tree: &T, table: T::Node, name: &[u8]) -> Option<T::Node> {
    if tree.kind(table) != Kind::Table {
        return None;
    }
    children(tree, table).find(|&entry| tree.name(entry) == name)
}

fn children<T: Tree>(tree: &T, node: T::Node) -> impl Iterator<Item = T::Node> + '_ {
    (0..tree.len(node)).map(move |at| tree.child(node, at))
}

/// What becomes of the entry `entry` of a table that changes, or `None` if it stays as it is. An entry
/// that the part drops from and the project does not have is nothing to drop: the server keeps less of
/// a project than the game loads.
fn change_of<T: Tree>(tree: &T, table: Change<T::Node>, entry: T::Node) -> Option<Change<T::Node>> {
    let name = tree.name(entry);
    let drop = table.drop.and_then(|drop| find(tree, drop, name));
    let add = table.add.and_then(|add| find(tree, add, name));
    (drop.is_some() || add.is_some()).then_some(Change { node: entry, drop, add })
}

/// The entries that the part adds to a table's and it does not have yet.
fn new_entries<T: Tree>(tree: &T, table: Change<T::Node>) -> impl Iterator<Item = T::Node> + '_ {
    table.add.into_iter()
        .flat_map(move |add| children(tree, add))
        .filter(move |&entry| find(tree, table.node, tree.name(entry)).is_none())
}

/// Whether the part drops `item` from a list.
fn dropped<T: Tree>(tree: &T, list: Change<T::Node>, item: T::Node) -> bool {
    list.drop.is_some_and(|drop| children(tree, drop).any(|matcher| matches(tree, item, matcher)))
}

/// Whether `item` has every value that `matcher`, a table of values, names. A matcher without one
/// matches nothing.
fn matches<T: Tree>(tree: &T, item: T::Node, matcher: T::Node) -> bool {
    tree.len(matcher) != 0
        && tree.kind(item) == Kind::Table
        && children(tree, matcher).all(|value| find(tree, item, tree.name(value)).is_some_and(|own| tree.same(own, value)))
}

/// How many children a changed table or list has when composed.
fn composed_len<T: Tree>(tree: &T, change: Change<T::Node>) -> Result<usize, Unfit> {
    let kind = tree.kind(change.node);
    let fits = |part: Option<T::Node>| part.is_none_or(|part| tree.kind(part) == kind);
    if kind == Kind::Value || !fits(change.drop) || !fits(change.add) {
        return Err(Unfit::Kind);
    }
    Ok(match kind {
        Kind::Table => tree.len(change.node) + new_entries(tree, change).count(),
        _ => children(tree, change.node).filter(|&item| !dropped(tree, change, item)).count() + change.add.map_or(0, |add| tree.len(add)),
    })
}

/// The slots of the room that a changed node's children take, and theirs.
fn slots_under<T: Tree>(tree: &T, change: Change<T::Node>) -> Result<usize, Unfit> {
    let mut slots = composed_len(tree, change)?;
    if tree.kind(change.node) == Kind::Table {
        for entry in children(tree, change.node) {
            if let Some(changed) = change_of(tree, change, entry) {
                slots += slots_under(tree, changed)?;
            }
        }
    }
    Ok(slots)
}

/// Composes a changed node into the slot `at`, its children into the slots from `free` on.
fn compose_into<T: Tree>(tree: &mut T, at: usize, change: Change<T::Node>, free: &mut usize) -> Result<(), Unfit> {
    let count = composed_len(tree, change)?;
    let first = *free;
    *free += count;
    if tree.kind(change.node) == Kind::Table {
        compose_table(tree, change, first, free)?;
    } else {
        compose_list(tree, change, first);
    }
    if tree.make(at, change.node, first, count) { Ok(()) } else { Err(Unfit::TooLong) }
}

fn compose_table<T: Tree>(tree: &mut T, table: Change<T::Node>, first: usize, free: &mut usize) -> Result<(), Unfit> {
    let mut len = tree.len(table.node);
    for at in 0..len {
        let entry = tree.child(table.node, at);
        match change_of(tree, table, entry) {
            Some(changed) => compose_into(tree, first + at, changed, free)?,
            None => tree.put(first + at, entry),
        }
    }
    let Some(add) = table.add else { return Ok(()) };
    for at in 0..tree.len(add) {
        let entry = tree.child(add, at);
        if find(tree, table.node, tree.name(entry)).is_some() {
            continue;
        }
        let (end, rank) = (first + len, tree.rank(entry));
        let place = (first..end).find(|&slot| tree.rank_at(slot) > rank).unwrap_or(end);
        tree.put(end, entry);
        tree.move_back(place, end);
        len += 1;
    }
    Ok(())
}

fn compose_list<T: Tree>(tree: &mut T, list: Change<T::Node>, first: usize) {
    let mut at = first;
    // by index: an iterator would hold the tree while its room is written
    for index in 0..tree.len(list.node) {
        let item = tree.child(list.node, index);
        if !dropped(tree, list, item) {
            tree.put(at, item);
            at += 1;
        }
    }
    let Some(add) = list.add else { return };
    for index in 0..tree.len(add) {
        let item = tree.child(add, index);
        tree.put(at + index, item);
    }
}

#[cfg(test)]
mod tests;

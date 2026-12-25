//! A part of a map: what a map's project (`client_project`) holds under [`PARTS`] and only the
//! matches that switch the part on build into the map. Every other reader looks its lists up by name
//! and never sees it, so their map stays as it is.
//!
//! A part has two tables, both mirroring the project's own: `drop`, whose lists name what leaves the
//! project's (an item goes when it has every value of one of the list's matchers), and `add`, whose
//! lists go at the end of the project's and whose new keys join its tables.
//!
//! The game composes its loaded config and the server its parsed one, each through [`Tree`], so that
//! both build one map.
#![forbid(unsafe_code)]

/// The project's table of parts, by part.
pub const PARTS: &str = "srp_parts";
/// The part that a mission's match switches on.
pub const MISSION: &str = "mission";
/// Between a project and its part in the server's name of the composed map (its bots' files').
const WITH: char = '-';

/// `project` composed with `part`, as the server names it: `level_01/day_2-mission`.
pub fn named(project: &str, part: &str) -> String {
    format!("{project}{WITH}{part}")
}

/// The project of a name [`named`] gave or of a plain one, and its part.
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

/// A config as composing reads it and makes its new nodes. A node that does not change is shared.
pub trait Tree {
    type Node: Clone;

    fn kind(&self, node: &Self::Node) -> Kind;
    /// The entries of a table or the items of a list, in order.
    fn children(&self, node: &Self::Node) -> Vec<Self::Node>;
    /// A table's entry's name.
    fn name<'a>(&'a self, node: &'a Self::Node) -> &'a [u8];
    /// Where an entry stands among a table's: one that is added goes before the first of a higher rank.
    fn rank(&self, node: &Self::Node) -> u32;
    /// Whether two values are the same.
    fn same(&self, a: &Self::Node, b: &Self::Node) -> bool;
    /// `node` with `children` for its own, or `None` if a config cannot hold so many.
    fn with_children(&mut self, node: &Self::Node, children: Vec<Self::Node>) -> Option<Self::Node>;
}

/// Why a part does not compose with its project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// The part adds to or drops from a node of another kind.
    Kind,
    /// More entries than a config can hold.
    TooLong,
}

/// `project` with its `part` composed into it, or `None` if it has no such part.
pub fn compose<T: Tree>(tree: &mut T, project: &T::Node, part: &str) -> Result<Option<T::Node>, Unfit> {
    let Some(part) = child(tree, project, PARTS).and_then(|parts| child(tree, &parts, part)) else {
        return Ok(None);
    };
    let mut composed = project.clone();
    if let Some(dropped) = child(tree, &part, "drop") {
        composed = drop_from(tree, &composed, &dropped)?;
    }
    if let Some(added) = child(tree, &part, "add") {
        composed = add_to(tree, &composed, &added)?;
    }
    Ok(Some(composed))
}

fn child<T: Tree>(tree: &T, table: &T::Node, name: &str) -> Option<T::Node> {
    if tree.kind(table) != Kind::Table {
        return None;
    }
    tree.children(table).into_iter().find(|entry| tree.name(entry) == name.as_bytes())
}

/// Where `children`, a table's, has an entry of `like`'s name.
fn place_of<T: Tree>(tree: &T, children: &[T::Node], like: &T::Node) -> Option<usize> {
    children.iter().position(|entry| tree.name(entry) == tree.name(like))
}

/// `node` without what `drop` names. A table or a list that the node does not have is nothing to drop:
/// the server keeps less of a project than the game loads.
fn drop_from<T: Tree>(tree: &mut T, node: &T::Node, drop: &T::Node) -> Result<T::Node, Unfit> {
    let mut children = tree.children(node);
    match (tree.kind(node), tree.kind(drop)) {
        (Kind::Table, Kind::Table) => {
            for entry in tree.children(drop) {
                if let Some(at) = place_of(tree, &children, &entry) {
                    children[at] = drop_from(tree, &children[at], &entry)?;
                }
            }
        }
        (Kind::List, Kind::List) => {
            let matchers = tree.children(drop);
            children.retain(|item| !matchers.iter().any(|matcher| matches(tree, item, matcher)));
        }
        _ => return Err(Unfit::Kind),
    }
    tree.with_children(node, children).ok_or(Unfit::TooLong)
}

/// Whether `item` has every value that `matcher`, a table of values, names. A matcher without one
/// matches nothing.
fn matches<T: Tree>(tree: &T, item: &T::Node, matcher: &T::Node) -> bool {
    let wanted = tree.children(matcher);
    if wanted.is_empty() || tree.kind(item) != Kind::Table {
        return false;
    }
    let values = tree.children(item);
    wanted.iter().all(|value| place_of(tree, &values, value).is_some_and(|at| tree.same(&values[at], value)))
}

/// `node` with what `add` holds.
fn add_to<T: Tree>(tree: &mut T, node: &T::Node, add: &T::Node) -> Result<T::Node, Unfit> {
    let mut children = tree.children(node);
    match (tree.kind(node), tree.kind(add)) {
        (Kind::Table, Kind::Table) => {
            for entry in tree.children(add) {
                match place_of(tree, &children, &entry) {
                    Some(at) => children[at] = add_to(tree, &children[at], &entry)?,
                    None => {
                        let rank = tree.rank(&entry);
                        let at = children.iter().position(|other| tree.rank(other) > rank);
                        children.insert(at.unwrap_or(children.len()), entry);
                    }
                }
            }
        }
        (Kind::List, Kind::List) => children.extend(tree.children(add)),
        _ => return Err(Unfit::Kind),
    }
    tree.with_children(node, children).ok_or(Unfit::TooLong)
}

#[cfg(test)]
mod tests;

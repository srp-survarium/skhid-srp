//! A project's part composed into a parsed config (`map-part`): the server's side of what the game
//! does to its loaded one.
use map_part::{Kind, Tree, Unfit};
pub use map_part::{MISSION, PARTS, named, split};

use crate::ConfigValue;

/// A node with the name it has in its table; a list's item and the root have none.
type Entry = (String, ConfigValue);

struct Values;

impl Tree for Values {
    type Node = Entry;

    fn kind(&self, (_, value): &Entry) -> Kind {
        match value {
            ConfigValue::Named(_) => Kind::Table,
            ConfigValue::Indexed(_) => Kind::List,
            _ => Kind::Value,
        }
    }
    fn children(&self, (_, value): &Entry) -> Vec<Entry> {
        match value {
            ConfigValue::Named(entries) => entries.clone(),
            ConfigValue::Indexed(items) => items.iter().map(|item| (String::new(), item.clone())).collect(),
            _ => Vec::new(),
        }
    }
    fn name<'a>(&'a self, (name, _): &'a Entry) -> &'a [u8] {
        name.as_bytes()
    }
    /// A parsed table is looked up by name, so an added entry goes at its end.
    fn rank(&self, _: &Entry) -> u32 {
        0
    }
    fn same(&self, a: &Entry, b: &Entry) -> bool {
        a.1 == b.1
    }
    fn with_children(&mut self, (name, value): &Entry, children: Vec<Entry>) -> Option<Entry> {
        let value = match value {
            ConfigValue::Named(_) => ConfigValue::Named(children),
            _ => ConfigValue::Indexed(children.into_iter().map(|(_, item)| item).collect()),
        };
        Some((name.clone(), value))
    }
}

/// `project` with its `part` composed into it, or `None` if it has no such part.
pub fn compose(project: &ConfigValue, part: &str) -> Result<Option<ConfigValue>, Unfit> {
    let root = (String::new(), project.clone());
    Ok(map_part::compose(&mut Values, &root, part)?.map(|(_, value)| value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[(&str, ConfigValue)]) -> ConfigValue {
        ConfigValue::Named(entries.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect())
    }

    #[test]
    fn a_parsed_projects_part_is_composed_into_its_lists() {
        let point = |id| table(&[("point_id", ConfigValue::Integer(id))]);
        let points = |ids: &[i32]| ConfigValue::Indexed(ids.iter().map(|&id| point(id)).collect());
        let objects = |ids: &[i32]| table(&[("respawn_points", points(ids))]);
        let part = table(&[("drop", table(&[("server_objects", objects(&[1]))])),
                           ("add", table(&[("server_objects", objects(&[9]))]))]);
        let parts = table(&[("mission", part)]);
        let project = table(&[("server_objects", objects(&[1, 2])), ("srp_parts", parts.clone())]);
        let composed = compose(&project, MISSION).unwrap().unwrap();
        assert_eq!(composed, table(&[("server_objects", objects(&[2, 9])), ("srp_parts", parts)]));
    }
}

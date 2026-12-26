//! A project's part composed into a parsed config (`map-part`): the server's side of what the game
//! does to its loaded one.
use std::marker::PhantomData;

use map_part::{Kind, Tree, Unfit, Value, WITH};
pub use map_part::{MISSION, PARTS, split};

use crate::ConfigValue;

/// `project` composed with `part`, as the server names it: `level_01/day_2-mission`.
pub fn named(project: &str, part: &str) -> String {
    format!("{project}{WITH}{part}")
}

/// A node with the name it has in its table; a list's item and the root have none.
type Entry<'p> = (&'p str, &'p ConfigValue);

/// The parsed project's nodes, and a `Vec`'s room of owned ones for the composed project.
#[derive(Default)]
struct Values<'p> {
    room: Vec<Option<(String, ConfigValue)>>,
    project: PhantomData<&'p ConfigValue>,
}

impl<'p> Tree for Values<'p> {
    type Node = Entry<'p>;

    fn kind(&self, (_, value): Entry<'p>) -> Kind {
        match value {
            ConfigValue::Named(_) => Kind::Table,
            ConfigValue::Indexed(_) => Kind::List,
            _ => Kind::Value,
        }
    }
    fn len(&self, (_, value): Entry<'p>) -> usize {
        match value {
            ConfigValue::Named(entries) => entries.len(),
            ConfigValue::Indexed(items) => items.len(),
            _ => 0,
        }
    }
    fn child(&self, (_, value): Entry<'p>, at: usize) -> Entry<'p> {
        match value {
            ConfigValue::Named(entries) => (&entries[at].0, &entries[at].1),
            ConfigValue::Indexed(items) => ("", &items[at]),
            _ => unreachable!("a value has no children"),
        }
    }
    fn name(&self, (name, _): Entry<'p>) -> &[u8] {
        name.as_bytes()
    }
    /// A parsed table is looked up by name, so an added entry goes at its end.
    fn rank(&self, _: Entry<'p>) -> u32 {
        0
    }
    fn value(&self, (_, value): Entry<'p>) -> Value<'_> {
        match value {
            ConfigValue::Boolean(flag) => Value::Boolean(*flag),
            ConfigValue::Integer(number) => Value::Integer(number.cast_unsigned()),
            ConfigValue::Float(number) => Value::Number(*number),
            ConfigValue::String(text) => Value::Text(text.as_bytes()),
            ConfigValue::Float2(floats) => Value::Float2(*floats),
            ConfigValue::Float3(floats) => Value::Float3(*floats),
            ConfigValue::Float4(floats) => Value::Float4(*floats),
            ConfigValue::Named(_) => Value::Unread(3),
            ConfigValue::Indexed(_) => Value::Unread(4),
        }
    }
    fn put(&mut self, at: usize, (name, value): Entry<'p>) {
        self.room[at] = Some((name.to_owned(), value.clone()));
    }
    fn make(&mut self, at: usize, (name, value): Entry<'p>, first: usize, count: usize) -> bool {
        let made = self.room[first..first + count].iter_mut().filter_map(Option::take);
        let value = match value {
            ConfigValue::Named(_) => ConfigValue::Named(made.collect()),
            _ => ConfigValue::Indexed(made.map(|(_, item)| item).collect()),
        };
        self.room[at] = Some((name.to_owned(), value));
        true
    }
    fn rank_at(&self, _: usize) -> u32 {
        0
    }
    fn move_back(&mut self, at: usize, last: usize) {
        self.room[at..=last].rotate_right(1);
    }
}

/// `project` with its `part` composed into it, or `None` if it has no such part.
pub fn compose(project: &ConfigValue, part: &str) -> Result<Option<ConfigValue>, Unfit> {
    let mut values = Values::default();
    let Some(plan) = map_part::plan(&values, ("", project), part)? else { return Ok(None) };
    values.room.resize_with(plan.slots(), || None);
    plan.fill(&mut values)?;
    Ok(values.room.swap_remove(0).map(|(_, composed)| composed))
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

    #[test]
    fn a_composed_maps_name_tells_its_project_and_part() {
        assert_eq!(named("level_01/day_2", MISSION), "level_01/day_2-mission");
        assert_eq!(split("level_01/day_2-mission"), ("level_01/day_2", Some("mission")));
        assert_eq!(split("level_01/day_2"), ("level_01/day_2", None));
    }
}

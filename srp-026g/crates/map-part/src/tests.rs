use super::*;

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Value(u32),
    List(Vec<Node>),
    Table(Vec<(&'static str, Node)>),
}

/// A table's entry, or a list's item and the root under an empty name.
type Entry = (&'static str, Node);

struct Toy;

impl Tree for Toy {
    type Node = Entry;

    fn kind(&self, (_, node): &Entry) -> Kind {
        match node {
            Node::Value(_) => Kind::Value,
            Node::List(_) => Kind::List,
            Node::Table(_) => Kind::Table,
        }
    }
    fn children(&self, (_, node): &Entry) -> Vec<Entry> {
        match node {
            Node::Value(_) => Vec::new(),
            Node::List(items) => items.iter().map(|item| ("", item.clone())).collect(),
            Node::Table(entries) => entries.clone(),
        }
    }
    fn name<'a>(&'a self, (name, _): &'a Entry) -> &'a [u8] {
        name.as_bytes()
    }
    /// The toy's tables are ordered by name.
    fn rank(&self, (name, _): &Entry) -> u32 {
        name.bytes().next().map_or(0, u32::from)
    }
    fn same(&self, a: &Entry, b: &Entry) -> bool {
        a.1 == b.1
    }
    fn with_children(&mut self, (name, node): &Entry, children: Vec<Entry>) -> Option<Entry> {
        let node = match node {
            Node::Table(_) => Node::Table(children),
            _ => Node::List(children.into_iter().map(|(_, item)| item).collect()),
        };
        Some((name, node))
    }
}

fn table(entries: &[Entry]) -> Node {
    Node::Table(entries.to_vec())
}

fn item(id: u32) -> Node {
    table(&[("id", Node::Value(id))])
}

fn project(part: &[Entry]) -> Entry {
    let parts = table(&[("mission", table(part))]);
    ("", table(&[("boxes", Node::List(vec![item(1), item(2)])), ("srp_parts", parts)]))
}

fn composed(part: &[Entry]) -> Vec<Entry> {
    let composed = compose(&mut Toy, &project(part), MISSION).unwrap().unwrap();
    Toy.children(&composed)
}

#[test]
fn a_part_drops_what_its_matchers_name_and_adds_at_the_end() {
    let drop = table(&[("boxes", Node::List(vec![item(1)]))]);
    let add = table(&[("boxes", Node::List(vec![item(3)]))]);
    assert_eq!(composed(&[("add", add), ("drop", drop)])[0], ("boxes", Node::List(vec![item(2), item(3)])));
}

#[test]
fn a_new_key_joins_its_table_where_its_rank_puts_it() {
    let add = table(&[("lamps", Node::Value(7))]);
    let names: Vec<_> = composed(&[("add", add)]).iter().map(|entry| entry.0).collect();
    assert_eq!(names, ["boxes", "lamps", "srp_parts"]);
}

#[test]
fn a_matcher_of_nothing_and_a_missing_list_drop_nothing() {
    let drop = table(&[("boxes", Node::List(vec![table(&[])])), ("gone", Node::List(vec![item(1)]))]);
    assert_eq!(composed(&[("drop", drop)])[0], ("boxes", Node::List(vec![item(1), item(2)])));
}

#[test]
fn a_project_without_the_part_is_not_composed() {
    let plain: Entry = ("", table(&[("boxes", Node::List(vec![item(1)]))]));
    assert_eq!(compose(&mut Toy, &plain, MISSION), Ok(None));
    assert_eq!(compose(&mut Toy, &project(&[]), "other"), Ok(None));
}

#[test]
fn a_part_that_adds_over_a_value_is_unfit() {
    let add = table(&[("boxes", table(&[]))]);
    assert_eq!(compose(&mut Toy, &project(&[("add", add)]), MISSION), Err(Unfit::Kind));
}

#[test]
fn a_composed_maps_name_tells_its_project_and_part() {
    assert_eq!(named("level_01/day_2", MISSION), "level_01/day_2+mission");
    assert_eq!(split("level_01/day_2+mission"), ("level_01/day_2", Some("mission")));
    assert_eq!(split("level_01/day_2"), ("level_01/day_2", None));
}

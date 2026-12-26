use super::*;

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Value(u32),
    Text(&'static str),
    Place([f32; 3]),
    Odd,
    List(Vec<Node>),
    Table(Vec<(&'static str, Node)>),
}

type Entry = (&'static str, Node);

/// The toy's nodes, borrowed, and its room of owned ones.
struct Toy<'p> {
    room: Vec<Option<(&'static str, Node)>>,
    project: std::marker::PhantomData<&'p Node>,
}

impl<'p> Tree for Toy<'p> {
    /// A table's entry, or a list's item and the root under an empty name.
    type Node = (&'static str, &'p Node);

    fn kind(&self, (_, node): Self::Node) -> Kind {
        match node {
            Node::Value(_) | Node::Text(_) | Node::Place(_) | Node::Odd => Kind::Value,
            Node::List(_) => Kind::List,
            Node::Table(_) => Kind::Table,
        }
    }
    fn len(&self, (_, node): Self::Node) -> usize {
        match node {
            Node::Value(_) | Node::Text(_) | Node::Place(_) | Node::Odd => 0,
            Node::List(items) => items.len(),
            Node::Table(entries) => entries.len(),
        }
    }
    fn child(&self, (_, node): Self::Node, at: usize) -> Self::Node {
        match node {
            Node::Value(_) | Node::Text(_) | Node::Place(_) | Node::Odd => panic!("a value has no children"),
            Node::List(items) => ("", &items[at]),
            Node::Table(entries) => (entries[at].0, &entries[at].1),
        }
    }
    fn name(&self, (name, _): Self::Node) -> &[u8] {
        name.as_bytes()
    }
    /// The toy's tables are ordered by name.
    fn rank(&self, (name, _): Self::Node) -> u32 {
        rank(name)
    }
    fn value(&self, (_, node): Self::Node) -> Value<'_> {
        match node {
            Node::Value(number) => Value::Integer(*number),
            Node::Text(text) => Value::Text(text.as_bytes()),
            Node::Place(at) => Value::Float3(*at),
            Node::Odd | Node::List(_) | Node::Table(_) => Value::Unread(9),
        }
    }
    fn put(&mut self, at: usize, (name, node): Self::Node) {
        self.room[at] = Some((name, node.clone()));
    }
    fn make(&mut self, at: usize, (name, node): Self::Node, first: usize, count: usize) -> bool {
        let made = self.room[first..first + count].iter_mut().map(|slot| slot.take().expect("an unfilled slot"));
        let node = match node {
            Node::Table(_) => Node::Table(made.collect()),
            _ => Node::List(made.map(|(_, item)| item).collect()),
        };
        self.room[at] = Some((name, node));
        true
    }
    fn rank_at(&self, at: usize) -> u32 {
        rank(self.room[at].as_ref().expect("an unfilled slot").0)
    }
    fn move_back(&mut self, at: usize, last: usize) {
        self.room[at..=last].rotate_right(1);
    }
}

fn rank(name: &str) -> u32 {
    name.bytes().next().map_or(0, u32::from)
}

/// `project` with `part`, composed into a room of exactly the planned slots.
fn compose(project: &Node, part: &str) -> Result<Option<Node>, Unfit> {
    let mut toy = Toy { room: Vec::new(), project: std::marker::PhantomData };
    let Some(plan) = plan(&toy, ("", project), part)? else { return Ok(None) };
    toy.room = vec![None; plan.slots()];
    plan.fill(&mut toy)?;
    Ok(toy.room.swap_remove(0).map(|(_, node)| node))
}

fn table(entries: &[Entry]) -> Node {
    Node::Table(entries.to_vec())
}

fn item(id: u32) -> Node {
    table(&[("id", Node::Value(id))])
}

fn list(ids: &[u32]) -> Node {
    Node::List(ids.iter().map(|&id| item(id)).collect())
}

fn project(part: &[Entry]) -> Node {
    let parts = table(&[("mission", table(part))]);
    table(&[("boxes", list(&[1, 2])), ("srp_parts", parts)])
}

fn composed(part: &[Entry]) -> Vec<Entry> {
    match compose(&project(part), MISSION).unwrap().unwrap() {
        Node::Table(entries) => entries,
        other => panic!("not a table: {other:?}"),
    }
}

#[test]
fn a_part_drops_what_its_matchers_name_and_adds_at_the_end() {
    let drop = table(&[("boxes", list(&[1]))]);
    let add = table(&[("boxes", list(&[3]))]);
    assert_eq!(composed(&[("add", add), ("drop", drop)])[0], ("boxes", list(&[2, 3])));
}

#[test]
fn a_new_key_joins_its_table_where_its_rank_puts_it() {
    let add = table(&[("lamps", Node::Value(7)), ("apples", Node::Value(8))]);
    let names: Vec<_> = composed(&[("add", add)]).iter().map(|entry| entry.0).collect();
    assert_eq!(names, ["apples", "boxes", "lamps", "srp_parts"]);
}

#[test]
fn a_matcher_of_nothing_and_a_missing_list_drop_nothing() {
    let drop = table(&[("boxes", Node::List(vec![table(&[])])), ("gone", list(&[1]))]);
    assert_eq!(composed(&[("drop", drop)])[0], ("boxes", list(&[1, 2])));
}

#[test]
fn a_project_without_the_part_is_not_composed() {
    let plain = table(&[("boxes", list(&[1]))]);
    assert_eq!(compose(&plain, MISSION), Ok(None));
    assert_eq!(compose(&project(&[]), "other"), Ok(None));
}

#[test]
fn a_value_that_a_part_adds_takes_the_place_of_the_projects() {
    let part = |sound| table(&[("mission", table(&[("add", table(&[("rooms", table(&[("hall", table(&[("sound", Node::Value(sound))]))]))]))]))]);
    let project = |held| Node::Table(vec![("rooms", table(&[("hall", table(&[("fade", Node::Value(3)), ("sound", Node::Value(held))]))])),
                                          ("srp_parts", part(2))]);
    assert_eq!(compose(&project(1), MISSION), Ok(Some(project(2))));
}

#[test]
fn a_part_that_adds_a_table_over_a_value_is_unfit() {
    let add = table(&[("boxes", table(&[]))]);
    assert_eq!(compose(&project(&[("add", add)]), MISSION), Err(Unfit::Kind));
}

/// The shapes of `level_01/day_2`'s part (make_rudnya.py): lists dropped from and added to in tables
/// two deep, new entries in a table of the project, a table the project has none of, a list that only
/// grows and one that empties.
#[test]
fn the_filled_room_holds_what_dropping_and_then_adding_gives() {
    let objects = |ids: &[u32]| table(&[("respawn_points", list(ids)), ("zones", list(&[10, 11]))]);
    let lamps = |names: &[&'static str]| {
        table(&[("lamps", Node::Table(names.iter().map(|&name| (name, item(1))).collect()))])
    };
    let part = table(&[
        ("drop", table(&[("server_objects", table(&[("respawn_points", list(&[1, 3])), ("containers", list(&[7]))])),
                         ("use_shapes", list(&[20, 21]))])),
        ("add", table(&[("server_objects", table(&[("respawn_points", list(&[8, 9]))])),
                        ("render_visuals", list(&[30])),
                        ("srp_lamps", lamps(&["a"]))])),
    ]);
    let project = |objects: Node, visuals: &[u32], shapes: &[u32], lamps: Option<Node>| {
        let parts = table(&[("mission", part.clone())]);
        let mut entries = vec![("render_visuals", list(visuals)), ("server_objects", objects)];
        // a new key goes after those of its rank, which in the toy is the first letter's
        entries.push(("srp_parts", parts));
        entries.extend(lamps.map(|lamps| ("srp_lamps", lamps)));
        entries.push(("use_shapes", list(shapes)));
        Node::Table(entries)
    };
    let loaded = project(objects(&[1, 2, 3, 4]), &[5], &[20, 21], None);
    let expected = project(objects(&[2, 4, 8, 9]), &[5, 30], &[], Some(lamps(&["a"])));
    assert_eq!(compose(&loaded, MISSION), Ok(Some(expected)));
}

fn thing(name: &'static str, at: Node) -> Node {
    table(&[("lib_name", Node::Text(name)), ("position", at)])
}

/// The misses of a part that drops `matchers` from a list of `items`, as (place, called, unread type).
fn misses(items: Vec<Node>, matchers: Vec<Node>) -> (Tally, Vec<(u32, String, Option<u16>)>) {
    let drop = table(&[("things", Node::List(matchers)), ("gone", list(&[1]))]);
    let parts = table(&[("mission", table(&[("drop", drop)]))]);
    let project = table(&[("srp_parts", parts), ("things", Node::List(items))]);
    let toy = Toy { room: Vec::new(), project: std::marker::PhantomData };
    let mut missed = Vec::new();
    let tally = check(&toy, ("", &project), MISSION, |miss| {
        let name = called(&toy, miss.matcher).map(|name| String::from_utf8_lossy(name).into_owned());
        missed.push((miss.at, name.unwrap_or_default(), miss.unread));
    });
    (tally, missed)
}

#[test]
fn a_position_is_compared_as_numbers_are() {
    let items = vec![thing("a", Node::Place([0.0, 19.302, 16.32]))];
    let (tally, missed) = misses(items, vec![thing("a", Node::Place([-0.0, 19.302, 16.32])),
                                             thing("a", Node::Place([0.0, 19.302, 16.33]))]);
    // the list the project has none of has a matcher too
    assert_eq!(tally, Tally { named: 3, matched: 1 });
    assert_eq!(missed, [(1, "a".to_owned(), None), (0, String::new(), None)]);
}

#[test]
fn a_value_that_is_not_compared_is_named_and_equals_nothing() {
    let odd = || table(&[("lib_name", Node::Text("b")), ("position", Node::Odd)]);
    let (tally, missed) = misses(vec![odd()], vec![odd()]);
    assert_eq!(tally, Tally { named: 2, matched: 0 });
    assert_eq!(missed[0], (0, "b".to_owned(), Some(9)));
}

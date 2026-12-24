use std::collections::BTreeSet;

use crate::cast::{Character, People};
use crate::saved::{Loaded, read};
use crate::{Alias, Company, Counted, Mission, Name, NameKind, Text};

/// It has everything that a mission can have.
const KEPT: &str = include_str!("../../../mission-content/src/compile/first.json");

/// Changes each of these words of the kept mission alone into one that asks for `unheard_of`. Tells how many of them are
/// missed then, and where the others stand: by their field, or by themselves in a list.
fn changed(is_one: impl Fn(&str) -> bool, into: &str) -> (usize, BTreeSet<&'static str>) {
    let lines: Vec<&str> = KEPT.lines().collect();
    let (mut missed, mut others) = (0, BTreeSet::new());
    for (at, line) in lines.iter().enumerate() {
        let (field, value) = line.split_once("\": ").unwrap_or(("", line));
        let value = value.trim().trim_end_matches(',');
        let word = value.trim_matches('"');
        if word == value || !is_one(word) {
            continue;
        }
        let changed = line.replace(value, &format!("\"{into}\""));
        let text = [&lines[..at], &[changed.as_str()], &lines[at + 1..]].concat();
        // Where it cannot be read, it is a word of a list.
        let Ok(Loaded { mut mission }) = read(&text.join("\n")) else {
            continue;
        };
        let unknown = mission.unknown();
        if unknown.is_some_and(|(_, name)| name.as_str() == "unheard_of") {
            missed += 1;
        } else {
            let field = field.trim().trim_matches('"');
            others.insert(if field.is_empty() { word } else { field });
        }
    }
    (missed, others)
}

#[test]
fn every_name_that_asks_for_something_is_looked_up() {
    let Loaded { mut mission } = read(KEPT).unwrap();
    assert_eq!(mission.unknown(), None);
    let given = mission.given().into_values().flatten();
    let given: BTreeSet<String> = given.map(String::from).collect();
    let (missed, others) = changed(|word| given.contains(word), "unheard_of");
    // The names that are given ("names" is of an alias, which is missed itself; the two sides stand in a list), and those
    // of the game's own data: "map", "model", "lies", "clip" and the second clip of a pair, "sit_down".
    let given = ["locals", "millers", "name", "names"];
    let of_the_game = ["clip", "lies", "map", "model", "sit_down"];
    assert_eq!(others, given.into_iter().chain(of_the_game).collect());
    assert!(missed > 100, "{missed}");
}

#[test]
fn a_name_counts_a_fact_or_who_lives_of_a_group_or_a_side() {
    let Loaded { mut mission } = read(KEPT).unwrap();
    let group = Counted::Living(Company::Group(name("villagers")));
    let side = Counted::Living(Company::Side(name("locals")));
    assert_eq!(mission.counted(&name("bell_rung")), Some(Counted::Fact));
    assert_eq!(mission.counted(&name("villagers")), Some(group.clone()));
    assert_eq!(mission.counted(&name("locals")), Some(side));
    assert_eq!(mission.counted(&name("bridge")), None);
    mission.cast.sides.insert(name("villagers"));
    assert_eq!(mission.counted(&name("villagers")), Some(group));
    mission.head.facts[0].name = name("villagers");
    assert_eq!(mission.counted(&name("villagers")), Some(Counted::Fact));
}

#[test]
fn every_line_for_players_is_looked_through_for_its_numbers() {
    let (missed, others) = changed(|_| true, "{n:unheard_of} men");
    // What no player reads: the two hashes, and the names of the game's own data ("Pack-01" and the clips "sit_down" and
    // "sit_idle" stand in lists).
    let hashes = ["hash", "sources"];
    let of_the_game = [
        "Pack-01", "Take", "clip", "dress", "emblem", "lies", "map", "model", "project",
        "sit_down", "sit_idle", "voice",
    ];
    assert_eq!(others, hashes.into_iter().chain(of_the_game).collect());
    assert!(missed > 10, "{missed}");
}

/// The kept mission's first villager.
fn baker(mission: &mut Mission) -> &mut Character {
    let mut people = mission
        .cast
        .groups
        .values_mut()
        .flat_map(|group| &mut group.people);
    let baker = people.find_map(|people| match people {
        People::Character(character) => Some(character),
        People::Unnamed { .. } | People::Wave { .. } => None,
    });
    baker.unwrap()
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// From now on `alias` stands for this thing, whatever is drawn.
fn alias(mission: &mut Mission, alias: &str, thing: &Name) {
    for option in &mut mission.head.variants[0].options {
        option.aliases.push(Alias {
            name: name(alias),
            names: thing.clone(),
        });
    }
}

/// The kept mission's `meeting` is another point with each option.
#[test]
fn an_alias_stands_for_a_place_and_never_for_how_somebody_looks() {
    let Loaded { mut mission } = read(KEPT).unwrap();
    let look = baker(&mut mission).person.look.clone();
    alias(&mut mission, "clothes", &look);
    baker(&mut mission).starts.as_mut().unwrap().at = name("meeting");
    assert_eq!(mission.unknown(), None);
    baker(&mut mission).person.look = name("clothes");
    assert_eq!(mission.unknown(), Some((NameKind::Look, name("clothes"))));
}

/// By the people that it has, and by those of them who live now.
#[test]
fn a_line_counts_a_group_by_its_alias() {
    let Loaded { mut mission } = read(KEPT).unwrap();
    let group = mission.cast.groups.keys().next().unwrap().clone();
    alias(&mut mission, "watch", &group);
    for number in ["n", "now"] {
        let line = format!("One is there.|{{{number}:watch}} are there.");
        let mut objectives = mission.objectives.values_mut();
        objectives.next().unwrap().goal = Text::read(&line).unwrap();
        assert_eq!(mission.unknown(), None, "{line}");
    }
}

use std::collections::BTreeSet;

use crate::saved::{Loaded, read};

/// The kept mission has everything that a mission can have. Each name in it is changed alone, into one that nothing has.
#[test]
fn every_name_that_asks_for_something_is_looked_up() {
    let kept = include_str!("../../../mission-content/src/compile/first.json");
    let Loaded { mut mission } = read(kept).unwrap();
    assert_eq!(mission.unknown(), None);
    let given = mission.given().into_values().flatten();
    let given: BTreeSet<String> = given.map(String::from).collect();
    let lines: Vec<&str> = kept.lines().collect();
    let (mut missed, mut not_missed) = (0, BTreeSet::new());
    for (at, line) in lines.iter().enumerate() {
        let (field, value) = line.rsplit_once(": ").unwrap_or(("", line));
        let value = value.trim().trim_end_matches(',');
        let word = value.trim_matches('"');
        if word == value || !given.contains(word) {
            continue;
        }
        let changed = line.replace(value, "\"unheard_of\"");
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
            not_missed.insert(if field.is_empty() { word } else { field });
        }
    }
    // The names that are given ("names" is of an alias, which is missed itself; the two sides stand in a list), and those
    // of the game's own data: "map", "model", "lies", "clip" and the second clip of a pair, "sit_down".
    let given = ["locals", "millers", "name", "names"];
    let others = ["clip", "lies", "map", "model", "sit_down"];
    let others = BTreeSet::from_iter(given.into_iter().chain(others));
    assert_eq!(not_missed, others);
    assert!(missed > 100, "{missed}");
}

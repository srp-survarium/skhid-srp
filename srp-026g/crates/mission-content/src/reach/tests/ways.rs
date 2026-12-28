//! The ways of those who go calmly, unnoticed, or round a trap.

use super::{MEADOW, Map, POINTS, told, with_routes, with_text};
use crate::files::Texts;

const CAST: &str = "first/cast.kdl";
const SITES: &str = "maps/meadow/sites.kdl";
const STAGE: &str = "first/stages/crossing.kdl";

/// Floors at the points of [`with_routes`], with a way to each.
const FIELD: Map = Map { floors: &[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]], with_a_way: 4, ..MEADOW };

/// The small mission with a route `lane`, the guards who are hostile to the players, and these lines in the block of their group.
fn with_guards(stops: &str, life: &str) -> Texts {
    let mut texts = with_routes(&format!("route lane loop=#false {{\n{stops}}}\n"));
    texts.get_mut(POINTS).unwrap().push_str("point behind x=40 y=0 z=0\n");
    texts.get_mut(CAST).unwrap().push_str(&format!(
        "side guards\nrelation guards locals hostile\ngroup watch side=guards {{\n    character porter name=villager look=villager profile=man\n    life {{\n        {life}\n    }}\n}}\n"
    ));
    texts
}

/// Only what is told of the ways.
fn told_of_the_ways(texts: &Texts, map: &Map) -> Vec<String> {
    let ways = ["a calm man ", "the quiet way ", "is told of the traps"];
    told(texts, map).into_iter().filter(|line| ways.iter().any(|way| line.contains(way))).collect()
}

#[test]
fn a_patrol_takes_no_stairs_and_waits_at_no_two_stops_that_are_too_near() {
    let apart = "    stop at=gate wait=\"1 2\"\n    stop at=barn wait=\"1 2\"\n";
    let near = "    stop at=tree_1 wait=\"1 2\"\n    stop at=bridge wait=\"1 2\"\n";
    let passed = "    stop at=tree_1 wait=\"1 2\"\n    stop at=bridge\n";
    let told = |stops, map: &Map| told_of_the_ways(&with_guards(stops, "patrol route=lane"), map);
    assert_eq!(told(apart, &FIELD), Vec::<String>::new());
    assert_eq!(told(passed, &FIELD), Vec::<String>::new());
    let short = told(near, &FIELD);
    assert!(short.len() == 1 && short[0].contains("5.0 m apart, and walks calmly no less than 5.7 m"), "{short:?}");
    let steep = told(apart, &Map { stairs: Some(15.0), ..FIELD });
    assert!(steep.len() == 1 && steep[0].contains("from 'gate' to 'barn', and every way there takes stairs"), "{steep:?}");
}

#[test]
fn a_quiet_stretch_that_a_man_sees_whichever_way_he_looks_is_refused() {
    let quiet = |looks: &str, map: &Map| {
        let stops = "    stop at=gate\n    stop at=bridge\n";
        let mut texts = with_guards(stops, "site post_site");
        let site = format!("format 1\nmap \"meadow\"\nsite post_site center=barn {{\n    post door guard prio=1 at=barn look=\"{looks}\" always=#true\n}}\n");
        texts.insert(SITES.to_owned(), site);
        let texts = with_text(texts, STAGE, "attack target=humans", "walk route=lane how=quiet");
        told_of_the_ways(&texts, map)
    };
    let seen = quiet("tree_1", &FIELD);
    assert!(seen.len() == 1 && seen[0].contains("is seen by 'door' whichever way he looks"), "{seen:?}");
    // He turns away at times, or a wall stands before him.
    assert_eq!(quiet("tree_1 behind", &FIELD), Vec::<String>::new());
    assert_eq!(quiet("tree_1", &Map { wall: 15.0, ..FIELD }), Vec::<String>::new());
}

#[test]
fn a_friend_who_is_told_of_a_trap_has_a_way_left() {
    let trapped = |spares: &str| {
        let mut texts = with_guards("    stop at=tree_1\n    stop at=barn\n", "patrol route=lane");
        texts.get_mut("first/things.kdl").unwrap().push_str(&format!("trap snare at=\"gate\" told=\"baker\" {spares}\n"));
        let texts = with_text(texts, STAGE, "order villagers {\n            attack target=humans", "order baker {\n            walk route=lane");
        told_of_the_ways(&texts, &FIELD)
    };
    let shut = trapped("");
    assert!(shut.iter().any(|line| line.contains("'baker' walks from 'tree_1' to 'barn' and is told of the traps")), "{shut:?}");
    assert_eq!(trapped("spares=\"locals\""), Vec::<String>::new());
}

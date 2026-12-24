use mission::Seconds;

use super::cut_short;
use crate::files::tests::{Game, files, with};
use crate::files::{Texts, read};

fn told(texts: &Texts, match_time: f64) -> Option<String> {
    let sources = read(texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    cut_short(&sources, Seconds(match_time)).map(|fault| fault.to_string())
}

#[test]
fn a_match_may_last_as_long_as_the_mission_and_no_shorter() {
    assert_eq!(told(&files(), 60.0), None);
    let cut = "first/mission.kdl:7: with its restarts and short scenes the mission can last 60 s, and a match on its map ends after 59 s";
    assert_eq!(told(&files(), 59.0), Some(cut.to_owned()));
}

#[test]
fn every_restart_may_take_the_whole_time_and_every_short_scene_again() {
    let mut texts = with("first/mission.kdl", "restarts 0", "restarts 2");
    let scene = |name: &str, most: u32| {
        format!(
            "format 1\ncutscene {name} most={most} {{\n    shot from=over_the_bridge for=5\n}}\n"
        )
    };
    let cameras = "format 1\nmap \"meadow\"\ncamera over_the_bridge x=5 y=2 z=0\n";
    for (path, text) in [
        ("maps/meadow/cameras.kdl", cameras),
        ("first/scenes/crow.kdl", &scene("crow", 8)),
        ("first/scenes/bridge.kdl", &scene("bridge_falls", 12)),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    assert_eq!(told(&texts, 240.0), None);
    assert!(told(&texts, 239.0).unwrap().contains("can last 240 s"));
}

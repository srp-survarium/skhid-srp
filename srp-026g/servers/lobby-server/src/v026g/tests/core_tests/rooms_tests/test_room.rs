//! The room that plays by itself (`rooms::test_room`): nobody asks the lobby for anything here.

use session::v026g::match_kind::MatchKind;

use super::mission::with_a_mission;
use super::standing_bots::with_maps;
use super::*;
use crate::v026g::MatchSetup;
use crate::v026g::missions::tests::a_mission;
use crate::v026g::rooms::test_room::{TestRoom, Wanted};

/// Longer than all rest before a match, and longer than what a match's end takes.
const A_MATCH_IS_MADE: Duration = Duration::from_secs(30);

fn ask_for(world: &mut World, setting: &str) {
    world.core.test_room = Some(TestRoom::new(Wanted::parse(setting).expect("a room")));
}

fn made(world: &World) -> Vec<(u32, MatchSetup)> {
    world.host.made.locked().clone()
}

fn humans(setup: &MatchSetup) -> Vec<&str> {
    let mut names: Vec<_> = setup.players.iter().filter(|player| !player.driven).map(|player| player.profile.name.as_str()).collect();
    names.sort_unstable();
    names
}

#[test]
fn its_games_play_as_many_matches_as_it_was_asked_for() {
    let mut world = with_maps();
    let map = world.core.settings.pvb.bot_maps[0];
    ask_for(&mut world, &format!("2:{}:6:2", map.get()));
    world.connect("Alice");
    world.advance(A_MATCH_IS_MADE);
    assert!(made(&world).is_empty(), "one is missing");
    world.connect("Bob");
    world.connect("Carol");
    for count in 1..=2 {
        world.advance(A_MATCH_IS_MADE);
        let made = made(&world);
        assert_eq!(made.len(), count);
        let (id, setup) = made.last().expect("a match");
        assert_eq!((setup.played.map().id, humans(setup)), (map, vec!["Alice", "Bob"]));
        world.end_match(*id, 0);
    }
    world.advance(A_MATCH_IS_MADE * 2);
    assert_eq!(made(&world).len(), 2);
}

/// Its room is a mission's own, at the first difficulty.
#[test]
fn it_plays_a_mission_on_the_missions_map() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    ask_for(&mut world, &format!("2:{}:6:1", map.get()));
    world.connect("Alice");
    world.connect("Bob");
    world.advance(A_MATCH_IS_MADE);
    let made = made(&world);
    let [(_, setup)] = made.as_slice() else { panic!("{} matches", made.len()) };
    assert_eq!((setup.kind, setup.played.map().id, humans(setup)), (MatchKind::Mission { level: Default::default() }, map, vec!["Alice", "Bob"]));
}

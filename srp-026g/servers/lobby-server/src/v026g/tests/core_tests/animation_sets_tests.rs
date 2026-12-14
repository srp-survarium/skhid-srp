//! The animation set an account plays (`animation_sets`,
//! `docs/notes/weapon-handling-021.md`): the movie's state and choice
//! (`3B` / `91`), kept with the account, refused in a match, and carried by
//! the match it plays next in every kit's modifier 37.

use srp_modifier_kinds::{AnimationSet, KitSrp, SET_MODIFIER};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::animation_sets::ANIMATION_SETS_FIRST;
use survarium::v026g::match_msgs::static_info::{self, StaticInfo};

use super::*;

/// The rows of the `91` a `3B` at `start` is answered with.
fn asked(world: &mut World, index: usize, start: u32) -> Vec<String> {
    world.settle();
    world.take(index);
    world.ask(index, request::ranking(start, 1));
    world
        .take(index)
        .iter()
        .find_map(|message| match message {
            Decoded::EloList(rows) => Some(rows.iter().map(|row| row.0.clone()).collect()),
            _ => None,
        })
        .expect("an answer")
}

const CHOOSE_026: u32 = ANIMATION_SETS_FIRST + 1;
const CHOOSE_021: u32 = ANIMATION_SETS_FIRST + 2;

#[test]
fn a_set_is_chosen_kept_and_refused_in_a_match() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    assert_eq!(asked(&mut world, alice, ANIMATION_SETS_FIRST), ["A1;0;0"]);
    assert_eq!(asked(&mut world, alice, CHOOSE_021), ["A1;1;1"]);
    assert_eq!(world.account(alice).animations, AnimationSet::V021);
    assert_eq!(asked(&mut world, alice, ANIMATION_SETS_FIRST), ["A1;0;1"]);
    // On the way to a match and in it: refused, the state told.
    world.match_of(alice, bob);
    assert_eq!(asked(&mut world, alice, CHOOSE_026), ["A1;2;1"]);
    assert_eq!(world.account(alice).animations, AnimationSet::V021);
}

/// The match a player is sent to carries his set in each of his kits' modifier 37 (`KitSrp`),
/// beside each kit's whole set's lines; a 0.26 player's kits carry their lines alone, as before.
#[test]
fn a_match_carries_the_set_in_every_kit_of_its_player() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    asked(&mut world, alice, CHOOSE_021);
    world.match_of(alice, bob);
    let made = world.host.made.locked();
    let (_, setup) = made.last().unwrap();
    let place = |name: &str| setup.players.iter().position(|player| player.profile.name == name).unwrap();
    let (alice_place, bob_place) = (place("Alice"), place("Bob"));
    assert_eq!(setup.players[alice_place].profile.animations, AnimationSet::V021);
    assert_eq!(setup.players[bob_place].profile.animations, AnimationSet::V026);
    let options = static_info::MatchOptions {
        players: setup.players.iter().map(|player| player.profile.clone()).collect(),
        map: setup.played.match_map(),
        match_id: 1,
        match_level: setup.match_level,
        score_weights: static_info::SCORE_WEIGHTS,
        privacy: static_info::Privacy::Public,
        ladder: None,
        start: static_info::Start::Countdown,
    };
    let dictionary = Dictionary::shared();
    let info = StaticInfo::new(&options, dictionary).unwrap();
    let (_, read) = static_info::parse_payload(&info.payload(0).unwrap(), dictionary).unwrap();
    assert_eq!(read.players, options.players);
    // On the wire: every kit of Alice's -1 less its lines, Bob's its lines.
    let bytes = info.options();
    let alice_kits = &setup.players[alice_place].profile.kits;
    assert!(!alice_kits.is_empty());
    for kit in alice_kits {
        let wire = KitSrp {
            lines: srp_modifier_kinds::SetLines::parse(kit.modifiers[SET_MODIFIER]).unwrap(),
            animations: AnimationSet::V021,
        }
        .modifier();
        assert!(wire <= -1.0);
        assert!(bytes.windows(4).any(|window| window == wire.to_le_bytes()));
    }
}

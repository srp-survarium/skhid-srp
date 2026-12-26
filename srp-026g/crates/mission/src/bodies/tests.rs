use std::collections::BTreeMap;

use super::*;
use crate::cast::{Character, Group, People, Start};

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

fn person(shown_name: &str, look: &str) -> Person {
    Person { shown_name: name(shown_name), look: name(look), profile: name("any") }
}

/// So many bandits of this look, there from the start.
fn camp(count: i64, look: &str) -> People {
    People::Unnamed { count, per_player: None, person: person("bandit", look) }
}

fn wave(wave: u16, count: i64, shown_name: &str, look: &str) -> People {
    People::Wave { wave, count, person: person(shown_name, look) }
}

/// Hawk, who goes with the players, and these bandits.
fn cast(bandits: Vec<People>) -> Cast {
    let hawk = Character { name: name("hawk"), person: person("hawk", "scout"), prefers: None, starts: None, needed: None, face: None };
    let group = |side, people| Group { side: name(side), people, mix: Vec::new(), life: None, missing: None, helps: Vec::new(), returns: Vec::new(), night_vision: false, stays_home: None };
    let groups = [("friends", group("squad", vec![People::Character(hawk)])), ("camp", group("bandits", bandits))];
    Cast {
        sides: [name("bandits"), name("squad")].into(),
        players: name("squad"),
        relations: Vec::new(),
        groups: groups.map(|(own, group)| (name(own), group)).into_iter().collect::<BTreeMap<_, _>>(),
        roll_calls: Vec::new(), joined: Default::default(),
    }
}

/// Each body as the name over its head and its looks.
fn dealt(cast: &Cast, count: usize) -> Vec<String> {
    let wardrobe = Wardrobe::deal(cast, count).expect("a body for everybody");
    let told = |body: &Dressed| format!("{}: {}", body.shown_name, body.looks.iter().map(Name::as_str).collect::<Vec<_>>().join(" "));
    wardrobe.bodies().iter().map(told).collect()
}

#[test]
fn everybody_has_a_body_of_his_own_while_there_are_enough() {
    let cast = cast(vec![camp(2, "rifle"), wave(1, 2, "bandit", "smg")]);
    let own = ["hawk: scout", "bandit: rifle", "bandit: rifle", "bandit: smg", "bandit: smg"];
    assert_eq!(dealt(&cast, 5), own);
    assert_eq!(dealt(&cast, 19), own, "nobody is dressed for whom there is no man");
    let wardrobe = Wardrobe::deal(&cast, 5).expect("enough");
    assert_eq!((0..5).map(|man| wardrobe.own(man)).collect::<Vec<_>>(), [0, 1, 2, 3, 4].map(Some));
}

#[test]
fn the_later_wave_comes_in_the_bodies_of_others() {
    let cast = cast(vec![camp(2, "rifle"), wave(2, 2, "bandit", "marksman"), wave(1, 1, "bandit", "smg")]);
    assert_eq!(dealt(&cast, 4), ["hawk: scout", "bandit: rifle marksman", "bandit: rifle marksman", "bandit: smg"]);
    let wardrobe = Wardrobe::deal(&cast, 4).expect("enough");
    assert_eq!((0..6).map(|man| wardrobe.own(man)).collect::<Vec<_>>(), [Some(0), Some(1), Some(2), None, None, Some(3)]);
    let men = cast.men();
    let outfits = |man: usize| wardrobe.bodies().iter().map(|body| body.outfit_of(&men[man])).collect::<Vec<_>>();
    assert_eq!(outfits(3), [None, Some(1), Some(1), None], "never the friend's");
    assert_eq!(outfits(1), [None, Some(0), Some(0), None]);
}

#[test]
fn a_kind_of_man_has_no_more_bodies_than_there_are_of_it_and_a_body_no_more_looks_than_the_games_load() {
    let cast = cast(vec![camp(3, "rifle"), wave(1, 1, "bandit", "smg"), wave(2, 3, "bandit", "marksman"), wave(3, 2, "bandit", "boss")]);
    assert_eq!(dealt(&cast, 4), ["hawk: scout", "bandit: rifle smg marksman", "bandit: rifle marksman boss", "bandit: rifle marksman boss"]);
}

/// Two of the wave have bodies of their own; for the third man of it a body of the camp has room.
#[test]
fn a_wave_that_only_some_bodies_are_left_for_comes_in_as_many_as_it_has_men() {
    let cast = cast(vec![camp(2, "rifle"), wave(1, 3, "bandit", "smg")]);
    assert_eq!(dealt(&cast, 5), ["hawk: scout", "bandit: rifle smg", "bandit: rifle", "bandit: smg", "bandit: smg"]);
}

/// The camp's two, and a wave of soldiers of another side and name.
fn with_soldiers(look: &str) -> Cast {
    let mut cast = cast(vec![camp(2, "rifle")]);
    cast.sides.insert(name("army"));
    let soldiers = Group { side: name("army"), people: vec![wave(1, 2, "soldier", look)], mix: Vec::new(), life: None, missing: None, helps: Vec::new(), returns: Vec::new(), night_vision: false, stays_home: None };
    cast.groups.insert(name("army"), soldiers);
    cast
}

/// One of the army who has a name, and no body until the story brings him.
fn brought(word: &str, look: &str) -> People {
    let starts = Some(Start { at: name("gate"), has_body: false, pose: None, gun: None });
    People::Character(Character { name: name(word), person: person("soldier", look), prefers: None, starts, needed: None, face: None })
}

/// Hawk, two of the camp, and these of the army.
fn with_brought(people: Vec<People>) -> Cast {
    let mut cast = with_soldiers("greatcoat");
    cast.groups.get_mut(&name("army")).expect("army").people = people;
    cast
}

#[test]
fn one_whom_the_story_brings_keeps_a_body_of_his_own_where_the_match_has_one_for_him() {
    let cast = with_brought(vec![brought("smith", "smock")]);
    let wardrobe = Wardrobe::deal(&cast, 4).expect("one each");
    assert_eq!((0..4).map(|man| wardrobe.own(man)).collect::<Vec<_>>(), [0, 1, 2, 3].map(Some));
    assert!(wardrobe.bodies().iter().all(|body| body.looks.len() == 1), "nothing is dressed for lending");
}

#[test]
fn one_whom_the_story_brings_and_who_has_no_body_has_room_in_every_body_that_is_lent() {
    // The army is before the camp in the cast: the camp's men have their bodies all the same.
    let cast = with_brought(vec![brought("smith", "smock"), brought("scout", "greatcoat")]);
    let wardrobe = Wardrobe::deal(&cast, 3).expect("they borrow the camp's");
    assert_eq!((0..5).map(|man| wardrobe.own(man)).collect::<Vec<_>>(), [Some(0), None, None, Some(1), Some(2)]);
    let looks: Vec<usize> = wardrobe.bodies().iter().map(|body| body.looks.len()).collect();
    assert_eq!(looks, [1, 3, 3], "the friend's body is lent to nobody");
}

/// The waves come first: whoever is brought by himself has what they leave.
#[test]
fn a_wave_has_a_body_before_one_whom_the_story_brings_by_himself() {
    let mut cast = with_brought(vec![brought("smith", "smock")]);
    cast.groups.get_mut(&name("camp")).expect("camp").people.push(wave(1, 1, "bandit", "rifle"));
    let wardrobe = Wardrobe::deal(&cast, 4).expect("the smith borrows");
    assert_eq!(wardrobe.own(1), None, "the smith");
    assert_eq!(wardrobe.own(4), Some(3), "the wave's man");
}

/// A match of 20 places, the players' among them, and 20 people behind the players: Hawk, a camp of 16, and three who are brought.
#[test]
fn with_one_two_and_three_players_those_who_do_not_fit_borrow() {
    let mut cast = with_brought(["smith", "mason", "cooper"].map(|word| brought(word, "smock")).to_vec());
    cast.groups.get_mut(&name("camp")).expect("camp").people = vec![camp(16, "rifle")];
    let without_own = |players: usize| {
        let wardrobe = Wardrobe::deal(&cast, 20 - players).expect("the camp lends");
        (0..cast.men().len()).filter(|&man| wardrobe.own(man).is_none()).count()
    };
    assert_eq!([1, 2, 3].map(without_own), [1, 2, 3]);
}

#[test]
fn those_whom_the_story_brings_need_a_body_each() {
    let two = with_brought(vec![brought("smith", "smock"), brought("mason", "smock")]);
    assert!(Wardrobe::deal(&two, 3).is_ok(), "the camp's two bodies");
    let three = with_brought(vec![brought("smith", "smock"), brought("mason", "smock"), brought("cooper", "apron")]);
    assert_eq!(
        Wardrobe::deal(&three, 3).expect_err("two bodies for three").to_string(),
        "a match has too few bodies for those whom the story brings: none that is lent is left for the look 'apron' of 'soldier' of 'army'"
    );
    // With one body more the first keeps it, and it is not counted on for another: three still borrow the camp's two.
    assert!(Wardrobe::deal(&three, 4).is_ok(), "two borrow");
    let four = with_brought(["smith", "mason", "cooper", "clerk"].map(|word| brought(word, "smock")).to_vec());
    assert!(Wardrobe::deal(&four, 4).expect_err("three borrow two bodies").is_brought);
}

/// A friend can borrow nothing: he has a body as whoever is there from the start, before any wave.
#[test]
fn a_friend_whom_the_story_brings_has_a_body_of_his_own_before_a_wave_has_one() {
    let mut cast = cast(vec![camp(2, "rifle"), wave(1, 1, "bandit", "rifle")]);
    cast.groups.get_mut(&name("friends")).expect("friends").people.push(brought("guide", "scout"));
    let wardrobe = Wardrobe::deal(&cast, 4).expect("the wave's man borrows");
    assert_eq!((0..5).map(|man| wardrobe.own(man)).collect::<Vec<_>>(), [Some(0), Some(1), Some(2), Some(3), None]);
    assert!(!Wardrobe::deal(&cast, 3).expect_err("no body for the friend").is_brought);
}

#[test]
fn a_man_of_another_side_and_name_comes_in_a_freed_body() {
    let cast = with_soldiers("greatcoat");
    // The army's side has the number 1 and the bandits' 2.
    let wardrobe = Wardrobe::deal(&cast, 3).expect("the camp's bodies are lent to them");
    let looks: Vec<usize> = wardrobe.bodies().iter().map(|body| body.looks.len()).collect();
    assert_eq!(looks, [1, 2, 2], "the friend's body, the first, is lent to nobody");
    let told = |role: &Role| format!("{} {} {}", role.side, role.shown_name, role.outfit);
    let roles: Vec<String> = wardrobe.roles(&cast).iter().map(told).collect();
    assert_eq!(roles, ["0 hawk 0", "1 soldier 1", "2 bandit 0"]);
}

#[test]
fn a_man_whom_no_body_can_be_is_told_with_his_wave() {
    let mut full = cast(vec![camp(1, "rifle"), wave(1, 1, "bandit", "smg"), wave(2, 1, "bandit", "marksman")]);
    full.sides.insert(name("army"));
    let soldiers = Group { side: name("army"), people: vec![wave(4, 1, "soldier", "greatcoat")], mix: Vec::new(), life: None, missing: None, helps: Vec::new(), returns: Vec::new(), night_vision: false, stays_home: None };
    full.groups.insert(name("army"), soldiers);
    assert_eq!(
        Wardrobe::deal(&full, 2).expect_err("the only body to lend has three looks").to_string(),
        "a man of 'army' in the wave 4 never gets a body: all are taken, and none that is lent has room for the look 'greatcoat' of 'soldier'"
    );
    let friends = cast(vec![wave(1, 1, "hawk", "scout")]);
    assert_eq!(Wardrobe::deal(&friends, 1).expect_err("the friend's alone").wave, Some(1));
    let mut turned = cast(vec![camp(1, "rifle")]);
    let joiners = Group { side: name("squad"), people: vec![wave(1, 1, "hawk", "rifle")], mix: Vec::new(), life: None, missing: None, helps: Vec::new(), returns: Vec::new(), night_vision: false, stays_home: None };
    turned.groups.insert(name("joiners"), joiners);
    assert_eq!(Wardrobe::deal(&turned, 2).expect_err("nobody joins the players' side").group, name("joiners"));
    let too_many = Wardrobe::deal(&cast(vec![camp(3, "rifle")]), 3).expect_err("one short");
    assert_eq!(
        too_many.to_string(),
        "a match has too few bodies for the men who are there from its start: none is left for one of 'camp'"
    );
}

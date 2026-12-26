use std::time::Duration;

use super::*;
use crate::units::Seconds;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn face(who: &str) -> Step {
    Step::Deed(Deed::Face { who: name(who), at: crate::Whereabouts::At(Spot::Point(name("there"))) })
}

fn shot(eye: Eye, lasts: f64, steps: Vec<Step>) -> Shot {
    Shot { eye, look: None, zoom: None, lasts: Seconds(lasts), through_black: false, with_players: None, part: None, film: Default::default(), steps }
}

fn scene(players: u8, shots: Vec<Shot>) -> Cutscene {
    Cutscene {
        most: Seconds(20.0),
        always: false,
        mark: None,
        far_return: None,
        needs: None,
        protect: Vec::new(),
        roles: Default::default(),
        may_miss: Default::default(),
        cast_wait: Seconds(15.0),
        actors: Vec::new(),
        on_dead: None,
        players,
        shots,
        after: vec![face("player_1"), face("player_3")],
        asked: Vec::new(),
        captions_only: Vec::new(),
    }
}

#[test]
fn an_actor_is_called_by_his_number() {
    assert_eq!(player_name(2), name("player_2"));
    assert_eq!(player_number(&name("player_3")), Some(3));
    assert!(["player_4", "player_0", "player_", "player_01", "players", "hawk"].iter().all(|word| player_number(&name(word)).is_none()));
}

#[test]
fn a_form_leaves_out_what_is_of_one_who_is_not_there_and_its_time() {
    let wide = shot(Eye::Along(vec![name("far")]), 4.0, vec![face("player_1"), face("player_2"), face("hawk")]);
    let close_of_second = shot(Eye::Close(name("player_2")), 3.0, Vec::new());
    let mut alone = shot(Eye::Along(vec![name("far")]), 2.0, Vec::new());
    alone.with_players = Some([1, 1]);
    let scene = scene(3, vec![wide, close_of_second, alone]);
    let places = |actors| scene.shown(actors).iter().map(|(place, _)| *place).collect::<Vec<_>>();
    assert_eq!([places(1), places(2), places(3)], [vec![0, 2], vec![0, 1], vec![0, 1]]);
    assert_eq!(scene.shown(1)[0].1.steps, [face("player_1"), face("hawk")]);
    assert_eq!(scene.after_with(2), [face("player_1")]);
    let length = |actors| scene.length_with(actors, &|_| Duration::ZERO);
    assert_eq!(length(2) - length(1), Duration::from_secs(1));
    assert_eq!(scene.length(&|_| Duration::ZERO), length(2));
}

#[test]
fn a_scene_with_no_actors_has_its_one_form() {
    let scene = scene(0, vec![shot(Eye::Along(vec![name("far")]), 4.0, Vec::new())]);
    assert_eq!(scene.forms(), 0..=0);
    assert_eq!(scene.shown(0).len(), 1);
}

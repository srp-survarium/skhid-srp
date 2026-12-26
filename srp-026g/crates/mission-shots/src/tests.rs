use std::collections::BTreeMap;

use mission::cutscene::{Cutscene, Eye, Shot};
use mission::map::{Camera, Position};
use mission::story::{Deed, Step};
use mission::{Arrival, Mission, Name, Seconds, Spot, Who, kept_mission};

use super::*;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn shot(eye: Eye, lasts: f64, steps: Vec<Step>) -> Shot {
    let look = match &eye {
        Eye::Along(_) => Some(Spot::Point(name("there"))),
        Eye::With { .. } | Eye::Close(_) | Eye::OwnEyes => None,
    };
    Shot { eye, look, zoom: None, lasts: Seconds(lasts), through_black: false, with_players: None, part: None, film: Default::default(), steps }
}

/// The kept mission with a point that looks north and two camera points twenty metres apart, a character, and one scene
/// of these shots.
fn mission(shots: impl Fn(&Name) -> Vec<Shot>) -> (Mission, BTreeMap<Name, Cutscene>, Name) {
    let mut mission = kept_mission();
    let mut there = mission.map.points.values().next().unwrap().clone();
    there.position = Position { x: 0.0, y: 0.0, z: 10.0 };
    // Whoever stands there looks north, and the map's camera points are these two alone.
    there.yaw = None;
    mission.map.cameras.clear();
    mission.map.points.insert(name("there"), there);
    // the camera points' rows go by their names: only the test's own stand in this map
    mission.map.cameras.clear();
    for (camera, x) in [("near", 0.0), ("far", 20.0)] {
        let position = Position { x, y: 2.0, z: 0.0 };
        mission.map.cameras.insert(name(camera), Camera { position, field_of_view: None });
    }
    let men = mission.cast.men();
    let who = men.iter().find_map(|man| man.character).expect("a character").name.clone();
    let scene = Cutscene {
        most: Seconds(20.0),
        always: true,
        mark: Some(name("there")),
        far_return: None,
        needs: None,
        protect: Vec::new(),
        roles: BTreeMap::new(),
        may_miss: Default::default(),
        cast_wait: Seconds(15.0),
        actors: vec![who.clone()],
        on_dead: None,
        players: 0,
        after: Vec::new(),
        shots: shots(&who),
        asked: Vec::new(),
        captions_only: Vec::new(),
    };
    (mission, BTreeMap::from([(name("first"), scene)]), who)
}

fn along(camera: &str) -> Eye {
    Eye::Along(vec![name(camera)])
}

#[test]
fn a_camera_by_a_man_stands_where_the_scene_has_him() {
    let (mission, cutscenes, who) = mission(|who| {
        let bring = Deed::Teleport { who: Who::Character(who.clone()), at: vec![name("there")], black: true };
        vec![shot(along("near"), 4.0, Vec::new()), shot(Eye::Close(who.clone()), 4.0, vec![Step::Deed(bring)])]
    });
    let stage = Stage::new(&mission.map, &mission.doors, &mission.cast, &cutscenes).expect("a stage");
    let men: Vec<Stood> = stage.men(&name("first"), 1).into_iter().map(|places| places[0].clone()).collect();
    assert_eq!(men.iter().map(|man| (&man.who, man.feet)).collect::<Vec<_>>(), [(&who, [0.0, 0.0, 10.0])]);
    let picture = stage.picture(&name("first"), 1, 0.0, &men).expect("a picture");
    assert!((picture.pose.eye.y - 1.65).abs() < 0.1, "at his eyes: {:?}", picture.pose.eye);
    assert!(picture.pose.eye.z > 10.5, "before him, who looks north: {:?}", picture.pose.eye);
    assert_eq!(stage.picture(&name("first"), 1, 0.0, &[]), None, "without the man there is no picture");
}

#[test]
fn a_cut_is_straight_when_it_is_near_or_asked_ahead_and_a_man_who_is_brought_needs_black() {
    let (mission, cutscenes, who) = mission(|who| {
        let bring = Deed::Teleport { who: Who::Character(who.clone()), at: vec![name("there")], black: true };
        vec![
            shot(along("near"), 4.0, Vec::new()),
            shot(along("near"), 1.0, Vec::new()),
            shot(along("far"), 4.0, Vec::new()),
            shot(along("near"), 4.0, Vec::new()),
            shot(along("near"), 4.0, vec![Step::Deed(bring)]),
        ]
    });
    let stage = Stage::new(&mission.map, &mission.doors, &mission.cast, &cutscenes).expect("a stage");
    let cuts = cuts(&stage, &name("first"));
    assert_eq!(cuts[..2], [Ok(Cut::Begins), Ok(Cut::Near { metres: 0.0 })]);
    assert!(matches!(cuts[2], Err(CutFault::TooSoon { seconds: 1.0, .. })), "{:?}", cuts[2]);
    assert!(matches!(cuts[3], Ok(Cut::AskedAhead { seconds: 4.0, .. })), "{:?}", cuts[3]);
    assert_eq!(cuts[4], Err(CutFault::Moves(who)));
}

/// The cut to a shot from `camera` in which the character is teleported, after a shot from `near`.
fn moved(camera: &str, step: fn(Deed) -> Step) -> (Result<Cut, CutFault>, Name) {
    let (mission, cutscenes, who) = mission(|who| {
        let bring = Deed::Teleport { who: Who::Character(who.clone()), at: vec![name("there")], black: true };
        vec![shot(along("near"), 4.0, Vec::new()), shot(along(camera), 4.0, vec![step(bring)])]
    });
    let stage = Stage::new(&mission.map, &mission.doors, &mission.cast, &cutscenes).expect("a stage");
    (cuts(&stage, &name("first")).remove(1), who)
}

#[test]
fn one_moved_as_the_picture_changes_to_another_camera_is_not_seen_to_jump() {
    let (cut, _) = moved("far", Step::Deed);
    assert!(matches!(cut, Ok(Cut::AskedAhead { .. })), "{cut:?}");
}

#[test]
fn one_moved_while_the_shot_runs_is_seen_to_jump() {
    let (cut, who) = moved("far", |deed| Step::Sequence(vec![Step::Deed(deed)]));
    assert_eq!(cut, Err(CutFault::Moves(who)));
}

#[test]
fn one_moved_at_a_cut_that_keeps_the_camera_is_seen_to_jump() {
    let (cut, who) = moved("near", Step::Deed);
    assert_eq!(cut, Err(CutFault::Moves(who)));
}

#[test]
fn a_man_who_stands_is_moved_by_a_teleport_and_not_by_a_bring() {
    let feet = |deed: fn(Name) -> Deed| {
        let (mut mission, mut cutscenes, who) = mission(|who| vec![shot(along("near"), 4.0, vec![Step::Deed(deed(who.clone()))])]);
        let mut here = mission.map.points[&name("there")].clone();
        here.position = Position { x: 5.0, y: 0.0, z: 0.0 };
        mission.map.points.insert(name("here"), here);
        cutscenes.get_mut(&name("first")).unwrap().mark = Some(name("here"));
        let stage = Stage::new(&mission.map, &mission.doors, &mission.cast, &cutscenes).expect("a stage");
        let men = stage.men(&name("first"), 0);
        assert_eq!(men[0][0].who, who);
        men[0][0].feet
    };
    let brought = feet(|who| Deed::Bring { who: Who::Character(who), at: Some(Arrival::Point(name("there"))) });
    let moved = feet(|who| Deed::Teleport { who: Who::Character(who), at: vec![name("there")], black: true });
    assert_eq!((brought, moved), ([5.0, 0.0, 0.0], [0.0, 0.0, 10.0]));
}

#[test]
fn the_camera_points_have_their_rows_behind_the_points_of_the_table() {
    let (mission, cutscenes, _) = mission(|_| vec![shot(Eye::Along(vec![name("far"), name("near")]), 4.0, Vec::new())]);
    let row = |row| mission_rule::PointRow::new(row).unwrap();
    let rows = rows_of(&mission.map, &mission.doors, |_| Some(row(1)), 7, &cutscenes).expect("rows");
    // by the names, behind the points: far, then near, with whatever the map has between them
    let after = |camera| 7 + mission.map.cameras.keys().position(|one| *one == name(camera)).unwrap() as u16;
    let way = mission_rule::Way::through(&[row(after("far")), row(after("near"))]).unwrap();
    assert_eq!(rows[0].eye, mission_rule::Eye::On(way));
}

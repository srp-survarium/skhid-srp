use mission::map::Position;
use mission::{Company, kept_mission};

use super::*;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// The kept mission with points `near` and `far` of one spot and ten metres from it.
fn mission() -> Mission {
    let mut mission = kept_mission();
    let point = mission.map.points.values().next().unwrap().clone();
    for (word, x) in [("here", 0.0), ("near", 0.4), ("far", 10.0)] {
        let mut one = point.clone();
        one.position = Position { x, y: 0.0, z: 0.0 };
        mission.map.points.insert(name(word), one);
    }
    mission
}

#[test]
fn each_of_those_moved_needs_a_point_and_two_points_may_not_be_one_place() {
    let mission = mission();
    let group = mission.cast.groups.iter().find(|(_, group)| !group.people.is_empty()).map(|(name, _)| name.clone());
    let group = Who::Company(Company::Group(group.expect("a group")));
    let men = mission.cast.of(&group).len();
    let points = |words: &[&str]| words.iter().map(|word| name(word)).collect::<Vec<_>>();
    assert_eq!(few(&mission, &Who::Humans, &[]), Some(TeleportSlip::TooFew { points: Vec::new(), people: mission.head.humans.most as usize }));
    assert!(matches!(few(&mission, &group, &points(&[])), Some(TeleportSlip::TooFew { people, .. }) if people >= men));
    assert_eq!(one_place(&mission, &points(&["here", "far"])), None);
    assert_eq!(
        one_place(&mission, &points(&["here", "far", "near"])),
        Some(TeleportSlip::OnePlace { one: name("here"), other: name("near") })
    );
}

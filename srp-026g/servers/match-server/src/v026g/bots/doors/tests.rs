use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use mapdata::{NodeId, RayTree, Vec3, WalkGrid, World};
use mission_rule::{DoorRow, Leaf};

use super::*;
use crate::v026g::bots::body::tests::wall_x;
use crate::v026g::bots::tactics::tests::field_with_solids;

/// A wall across the whole field with one doorway in it, a metre wide.
fn field_with_a_doorway() -> Arc<World> {
    let [left, right] = [wall_x(20.0, 0.0, 19.5), wall_x(20.0, 20.5, 40.0)];
    field_with_solids(&[left, right].concat(), |_| {})
}

/// The door of that doorway, which the man of place 0 may open: shut across it, or swung aside.
fn door(is_open: bool) -> BotDoor {
    let edge = if is_open { [21.0, 0.0, 19.5] } else { [20.0, 0.0, 20.5] };
    let leaf = Leaf { hinge: [20.0, 0.0, 19.5], edge, high: 2.0 };
    BotDoor { row: DoorRow::new(0).expect("the first row"), leaf, is_open, users: 1 }
}

const BEFORE: Vec3 = Vec3::new(18.0, 0.0, 20.0);
const BEHIND: Vec3 = Vec3::new(22.0, 0.0, 20.0);

fn has_a_way(grid: &WalkGrid, shut: Option<&ShutWalks>) -> bool {
    let at = |point| grid.locate(point, 1.0).expect("a floor of the field");
    let (from, to) = (at(BEFORE), at(BEHIND));
    let mut seen: HashSet<NodeId> = HashSet::from([from]);
    let mut next = VecDeque::from([from]);
    while let Some(node) = next.pop_front() {
        for (link, _) in grid.links(node) {
            let is_shut = shut.is_some_and(|shut| shut.shut_walk_is(node, link));
            if !is_shut && seen.insert(link) {
                next.push_back(link);
            }
        }
    }
    seen.contains(&to)
}

#[test]
fn a_shut_leaf_shuts_the_way_to_those_who_may_not_open_it_and_to_no_other() {
    let world = field_with_a_doorway();
    let mut doors = Doors::default();
    doors.stand(&world.grid, &[door(false)]);
    assert!(doors.shut_to(0).is_none(), "who may open it plans his way through it");
    assert!(!has_a_way(&world.grid, doors.shut_to(1).as_deref()), "who may not has no way");
    let (second, third) = (doors.shut_to(1).expect("shut to him"), doors.shut_to(2).expect("and to him"));
    assert!(Arc::ptr_eq(&second, &third), "a party to whom the same is shut shares one list");
}

#[test]
fn an_open_leaf_is_a_wall_on_routes_beside_which_the_doorway_is_free() {
    let world = field_with_a_doorway();
    let mut doors = Doors::default();
    doors.stand(&world.grid, &[door(true)]);
    for place in [0, 1] {
        let shut = doors.shut_to(place).expect("no step goes through the leaf");
        assert!(has_a_way(&world.grid, Some(&shut)));
    }
}

#[test]
fn a_man_is_held_only_by_a_shut_leaf_that_he_walks_into() {
    let world = field_with_a_doorway();
    let mut doors = Doors::default();
    doors.stand(&world.grid, &[door(false)]);
    let near = Vec3::new(19.4, 0.0, 20.0);
    assert!(doors.in_the_way(near, [1.0, 0.0]).is_some());
    assert!(doors.in_the_way(near, [-1.0, 0.0]).is_none(), "away from it");
    assert!(doors.in_the_way(BEFORE, [1.0, 0.0]).is_none(), "far from it");
    assert!(doors.in_the_way(near + Vec3::new(0.0, 4.0, 0.0), [1.0, 0.0]).is_none(), "on another floor");
    doors.stand(&world.grid, &[door(true)]);
    assert!(doors.in_the_way(near, [1.0, 0.0]).is_none(), "the door is open");
}

#[test]
fn a_door_that_is_shut_in_a_fight_stops_the_lines_through_its_doorway() {
    let world = field_with_a_doorway();
    let mut doors = Doors::default();
    let lines = RayTree::from_corners(Vec::new()).with_moving(doors.walls());
    let up = Vec3::new(0.0, 1.5, 0.0);
    doors.stand(&world.grid, &[door(true)]);
    assert!(lines.visible(BEFORE + up, BEHIND + up));
    doors.stand(&world.grid, &[door(false)]);
    assert!(!lines.visible(BEFORE + up, BEHIND + up));
}

#[test]
fn a_route_pays_for_a_shut_leaf_only_for_the_one_who_may_open_it() {
    let world = field_with_a_doorway();
    let mut doors = Doors::default();
    doors.stand(&world.grid, &[door(false)]);
    let tolls = doors.tolls_of(0).expect("he opens it on his way");
    assert!(doors.tolls_of(1).is_none(), "shut to him, and so costs him nothing");
    let at = |point| world.grid.locate(point, 1.0).expect("a floor of the field");
    assert_eq!(tolls.weight(at(BEFORE)), 1.0, "away from the door");
    let beside = at(Vec3::new(20.0 + world.grid.cell_size() / 2.0, 0.0, 20.0));
    assert!(tolls.weight(beside) > 1.0, "beyond the leaf");
    doors.stand(&world.grid, &[door(true)]);
    assert!(doors.tolls_of(0).is_none(), "an open door costs nothing");
}

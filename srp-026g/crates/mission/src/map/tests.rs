use std::collections::BTreeMap;

use super::{Area, Doorway, Ground, Leaf, Map, Point, Position};
use crate::words::LeafModel;
use crate::{Degrees, Metres, Name};

/// A map with one point, the bridge, and one area, the bank.
fn map(ground: Ground, low: Option<f64>, high: Option<f64>) -> Map {
    let position = Position {
        x: 10.0,
        y: 0.0,
        z: -5.0,
    };
    let bridge = Point {
        position,
        yaw: None,
        entry: None,
        seat: None,
        on_ground: false,
    };
    Map {
        project: "valley/day".to_owned(),
        points: BTreeMap::from([(name("bridge"), bridge)]),
        areas: BTreeMap::from([(name("bank"), Area { ground, low, high })]),
        respawn_groups: BTreeMap::new(),
        crates: BTreeMap::new(),
        cameras: BTreeMap::new(),
        routes: BTreeMap::new(),
        sites: BTreeMap::new(),
        leaves: Vec::new(),
    }
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// Holds for each place whether somebody is inside the bank there.
fn holds(map: &Map, places: &[(f64, f64, f64, bool)]) {
    for &(x, y, z, is_inside) in places {
        let feet = Position { x, y, z };
        let told = map.is_inside(&name("bank"), feet);
        assert_eq!(told, is_inside, "{feet:?}");
    }
}

#[test]
fn a_circle_is_round_its_point() {
    let ground = Ground::Circle {
        at: name("bridge"),
        r: Metres(5.0),
    };
    let places = [
        (10.0, 0.0, -5.0, true),
        (13.0, 90.0, -1.0, true),
        (13.1, 0.0, -1.0, false),
        (0.0, 0.0, 0.0, false),
    ];
    holds(&map(ground, None, None), &places);
}

/// The corners of an L: a square of 10 m without its quarter in the northeast.
#[test]
fn a_polygon_can_have_a_corner_that_points_inwards() {
    let corners = [
        [0.0, 0.0],
        [10.0, 0.0],
        [10.0, 4.0],
        [4.0, 4.0],
        [4.0, 10.0],
        [0.0, 10.0],
    ];
    let places = [
        (2.0, 0.0, 2.0, true),
        (9.0, 0.0, 3.0, true),
        (3.0, 0.0, 9.0, true),
        (9.0, 0.0, 9.0, false),
        (-1.0, 0.0, 2.0, false),
        (11.0, 0.0, 2.0, false),
        (2.0, 0.0, -1.0, false),
    ];
    holds(&map(Ground::Polygon(corners.to_vec()), None, None), &places);
}

#[test]
fn an_area_can_lie_between_two_heights() {
    let ground = Ground::Circle {
        at: name("bridge"),
        r: Metres(5.0),
    };
    let places = [
        (10.0, 2.9, -5.0, false),
        (10.0, 3.0, -5.0, true),
        (10.0, 6.0, -5.0, true),
        (10.0, 6.1, -5.0, false),
    ];
    holds(&map(ground, Some(3.0), Some(6.0)), &places);
}

#[test]
fn two_areas_meet_where_somebody_can_stand_in_both() {
    let point = |name: &Name| Position { x: if name.as_str() == "near" { 4.0 } else { 30.0 }, y: 0.0, z: 5.0 };
    let area = |ground| Area { ground, low: None, high: None };
    let circle = |at: &str, r| area(Ground::Circle { at: Name::new(at).unwrap(), r: Metres(r) });
    let square = |from: f64, to: f64| area(Ground::Polygon(vec![[from, 0.0], [to, 0.0], [to, 10.0], [from, 10.0]]));
    let meets = |one: &Area, other: &Area| [one.meets(other, point), other.meets(one, point)];
    // Circles: their centres are 26 m apart.
    assert_eq!(meets(&circle("near", 13.0), &circle("far", 13.0)), [true; 2]);
    assert_eq!(meets(&circle("near", 13.0), &circle("far", 12.0)), [false; 2]);
    // A circle beside a square, and one whose centre is in it.
    assert_eq!(meets(&square(6.0, 20.0), &circle("near", 2.5)), [true; 2]);
    assert_eq!(meets(&square(6.0, 20.0), &circle("near", 1.5)), [false; 2]);
    assert_eq!(meets(&square(0.0, 20.0), &circle("near", 0.5)), [true; 2]);
    // Squares: one within the other, two that overlap, two apart, and two that cross with no corner in the other.
    assert_eq!(meets(&square(0.0, 20.0), &square(5.0, 10.0)), [true; 2]);
    assert_eq!(meets(&square(0.0, 20.0), &square(15.0, 30.0)), [true; 2]);
    assert_eq!(meets(&square(0.0, 10.0), &square(11.0, 30.0)), [false; 2]);
    let tall = area(Ground::Polygon(vec![[4.0, -5.0], [6.0, -5.0], [6.0, 15.0], [4.0, 15.0]]));
    assert_eq!(meets(&square(0.0, 20.0), &tall), [true; 2]);
    // One floor above the other is no place to stand in both.
    let upstairs = Area { low: Some(3.0), ..square(0.0, 20.0) };
    let downstairs = Area { high: Some(2.0), ..square(0.0, 20.0) };
    assert_eq!(meets(&upstairs, &downstairs), [false; 2]);
}

/// A leaf 1 m wide at the height `y`, which shuts towards the compass heading `shut` from its hinge at `x`.
fn shut_leaf(x: f64, y: f64, shut: f64) -> Leaf {
    let hinge = Position { x, y, z: 0.0 };
    Leaf { hinge, shut: Degrees(shut), open: Degrees(0.0), width: Metres(1.0), height: Metres(2.0), model: LeafModel::Pale }
}

#[test]
fn two_leaves_whose_free_edges_meet_when_shut_are_one_doorway() {
    let mut map = map(Ground::Circle { at: name("bridge"), r: Metres(1.0) }, None, None);
    // A pair that meets, one that stands apart, one as near but a floor higher, and the mate of that.
    map.leaves = vec![
        shut_leaf(0.0, 0.0, 90.0),
        shut_leaf(5.0, 0.0, 90.0),
        shut_leaf(2.04, 0.0, 270.0),
        shut_leaf(10.0, 3.0, 90.0),
        shut_leaf(12.0, 3.0, 270.0),
    ];
    let one = |first| Doorway { first, second: None };
    let two = |first, second| Doorway { first, second: Some(second) };
    assert_eq!(map.doorways(), [two(0, 2), one(1), two(3, 4)]);
}

use std::collections::BTreeMap;

use super::{Area, Ground, Map, Point, Position};
use crate::{Metres, Name};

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

use ::mission::map::{Area, Ground, Leg, Point, Round, Route, Stop};
use ::mission::Who;
use mapdata::{Body, MapData, RayTree, Triangle, WalkGrid, WalkerBehaviour};
use mission_run::meadow::{Bell, name};
use std::sync::Arc;

use super::*;

const MAN: usize = 0;
const PLAYER: usize = 3;
const OTHER: usize = 4;
/// The camp: from 10 to 20 east, from 5 to 15 north.
const THING: Vec3 = Vec3::new(15.0, 0.0, 10.0);
const WEST: Vec3 = Vec3::new(5.0, 0.0, 10.0);
const EAST: Vec3 = Vec3::new(27.0, 0.0, 10.0);

fn trail() -> Trail {
    Trail { area: name("camp"), fallback: name("back") }
}

/// The camp and the fallback route into it from the north.
fn map() -> Map {
    let stops = [("far", [15.0, 19.0]), ("door", [15.0, 16.0]), ("inside", [15.0, 12.0])];
    let points = stops.map(|(point, [x, z])| {
        let position = ::mission::map::Position { x, y: 0.0, z };
        (name(point), Point { position, yaw: None, entry: None, seat: None, on_ground: false })
    });
    let way = stops.map(|(point, _)| {
        let stop = Stop { at: name(point), wait: None, look: Vec::new(), pose: None, gun: None, act: None, meet: false };
        Leg::Stop(stop)
    });
    let corners = vec![[10.0, 5.0], [20.0, 5.0], [20.0, 15.0], [10.0, 15.0]];
    let area = Area { ground: Ground::Polygon(corners), low: None, high: None };
    let route = Route { round: Round::OneWay, when_wary: None, way: way.into() };
    Map {
        project: String::new(),
        points: points.into(),
        leaves: Vec::new(),
        respawn_groups: BTreeMap::new(),
        crates: BTreeMap::new(),
        cameras: BTreeMap::new(),
        areas: [(name("camp"), area)].into(),
        routes: [(name("back"), route)].into(),
        sites: BTreeMap::new(),
    }
}

fn floor([x0, x1]: [f32; 2], y: f32) -> [Triangle; 2] {
    let [a, b, c, d] = [(x0, 0.0), (x1, 0.0), (x1, 20.0), (x0, 20.0)].map(|(x, z)| Vec3::new(x, y, z));
    [[a, b, c], [a, c, d]].map(|v| Triangle { v, walker: WalkerBehaviour::BySlope })
}

/// Flat ground of 30 m by 20 m; `ledge`: east of 13 m it is so much higher, which nobody walks up.
fn world(ledge: f32) -> World {
    let floors = [floor([0.0, 13.0], 0.0), floor([13.0, 30.0], ledge)].concat();
    let grid = WalkGrid::build(&floors, [0.0, 0.0, 30.0, 20.0], 0.25, Body::default());
    World { map: MapData::default(), grid: Arc::new(grid), sight: Arc::new(RayTree::from_corners([])) }
}

fn kept() -> InSteps {
    InSteps { areas: [(name("camp"), IntoArea::default())].into(), ..InSteps::default() }
}

/// The player walks straight from one place to the other, a metre at a time.
fn walks(kept: &mut InSteps, place: usize, from: Vec3, to: Vec3) {
    let metres = (to - from).length().ceil() as usize;
    for step in 0..=metres {
        let at = from + (to - from) * (step as f32 / metres as f32);
        kept.sees(&map(), place, Some(at), true, Some(THING));
    }
}

fn way(kept: &mut InSteps, world: &World, from: Vec3) -> (CarryWay, Option<NoSteps>) {
    kept.way_of(MAN, &trail(), &map(), Some(world), from)
}

fn inside(at: Vec3) -> bool {
    map().is_inside(&name("camp"), position(at))
}

#[test]
fn he_walks_round_the_area_to_where_the_first_player_came_in_and_on_in_his_steps() {
    let mut kept = kept();
    walks(&mut kept, PLAYER, WEST, THING);
    // Whoever is there second changes nothing.
    walks(&mut kept, OTHER, EAST, THING);
    let (way, why) = way(&mut kept, &world(0.0), EAST);
    let CarryWay::InSteps(points) = way else {
        panic!("{why:?}");
    };
    let came_in = points.iter().position(|&at| inside(at)).expect("he comes in");
    assert!(came_in > 4, "round first: {points:?}");
    assert!(points[came_in].x < 13.0, "by the west side: {points:?}");
    assert!(points[came_in..].iter().all(|&at| inside(at) && at.x <= THING.x + 0.5), "{points:?}");
    assert!(points.last().is_some_and(|&last| last.distance_xz(THING) <= 2.5), "{points:?}");
}

#[test]
fn a_step_that_nobody_walks_sends_him_by_the_fallback_route() {
    let mut kept = kept();
    let up = Vec3::new(THING.x, 0.95, THING.z);
    for at in [WEST, Vec3::new(10.5, 0.0, 10.0), Vec3::new(12.0, 0.0, 10.0), Vec3::new(14.0, 0.95, 10.0), up] {
        kept.sees(&map(), PLAYER, Some(at), true, Some(up));
    }
    let (way, why) = way(&mut kept, &world(0.95), WEST);
    assert!(matches!(why, Some(NoSteps::Gap(_))), "{why:?}");
    assert!(matches!(way, CarryWay::Route(ref points) if points.len() == 3), "{way:?}");
}

#[test]
fn without_a_player_at_the_thing_or_after_he_died_on_his_way_it_is_the_fallback_route() {
    let world = world(0.0);
    let mut kept_nothing = kept();
    walks(&mut kept_nothing, PLAYER, WEST, Vec3::new(11.0, 0.0, 10.0));
    assert_eq!(way(&mut kept_nothing, &world, EAST).1, Some(NoSteps::Nobody));

    let mut lost = kept();
    walks(&mut lost, PLAYER, WEST, THING);
    lost.sees(&map(), PLAYER, None, true, Some(THING));
    assert_eq!(way(&mut lost, &world, EAST).1, Some(NoSteps::Lost));

    // Who has left the area has walked his way: what becomes of him is nothing to it.
    let mut walked = kept();
    walks(&mut walked, PLAYER, WEST, THING);
    walks(&mut walked, PLAYER, THING, WEST);
    walked.sees(&map(), PLAYER, None, true, Some(THING));
    assert_eq!(way(&mut walked, &world, EAST).1, None);
}

#[test]
fn he_keeps_his_way_until_it_is_lost_or_his_order_changes() {
    let world = world(0.0);
    let mut kept = kept();
    let (first, why) = way(&mut kept, &world, EAST);
    assert_eq!(why, Some(NoSteps::Nobody));
    walks(&mut kept, PLAYER, WEST, THING);
    assert_eq!(way(&mut kept, &world, WEST), (first, None), "he has set out");
    kept.forget(MAN);
    assert!(matches!(way(&mut kept, &world, EAST), (CarryWay::InSteps(_), None)));
    // From where he stands: the route's points before the nearest one are behind him.
    assert!(kept.falls_back(MAN, &map(), Vec3::new(14.0, 0.0, 12.0)));
    let (rest, why) = way(&mut kept, &world, EAST);
    assert!(matches!(rest, CarryWay::Route(ref points) if points.len() == 1) && why.is_none(), "{rest:?}");
    assert!(!kept.falls_back(MAN, &map(), EAST), "he has that route already");
}

#[test]
fn a_players_steps_are_bounded_and_his_loops_are_dropped() {
    let mut steps = vec![WEST];
    let mut takes = |x: f32, z: f32| takes_step(&mut steps, Vec3::new(x, 0.0, z)).then_some(steps.len());
    assert_eq!(takes(11.0, 10.0), Some(2));
    assert_eq!(takes(11.5, 10.0), Some(2), "too near to the last one");
    assert_eq!(takes(13.0, 10.0), Some(3));
    assert_eq!(takes(15.0, 12.0), Some(4));
    assert_eq!(takes(11.0, 10.5), Some(2), "back where he was: what was between goes");
    let far = (1..=MOST_STEPS).map(|step| takes(11.0 + 2.0 * step as f32, 100.0));
    assert_eq!(far.last(), Some(None), "further than is kept");
}

#[test]
fn the_areas_are_those_that_the_storys_orders_name() {
    let bell = Bell { stages: &[("ring", "\n    on enter=bank {\n        win\n    }")], ..Bell::default() };
    let mut mission = bell.compiled();
    assert_eq!(areas_of(&mission), BTreeSet::new());
    let order = Order::Carry { thing: name("box"), to: None, trail: Some(trail()) };
    let rules = &mut mission.stages.get_mut(&name("ring")).expect("its stage").rules;
    rules[0].steps.push(Step::Deed(Deed::Order { who: Who::Character(name("baker")), order }));
    assert_eq!(areas_of(&mission), [name("camp")].into());
}

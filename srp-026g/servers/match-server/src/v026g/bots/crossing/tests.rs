/// The body these checks were written for: the raw hit in the body pool of `health`, a share of 0.5 and a reserve of
/// 0.4, giving up under 0.25 (a fixture: the bots go by `ZoneSpend`, `CrossBody::of`).
pub(crate) fn fixture(health: f32) -> CrossBody {
    CrossBody {
        budget: Budget::raw(health),
        share: 0.5,
        left: 0.4,
        give_up_left: 0.25,
        battery_hurt: None,
    }
}

use mapdata::{Rotation, Shape, ShapeKind, Vec3, Zone, ZoneKind};

use super::*;
use crate::v026g::bots::tactics::tests::field_with;

/// A zone on all match hurting `per_s` a second: a box at `centre`, its
/// half size across x and z `half`.
fn zone(name: &str, per_s: f32, centre: (f32, f32), half: (f32, f32)) -> Zone {
    Zone {
        kind: ZoneKind::Damage,
        name: name.into(),
        team: -1,
        position: Vec3::new(centre.0, 0.0, centre.1),
        protection: None,
        damage_type: "fire".into(),
        damage: Some(mapdata::Damage {
            max_hit: per_s / 2.0,
            parts: 2,
            continuous: true,
            ..mapdata::Damage::default()
        }),
        shapes: vec![Shape {
            kind: ShapeKind::Box,
            center: Vec3::new(centre.0, 1.0, centre.1),
            rotation: Rotation::IDENTITY,
            half: Vec3::new(half.0, 1.0, half.1),
        }],
    }
}

/// The field (`tactics::tests::field`: a wall across x = 40 from z = 0 to
/// 25) with the way round it, past z = 25, under a zone of `gap` a
/// second, and a 6 x 6 m patch at (20, 10) ringed by zones of `ring` a
/// second (none at 0).
fn tactics(gap: f32, ring: f32) -> Tactics {
    let world = field_with(|map| {
        if gap > 0.0 {
            map.zones.push(zone("gap", gap, (40.0, 32.5), (2.0, 7.5)));
        }
        if ring > 0.0 {
            map.zones.push(zone("west", ring, (16.0, 10.0), (1.0, 5.0)));
            map.zones.push(zone("east", ring, (24.0, 10.0), (1.0, 5.0)));
            map.zones.push(zone("south", ring, (20.0, 6.0), (5.0, 1.0)));
            map.zones.push(zone("north", ring, (20.0, 14.0), (5.0, 1.0)));
        }
    });
    Tactics::new(world, 1.0)
}

/// The plain search, then the crossing's, as the motor makes them.
fn plan(tactics: &Tactics, from: Vec3, to: Vec3, health: f32) -> (Option<Route>, bool) {
    let body = &fixture(health);
    let grid = &tactics.world.grid;
    let (a, b) = (grid.locate(from, 1.5).unwrap(), grid.locate(to, 1.5).unwrap());
    let plain = tactics.route_nodes(a, b, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    if !wanted(tactics, plain.as_ref(), a, b, Some(0), false, body) {
        return (plain, false);
    }
    let mut iters = usize::MAX;
    let Ok(crossed) = start(tactics, a, b, Access { time: 0, side: Some(0), objective: false }, body, &RouteFilter::open(), &mut iters) else {
        panic!("an unbounded search ends");
    };
    let (route, crossing, _, _) = choose(tactics, a, plain, crossed, body, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    (route, crossing)
}

const WEST: Vec3 = Vec3::new(30.0, 0.0, 30.0);
const EAST: Vec3 = Vec3::new(50.0, 0.0, 10.0);

/// The only way past the wall under a zone on all match: crossed when
/// the bot's health bears it (`bears`, a battery's rule), else no way as
/// before.
#[test]
fn the_only_way_under_a_weak_zone_on_all_match_is_crossed_when_health_bears_it() {
    let weak = tactics(0.04, 0.0);
    let (route, crossing) = plan(&weak, WEST, EAST, 1.0);
    let route = route.expect("a crossing");
    assert!(crossing);
    let cost = hurt(&weak, &route, 0.0, route.length(), None).body;
    assert!(cost > 0.0 && cost < 0.2, "{cost}");
    // Too hurt to bear it: no way, as before.
    let (route, crossing) = plan(&weak, WEST, EAST, 0.42);
    assert!(route.is_none() && !crossing);
    // Hurt (under `START_HEALTH`), though it would bear it: not begun.
    let (route, crossing) = plan(&weak, WEST, EAST, START_HEALTH - 0.05);
    assert!(route.is_none() && !crossing);
    // A zone that would take more than half its health: no way.
    let harsh = tactics(0.5, 0.0);
    assert!(plan(&harsh, WEST, EAST, 1.0).0.is_none());
    // One that kills at its thinnest is not even searched over.
    let deadly = tactics(1.2, 0.0);
    let grid = &deadly.world.grid;
    let mid = grid.locate(Vec3::new(40.0, 0.0, 32.5), 1.5).unwrap();
    assert!(!crossable(&deadly, mid, &fixture(1.0)));
}

/// [jump loop] A crossing's search keeps off the landings the body gave up on every floor, as the plain search does: with a
/// floor its crossing walks over shut (a jump's landing failed there), the crossing it finds walks over no floor of that
/// landing. Before, the shut reached the zone's floors alone, and an ordinary floor it had shut was routed onto again (the
/// bench's Mamayev Kurgan batteries, seed 3: 1,146 jump failures of one link at the route's first tick). Not the goal's own
/// floor: a search reaches the goal's floor whatever the filter (T2's "a goal's floor is never shut"), so the test as first
/// written (the goal shut, no way expected) failed from its merge (#2457, gated on compile alone).
#[test]
fn a_crossing_keeps_off_a_landing_the_body_gave_up_on_an_ordinary_floor() {
    let weak = tactics(0.04, 0.0);
    let grid = &weak.world.grid;
    let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
    assert!(weak.hazards.allowed(b, 0), "the goal is an ordinary floor");
    let cross = |filter: &RouteFilter| {
        let mut iters = usize::MAX;
        match start(&weak, a, b, Access { time: 0, side: Some(0), objective: false }, &fixture(1.0), filter, &mut iters) {
            Ok(route) => route,
            Err(_) => panic!("an unbounded search ends"),
        }
    };
    // Every 0.1 m of a route's legs: whether any lies on `landing`'s floors.
    let over = |route: &Route, landing: &super::super::stuck::Shut| {
        route.points().windows(2).any(|w| {
            let (p, q) = (w[0].at, w[1].at);
            let steps = (p.distance_xz(q) / 0.1).ceil().max(1.0) as usize;
            (0..=steps).any(|k| landing.covers(p + (q - p) * (k as f32 / steps as f32)))
        })
    };
    let open = cross(&RouteFilter::open()).expect("the crossing");
    // A floor the open crossing walks over, halfway, away from both ends: a landing the body gave up there.
    let mid = grid.position(grid.locate(open.point_at(open.length() * 0.5), 1.5).expect("its floor"));
    let landing = super::super::stuck::Shut::jump(mid);
    assert!(mid.distance_xz(WEST) > 3.0 && mid.distance_xz(EAST) > 3.0 && over(&open, &landing), "the open crossing walks over it");
    let shut = RouteFilter::shutting_landings(vec![landing]);
    let mid_node = grid.locate(mid, 0.5).expect("the landing's floor");
    assert!(!shut.hard_open(grid, mid_node));
    let around = cross(&shut).expect("a crossing round the landing");
    assert!(!over(&around, &landing), "the crossing keeps off the landing it gave up");
}

/// A goal on a zone's floor (a battery lying in a zone on all match) from the dry floor by the zone, both in one 8 m
/// block of the regions (x 32-40): the regions' walk with the zones shut reached the goal's region next door, so no
/// crossing's search was asked and the plain search refused the goal's floor ("no way"); now the crossing's search is
/// asked and finds the way in. Too hurt to bear the zone's floor: no search, as before. Chemical Plant's battery 0
/// (match 1f52a49c): every take of the team ended "no way to its goal" from the dry edge 5 m off.
#[test]
fn a_goal_on_a_zone_floor_asks_the_crossings_search_from_the_dry_floor_by_it() {
    let weak = tactics(0.04, 0.0);
    let grid = &weak.world.grid;
    let (edge, goal) = (Vec3::new(36.25, 0.0, 32.5), Vec3::new(38.75, 0.0, 32.5));
    let (from, to) = (grid.locate(edge, 1.5).unwrap(), grid.locate(goal, 1.5).unwrap());
    assert!(weak.hazards.only_fixed_at(to) && !weak.hazards.fixed_at(from), "a dry edge, the goal on the zone's floor");
    let plain = weak.route_nodes(from, to, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(plain.is_none(), "the plain search refuses the goal's floor");
    assert!(wanted(&weak, None, from, to, Some(0), false, &fixture(1.0)));
    let mut iters = usize::MAX;
    let Ok(crossed) = start(&weak, from, to, Access { time: 0, side: Some(0), objective: false }, &fixture(1.0), &RouteFilter::open(), &mut iters) else {
        panic!("an unbounded search ends");
    };
    let crossed = crossed.expect("the crossing's search finds the way in");
    assert!(crossed.end().distance_xz(goal) < 1.0, "{:?}", crossed.end());
    // A body that may not walk the goal's floor (`crossable`): no search, as before.
    assert!(!wanted(&weak, None, from, to, Some(0), false, &fixture(0.2)));
}

/// The gate reads the client's rate, the interval included: a continuous zone of 0.8 a second raw whose interval is 500 ms
/// takes 1.6 a second (Vector Laboratory's `death_damage_zone`), more than the walk across its thinnest bears; the
/// same hit every 1000 ms is borne.
#[test]
fn the_gate_reads_a_continuous_zones_rate_over_its_interval() {
    let gate = |interval_ms: u32| {
        let world = field_with(|map| {
            let mut gap = zone("gap", 0.8, (40.0, 32.5), (2.0, 7.5));
            gap.damage.as_mut().unwrap().interval_ms = interval_ms;
            map.zones.push(gap);
        });
        let tactics = Tactics::new(world, 1.0);
        let mid = tactics.world.grid.locate(Vec3::new(40.0, 0.0, 32.5), 1.5).unwrap();
        crossable(&tactics, mid, &fixture(1.0))
    };
    assert!(gate(1000), "0.8 a second leaves 0.36 after the thinnest walk");
    assert!(!gate(500), "1.6 a second does not");
}

/// A crossing hurt on the way is stopped once the rest of it would leave
/// the bot under its give-up; past the zone it is borne.
#[test]
fn a_crossing_is_stopped_once_its_rest_would_leave_too_little_health() {
    let weak = tactics(0.04, 0.0);
    let route = plan(&weak, WEST, EAST, 1.0).0.expect("a crossing");
    let cost = hurt(&weak, &route, 0.0, route.length(), None).body;
    assert!(still_borne(&weak, &route, 0.0, &fixture(1.0)));
    let low = fixture(1.0).give_up_left + cost / 2.0;
    assert!(!still_borne(&weak, &route, 0.0, &fixture(low)));
    assert!(still_borne(&weak, &route, route.length(), &fixture(low)));
}

/// [no-way crossing] A plain search that found no way while the body holds shut landings asks the crossing's search though
/// the regions may see a way (Mamayev Kurgan's pit: its gap jumps the body gave up); not with no shut held (`wanted`'s call
/// alone), not past a plain way found, not on a map with no zone on all match.
#[test]
fn a_no_way_with_shut_landings_held_asks_the_crossings_search() {
    let weak = tactics(0.04, 0.0);
    let grid = &weak.world.grid;
    let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
    // A landing shut far off (a jump it gave up elsewhere): held, but the body is not ringed.
    let far = RouteFilter::shutting_landings(vec![super::super::stuck::Shut::jump(Vec3::new(60.0, 0.0, 5.0))]);
    assert!(!wanted_past_shuts(&weak, None, a, b, Access { time: 0, side: Some(0), objective: false }, &far, false), "not ringed: no search");
    // In the patch the weak zone rings, holding a landing it gave up (anywhere): asked.
    let ringed = tactics(0.0, 0.04);
    let rg = &ringed.world.grid;
    let inside = rg.locate(Vec3::new(20.0, 0.0, 10.0), 1.5).unwrap();
    let goal = rg.locate(EAST, 1.5).unwrap();
    let open = RouteFilter::open();
    assert!(ringed.ringed_for(inside, Access { time: 0, side: Some(0), objective: false }, ring_floors(), |n| open.hard_open(rg, n)), "the patch is ringed");
    let held = RouteFilter::shutting_landings(vec![super::super::stuck::Shut::jump(Vec3::new(60.0, 0.0, 5.0))]);
    assert!(wanted_past_shuts(&ringed, None, inside, goal, Access { time: 0, side: Some(0), objective: false }, &held, false));
    assert!(!wanted_past_shuts(&ringed, None, inside, goal, Access { time: 0, side: Some(0), objective: false }, &open, false), "no shut held");
    assert!(!wanted_past_shuts(&ringed, None, inside, goal, Access { time: 0, side: Some(0), objective: false }, &held, true), "held off");
    let plain = tactics(0.0, 0.0);
    let pg = &plain.world.grid;
    let (pa, pb) = (pg.locate(WEST, 1.5).unwrap(), pg.locate(EAST, 1.5).unwrap());
    let route = plain.route_nodes(pa, pb, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(route.is_some());
    assert!(!wanted_past_shuts(&ringed, route.as_ref(), inside, goal, Access { time: 0, side: Some(0), objective: false }, &held, false), "a plain way is kept");
    assert!(!wanted_past_shuts(&plain, None, pa, pb, Access { time: 0, side: Some(0), objective: false }, &held, false), "no zone on all match");
    // An ask that took nothing holds the next ones off for LONG_RETRY_MS.
    let mut state = BotState::default();
    assert!(!past_shuts_held_off(&state, 1_000));
    past_shuts_took_nothing(&mut state, 1_000);
    assert!(past_shuts_held_off(&state, 1_000 + LONG_RETRY_MS - 1));
    assert!(!past_shuts_held_off(&state, 1_000 + LONG_RETRY_MS));
}

/// [no-way crossing] A crossing past shut landings is kept while the bot's route heads to its goal, and logged with the
/// health at its start and at its end, once.
#[test]
fn a_crossing_past_shut_landings_is_kept_until_its_route_ends() {
    let plain = tactics(0.0, 0.0);
    let grid = &plain.world.grid;
    let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
    let route = plain.route_nodes(a, b, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open()).expect("a route");
    let mut state = BotState::default();
    let line = past_shuts_taken(&mut state, &route, EAST, 0.9, WEST, 2, 1_000);
    assert!(line.contains("2 shut landings held") && line.contains("health 0.900 at its start"), "{line}");
    assert_eq!(past_shuts_ended(&mut state, Some(EAST), 0.8, WEST, 2_000), None, "still heading there");
    let end = past_shuts_ended(&mut state, None, 0.75, EAST, 5_000).expect("ended");
    assert!(end.contains("after 4000 ms") && end.contains("health 0.900 at its start, 0.750 now"), "{end}");
    assert!(state.past_shuts.is_none());
    assert_eq!(past_shuts_ended(&mut state, None, 0.7, EAST, 6_000), None, "told once");
    // Another route's goal ends it too.
    past_shuts_taken(&mut state, &route, EAST, 0.9, WEST, 1, 7_000);
    assert!(past_shuts_ended(&mut state, Some(WEST), 0.9, WEST, 8_000).is_some());
}

/// With no zone, the plain route stands and no second search is made.
#[test]
fn a_plain_route_is_kept_and_no_crossing_is_searched_where_no_zone_is_on_all_match() {
    let plain = tactics(0.0, 0.0);
    let grid = &plain.world.grid;
    let (a, b) = (grid.locate(WEST, 1.5).unwrap(), grid.locate(EAST, 1.5).unwrap());
    let route = plain.route_nodes(a, b, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(route.is_some());
    assert!(!wanted(&plain, route.as_ref(), a, b, Some(0), false, &fixture(1.0)));
}

/// A bot in a patch ringed by a weak zone on all match (fallen in): out
/// by its crossing to the goal when it bears it; else, too hurt for that,
/// only to the first floor past the ring toward the goal, when that walk
/// leaves it its give-up; from there it plans as ever.
#[test]
fn a_bot_ringed_by_a_weak_zone_on_all_match_walks_out_toward_its_goal() {
    let ringed = tactics(0.0, 0.04);
    let inside = Vec3::new(20.0, 0.0, 10.0);
    let grid = &ringed.world.grid;
    let from = grid.locate(inside, 1.5).unwrap();
    assert!(ringed.ringed(from, Access { time: 0, side: Some(0), objective: false }, ring_floors()));
    let (route, crossing) = plan(&ringed, inside, EAST, 1.0);
    assert!(crossing);
    let route = route.expect("a crossing");
    assert!(route.end().distance_xz(EAST) < 1.0, "{:?}", route.end());
    // Too hurt to bear the whole walk: out of the ring only, east.
    let (route, crossing) = plan(&ringed, inside, EAST, 0.41);
    assert!(crossing);
    let out = route.expect("a way out of the ring").end();
    assert!(out.x > 25.0 && out.x < 28.0, "{out:?}");
    let out = grid.locate(out, 0.6).unwrap();
    assert!(ringed.allowed(out, 0, Some(0), false));
    // Too hurt even for that: it stays, as before.
    assert!(plan(&ringed, inside, EAST, 0.26).0.is_none());
    // Off the patch the field is no ring.
    let west = grid.locate(WEST, 1.5).unwrap();
    assert!(!ringed.ringed(west, Access { time: 0, side: Some(0), objective: false }, ring_floors()));
}

/// [no-way crossing] A patch the weak zone rings on three sides, its fourth (north) a strip of landings the body gave up:
/// no ring by the grid (`ringed`), a ring for the body (`ringed_for`). Too hurt for the whole crossing, it walks out of
/// the ring only, keeping off those landings, and the walk is told as one its shut landings make; with none shut, no walk
/// (the patch opens north), as before.
#[test]
fn a_weak_body_walks_out_of_a_ring_its_shut_landings_close() {
    let world = field_with(|map| {
        map.zones.push(zone("west", 0.04, (16.0, 10.0), (1.0, 5.0)));
        map.zones.push(zone("east", 0.04, (24.0, 10.0), (1.0, 5.0)));
        map.zones.push(zone("south", 0.04, (20.0, 6.0), (5.0, 1.0)));
    });
    let three = Tactics::new(world, 1.0);
    let grid = &three.world.grid;
    let inside = Vec3::new(20.0, 0.0, 10.0);
    let from = grid.locate(inside, 1.5).unwrap();
    assert!(!three.ringed(from, Access { time: 0, side: Some(0), objective: false }, ring_floors()), "open north");
    let mut strip = Vec::new();
    for i in 0..=48 {
        for z in [13.5, 13.75, 14.0] {
            strip.push(super::super::stuck::Shut::jump(Vec3::new(14.0 + i as f32 * 0.25, 0.0, z)));
        }
    }
    let hard = RouteFilter::shutting_landings(strip);
    assert!(three.ringed_for(from, Access { time: 0, side: Some(0), objective: false }, ring_floors(), |n| hard.hard_open(grid, n)), "ringed for the body");
    let goal = grid.locate(EAST, 1.5).unwrap();
    let weak = fixture(0.41);
    let mut iters = usize::MAX;
    let crossed = start(&three, from, goal, Access { time: 0, side: Some(0), objective: false }, &fixture(1.0), &hard, &mut iters)
        .ok()
        .flatten()
        .expect("the crossing over the ring");
    let before = past_shuts::counts()[past_shuts::RING_WALK];
    let (route, crossing, _, line) = choose(&three, from, None, Some(crossed.clone()), &weak, Access { time: 0, side: Some(0), objective: false }, &hard);
    let out = route.expect("a walk out of the ring");
    assert!(crossing);
    assert!(line.is_some_and(|l| l.contains("a ring its shut landings close")));
    assert_eq!(past_shuts::counts()[past_shuts::RING_WALK], before + 1);
    let shut = hard.landings();
    assert!(
        out.points().iter().all(|w| !shut.iter().any(|s| s.covers(w.at))),
        "the walk keeps off the landings it gave up"
    );
    // No landing shut: the grid's ring alone, which the open north is not: no walk, as before.
    let (route, _, _, _) = choose(&three, from, None, Some(crossed), &weak, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(route.is_none());
}

#[test]
fn escape_borne_skips_duplicate_escape_when_landings_unchanged() {
    let world = field_with(|map| {
        map.zones.push(zone("harsh", 0.50, (30.0, 20.0), (12.0, 12.0)));
    });
    let tactics = Tactics::new(world, 1.0);
    let from = tactics.world.grid.locate(Vec3::new(30.0, 0.0, 20.0), 1.5).unwrap();
    // Low-health body where the kept escape does not leave give_up_left, triggering the fallback path.
    let low = fixture(0.30);
    let before = path::searches().searches;
    let (route_open, line_open) = escape_borne(&tactics, from, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open(), &low, &GivenUp::default());
    let searches_open = path::searches().searches - before;
    assert!(route_open.is_some());
    assert!(line_open.is_none());
    assert_eq!(searches_open, 1, "open filter must not re-run identical escape_way: {searches_open}");

    // Filter whose only shut landing is Refused (unchanged by landings_opened) also runs once.
    let refused = RouteFilter::shutting_landings(vec![super::super::stuck::Shut {
        kind: super::super::stuck::ShutKind::Refused,
        landing: Vec3::new(5.0, 0.0, 5.0),
        lasts: super::super::stuck::Lasts::Until(u32::MAX),
    }]);
    let before = path::searches().searches;
    let (route_refused, _) = escape_borne(&tactics, from, None, Access { time: 0, side: Some(0), objective: false }, &refused, &low, &GivenUp::default());
    let searches_refused = path::searches().searches - before;
    assert!(route_refused.is_some());
    assert_eq!(searches_refused, 1, "unchanged Refused-only filter must not re-run escape_way");
}

/// [slid step] The way out of a zone keeps off the walk steps the body gave up: out by another side, though that is farther. With every step
/// out given up it goes over them, as before: it never stands in the zone for want of a way. Nor does it go the long way through a zone that
/// hurts so much that the way does not leave the body its give-up.
#[test]
fn a_way_out_keeps_off_the_steps_given_up_while_there_is_another() {
    let field = |per_s: f32| Tactics::new(field_with(|map| map.zones.push(zone("fire", per_s, (30.0, 20.0), (6.0, 6.0)))), 1.0);
    let (tactics, harsh) = (field(0.02), field(0.4));
    let grid = &tactics.world.grid;
    let body = fixture(1.0);
    let from = grid.locate(Vec3::new(33.5, 0.0, 20.0), 1.5).unwrap();
    let out_of = |tactics: &Tactics, walks: Option<Vec<(NodeId, NodeId)>>| {
        let given_up = GivenUp { spent: Vec::new(), walks: walks.map(|steps| Arc::new(ShutWalks::shut_walks_of(steps))) };
        escape_borne(tactics, from, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open(), &body, &given_up).0.expect("a way out")
    };
    let out = |walks: Option<Vec<(NodeId, NodeId)>>| out_of(&tactics, walks);
    let near = out(None);
    assert!(near.points().iter().any(|p| p.at.x > 35.0), "out by the near side: {:?}", near.points());
    // Every step over the line x = 35, eastward: the near side.
    let steps = |over: &dyn Fn(Vec3, Vec3) -> bool| -> Vec<(NodeId, NodeId)> {
        let floors: Vec<NodeId> = grid.floors_in([20.0, 10.0, 40.0, 30.0]).collect();
        let links = |a: NodeId| grid.links(a).map(move |(b, _)| (a, b));
        floors.into_iter().flat_map(links).filter(|&(a, b)| over(grid.position(a), grid.position(b))).collect()
    };
    let round = out(Some(steps(&|a, b| a.x <= 35.0 && b.x > 35.0)));
    assert!(round.points().iter().all(|p| p.at.x <= 35.1), "not over them: {:?}", round.points());
    assert!(round.length() > near.length());
    let cost = |route: &Route| hurt(&harsh, route, 0.0, route.length(), body.armour());
    assert!(body.leaves(cost(&near)) && !body.leaves(cost(&round)), "the near side is borne there, the way round is not");
    let over = out_of(&harsh, Some(steps(&|a, b| a.x <= 35.0 && b.x > 35.0)));
    assert!((over.length() - near.length()).abs() < 0.01, "over the steps: {:?}", over.points());
    let from_at = grid.position(from);
    let shut_in = out(Some(steps(&|a, b| a.distance_xz(from_at) <= 1.0 && b.distance_xz(from_at) > 1.0)));
    assert!((shut_in.length() - near.length()).abs() < 0.01, "no other way: over them");
}

/// Fix 4: `crossing::choose` enforces `START_HEALTH` when entering from a dry floor, but
/// skips `START_HEALTH` when `from` is already inside a fixed zone (still enforcing `body.bears`).
#[test]
fn choose_skips_start_health_when_already_inside_fixed_zone() {
    let weak = tactics(0.04, 0.0);
    let grid = &weak.world.grid;
    let dry_from = grid.locate(Vec3::new(36.25, 0.0, 32.5), 1.5).unwrap();
    let in_zone_from = grid.locate(Vec3::new(38.0, 0.0, 32.5), 1.5).unwrap();
    let goal = grid.locate(Vec3::new(39.5, 0.0, 32.5), 1.5).unwrap();
    assert!(!weak.hazards.only_fixed_at(dry_from));
    assert!(weak.hazards.only_fixed_at(in_zone_from));

    let below_start = fixture(START_HEALTH - 0.05);
    let mut iters = usize::MAX;
    let dry_route = start(&weak, dry_from, goal, Access { time: 0, side: Some(0), objective: false }, &fixture(1.0), &RouteFilter::open(), &mut iters)
        .ok()
        .flatten()
        .expect("route from dry edge");
    let (dry_chosen, _, _, _) = choose(&weak, dry_from, None, Some(dry_route), &below_start, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(dry_chosen.is_none(), "dry-floor entry under START_HEALTH must still be refused");

    let mut iters = usize::MAX;
    let in_zone_route = start(&weak, in_zone_from, goal, Access { time: 0, side: Some(0), objective: false }, &fixture(1.0), &RouteFilter::open(), &mut iters)
        .ok()
        .flatten()
        .expect("short route inside zone");
    let (in_chosen, in_crossed, _, _) =
        choose(&weak, in_zone_from, None, Some(in_zone_route.clone()), &below_start, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(in_chosen.is_some() && in_crossed, "in-zone borne finish must not be blocked by START_HEALTH");

    // Still refuses when `body.bears(cost)` fails (e.g. health below `left = 0.40`).
    let too_low = fixture(0.35);
    let (low_chosen, _, _, _) = choose(&weak, in_zone_from, None, Some(in_zone_route), &too_low, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(low_chosen.is_none(), "in-zone crossing must still respect body.bears");
}

/// Fix 7: `Collect` battery crossings (`CrossBody::battery_hurt = Some(...)`) route around an
/// intense core via the low-intensity fringe and price using intensity-weighted `hurt_for`,
/// while general non-battery crossings (`battery_hurt = None`) keep exact unweighted search
/// and `|_| 1.0` `crossing::hurt`.
#[test]
fn battery_crossing_uses_intensity_weighted_route_and_cost_while_general_keeps_raw_hurt() {
    let world = field_with(|map| {
        // Radial linear-falloff radiation cylinder centered at (40, 32) with radius 10 m.
        // Core hits 0.36/s (`intensity = 1.0`), outer fringe at r=8.5 m hits ~0.054/s (`intensity = 0.15`).
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "rad_falloff".into(),
            team: -1,
            position: Vec3::new(40.0, 0.0, 32.0),
            protection: None,
            damage_type: "fire".into(),
            damage: Some(mapdata::Damage {
                max_hit: 0.18,
                parts: 2,
                continuous: true,
                hit_curve: vec![(0.0, 1.0), (1.0, 0.0)],
                ..mapdata::Damage::default()
            }),
            shapes: vec![Shape {
                kind: ShapeKind::Cylinder,
                center: Vec3::new(40.0, 1.0, 32.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(10.0, 2.0, 10.0),
            }],
        });
    });
    let tactics = Tactics::new(world, 1.0);
    let grid = &tactics.world.grid;
    // Dry entry on the west fringe to a goal on the east fringe; straight line cuts through the core.
    let from = grid.locate(Vec3::new(28.0, 0.0, 32.0), 1.5).unwrap();
    let to = grid.locate(Vec3::new(48.5, 0.0, 32.0), 1.5).unwrap();
    let rule = super::super::hazards::HurtTest {
        floors: super::super::hazards::HurtFloors::Margin,
        by_intensity: true,
    };
    let general_body = fixture(1.0);
    let battery_body = fixture(1.0).with_battery_hurt(rule);

    // General crossing (`battery_hurt = None`): unweighted search through the core, priced at `|_| 1.0`.
    let mut iters = usize::MAX;
    let gen_route = start(&tactics, from, to, Access { time: 0, side: Some(0), objective: false }, &general_body, &RouteFilter::open(), &mut iters)
        .ok()
        .flatten()
        .expect("general route");
    let raw_cost = hurt(&tactics, &gen_route, 0.0, gen_route.length(), None);
    assert_eq!(
        hurt_for(&tactics, &gen_route, 0.0, gen_route.length(), &general_body),
        raw_cost,
        "non-battery hurt_for must stay bit-for-bit identical to crossing::hurt"
    );
    let (gen_chosen, _, _, _) = choose(&tactics, from, None, Some(gen_route.clone()), &general_body, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(gen_chosen.is_none(), "general raw-priced route through core ({raw_cost:?}) must be refused");

    // Battery crossing (`battery_hurt = Some(rule)`): dose-weighted search arcs along the cheap fringe
    // and intensity-weighted `hurt_for` admits it.
    let mut iters = usize::MAX;
    let bat_route = start(&tactics, from, to, Access { time: 0, side: Some(0), objective: false }, &battery_body, &RouteFilter::open(), &mut iters)
        .ok()
        .flatten()
        .expect("battery fringe route");
    let bat_cost = hurt_for(&tactics, &bat_route, 0.0, bat_route.length(), &battery_body);
    assert!(
        bat_cost.body < raw_cost.body * 0.5,
        "battery fringe cost ({:.3}) must be much lower than raw core cost ({:.3})",
        bat_cost.body,
        raw_cost.body
    );
    assert!(
        bat_route.length() > gen_route.length(),
        "battery fringe route ({:.1} m) should arc around the core vs direct ({:.1} m)",
        bat_route.length(),
        gen_route.length()
    );
    let (bat_chosen, bat_crossed, _, _) =
        choose(&tactics, from, None, Some(bat_route.clone()), &battery_body, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open());
    assert!(bat_chosen.is_some() && bat_crossed, "battery crossing must be borne ({bat_cost:?})");
    assert!(still_borne(&tactics, &bat_route, 0.0, &battery_body));
}

/// [commander cost] `Tactics::only_across_fixed` with its walk with the zones on all match shut kept
/// (`Tactics::dry_reach`) answers as it did with both walks made each time (`walked`, its code before): for pairs of
/// regions all over the field, each side and objective, a body that crosses and one that does not; and again after a
/// zone's control changed (a switching zone no longer shuts its floors all match: the kept sets are made again).
#[test]
fn only_across_fixed_with_its_dry_walk_kept_answers_as_both_walks_made() {
    // `Tactics::only_across_fixed` before its first walk was kept: both walks over the regions made each time.
    fn walked(tactics: &Tactics, from: NodeId, to: NodeId, side: Option<i32>, objective: bool, open: impl Fn(NodeId) -> bool) -> bool {
        let regions = tactics.regions();
        let (start, goal) = (regions.of(from), regions.of(to));
        let reach = |pass: &dyn Fn(NodeId) -> bool| {
            let mut seen = vec![false; regions.len()];
            seen[start as usize] = true;
            let mut queue = vec![start];
            while let Some(a) = queue.pop() {
                if a == goal {
                    return true;
                }
                for &(b, _) in regions.out(a) {
                    let middle = regions.middle(b);
                    if !seen[b as usize] && (b == goal || (tactics.spawn_ok(middle, side, objective) && pass(middle))) {
                        seen[b as usize] = true;
                        queue.push(b);
                    }
                }
            }
            false
        };
        let opened = |middle: NodeId| !tactics.hazards.fixed_at(middle) || open(middle);
        if tactics.hazards.fixed_at(to) {
            return open(to) && reach(&opened);
        }
        !reach(&|middle| !tactics.hazards.fixed_at(middle)) && reach(&opened)
    }
    fn check(tactics: &Tactics) -> [usize; 2] {
        let regions = tactics.regions();
        let n = regions.len() as u32;
        let step = (n / 60).max(1) as usize;
        let mut answers = [0; 2];
        for health in [1.0, 0.42] {
            let body = fixture(health);
            let open = |middle| crossable(tactics, middle, &body);
            for side in [None, Some(0), Some(1)] {
                for objective in [false, true] {
                    for a in (0..n).step_by(step) {
                        for b in (0..n).step_by(step) {
                            let (from, to) = (regions.middle(a), regions.middle(b));
                            let kept = tactics.only_across_fixed(from, to, side, objective, open);
                            let made = walked(tactics, from, to, side, objective, open);
                            assert_eq!(kept, made, "regions {a} -> {b}, side {side:?}, objective {objective}, health {health}");
                            answers[usize::from(kept)] += 1;
                        }
                    }
                }
            }
        }
        answers
    }
    for (gap, ring) in [(0.04, 0.0), (0.0, 0.04), (0.04, 0.04), (0.5, 0.04)] {
        let mut tactics = tactics(gap, ring);
        let [no, yes] = check(&tactics);
        assert!(no > 0 && yes > 0, "gap {gap} ring {ring}: both answers asked ({no} no, {yes} yes)");
        for zone in &mut tactics.hazards.zones {
            zone.control = crate::v026g::bots::anomalies::Control::Timer;
        }
        check(&tactics);
    }
}

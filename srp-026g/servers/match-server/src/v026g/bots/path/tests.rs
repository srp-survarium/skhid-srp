use mapdata::WalkGrid;
use mapdata::grid::controlled::PullWalk;
use mapdata::regions::Regions;

use super::floors::{GOAL_REACH_M, GOAL_RISE_M};
use super::planning::{END_SINCE_MARK, FloorTests, LAST_END, finish};
use super::pull::{PULL_WALK_LEG_M, pull, pull_straight, straight_by_places};
use super::unverified_legs::VERIFY_LEGS_AHEAD;
use super::*;

/// [walk lane] A route over a Walk link walked on a side line goes onto that line at the link's foot and walks it to the
/// top, the link recorded for the trace; without the lane it is one straight leg. The floors' distances stay the points'.
#[test]
fn a_route_walks_a_lane_link_on_its_line() {
    use mapdata::grid::controlled::WalkLane;
    let (_, plain) = lane_step_route(false);
    assert_eq!(plain.points().len(), 2, "{:?}", plain.points());
    assert!(plain.lane_walks().is_empty());
    let (grid, laned) = lane_step_route(true);
    assert_eq!(laned.lane_walks().len(), 1, "{:?}", laned.lane_walks());
    let (foot, top, lane) = laned.lane_walks()[0];
    assert_eq!(lane, WalkLane::Plus);
    let (start, end) = lane.line(grid.position(foot), grid.position(top));
    let k = laned.points().iter().position(|p| p.at == start).expect("the line's start");
    assert_eq!(laned.points()[k + 1].at, end, "{:?}", laned.points());
    assert_eq!((laned.points()[k].node, laned.points()[k + 1].node), (foot, top));
    // Its start is 0.1 m across the link from the foot's centre (Plus: +z for a link along +x).
    assert!((start.z - grid.position(foot).z - 0.1).abs() < 1e-4 && start.x == grid.position(foot).x, "{start:?}");
    assert!(laned.floors.windows(2).all(|w| w[0].0 <= w[1].0), "{:?}", laned.floors);
    assert!((laned.floors.last().unwrap().0 - laned.length()).abs() < 1e-3, "{:?} {}", laned.floors.last(), laned.length());
}

/// [slid step] Level 1's step, as its bots were caught there: the route goes over the step's top and 0.1 m aside onto a lane's line, all on the
/// top's floor. The body at the foot, 0.4 to 0.6 m under the top, is found on that short leg and never back; the leg that holds it is the one up
/// the step.
#[test]
fn a_body_under_a_leg_on_the_steps_top_is_held_at_the_leg_up_it() {
    let point = |x: f32, y: f32, z: f32, node| Waypoint { at: Vec3::new(x, y, z), node, jump: None, low: false };
    let mut route = Route::new(vec![
        point(-9.317, 21.38, -56.899, 1),
        point(-8.817, 22.0, -56.399, 2),
        point(-8.888, 22.0, -56.328, 2),
        point(-8.567, 21.9, -56.149, 3),
    ]);
    let (up, foot, top) = (Vec3::new(-9.293, 21.547, -56.265), Vec3::new(-9.206, 21.37, -56.589), Vec3::new(-8.85, 22.0, -56.35));
    route.progress(foot);
    assert_eq!((route.segment(), route.segment_under(foot)), (0, 0));
    for feet in [up, foot] {
        route.progress(feet);
        assert_eq!((route.segment(), route.segment_under(feet)), (1, 0), "{feet:?}");
    }
    assert_eq!(route.segment_under(top), 1, "a body on the top is on the leg it was found on");
    // A leg on to another floor may be the step the body slides off: it stays the one that holds it, however high it starts.
    route.progress(Vec3::new(-8.6, 21.9, -56.167));
    assert_eq!((route.segment(), route.segment_under(foot)), (2, 2));
}

/// [CPU] A search's floor test is asked once a floor and answers as the test does, a floor past the grid each time.
#[test]
fn a_kept_floor_test_asks_each_floor_once_and_answers_as_it() {
    let calls = std::cell::Cell::new(0);
    let allowed = |n: NodeId| {
        calls.set(calls.get() + 1);
        !n.is_multiple_of(3)
    };
    let tested = FloorTests::new(100);
    let kept = tested.kept(&allowed);
    for _ in 0..3 {
        for n in 0..140 {
            assert_eq!(kept(n), !n.is_multiple_of(3), "floor {n}");
        }
    }
    // The table holds 128 floors (100 rounded up to whole words): those once each, the 12 past it each time.
    assert_eq!(calls.get(), 128 + 12 * 3);
}

/// [CPU] A sliced search with its floor test kept ([`plan_start`], [`Planning::resume`]) gives the route the grid's
/// search gives with the test asked at every link, and asks each floor at most once.
#[test]
fn a_sliced_search_with_its_floor_test_kept_is_the_plain_search() {
    let world = crate::v026g::bots::tactics::tests::field();
    let grid = &world.grid;
    let regions = Regions::build(grid, None);
    // A strip shut across the field's open half, with a gap: the way bends through it.
    let shut = |n: NodeId| {
        let at = grid.position(n);
        (55.0..57.0).contains(&at.x) && at.z > 4.0
    };
    let asked = std::cell::RefCell::new(std::collections::HashMap::<NodeId, u32>::new());
    let allowed = |n: NodeId| {
        *asked.borrow_mut().entry(n).or_default() += 1;
        !shut(n)
    };
    let (from, to) = (grid.locate(Vec3::new(5.0, 0.0, 10.0), 1.0).unwrap(), grid.locate(Vec3::new(75.0, 0.0, 12.0), 1.0).unwrap());
    // Sliced: 200 floors a slice.
    let mut iters = 200;
    let hot = mapdata::grid::HotIndex::for_grid(grid);
    let ground = Ground { grid, regions: &regions, hot: &hot };
    let mut sliced = plan_start(ground, from, to, allowed, |_| true, Limits::FULL, &mut iters);
    let mut slices = 1;
    let route = loop {
        match sliced {
            Ok(route) => break route,
            Err(mut planning) => {
                let mut iters = 200;
                match planning.resume(ground, allowed, |_| true, &|_| 1.0, &mut iters) {
                    Some(route) => break route,
                    None => sliced = Err(planning),
                }
                slices += 1;
            }
        }
    }
    .expect("a way through the gap");
    assert!(slices > 2, "{slices} slices");
    // Each floor asked once by the search; the start of the search and the pull ask their own few again.
    let most = asked.borrow().values().copied().max().unwrap();
    assert!(most <= 3, "a floor asked {most} times");
    // The grid's search with the test asked at every link, pulled the same way.
    let plain = |n: NodeId| !shut(n);
    let mut search = regions.start_route_search_reaching(grid, from, to, plain, |_| true, usize::MAX, mapdata::Reach::FULL).ok().unwrap();
    let mut all = usize::MAX;
    let (found, _) = search.step(&regions, grid, plain, |_| true, |_| 1.0, &mut all).unwrap();
    let reference = finish(grid, found, plain, None, None).unwrap();
    assert_eq!(format!("{:?}", route.points), format!("{:?}", reference.points));
}

/// [face] A low leg past a riser's top is not crouched for before the climb: the riser is climbed standing; from its top on
/// the low leg is crouched for as before.
#[test]
fn a_low_leg_past_a_riser_is_crouched_for_from_its_top() {
    let wp = |z: f32, y: f32, low: bool| Waypoint { at: Vec3::new(20.8, y, z), node: 0, jump: None, low };
    let points = vec![wp(-20.0, 20.94, false), wp(-17.54, 20.94, false), wp(-17.04, 22.02, false), wp(-16.5, 22.02, true)];
    let plain = Route::new(points.clone());
    assert!(plain.low_ahead(2.0, 1.0), "with no riser the low leg 0.96 m on is crouched for");
    let route = Route::new(points).with_riser(RiserUp {
        top: Vec3::new(20.8, 22.02, -17.04),
        take_off: Vec3::new(20.8, 20.94, -17.54),
        press: RiserPress::NoPress,
    });
    assert!(!route.low_ahead(2.0, 1.0), "before the climb");
    assert!(!route.low_ahead(2.6, 1.0), "on the climb's leg");
    assert!(route.low_ahead(3.0, 1.0), "on its top");
}

/// [A386] A gap or rim link's press reaches the route as the grid flew it: the short jump at the cap or slow from a stand,
/// the sprint with its walking press for a refused sprint, the share kept; a walk-off is no press.
#[test]
fn a_links_press_reaches_the_route_as_flown() {
    use mapdata::grid::gap::Takeoff;
    use mapdata::{PressLead, Share};
    let link = |press: Takeoff, walk: Option<(PressLead, Share)>| mapdata::OffLink {
        from: 0,
        to: 1,
        kind: LinkKind::GapJump,
        press,
        share: Share::landed(11),
        walk,
        aim: mapdata::grid::Aim::STRAIGHT,
        way: None,
    };
    let lead = PressLead::from_metres(0.9);
    assert_eq!(
        Leap::of_link(&link(Takeoff::Press(lead), None)),
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share: Share::landed(11), aim: PressAim::STRAIGHT, way: None }))
    );
    assert_eq!(
        Leap::of_link(&link(Takeoff::Slow { lead, steps: 2 }, None)),
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Slow(2), share: Share::landed(11), aim: PressAim::STRAIGHT, way: None }))
    );
    let walk = PressLead::from_metres(1.2);
    assert_eq!(
        Leap::of_link(&link(Takeoff::Sprint(lead), Some((walk, Share::landed(4))))),
        Some(Leap::SprintGap(SprintPress {
            lead,
            share: Share::landed(11),
            walk: Some(GapPress { lead: walk, walk: WalkPress::Cap, share: Share::landed(4), aim: PressAim::STRAIGHT, way: None }),
            aim: PressAim::STRAIGHT,
            after: AfterLanding::LetGo,
            way: None,
        }))
    );
    // [item 10] A held sprint: the same press, the forward key held on after the landing.
    assert!(matches!(
        Leap::of_link(&link(Takeoff::SprintHeld(lead), None)),
        Some(Leap::SprintGap(SprintPress { after: AfterLanding::Held { steps: mapdata::controller::jump::HELD_STEPS }, .. }))
    ));
    assert_eq!(Leap::of_link(&link(Takeoff::WalkOff, None)), None);
    // [A386 R83/R94] The link's aim is its press's, a sprint link's walking press's too (flown aimed by the builder).
    let aim = mapdata::grid::Aim::new(-6, 4).expect("within the record's steps");
    let aimed = |press: Takeoff, walk| mapdata::OffLink { aim, ..link(press, walk) };
    assert_eq!(Leap::of_link(&aimed(Takeoff::Press(lead), None)).map(Leap::aim), Some(aim));
    let sprint = Leap::of_link(&aimed(Takeoff::Sprint(lead), Some((lead, Share::landed(4)))));
    assert_eq!(sprint.map(Leap::aim), Some(aim));
    assert!(matches!(sprint, Some(Leap::SprintGap(SprintPress { walk: Some(walk), .. })) if walk.aim == aim));
    // A riser's flown press (A385 rule (d)).
    assert_eq!(RiserPress::of(None), RiserPress::Unflown);
    assert_eq!(RiserPress::of(Some(mapdata::grid::Riser::NoPress)), RiserPress::NoPress);
    assert_eq!(
        RiserPress::of(Some(mapdata::grid::Riser::Pressed { press: Takeoff::Press(lead), share: Share::landed(7) })),
        RiserPress::Flown(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share: Share::landed(7), aim: PressAim::STRAIGHT, way: None }))
    );
}
use crate::v026g::bots::body::tests::walled;

/// [pull unknown] A flat 20 m by 6 m floor with the pulled legs walked (`WalkGrid::with_pull_walk`) and no clearance table, so
/// every leg is a risky one; a path across it, and the floor at `x`.
fn unverified_world() -> (WalkGrid, impl Fn(f32) -> NodeId) {
    use crate::v026g::bots::body::tests::floor;
    let triangles = floor(0.0, 0.0, 20.0, 6.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 6.0], 0.25, mapdata::Body::default()).with_pull_walk();
    let nodes: Vec<(f32, NodeId)> = (0..80).map(|i| i as f32 * 0.25 + 0.125).filter_map(|x| grid.locate(Vec3::new(x, 0.0, 3.125), 0.2).map(|n| (x, n))).collect();
    (grid, move |x: f32| nodes.iter().min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs())).unwrap().1)
}

/// [pull unknown] A leg whose walk test the budget did not reach ([`PullWalk::Unknown`]) is kept straight and unverified, not
/// pulled back a floor at a time as a failing one is; once its test says the client walks it, it is no longer unverified.
#[test]
fn an_unknown_leg_is_kept_straight_and_verified_later() {
    let (grid, at) = unverified_world();
    let path = || grid.path(at(1.0), at(19.0)).unwrap();
    let kept = pull_straight(&grid, path(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let failed = pull_straight(&grid, path(), |_| true, &|_, _| false, &|_, _| PullWalk::Fails, &|_, _| false, &|| {});
    assert!(kept.points.len() <= 4, "a long leg shortened to its walk length, then straight: {:?}", kept.points);
    assert!(!kept.unverified.is_empty(), "its legs wait for their test");
    assert!(failed.points.len() > 3 * kept.points.len(), "a failing leg is pulled back a floor at a time: {} vs {}", failed.points.len(), kept.points.len());
    assert!(failed.unverified.is_empty());
    let mut route = kept.clone();
    assert_eq!(route.verify_ahead(&mut |_, _| PullWalk::Walks), LegCheck::Clear);
    assert!(route.unverified.iter().all(|leg| leg.to > route.segment() + VERIFY_LEGS_AHEAD), "the legs ahead are verified: {:?}", route.unverified);
    assert_eq!(route.points.len(), kept.points.len(), "a verified leg changes nothing");
    // One the budget still does not reach waits.
    let mut waiting = kept.clone();
    assert_eq!(waiting.verify_ahead(&mut |_, _| PullWalk::Unknown), LegCheck::Clear);
    assert_eq!(waiting.unverified, kept.unverified);
}

/// [pull unknown] A leg kept unverified whose test then fails is the check's answer ([`LegCheck::FailsAhead`]); the plan from there,
/// with the failing verdict known, pulls that leg back as before (level_06 day 4's (62.03, 33.59, 120.24) leg, #2624).
#[test]
fn an_unverified_leg_that_fails_is_pulled_back_once_known() {
    let (grid, at) = unverified_world();
    let path = || grid.path(at(1.0), at(19.0)).unwrap();
    let mut route = pull_straight(&grid, path(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let first = route.unverified[0];
    let bad = (first.a, first.b);
    match route.verify_ahead(&mut |a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks }) {
        LegCheck::FailsUnderBody { from, to, .. } => {
            assert_eq!(first.to, 1, "the body is on the first leg only");
            assert_eq!((from, to), (route.points[0].at, route.points[1].at));
        }
        LegCheck::FailsAhead { from, to, start, .. } => {
            assert!(first.to > 1);
            assert_eq!(start, first.to - 1);
            assert_eq!((from, to), (route.points[first.to - 1].at, route.points[first.to].at));
        }
        LegCheck::Clear => panic!("the failing leg is the answer"),
    }
    // Planned again with the verdict known: that straight leg is not taken.
    let again = pull_straight(&grid, path(), |_| true, &|_, _| false, &|a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks }, &|_, _| false, &|| {});
    assert!(again.points.windows(2).all(|w| (w[0].node, w[1].node) != bad), "{:?}", again.points);
    assert!(again.unverified.is_empty());
}

/// [pull unknown] Every unverified leg of `route` with floors kept ends on its last floor and starts on its first one before
/// that, and its floors in [`Route::leg_paths`] run from its first floor to its last: what [`Route::verify_ahead`] tests and
/// [`Route::relaid_leg`] lays again. A leg with none kept (a piece of a leg a splice cut) still ends on a point of the route.
fn assert_legs_hold(route: &Route) {
    for leg in &route.unverified {
        assert!(leg.to >= 1 && leg.to < route.points.len(), "{leg:?} of {} points", route.points.len());
        if leg.floors.1 == 0 {
            continue;
        }
        assert_eq!(route.points[leg.to].node, leg.b, "{leg:?} ends on its last floor: {:?}", route.points);
        assert!((0..leg.to).any(|k| route.points[k].node == leg.a), "{leg:?} starts on its first floor: {:?}", route.points);
        let (first, count) = (leg.floors.0 as usize, leg.floors.1 as usize);
        let floors = &route.leg_paths[first..first + count];
        assert_eq!((floors[0].0, floors[count - 1].0), (leg.a, leg.b), "{leg:?}");
    }
}

/// [pull unknown] A threat detour spliced into a route ([`Route::spliced`], `threat.rs`) keeps the route's unverified legs before
/// and after the stretch it replaces and adds the detour's own, their floors carried into the new [`Route::leg_paths`], so
/// each is tested before the body walks it and a failing one is laid again in place. The leg the splice cuts keeps its
/// walked piece, tested by its own floors.
#[test]
fn a_spliced_route_keeps_the_unverified_legs() {
    let (grid, at) = unverified_world();
    let unknown = |from: f32, to: f32| pull_straight(&grid, grid.path(at(from), at(to)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let plain = unknown(1.0, 19.0);
    let x0 = plain.points[0].at.x;
    // A detour of the middle stretch, through a floor off the line (the threat's way round), its legs unverified too.
    let side = grid.locate(Vec3::new(10.125, 0.0, 1.125), 0.2).unwrap();
    let back = pull_straight(&grid, grid.path(side, at(14.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let to_side = pull_straight(&grid, grid.path(at(6.0), side).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let mid = to_side.spliced(to_side.length(), to_side.length(), &back);
    assert!(!mid.unverified.is_empty(), "the detour's legs wait for their test: {:?}", mid.points);
    let (s0, s1) = (grid.position(at(6.0)).x - x0, grid.position(at(14.0)).x - x0);
    let spliced = plain.spliced(s0, s1, &mid);
    assert_legs_hold(&spliced);
    let mids: Vec<_> = spliced.unverified.iter().filter(|leg| mid.unverified.iter().any(|m| (m.a, m.b) == (leg.a, leg.b))).copied().collect();
    assert_eq!(mids.len(), mid.unverified.len(), "the detour's legs: {:?}", spliced.unverified);
    assert!(spliced.unverified.len() > mid.unverified.len(), "the route's own legs kept around it: {:?}", spliced.unverified);
    assert!(spliced.unverified.windows(2).all(|w| w[0].to < w[1].to), "in order: {:?}", spliced.unverified);
    // Walking it: every leg is tested, none passed untested.
    let mut route = spliced.clone();
    let mut tested = 0;
    for k in 0..route.points.len() {
        route.progress(route.points[k].at);
        let before = route.unverified.len();
        assert_eq!(route.verify_ahead(&mut |_, _| { tested += 1; PullWalk::Walks }), LegCheck::Clear);
        assert!(before - route.unverified.len() <= tested);
    }
    assert_eq!(tested, spliced.unverified.len(), "each kept leg tested once before it is walked");
    // A failing leg of the detour is laid again in place from its floors.
    let leg = mids[0];
    let relaid = spliced.relaid_leg(leg, &grid, spliced.points[0].at, &|_, _| PullWalk::Walks).expect("laid again from its floors");
    assert_legs_hold(&relaid);
}

/// [pull unknown] A verdict that comes late, with the body already on the leg's risky part: the check says so (`on_leg`), the
/// route ends (the drive stands the body: no step on toward the leg's end), and the plan from the body's own floor starts
/// there and never takes the failing leg's straight line.
#[test]
fn a_late_failing_verdict_plans_again_from_the_body() {
    let (grid, at) = unverified_world();
    let mut route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let first = route.unverified[0];
    assert_eq!(first.to, 1, "the first leg is unverified");
    let (from, to) = (route.points[0].at, route.points[1].at);
    // The body halfway along it.
    let feet = from + (to - from) * 0.5;
    route.progress(feet);
    assert_eq!(route.segment(), 0);
    let bad = (first.a, first.b);
    let check = route.verify_ahead(&mut |a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks });
    assert_eq!(check, LegCheck::FailsUnderBody { from, to, leg: first });
    // From the body's floor, the failing pair's straight leg known: the new route starts under the body, and no leg of it is
    // the failed one (both its floors are behind or under the body now).
    let body = grid.locate(feet, 0.3).unwrap();
    let again = pull_straight(&grid, grid.path(body, at(19.0)).unwrap(), |_| true, &|_, _| false, &|a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks }, &|_, _| false, &|| {});
    assert_eq!(again.points[0].node, body);
    assert!(again.points.windows(2).all(|w| (w[0].node, w[1].node) != bad));
    assert!(again.points[0].at.distance_xz(feet) <= 0.25, "it starts where the body is");
}

/// [pull unknown] A leg failing ahead of the body cuts the route back to that leg's foot: the body keeps the verified legs
/// before it (the route ends at the foot), the unverified legs past it go, and the leg it is on is unchanged.
#[test]
fn a_leg_failing_ahead_cuts_the_route_back_to_its_foot() {
    let (grid, at) = unverified_world();
    let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    // A route of three legs at least, its second leg unverified: walked ahead of the body (on the first).
    let mut route = route;
    let Some(second) = route.unverified.iter().copied().find(|leg| leg.to == 2) else {
        // Every leg of this world is unverified: the second one is.
        panic!("no unverified second leg: {:?}", route.unverified);
    };
    let n = route.points.len();
    assert!(n >= 3, "{:?}", route.points);
    let bad = (second.a, second.b);
    let check = route.verify_ahead(&mut |a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks });
    let LegCheck::FailsAhead { from, to, start, .. } = check else { panic!("ahead: {check:?}") };
    assert_eq!(start, 1);
    assert_eq!((from, to), (route.points[1].at, route.points[2].at));
    let length = route.length();
    route.cut_before(start);
    assert_eq!(route.points.len(), 2, "it ends at the failing leg's foot");
    assert_eq!(route.points[1].at, from);
    assert!(route.length() < length);
    assert!(route.unverified.iter().all(|leg| leg.to < 2), "{:?}", route.unverified);
    assert_eq!(route.segment(), 0, "the body is still on its first leg");
}

/// [pull unknown] A failing unverified leg is laid again in place from the search's own floors of it: the relaid stretch
/// does not take the failing straight line, starts and ends where the leg did, and the route keeps its points after it
/// and the unverified legs after it (moved by the points put in). With no floors kept for the leg, there is no relay.
#[test]
fn a_failing_leg_is_laid_again_in_place_from_its_own_floors() {
    let (grid, at) = unverified_world();
    let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    assert!(route.unverified.len() >= 2, "{:?}", route.unverified);
    let leg = route.unverified[0];
    assert!(leg.floors.1 >= 2, "the leg keeps its floors: {leg:?}");
    let bad = (leg.a, leg.b);
    let relaid = route.relaid_leg(leg, &grid, route.points[0].at, &|_, _| PullWalk::Walks).expect("laid again");
    assert!(relaid.points.windows(2).all(|w| (w[0].node, w[1].node) != bad), "{:?}", relaid.points);
    assert_eq!(relaid.points[0].at, route.points[0].at, "it starts where the leg did");
    assert_eq!(relaid.points.last().unwrap().at, route.points.last().unwrap().at, "the route still ends at its end");
    let put_in = relaid.points.len() - route.points.len();
    assert!(put_in > 0);
    let after: Vec<usize> = route.unverified[1..].iter().map(|l| l.to + put_in).collect();
    let now: Vec<usize> = relaid.unverified.iter().map(|l| l.to).collect();
    assert_eq!(now, after, "the later legs moved by the points put in");
    assert!(relaid.unverified.iter().all(|l| relaid.points[l.to].node == l.b), "each still ends at its floor");
    // No floors kept (a route made before the store, or a leg with none): no relay, the old handling.
    let bare = UnverifiedLeg { floors: (0, 0), ..leg };
    assert!(route.relaid_leg(bare, &grid, route.points[0].at, &|_, _| PullWalk::Walks).is_none());
}

/// [pull unknown] A body more than RELAY_FROM_BODY_M along its failing leg has it laid again from the leg's floor nearest
/// the feet: the relaid stretch starts there, not back at the leg's start.
#[test]
fn a_leg_failing_under_a_body_part_way_along_is_laid_again_from_the_body() {
    let (grid, at) = unverified_world();
    let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let leg = route.unverified[0];
    let (from, to) = (route.points[0].at, route.points[leg.to].at);
    let feet = from + (to - from) * 0.5;
    let relaid = route.relaid_leg(leg, &grid, feet, &|_, _| PullWalk::Walks).expect("laid again");
    assert!(relaid.points[0].at.distance_xz(feet) <= 0.3, "from the body's floor: {:?} vs {feet:?}", relaid.points[0].at);
}

#[test]
fn relaid_leg_with_exhausted_budget_falls_back_without_unverified_loop() {
    let (grid, at) = unverified_world();
    let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    assert!(route.unverified.len() >= 2, "{:?}", route.unverified);
    let leg = route.unverified[0];
    let bad = (leg.a, leg.b);
    // Simulate exhausted poll walk budget right after verify_ahead failed `leg`.
    let relaid = route.relaid_leg(leg, &grid, route.points[0].at, &|_, _| PullWalk::Unknown).expect("falls back to grid corridor");
    assert!(relaid.points.windows(2).all(|w| (w[0].node, w[1].node) != bad), "failing straight leg must be gone");
    assert_eq!(relaid.unverified.len(), route.unverified.len() - 1, "relaid stretch must not emit a new UnverifiedLeg");
    assert_legs_hold(&relaid);
}

#[test]
fn relaid_leg_from_mid_leg_does_not_reemit_remainder_unverified() {
    let (grid, at) = unverified_world();
    let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
    let leg = route.unverified[0];
    let (from, to) = (route.points[0].at, route.points[leg.to].at);
    let feet = from + (to - from) * 0.5;
    let relaid = route.relaid_leg(leg, &grid, feet, &|_, _| PullWalk::Unknown).expect("falls back from body");
    assert!(relaid.points[0].at.distance_xz(feet) <= 0.3, "starts near feet: {:?} vs {feet:?}", relaid.points[0].at);
    let first_node = relaid.points[0].node;
    assert!(
        relaid.points.windows(2).all(|w| (w[0].node, w[1].node) != (first_node, leg.b)),
        "must not re-emit (floors[from], leg.b) as a straight leg"
    );
    assert_eq!(relaid.unverified.len(), route.unverified.len() - 1, "no new unverified leg emitted under body");
    assert_legs_hold(&relaid);
}

/// A path that goes round a low ceiling (a patch of floors a standing body does not fit under) is pulled straight past it, not
/// under it: a leg marked standing crosses no floor without standing room (nav-team's stall s5, Cologne).
#[test]
fn a_pulled_leg_does_not_cut_under_a_low_ceiling_the_path_went_round() {
    use mapdata::{Body, Triangle};
    use crate::v026g::bots::body::tests::floor;
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    // A slab 1.3 m up over x 8-12, z 0-7: room for a crouched body only; the way round is z 7-10.
    triangles.extend(floor(8.0, 0.0, 12.0, 7.0, 1.3));
    let body = Body::client();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, body);
    let at = |x: f32, z: f32| grid.locate(Vec3::new(x, 0.0, z), 0.5).unwrap();
    let under = at(10.0, 3.0);
    assert!(!grid.can_stand(under), "the slab's floor is low: {}", grid.headroom(under));
    // The search kept off the low floors; the pull may take any.
    let path = grid.path_where(at(5.0, 5.0), at(15.0, 5.0), |n| grid.can_stand(n)).unwrap();
    let route = pull(&grid, path, |_| true, None);
    for k in 1..route.points.len() {
        let (from, to) = (route.points[k - 1], route.points[k]);
        let crossed = std::cell::RefCell::new(Vec::new());
        assert!(grid.walks_straight(from.node, to.node, f32::INFINITY, |n| {
            crossed.borrow_mut().push(n);
            true
        }));
        let low = crossed.borrow().iter().any(|&n| !grid.can_stand(n));
        assert!(!low || to.low, "leg {:?} -> {:?} goes under the slab standing", from.at, to.at);
    }
    assert!(route.points.iter().all(|p| !p.low), "the way round has room to stand");
}

/// A Walk link only a crouching body walks ([`mapdata::grid::WalkGait::Crouch`]: the walk check's standing body refused under a
/// low ceiling between two floors that both have standing room, #1770): the route's leg over it is walked crouched
/// ([`Waypoint::low`]), and a line pulled straight crosses such a link only where the path does (nav-team's stalls s5 and
/// s40). The links are marked here as the grid's walk check marks them (`WalkGrid::walk_crouched`).
#[test]
fn a_link_only_a_crouching_body_walks_is_walked_crouched() {
    use crate::v026g::bots::body::tests::floor;
    let triangles = floor(0.0, 0.0, 10.0, 6.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 6.0], 0.25, mapdata::Body::default());
    let at = |x: f32, z: f32| grid.locate(Vec3::new(x, 0.0, z), 0.3).unwrap();
    // Every Walk link crossing x = 5 at z under 4 is crouch-only (a beam over z 0-4 at x 5); round it, z 4-6, is free.
    let crouch = |a: NodeId, b: NodeId| {
        let (pa, pb) = (grid.position(a), grid.position(b));
        (pa.x - 5.0) * (pb.x - 5.0) < 0.0 && pa.z.max(pb.z) < 4.0
    };
    // A path straight under the beam: the leg over it is low; the legs before and after it are not walked crouched for it.
    let path = grid.path(at(2.0, 2.0), at(8.0, 2.0)).unwrap();
    let route = pull_straight(&grid, path, |_| true, &crouch, &|a, b| grid.pull_walk_verdict(a, b), &|_, _| false, &|| {});
    let over = |k: usize| route.points[k - 1].at.x < 5.0 && route.points[k].at.x > 5.0;
    assert!((1..route.points.len()).any(over), "{:?}", route.points);
    for k in 1..route.points.len() {
        assert_eq!(route.points[k].low, over(k), "leg {k}: {:?}", route.points);
    }
    // Without the marks the same path is all standing.
    let path = grid.path(at(2.0, 2.0), at(8.0, 2.0)).unwrap();
    assert!(pull_straight(&grid, path, |_| true, &|_, _| false, &|a, b| grid.pull_walk_verdict(a, b), &|_, _| false, &|| {}).points.iter().all(|p| !p.low));
    // A path round the beam (searched over z 4-6) is not pulled straight under it: no leg crosses a crouch link standing.
    let path = grid.path_where(at(2.0, 3.0), at(8.0, 3.0), |n| (grid.position(n).x - 5.0).abs() > 0.3 || grid.position(n).z > 4.0).unwrap();
    let nodes = path.nodes.clone();
    let route = pull_straight(&grid, path, |_| true, &crouch, &|a, b| grid.pull_walk_verdict(a, b), &|_, _| false, &|| {});
    assert!(nodes.windows(2).all(|w| !crouch(w[0], w[1])), "the search went round");
    for k in 1..route.points.len() {
        let (a, b) = (route.points[k - 1].node, route.points[k].node);
        let crossed = std::cell::RefCell::new(vec![a]);
        assert!(grid.walks_straight(a, b, f32::INFINITY, |n| {
            crossed.borrow_mut().push(n);
            true
        }));
        let under = crossed.borrow().windows(2).any(|w| crouch(w[0], w[1]));
        assert!(!under, "leg {:?} -> {:?} cut under the beam standing", route.points[k - 1].at, route.points[k].at);
    }
}

/// A census on a real map's grid (nav-team's stall s5, Cologne): of the walked legs of random routes that the route does not
/// mark low ([`Waypoint::low`]), how many cross a floor a standing body does not fit under on their straight line, which the
/// motor then walks standing. `SRP_LOWPULL_MAP` (`level_08/day_2`), `SRP_MAPDATA_DIR`, `SRP_A304_BUILT` (the store's built
/// files), `SRP_LOWPULL_AT=x,y,z` (a point whose floor is reported). Ignored; it prints the counts.
#[test]
#[ignore = "needs a map's data (SRP_LOWPULL_MAP, SRP_MAPDATA_DIR)"]
fn pulled_legs_under_low_ceilings_on_a_real_map() {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let (Some(project), Some(dir)) = (var("SRP_LOWPULL_MAP"), crate::v026g::bots::tests::real_maps::dir()) else {
        eprintln!("skipping: SRP_LOWPULL_MAP and SRP_MAPDATA_DIR are needed");
        return;
    };
    let tuning = crate::v026g::bots::tests::bench_tuning();
    let maps = crate::v026g::bots::maps::Maps::configured_for(
        Some(std::path::PathBuf::from(&dir)),
        1,
        1,
        var("SRP_A304_BUILT").map(std::path::PathBuf::from),
        crate::v026g::bots::maps::GridRules::of(&tuning),
        crate::v026g::bots::maps::AtLoad::Build,
    );
    let world = loop {
        match maps.get(&project) {
            crate::v026g::bots::maps::MapState::Ready(base) => break base.world.clone(),
            crate::v026g::bots::maps::MapState::Absent(why) => panic!("{project}: {why}"),
            _ => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    };
    let grid = &*world.grid;
    if let Some(at) = var("SRP_LOWPULL_AT") {
        let v: Vec<f32> = at.split(',').filter_map(|x| x.parse().ok()).collect();
        let feet = Vec3::new(v[0], v[1], v[2]);
        for node in grid.floors_in([feet.x - 0.5, feet.z - 0.5, feet.x + 0.5, feet.z + 0.5]) {
            let p = grid.position(node);
            if (p.y - feet.y).abs() < 1.0 {
                eprintln!("floor {node} at {p:?}: can_stand {} headroom {:.2}", grid.can_stand(node), grid.headroom(node));
            }
        }
    }
    let low_floors = (0..grid.len() as NodeId).filter(|&n| !grid.can_stand(n)).count();
    let mut rng = crate::v026g::bots::rng::Rng::new(7);
    let (mut routes, mut legs, mut standing_legs, mut under_low) = (0u64, 0u64, 0u64, 0u64);
    let mut examples = Vec::new();
    while routes < 20_000 {
        let a = rng.below(grid.len()) as NodeId;
        let b = rng.below(grid.len()) as NodeId;
        if grid.position(a).distance_xz(grid.position(b)) > 40.0 {
            continue;
        }
        let Some(route) = plan(grid, a, b) else { continue };
        routes += 1;
        for k in 1..route.points.len() {
            let (from, to) = (route.points[k - 1], route.points[k]);
            if to.jump.is_some() {
                continue;
            }
            legs += 1;
            if to.low {
                continue;
            }
            standing_legs += 1;
            let crossed = std::cell::RefCell::new(Vec::new());
            grid.walks_straight(from.node, to.node, f32::INFINITY, |n| {
                crossed.borrow_mut().push(n);
                true
            });
            if let Some(&n) = crossed.borrow().iter().find(|&&n| !grid.can_stand(n)) {
                under_low += 1;
                if examples.len() < 10 {
                    examples.push((from.at, to.at, grid.position(n)));
                }
            }
        }
    }
    eprintln!(
        "LOWPULL {project}: {low_floors} of {} floors without standing room; {routes} routes, {legs} walked legs, {standing_legs} not marked low, {under_low} of them crossing a floor without standing room",
        grid.len()
    );
    for (a, b, n) in examples {
        eprintln!("  leg {a:?} -> {b:?} crosses {n:?}");
    }
}

/// A body still on a drop's top past which the drop's landing lies on the ground plane (a walk-off
/// 0.7 m across and 3 m down, Mamayev Kurgan's) is on the drop's own leg, heading for the landing; once down it is on the leg past the landing.
#[test]
fn a_body_on_a_drops_top_is_not_on_the_legs_past_its_landing() {
    let wp = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let route = Route::new(vec![wp(0.0, 3.0, 0.0), wp(5.0, 3.0, 0.0), wp(4.5, 0.0, 0.5), wp(2.5, 0.0, 3.0)]);
    let on = |path: &[Vec3]| {
        let mut route = route.clone();
        for &feet in path {
            route.progress(feet);
        }
        route.segment()
    };
    // Along the top to the edge, a little past the landing on the ground plane, braked back.
    let top = [Vec3::new(2.0, 3.0, 0.0), Vec3::new(4.6, 3.0, 0.3), Vec3::new(4.4, 3.0, 0.62), Vec3::new(4.9, 3.0, 0.05)];
    assert_eq!(on(&top), 1, "landed: on the drop's leg");
    // Down on the landing and on.
    let down = [Vec3::new(2.0, 3.0, 0.0), Vec3::new(4.6, 3.0, 0.3), Vec3::new(4.4, 0.0, 0.62)];
    assert_eq!(on(&down), 2);
}

/// [drop give-ups] The route's own walk-off is within reach from the forecast's reach before its take-off through its leg, and
/// not before or after; a route with no walk-off has none. The level_02 walk-off of fix-builder's diagnostic match:
/// (11.20, 19.40, 37.97) to (9.95, 16.18, 39.22).
#[test]
fn a_walk_off_is_within_from_its_reach_through_its_leg() {
    let wp = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let (take_off, landing) = (Vec3::new(11.20, 19.40, 37.97), Vec3::new(9.95, 16.18, 39.22));
    let mut route = Route::new(vec![wp(16.20, 19.40, 37.97), wp(take_off.x, take_off.y, take_off.z), wp(landing.x, landing.y, landing.z), wp(6.0, 16.18, 39.22)]);
    route.walk_offs = vec![WalkOffRelease { take_off, landing, let_go: LetGo::Standing, crouched: false, line: DropLine::ToLanding }];
    // The take-off is 5 m along: from 4 m on (1 m before it) through its leg (to 5 + 1.77 m), not at 3.9 m nor past the landing.
    assert!(!route.walk_off_within(3.9, 1.0));
    assert!(route.walk_off_within(4.05, 1.0));
    assert!(route.walk_off_within(5.0, 1.0));
    assert!(route.walk_off_within(6.5, 1.0));
    assert!(!route.walk_off_within(7.0, 1.0));
    let mut plain = route.clone();
    plain.walk_offs.clear();
    assert!(!plain.walk_off_within(5.0, 1.0));
    // [fix-lip] Past the landing's flat place with the take-off within reach behind (a body just over the edge, measured on the
    // next leg): still the route's drop; not with the take-off out of reach behind.
    assert!(route.walk_off_within(6.9, 2.0));
    assert!(!route.walk_off_within(7.5, 2.0));
    assert!(route.walk_off_behind(6.9, 2.0) && route.walk_off_behind(5.5, 1.0) && !route.walk_off_behind(4.5, 1.0));
}

/// [drop give-ups] A stop forecast is the route's walk-off only while it keeps to the route's line until it is down: walked on
/// along the line over the take-off it is, side-stepped off the line before its fall it is not, and with no walk-off ahead
/// nothing is. The route: along +x to the take-off (11.20, 19.40, 37.97), down to (9.95, 16.18, 39.22).
#[test]
fn a_forecast_is_the_walk_offs_only_on_the_routes_line() {
    let wp = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let (take_off, landing) = (Vec3::new(11.20, 19.40, 37.97), Vec3::new(9.95, 16.18, 39.22));
    let mut route = Route::new(vec![wp(16.20, 19.40, 37.97), wp(take_off.x, take_off.y, take_off.z), wp(landing.x, landing.y, landing.z), wp(6.0, 16.18, 39.22)]);
    route.walk_offs = vec![WalkOffRelease { take_off, landing, let_go: LetGo::Standing, crouched: false, line: DropLine::ToLanding }];
    let up = |x: f32, z: f32| Vec3::new(x, 19.40, z);
    // From 1.6 m before the take-off: on along the line, over it and down the leg.
    let on = [up(12.80, 37.97), up(12.30, 37.97), up(11.80, 37.98), up(11.30, 38.00), Vec3::new(10.90, 18.90, 38.25), Vec3::new(10.60, 17.80, 38.55)];
    assert!(route.walk_off_path_on_line(3.4, 2.05, &on, 0.3));
    // The same start, stepped off to the side (+z) before the take-off: 0.45 m off the line while still up.
    let side = [up(12.80, 37.97), up(12.60, 38.17), up(12.40, 38.42), Vec3::new(12.30, 18.20, 38.60)];
    assert!(!route.walk_off_path_on_line(3.4, 2.05, &side, 0.3));
    // Out of reach of the take-off: not the drop's.
    assert!(!route.walk_off_path_on_line(1.0, 2.05, &on, 0.3));
    let mut plain = route.clone();
    plain.walk_offs.clear();
    assert!(!plain.walk_off_path_on_line(3.4, 2.05, &on, 0.3));
}

#[test]
fn a_stretch_of_a_route_is_replaced_by_a_detour_and_the_rest_is_kept() {
    let wp = |x: f32, z: f32| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let plain = Route::new(vec![wp(0.0, 0.0), wp(30.0, 0.0), wp(60.0, 0.0), wp(90.0, 0.0)]);
    // The stretch 20-70 m goes round by z = 10.
    let mid = Route::new(vec![wp(20.0, 0.0), wp(30.0, 10.0), wp(60.0, 10.0), wp(70.0, 0.0)]);
    let round = plain.spliced(20.0, 70.0, &mid);
    let xs: Vec<(f32, f32)> = round.points().iter().map(|p| (p.at.x, p.at.z)).collect();
    assert_eq!(
        xs,
        vec![(0.0, 0.0), (20.0, 0.0), (30.0, 10.0), (60.0, 10.0), (70.0, 0.0), (90.0, 0.0)]
    );
    // 20 m, the detour's own length, 20 m.
    assert!((round.length() - (20.0 + mid.length() + 20.0)).abs() < 0.01, "{}", round.length());
    assert!(round.floors.windows(2).all(|w| w[0].0 <= w[1].0), "{:?}", round.floors);
    // No corner at the cut: the first corner after it is kept.
    let whole = plain.spliced(0.0, 90.0, &Route::new(vec![wp(0.0, 0.0), wp(90.0, 5.0)]));
    assert_eq!(whole.points().len(), 2);
}

#[test]
fn a_rest_point_on_a_lip_is_moved_inward_to_a_floor_off_the_edge() {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::Body;
    // A 20 m deck at height 5 over a ground 5 m lower: a drop along x = 10.
    let mut tris = floor(0.0, 0.0, 10.0, 10.0, 5.0).to_vec();
    tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.0));
    let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    // On the lip (0.1 m from the edge): moved inward (west), to a floor that is not a lip and not near one.
    let on_edge = Vec3::new(9.9, 5.0, 5.0);
    let moved = off_lip(&grid, on_edge).expect("a lip");
    assert!(moved.x < on_edge.x - 0.4 && moved.x > on_edge.x - REST_SHIFT_M - 0.01, "{moved:?}");
    let node = grid.locate(moved, 0.3).unwrap();
    assert!(!grid.is_lip(node) && !grid.near_lip(node));
    // Well inside the deck, or on the ground below: left as it is.
    assert_eq!(off_lip(&grid, Vec3::new(5.0, 5.0, 5.0)), None);
    assert_eq!(off_lip(&grid, Vec3::new(15.0, 0.0, 5.0)), None);
}

/// The planner marks the drops a sprint carries over the harmless fall. A 4 m ledge over a strip 3.8 m wide with a pit beyond
/// it: the grid's ways down off the deck are walk-offs (S5c), made only where the client lands on one level at every walk-off
/// speed, a sprint's included (`gap::WALK_OFF_SPEEDS`): the route's drop lands on the strip and is safe at a sprint (a plain
/// 4 m Drop whose sprint flight cleared the strip was unsafe). A 3 m ledge is safe, and a route made by hand (no grid) has every
/// drop unsafe.
#[test]
fn a_walk_off_over_a_strip_is_safe_at_a_sprint_and_a_drop_on_a_route_by_hand_is_not() {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::Body;
    let route_over = |deck: f32, strip: Option<f32>| {
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, deck).to_vec();
        match strip {
            Some(pit) => {
                tris.extend(floor(10.0, 0.0, 13.8, 10.0, 0.0));
                tris.extend(floor(13.8, 0.0, 24.0, 10.0, pit));
            }
            None => tris.extend(floor(10.0, 0.0, 24.0, 10.0, 0.0)),
        }
        let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 24.0, 10.0], 0.25, Body::default());
        let from = grid.locate(Vec3::new(5.0, deck, 5.0), 0.3).unwrap();
        let to = grid.locate(Vec3::new(11.5, 0.0, 5.0), 0.3).unwrap();
        plan(&grid, from, to).expect("a way down")
    };
    let strip = route_over(4.0, Some(-3.5));
    let ledge = route_over(3.0, None);
    assert!(!strip.drop_landings(0.0, 10.0).is_empty() && !ledge.drop_landings(0.0, 10.0).is_empty());
    assert!(strip.drop_landings(0.0, 10.0).iter().all(|p| p.x < 13.8 && p.y > -0.1), "{:?}", strip.drop_landings(0.0, 10.0));
    assert!(!strip.sprint_unsafe_drop(0.0, 10.0), "the walk-off lands on the strip at a sprint too");
    assert!(!ledge.sprint_unsafe_drop(0.0, 10.0), "a 3 m ledge is harmless at a sprint");
    let by_hand = Route::new(ledge.points().to_vec());
    assert!(by_hand.sprint_unsafe_drop(0.0, 10.0), "none known: unsafe");
}

/// A descent by walk links (stairs of 0.5 m steps, 2 m down in 16 m) has no drop at all.
/// A 3 m ledge in the same place is a drop with a record. The routes made from another one keep
/// the record.
#[test]
fn a_descent_by_walk_links_is_no_drop_and_a_record_survives_a_splice() {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::Body;
    let stairs = || {
        let mut tris = Vec::new();
        for (k, h) in [2.0, 1.5, 1.0, 0.5].into_iter().enumerate() {
            tris.extend(floor(4.0 * k as f32, 0.0, 4.0 * (k as f32 + 1.0), 10.0, h));
        }
        tris.extend(floor(16.0, 0.0, 24.0, 10.0, 0.0));
        tris
    };
    let route_of = |tris: &[mapdata::Triangle], from: Vec3, to: Vec3| {
        let grid = mapdata::WalkGrid::build(tris, [0.0, 0.0, 24.0, 10.0], 0.25, Body::default());
        let a = grid.locate(from, 0.3).unwrap();
        let b = grid.locate(to, 0.3).unwrap();
        plan(&grid, a, b).expect("a way down")
    };
    let walked = route_of(&stairs(), Vec3::new(2.0, 2.0, 5.0), Vec3::new(20.0, 0.0, 5.0));
    // By the links the stairs have no drop at all.
    assert!(walked.drop_landings(0.0, 30.0).is_empty());
    assert_eq!(walked.drop_record(0.0, 30.0), DropRecord::None);
    // A ledge: a drop with a record, kept over a splice by a detour.
    let mut ledge = floor(0.0, 0.0, 10.0, 10.0, 3.0).to_vec();
    ledge.extend(floor(10.0, 0.0, 24.0, 10.0, 0.0));
    let drop = route_of(&ledge, Vec3::new(5.0, 3.0, 5.0), Vec3::new(20.0, 0.0, 5.0));
    assert_eq!(drop.drop_record(0.0, 30.0), DropRecord::Safe);
    let detour = Route::new(vec![
        Waypoint { at: Vec3::new(1.0, 3.0, 5.0), node: 0, jump: None, low: false },
        Waypoint { at: Vec3::new(2.0, 3.0, 6.0), node: 0, jump: None, low: false },
        Waypoint { at: Vec3::new(3.0, 3.0, 5.0), node: 0, jump: None, low: false },
    ]);
    let spliced = drop.spliced(1.0, 3.0, &detour);
    assert_eq!(spliced.drop_record(0.0, 30.0), DropRecord::Safe, "the record survives a splice");
}

/// A Drop link of the planner under a lip's height (the client's step is 0.8 m, a lip 1.0) is a drop by the links.
#[test]
fn a_drop_link_under_a_lips_height_is_a_drop_by_the_links_only() {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::Body;
    let route_over = |deck: f32| {
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, deck).to_vec();
        tris.extend(floor(10.0, 0.0, 24.0, 10.0, 0.0));
        let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 24.0, 10.0], 0.25, Body::client());
        let from = grid.locate(Vec3::new(5.0, deck, 5.0), 0.3).unwrap();
        let to = grid.locate(Vec3::new(20.0, 0.0, 5.0), 0.3).unwrap();
        plan(&grid, from, to).expect("a way down")
    };
    let shallow = route_over(0.9);
    assert_eq!(shallow.drop_landings(0.0, 30.0).len(), 1, "a Drop link");
    assert!(shallow.next_drop(0.0, 30.0).is_some());
    let at = shallow.next_drop_edge_along(0.0, 30.0).expect("its edge");
    assert!(shallow.left_drop_edge(at - 0.1, at + 0.1));
    let deep = route_over(3.0);
    assert_eq!(deep.drop_landings(0.0, 30.0).len(), 1);
}

#[test]
fn a_body_on_no_floor_plans_from_the_floor_it_drops_to_within_five_metres() {
    let grid = walled();
    let feet = Vec3::new(10.0, 3.0, 10.0);
    // 3 m over the floor: `locate` sees floors 2.5 m under the feet at most.
    assert!(grid.locate(feet, 1.5).is_none());
    let from = stranded_floor(&grid, feet).expect("a floor 3 m under");
    assert!(grid.position(from).y.abs() < 0.2 && grid.position(from).distance_xz(feet) < 0.3);
    // 5.5 m up the drop would hurt (`docs/notes/fall_damage.md`): no start. Nor from under the floor.
    assert!(stranded_floor(&grid, Vec3::new(10.0, 5.5, 10.0)).is_none());
    assert!(stranded_floor(&grid, Vec3::new(10.0, -1.0, 10.0)).is_none());
    let to = grid.locate(Vec3::new(30.0, 0.0, 10.0), 1.0).unwrap();
    let mut route = plan(&grid, from, to).unwrap().starting_at_stand(feet);
    assert_eq!(route.points()[0].at, feet);
    assert!(route.floors.windows(2).all(|w| w[0].0 <= w[1].0), "{:?}", route.floors);
    // The body on its stand is on the route, and so is it on the floor it landed on, half a metre on.
    let (s, off) = route.progress(feet);
    assert!(s < 0.01 && off < 0.01, "{s} {off}");
    let (_, off) = route.progress(Vec3::new(10.5, 0.0, 10.0));
    assert!(off < 1.0, "{off}");
}

#[test]
fn stranded_route_allows_walking_segment_one_but_keeps_real_drop_bounds() {
    let wp = |x, y, z| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
    let base = Route::new(vec![
        wp(10.0, 0.0, 10.0),
        wp(14.0, 0.0, 10.0),
        wp(16.0, -2.0, 10.0),
        wp(20.0, -2.0, 10.0),
    ]);
    assert!(!base.is_stranded());
    let stand = Vec3::new(10.0, 3.0, 10.0);
    let mut stranded = base.starting_at_stand(stand);
    assert!(stranded.is_stranded());

    // Walking 1.0 m along segment 1 at prop height (3.0 m) stays on the route so the bot can
    // walk to the prop edge and drop down.
    let (s, off) = stranded.progress(Vec3::new(11.0, 3.0, 10.0));
    assert!(off < 0.05 && (s - 1.0).abs() < 0.05, "s={s} off={off}");

    // Real drops at k >= 2 keep the [past_drop] bound intact: once on segment 3 (past the real
    // 2.0 m drop into y = -2.0), a body still 2.0 m above the landing floor is off the route.
    let (_, off_floor) = stranded.progress(Vec3::new(16.5, -2.0, 10.0));
    assert!(off_floor < 0.05, "on landing floor: {off_floor}");
    let (_, off_high_past_drop) = stranded.progress_readonly(Vec3::new(16.5, 0.0, 10.0));
    assert!(off_high_past_drop.is_infinite(), "above real drop landing: {off_high_past_drop}");

    // Non-stranded routes with a real drop at k = 1 still reject staying above the drop on segment 1:
    // from segment 0, segment 1 is skipped (projecting only onto segment 0 with off ~ 0.9 m), and
    // once on segment 1 it is infinitely off.
    let mut non_stranded = Route::new(vec![
        wp(10.0, 3.0, 10.0),
        wp(10.1, 0.0, 10.0),
        wp(14.0, 0.0, 10.0),
    ]);
    assert!(!non_stranded.is_stranded());
    assert_eq!(non_stranded.fall_back_from(1, 1.0), non_stranded.along[1]);
    let (s_seg0, off_seg0) = non_stranded.progress_readonly(Vec3::new(11.0, 3.0, 10.0));
    assert!(s_seg0 < 0.2 && off_seg0 > 0.8, "segment 1 rejected from segment 0: s={s_seg0} off={off_seg0}");
    let (_, off_landed) = non_stranded.progress(Vec3::new(10.5, 0.0, 10.0));
    assert!(off_landed < 0.05);
    let (_, off_non_stranded) = non_stranded.progress_readonly(Vec3::new(11.0, 3.0, 10.0));
    assert!(off_non_stranded.is_infinite(), "non-stranded k=1 drop stays bounded: {off_non_stranded}");
}

#[test]
fn a_path_round_a_wall_is_pulled_to_a_few_corners() {
    let grid = walled();
    let from = grid.locate(Vec3::new(10.0, 0.0, 10.0), 1.0).unwrap();
    let to = grid.locate(Vec3::new(30.0, 0.0, 10.0), 1.0).unwrap();
    let path = grid.path(from, to).unwrap();
    let route = plan(&grid, from, to).unwrap();
    // Cell by cell the path has a hundred-odd floors; pulled straight,
    // a few corners at the wall's end.
    assert!(path.nodes.len() > 80, "{}", path.nodes.len());
    assert!(
        (3..=6).contains(&route.points().len()),
        "{:?}",
        route.points()
    );
    // Each leg is walkable straight, and it goes round past z = 30.
    for pair in route.points().windows(2) {
        assert!(straight(&grid, pair[0].node, pair[1].node));
    }
    assert!(route.points().iter().any(|point| point.at.z > 30.0));
    // About as long as the grid path, shorter than its zig-zag.
    assert!(route.length() <= path.cost + 0.01);
    assert!(route.length() > 2.0 * (20.0_f32.hypot(10.0)) - 1.0);
    // A line through the wall is not straight.
    assert!(!straight(&grid, from, to));
    // On open floor the route is one line.
    let near = grid.locate(Vec3::new(12.0, 0.0, 25.0), 1.0).unwrap();
    assert_eq!(plan(&grid, from, near).unwrap().points().len(), 2);
}

/// Lines between random floors, over all floors and with round holes
/// shut: [`WalkGrid::walks_straight`] answers as the check by the
/// floors' places did, on `grid`; how many were straight, and the
/// microseconds of each check (the new, the old).
fn straight_as_before(
    grid: &WalkGrid,
    seed: u64,
    pairs: usize,
    near_m: f32,
) -> (usize, f64, f64) {
    let mut rng = crate::v026g::bots::rng::Rng::new(seed);
    let mut lines = Vec::with_capacity(pairs);
    while lines.len() < pairs {
        let a = rng.below(grid.len()) as NodeId;
        let b = rng.below(grid.len()) as NodeId;
        let (pa, pb) = (grid.position(a), grid.position(b));
        if pa.distance_xz(pb) > near_m {
            continue;
        }
        let holes: Vec<Vec3> = (0..lines.len() % 3)
            .map(|_| pa + (pb - pa) * rng.range(0.2, 0.8))
            .collect();
        lines.push((a, b, holes));
    }
    let allowed = |holes: &[Vec3], n: NodeId| {
        let p = grid.position(n);
        holes.iter().all(|h| h.distance_xz(p) > 1.0)
    };
    // Each check over every line, in turns, the best of three: the
    // same lines in the same order, the caches as warm for both.
    let (mut new, mut old) = (Vec::new(), Vec::new());
    let (mut new_us, mut old_us) = (f64::MAX, f64::MAX);
    for _ in 0..3 {
        let started = std::time::Instant::now();
        new = lines
            .iter()
            .map(|(a, b, holes)| straight_where(grid, *a, *b, |n| allowed(holes, n)))
            .collect();
        new_us = new_us.min(started.elapsed().as_secs_f64() * 1e6);
        let started = std::time::Instant::now();
        old = lines
            .iter()
            .map(|(a, b, holes)| straight_by_places(grid, *a, *b, |n| allowed(holes, n)))
            .collect();
        old_us = old_us.min(started.elapsed().as_secs_f64() * 1e6);
    }
    for (k, (a, b, holes)) in lines.iter().enumerate() {
        assert_eq!(new[k], old[k], "floors {a} to {b}, holes {holes:?}");
    }
    let straight_lines = new.iter().filter(|&&straight| straight).count();
    (straight_lines, new_us / pairs as f64, old_us / pairs as f64)
}

#[test]
fn straight_lines_are_checked_as_before() {
    let grid = walled();
    let (straight_lines, _, _) = straight_as_before(&grid, 7, 20_000, 45.0);
    // Both answers are met often.
    assert!(
        (2_000..18_000).contains(&straight_lines),
        "{straight_lines} of 20000 straight"
    );
}

/// [`straight_lines_are_checked_as_before`] on the real maps, only
/// with `SRP_MAPDATA_DIR`, and the time of a check:
///
/// ```text
/// SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_straight_lines -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
fn real_straight_lines() {
    let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    for project in [
        "level_06/day_2",
        "level_01/day_4",
        "level_03/day_3",
        "level_02/day_2",
    ] {
        let map =
            mapdata::MapData::read(&dir.join(mapdata::format::file_name(project))).unwrap();
        let world = mapdata::World::build(map, mapdata::CELL, mapdata::Body::default());
        let (straight_lines, new_us, old_us) =
            straight_as_before(&world.grid, 11, 100_000, 45.0);
        eprintln!(
            "{project}: {straight_lines} of 100000 straight, the same answers; \
                 {new_us:.2} µs a check, was {old_us:.2}"
        );
    }
}

#[test]
fn progress_and_points_along_a_route() {
    let p = |x, z| Waypoint {
        at: Vec3::new(x, 0.0, z),
        node: 0,
        jump: None,
        low: false,
    };
    let mut route = Route::new(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
    assert_eq!(route.length(), 20.0);
    let (s, off) = route.progress(Vec3::new(4.0, 0.0, 1.0));
    assert!((s - 4.0).abs() < 1e-4 && (off - 1.0).abs() < 1e-4);
    assert_eq!(route.point_at(15.0), Vec3::new(10.0, 0.0, 5.0));
    assert_eq!(route.point_at(99.0), Vec3::new(10.0, 0.0, 10.0));
    // A right angle at the corner, 6 m ahead.
    let (ahead, corner) = route.straight_ahead(4.0, 0.5);
    assert!((ahead - 6.0).abs() < 1e-4 && corner == Some(1));
    assert!((route.turn_at(1) - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    // Progress never goes back to an earlier segment.
    let (s, _) = route.progress(Vec3::new(10.5, 0.0, 6.0));
    assert!((s - 16.0).abs() < 1e-4);
    let (s, _) = route.progress(Vec3::new(5.0, 0.0, 0.0));
    assert!(s >= 10.0, "{s}");
}

/// The landings of the route's drops of a metre or more within reach, and no step, jump or short drop.
#[test]
fn the_landings_of_a_routes_drops_are_found_within_reach() {
    let p = |x, y, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(Leap::Ledge),
        low: false,
    };
    // Along, down 0.5 m (a curb), along, down 2 m (a drop), along, up 1.2 m by a jump, along.
    let route = Route::new(vec![
        p(0.0, 3.0, false),
        p(4.0, 3.0, false),
        p(4.5, 2.5, false),
        p(8.0, 2.5, false),
        p(9.0, 0.5, false),
        p(14.0, 0.5, false),
        p(15.0, 1.7, true),
    ]);
    assert_eq!(route.drop_landings(0.0, 20.0), vec![Vec3::new(9.0, 0.5, 0.0)]);
    // The drop's leg starts about 8 m along: out of reach from the start, in reach from 3 m.
    assert!(route.drop_landings(0.0, 6.0).is_empty());
    assert_eq!(route.drop_landings(3.0, 6.0).len(), 1);
    // On the drop's leg, and past it, none behind it.
    assert_eq!(route.drop_landings(8.5, 1.0).len(), 1);
    assert!(route.drop_landings(10.0, 20.0).is_empty());
}

/// The edge of a route's drop is crossed by the tick whose progress goes over its take-off: not the curb's, not a
/// jump's, not a tick before it, and not a new route's far-off progress.
#[test]
fn the_edge_of_a_routes_drop_is_crossed_once() {
    let p = |x, y, jump: bool| Waypoint {
        at: Vec3::new(x, y, 0.0),
        node: 0,
        jump: jump.then_some(Leap::Ledge),
        low: false,
    };
    let route = Route::new(vec![
        p(0.0, 3.0, false),
        p(4.0, 3.0, false),
        p(4.5, 2.5, false),
        p(8.0, 2.5, false),
        p(9.0, 0.5, false),
        p(14.0, 0.5, false),
        p(15.0, 1.7, true),
    ]);
    let (curb, edge, jump) = (route.along[1], route.along[3], route.along[5]);
    assert!(!route.left_drop_edge(curb - 0.1, curb + 0.1));
    assert!(route.left_drop_edge(edge - 0.1, edge + 0.1));
    assert!(!route.left_drop_edge(edge - 0.3, edge - 0.1));
    assert!(!route.left_drop_edge(edge + 0.1, edge + 0.3));
    // Backwards, or a step too long for a walk, is no crossing.
    assert!(!route.left_drop_edge(edge + 0.1, edge - 0.1));
    assert!(!route.left_drop_edge(edge - 2.0, edge + 2.0));
    // The jump's take-off is no drop.
    assert!(!route.left_drop_edge(jump - 0.1, jump + 0.1));
}

/// A body that fell off a walkway its route goes on along is off the
/// route, though the walkway is right over it on the ground plane; one
/// a step under it or a jump's rise over it is on it.
#[test]
fn a_body_on_the_floor_under_its_route_is_off_it() {
    let p = |x, y, z| Waypoint {
        at: Vec3::new(x, y, z),
        node: 0,
        jump: None,
        low: false,
    };
    // Up a ramp from x 20 to x 12, then along a walkway 3 m up to x 0.
    let route = Route::new(vec![p(20.0, 0.0, 0.0), p(12.0, 3.0, 0.0), p(0.0, 3.0, 0.0)]);
    let fell = Vec3::new(8.0, 0.0, 0.7);
    let mut on_walkway = route.clone();
    on_walkway.progress(Vec3::new(10.0, 3.0, 0.0));
    let (_, off) = on_walkway.clone().progress(fell);
    assert!(off.is_infinite(), "{off}");
    for y in [2.4, 3.0, 4.4] {
        let (s, off) = on_walkway.clone().progress(Vec3::new(8.0, y, 0.7));
        assert!(
            (s - 12.0).abs() < 1e-3 && (off - 0.7).abs() < 1e-3,
            "{y}: {s} {off}"
        );
    }
    // 1.4 m under the walked walkway is a fall off it, though a jump's rise is less.
    let (_, off) = on_walkway.clone().progress(Vec3::new(8.0, 1.6, 0.7));
    assert!(off.is_infinite(), "{off}");
    // On the ramp's foot the ramp is the leg it is on.
    let (s, off) = route.clone().progress(Vec3::new(18.0, 0.2, 0.5));
    assert!(
        (s - 2.0).abs() < 1e-3 && (off - 0.5).abs() < 1e-3,
        "{s} {off}"
    );
}

/// A body falling down its route's own drop is on the route while in
/// the air past the drop's foot; one as high over the route further on
/// (on a walkway over it) is off it.
#[test]
fn a_body_falling_down_its_routes_drop_is_on_it() {
    let p = |x, y, z| Waypoint {
        at: Vec3::new(x, y, z),
        node: 0,
        jump: None,
        low: false,
    };
    // Along a walkway 3 m up to x 10, down to the ground at x 10.5, on
    // to x 20.
    let route = Route::new(vec![
        p(0.0, 3.0, 0.0),
        p(10.0, 3.0, 0.0),
        p(10.5, 0.0, 0.0),
        p(20.0, 0.0, 0.0),
    ]);
    let mut falling = route.clone();
    falling.progress(Vec3::new(9.0, 3.0, 0.0));
    for (x, y) in [(10.5, 2.8), (11.5, 2.0), (12.5, 0.5)] {
        let (s, off) = falling.clone().progress(Vec3::new(x, y, 0.2));
        assert!(off.is_finite() && off < 1.5, "{x} {y}: {s} {off}");
        if y <= 1.0 {
            assert!((s - x).abs() < 1e-3 && (off - 0.2).abs() < 1e-3, "{x} {y}: {s} {off}");
        } else {
            assert!((s - 10.5).abs() < 1e-3, "{x} {y}: held on drop leg {s} {off}");
        }
    }
    let mut further = route.clone();
    further.progress(Vec3::new(15.0, 0.0, 0.0));
    let (_, off) = further.progress(Vec3::new(16.0, 3.0, 0.2));
    assert!(off.is_infinite(), "{off}");
    // Fallen off the walkway at x 6: from there; on the ground past the
    // drop, or under the walkway far across, it fell from nowhere.
    let mut walking = route.clone();
    walking.progress(Vec3::new(5.0, 3.0, 0.0));
    let from = walking.fell_from(Vec3::new(6.0, 0.0, 1.0)).unwrap();
    assert!(
        (from - Vec3::new(6.0, 3.0, 0.0)).length() < 1e-3,
        "{from:?}"
    );
    assert_eq!(walking.fell_from(Vec3::new(6.0, 0.0, 4.0)), None);
    assert_eq!(further.fell_from(Vec3::new(16.0, 0.0, 1.0)), None);
}

/// A body 1.1 m under a walked leg's floor (fallen into a hole beside
/// it) is off the route at once; the same under a jump leg is still on
/// it (the jump's floor rises along it), and one a step under a walked
/// leg (on the lower of two stairs) is on it.
#[test]
fn a_body_a_step_and_more_under_a_walked_leg_is_off_it() {
    let p = |x, y, z, jump: bool| Waypoint {
        at: Vec3::new(x, y, z),
        node: 0,
        jump: jump.then_some(Leap::Ledge),
        low: false,
    };
    let walked = Route::new(vec![p(0.0, 1.1, 0.0, false), p(10.0, 1.1, 0.0, false)]);
    let (_, off) = walked.clone().progress(Vec3::new(5.0, 0.0, 0.3));
    assert!(off.is_infinite(), "1.1 m under a walked leg: {off}");
    let (_, off) = walked.clone().progress(Vec3::new(5.0, 0.4, 0.3));
    assert!((off - 0.3).abs() < 1e-3, "0.7 m under: {off}");
    assert!(walked.clone().fell_from(Vec3::new(5.0, 0.0, 0.3)).is_some());
    let jumped = Route::new(vec![p(0.0, 0.0, 0.0, false), p(1.0, 1.05, 0.0, true)]);
    let (_, off) = jumped.clone().progress(Vec3::new(0.9, 0.0, 0.0));
    assert!(off.abs() < 1e-3, "short of a jump's landing: {off}");
}

/// A pulled leg keeps the heights of the floors it passes over, not
/// only of its ends: a leg over a rise is not off for a body on top.
#[test]
fn a_pulled_leg_has_the_heights_of_its_floors() {
    use crate::v026g::bots::body::tests::floor;
    // A flat floor with a gentle mound (0.4 m over 4 m each way).
    let mut triangles = floor(0.0, 0.0, 30.0, 10.0, 0.0).to_vec();
    let walker = mapdata::WalkerBehaviour::BySlope;
    let tri = |a: Vec3, b: Vec3, c: Vec3| mapdata::Triangle {
        v: [a, b, c],
        walker,
    };
    for (x0, x1, y0, y1) in [(11.0, 15.0, 0.01, 1.8), (15.0, 19.0, 1.8, 0.01)] {
        let (a, b) = (Vec3::new(x0, y0, 0.0), Vec3::new(x1, y1, 0.0));
        let (c, d) = (Vec3::new(x1, y1, 10.0), Vec3::new(x0, y0, 10.0));
        triangles.push(tri(a, b, c));
        triangles.push(tri(a, c, d));
    }
    let grid = WalkGrid::build(
        &triangles,
        [0.0, 0.0, 30.0, 10.0],
        0.25,
        mapdata::Body::default(),
    );
    let from = grid.locate(Vec3::new(5.0, 0.0, 5.0), 1.0).unwrap();
    let to = grid.locate(Vec3::new(25.0, 0.0, 5.0), 1.0).unwrap();
    let mut route = plan(&grid, from, to).unwrap();
    let top = grid.locate(Vec3::new(15.0, 1.8, 5.0), 1.0).unwrap();
    let (s, off) = route.progress(grid.position(top));
    assert!(
        off < 1.0 && (8.0..12.0).contains(&s),
        "{s} {off}: {:?}",
        route.points()
    );
}

/// A goal under a floor or in the air over one (as a play computes it
/// at another body's height) still has a floor to plan to, within
/// [`GOAL_RISE_M`]; one far over any floor has none.
#[test]
fn a_goal_off_its_floor_plans_to_the_nearest_floor() {
    use crate::v026g::bots::body::tests::floor;
    let triangles = floor(0.0, 0.0, 10.0, 10.0, 3.0).to_vec();
    let grid = WalkGrid::build(
        &triangles,
        [0.0, 0.0, 10.0, 10.0],
        0.25,
        mapdata::Body::default(),
    );
    // At the feet: as `locate` has it.
    let on = Vec3::new(5.0, 3.0, 5.0);
    assert_eq!(goal_floor(&grid, on), grid.locate(on, GOAL_REACH_M));
    // 2 m under the floor and 5 m over it: `locate` finds none.
    for y in [1.0, 8.0] {
        let at = Vec3::new(5.0, y, 5.0);
        assert_eq!(grid.locate(at, GOAL_REACH_M), None);
        let node = goal_floor(&grid, at).unwrap();
        let p = grid.position(node);
        assert!((p.y - 3.0).abs() < 0.1 && p.distance_xz(at) < 0.3, "{p:?}");
    }
    // 2 m beyond the floor's edge, under it: the edge.
    let p = grid.position(goal_floor(&grid, Vec3::new(12.0, 1.0, 5.0)).unwrap());
    assert!(p.x > 9.0 && p.distance_xz(Vec3::new(12.0, 1.0, 5.0)) <= GOAL_REACH_M);
    // Too far over it.
    assert_eq!(
        goal_floor(&grid, Vec3::new(5.0, 3.0 + GOAL_RISE_M + 1.0, 5.0)),
        None
    );
}

/// The search budget a real way needs, only with `SRP_MAPDATA_DIR`:
/// random pairs of floors 10-150 m apart on each map, the least of a
/// few budgets that finds the way, and the time of a full search.
///
/// ```text
/// SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_search_budget -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
fn real_search_budget() {
    use crate::v026g::bots::rng::Rng;
    use mapdata::Search;
    let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    const BUDGETS: [usize; 7] = [5_000, 10_000, 20_000, 50_000, 100_000, 200_000, 500_000];
    for level in 1..=8 {
        let project = format!("level_{level:02}/day_2");
        let map =
            mapdata::MapData::read(&dir.join(mapdata::format::file_name(&project))).unwrap();
        let world = mapdata::World::build(map, mapdata::CELL, mapdata::Body::default());
        let grid = &world.grid;
        let mut rng = Rng::new(level);
        let (mut needed, mut none, mut over) = ([0usize; BUDGETS.len()], 0, 0);
        let (mut found_us, mut found_n, mut worst_us) = (0.0, 0, 0.0f64);
        let mut tried = 0;
        while tried < 300 {
            let a = rng.below(grid.len()) as NodeId;
            let b = rng.below(grid.len()) as NodeId;
            let d = grid.position(a).distance_xz(grid.position(b));
            if !(10.0..=150.0).contains(&d) || !grid.may_reach(a, b) {
                continue;
            }
            tried += 1;
            let started = std::time::Instant::now();
            let full = grid.search(a, b, |_| true, usize::MAX);
            let us = started.elapsed().as_secs_f64() * 1e6;
            worst_us = worst_us.max(us);
            if !matches!(full, Search::Found(_)) {
                none += 1;
                continue;
            }
            found_us += us;
            found_n += 1;
            match BUDGETS.iter().position(|&budget| {
                matches!(grid.search(a, b, |_| true, budget), Search::Found(_))
            }) {
                Some(k) => needed[k] += 1,
                None => over += 1,
            }
        }
        eprintln!(
            "{project}: {} floors; of {tried} pairs in one piece, {none} with no way; ways found within {:?}: {:?}, more {over}; full search {:.0} µs on average when found, worst {:.0} µs",
            grid.len(),
            BUDGETS,
            needed,
            found_us / found_n.max(1) as f64,
            worst_us
        );
    }
}

/// The regions' search ([`mapdata::regions`]) against the search of
/// the whole grid on the real maps, only with `SRP_MAPDATA_DIR`: random
/// pairs of floors 10-150 m apart, with no filter and with round
/// "anomalies" shut (8 of 6 m on the way): the same answer on whether
/// there is a way, the route's cost, the time.
///
/// ```text
/// SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_route_search -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
fn real_route_search() {
    use crate::v026g::bots::rng::Rng;
    use mapdata::Search;
    use mapdata::regions::Stage;
    let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    for level in 1..=8 {
        let project = format!("level_{level:02}/day_2");
        let map =
            mapdata::MapData::read(&dir.join(mapdata::format::file_name(&project))).unwrap();
        let started = std::time::Instant::now();
        let world = mapdata::World::build(map, mapdata::CELL, mapdata::Body::default());
        let built = started.elapsed().as_secs_f32();
        let grid = &world.grid;
        let regions = mapdata::regions::Regions::build(grid, None);
        let mut rng = Rng::new(level);
        for filtered in [false, true] {
            let (mut tried, mut differ, mut worse) = (0, 0, 0usize);
            let (mut ratio_sum, mut ratio_max, mut found) = (0.0f64, 0.0f64, 0);
            let (mut whole_us, mut regions_us, mut regions_worst) = (0.0, 0.0, 0.0f64);
            let mut stages = [0usize; 4];
            while tried < 300 {
                let a = rng.below(grid.len()) as NodeId;
                let b = rng.below(grid.len()) as NodeId;
                let (pa, pb) = (grid.position(a), grid.position(b));
                let d = pa.distance_xz(pb);
                if !(10.0..=150.0).contains(&d) {
                    continue;
                }
                tried += 1;
                let holes: Vec<Vec3> = if filtered {
                    (0..8)
                        .map(|_| {
                            let t = rng.range(0.15, 0.85);
                            let p = pa + (pb - pa) * t;
                            Vec3::new(
                                p.x + rng.range(-8.0, 8.0),
                                p.y,
                                p.z + rng.range(-8.0, 8.0),
                            )
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let allowed = |n: NodeId| {
                    let p = grid.position(n);
                    holes.iter().all(|h| h.distance_xz(p) > 3.0)
                };
                let t = std::time::Instant::now();
                let whole = grid.search(a, b, allowed, usize::MAX);
                whole_us += t.elapsed().as_secs_f64() * 1e6;
                let t = std::time::Instant::now();
                let (by_regions, stage) =
                    regions.route_search(grid, a, b, allowed, |_| true, usize::MAX);
                let us = t.elapsed().as_secs_f64() * 1e6;
                regions_us += us;
                regions_worst = regions_worst.max(us);
                stages[stage as usize] += 1;
                match (&whole, &by_regions) {
                    (Search::Found(w), Search::Found(r)) => {
                        let ratio = f64::from(r.cost / w.cost);
                        ratio_sum += ratio;
                        ratio_max = ratio_max.max(ratio);
                        found += 1;
                        if ratio > 1.10 {
                            worse += 1;
                        }
                    }
                    (Search::NoWay, Search::NoWay) => {}
                    _ => differ += 1,
                }
            }
            eprintln!(
                "{project} ({} floors, {} regions, built in {built:.2} s){}: {tried} pairs, {differ} answered otherwise; {found} ways, cost x{:.3} on average, worst x{:.2}, {worse} over x1.10; stages {:?} (no way, corridor, widened, whole); µs a search: whole grid {:.0}, by regions {:.0} (worst {:.0})",
                grid.len(),
                regions.len(),
                if filtered { " with anomalies" } else { "" },
                ratio_sum / found.max(1) as f64,
                ratio_max,
                stages,
                whole_us / tried as f64,
                regions_us / tried as f64,
                regions_worst,
            );
            let _ = Stage::Corridor;
        }
    }
}

/// [bot traps] A crossing's search after a plain one that failed to the end leaves the plain one's end as the proof
/// (`EndsKept`), and an escape with no way out is its own exhaustive proof (`mark_no_exit`).
#[test]
fn the_plain_search_end_stays_the_proof_across_a_crossing_and_no_exit_is_exhaustive() {
    mark_ends();
    LAST_END.with(|e| e.set(Some(SearchEnd::NoWay)));
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::NoWay)));
    let plain = ends_kept();
    LAST_END.with(|e| e.set(Some(SearchEnd::Found)));
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::Found)));
    plain.put_back();
    assert_eq!(end_since_mark(), Some(SearchEnd::NoWay));
    assert_eq!(last_end(), Some(SearchEnd::NoWay));

    // A plain search that ran out of budget stays not exhaustive, whatever the crossing found.
    mark_ends();
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::Budget)));
    let plain = ends_kept();
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::NoWay)));
    plain.put_back();
    assert!(!end_since_mark().is_some_and(SearchEnd::exhaustive));

    mark_ends();
    mark_no_exit();
    let end = end_since_mark();
    assert_eq!(end, Some(SearchEnd::NoExit));
    assert!(end.is_some_and(SearchEnd::exhaustive));
    assert_eq!(last_end(), None, "the escape's proof is not a search's end for the log's line");
}

#[test]
fn progress_readonly_matches_cloned_progress_without_mutating_segment() {
    let p = |x| Waypoint {
        at: Vec3::new(x, 0.0, 0.0),
        node: 0,
        jump: None,
        low: false,
    };
    let route = Route::new(vec![p(0.0), p(5.0), p(10.0), p(15.0)]);
    assert_eq!(route.segment(), 0);
    for probe in [Vec3::new(2.5, 0.0, 0.4), Vec3::new(7.0, 0.0, -0.5), Vec3::new(12.5, 0.0, 0.2)] {
        let expected = route.clone().progress(probe);
        let actual = route.progress_readonly(probe);
        assert_eq!(actual.0.to_bits(), expected.0.to_bits());
        assert_eq!(actual.1.to_bits(), expected.1.to_bits());
        assert_eq!(route.segment(), 0, "readonly progress must not advance segment cursor");
    }
}

#[test]
fn floor_tests_pool_resets_touched_words_and_handles_reentrancy() {
    // First search marks several nodes across different words, then drops (returning a zeroed buffer to pool).
    {
        let first = FloorTests::new(200);
        let allowed = first.kept(&|n| n % 2 == 0);
        assert!(allowed(0) && !allowed(1) && allowed(64) && !allowed(129));
        let answers: Vec<(NodeId, bool)> = first.answers().collect();
        assert_eq!(answers, vec![(0, true), (1, false), (64, true), (129, false)]);
    }
    // Second search reuses pooled buffer: previously-marked nodes must be cleanly reset and re-asked.
    let outer = FloorTests::new(200);
    let outer_calls = std::cell::Cell::new(0u32);
    let outer_fn = |n| {
        outer_calls.set(outer_calls.get() + 1);
        n % 2 == 1
    };
    let outer_allowed = outer.kept(&outer_fn);
    assert!(!outer_allowed(0) && outer_allowed(1) && !outer_allowed(64));
    assert_eq!(outer_calls.get(), 3, "pooled FloorTests must not leak stale bits from previous search");
    // Reentrant / nested allocation while `outer` is alive must not panic and must stay isolated.
    {
        let inner = FloorTests::new(300);
        let inner_fn = |n| n == 250;
        let inner_allowed = inner.kept(&inner_fn);
        assert!(inner_allowed(250) && !inner_allowed(1));
        assert_eq!(inner.answers().collect::<Vec<_>>(), vec![(1, false), (250, true)]);
    }
    // Outer's kept answers stay intact after inner dropped.
    assert!(outer_allowed(1));
    assert_eq!(outer_calls.get(), 3);
}

#[test]
fn pull_straight_prefix_sums_and_on_path_bitset_match_long_and_deferred_legs() {
    use mapdata::grid::controlled::{pull_walk_budget_left, set_pull_walk_budget};
    // 30 m gentle sloped ramp along +z (y rises 0.15 m per metre => 0.075 m per 0.5 m cell > PULL_WALK_LEVEL_M),
    // so every step along the path is `risky = true` and exercises the PULL_WALK_LEG_M break and deferred verification.
    let p00 = Vec3::new(0.0, 0.0, 0.0);
    let p10 = Vec3::new(6.0, 0.0, 0.0);
    let p01 = Vec3::new(0.0, 4.8, 32.0);
    let p11 = Vec3::new(6.0, 4.8, 32.0);
    let tris = vec![
        mapdata::Triangle { v: [p00, p10, p11], walker: mapdata::WalkerBehaviour::Walk },
        mapdata::Triangle { v: [p00, p11, p01], walker: mapdata::WalkerBehaviour::Walk },
    ];
    let grid = WalkGrid::build(&tris, [0.0, 0.0, 6.0, 32.0], 0.5, mapdata::Body::client())
        .with_client_walker(&tris)
        .with_pull_walk();
    let a = grid.locate(Vec3::new(3.0, 0.15, 1.0), 1.0).unwrap();
    let b = grid.locate(Vec3::new(3.0, 4.5, 30.0), 1.0).unwrap();
    let path = grid.path(a, b).unwrap();
    // With budget available, `pull` verifies only the first `VERIFY_LEGS_AHEAD` (2) legs eagerly,
    // breaks each risky leg at `PULL_WALK_LEG_M` (11.4 m), and defers leg 3+ uncached verdicts to
    // `unverified` without draining the rest of the poll's budget.
    set_pull_walk_budget(500);
    let route = pull(&grid, path.clone(), |_| true, None);
    let left_after = pull_walk_budget_left();
    assert!(route.points().len() >= 4, "30 m risky path breaks into >= 3 legs (<= 11.4 m each): {:?}", route.points().len());
    for w in route.points().windows(2) {
        assert!(
            w[0].at.distance_xz(w[1].at) <= PULL_WALK_LEG_M + 0.05,
            "risky leg exceeded PULL_WALK_LEG_M: {:.2} m",
            w[0].at.distance_xz(w[1].at)
        );
    }
    assert!(left_after > 0, "remaining pull_walk budget must be restored after deferred legs");
    assert!(
        route.unverified.iter().all(|leg| leg.to > VERIFY_LEGS_AHEAD),
        "first VERIFY_LEGS_AHEAD legs must be verified eagerly when budget allows: {:?}",
        route.unverified
    );
    // Calling `pull` again after verifying leg 3 via `verify_ahead` must apply the now-cached verdict immediately.
    let mut r2 = route;
    let mut verified_deferred = 0usize;
    for seg in 0..r2.points().len() {
        r2.segment = seg;
        if !r2.unverified.is_empty() {
            let before = r2.unverified.len();
            assert_eq!(r2.verify_ahead(&mut |u, v| grid.pull_walk_verdict(u, v)), LegCheck::Clear);
            verified_deferred += before - r2.unverified.len();
        }
    }
    assert!(verified_deferred > 0, "deferred legs must verify cleanly via verify_ahead");
    let cached_route = pull(&grid, path, |_| true, None);
    assert!(cached_route.unverified.is_empty(), "already-cached verdicts on legs 3+ must apply immediately");
}

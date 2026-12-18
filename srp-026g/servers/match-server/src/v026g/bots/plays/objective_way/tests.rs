//! The unit tests of `objective_way.rs`, on an open floor of 120 by 72 m (side 0's spawns at x 5, side 1's at x 115): the direct way
//! from [`START`] to [`GOAL`] is the straight one, along z 36.

use std::sync::Arc;

use super::super::Go;
use super::super::tests::Scenario;
use super::*;
use crate::v026g::bots::body::tests::floor;
use crate::v026g::bots::know::{DangerSpot, Source};
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::threat::{HeldLine, Picture};
use crate::v026g::bots::tuning::{Metres, Positive};
use crate::v026g::bots::view::Mode;

const START: Vec3 = Vec3 { x: 27.0, y: 0.0, z: 36.0 };
const GOAL: Vec3 = Vec3 { x: 95.0, y: 0.0, z: 36.0 };
/// A way round, 16 m off the direct one and about a fifth longer (its points at the regions' middles, 8 m blocks: its cost on the
/// regions is its length).
const WIDE: [Vec3; 3] = [Vec3 { x: 44.0, y: 0.0, z: 52.0 }, Vec3 { x: 60.0, y: 0.0, z: 52.0 }, Vec3 { x: 76.0, y: 0.0, z: 52.0 }];

fn row(points: &[Vec3]) -> HumanRoute {
    HumanRoute { team: 0, lives: 20, reward: 1.0, fight: 1.0, points: points.to_vec(), ..Default::default() }
}

/// Bot 0 of side 0 at [`START`], its side's routes `rows`.
fn field(rows: &[&[Vec3]]) -> Scenario {
    let triangles = floor(0.0, 0.0, 120.0, 72.0, 0.0);
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 120.0, 72.0], 0.25, mapdata::Body::default());
    let spawn = |team: i32, x: f32| mapdata::Spawn {
        position: Vec3::new(x, 0.0, 36.0),
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    let map = mapdata::MapData { spawns: vec![spawn(0, 5.0), spawn(1, 115.0)], ..Default::default() };
    let world = mapdata::World::assemble(map, grid.into(), mapdata::RayTree::build(&triangles).into());
    let mut s = Scenario::field(Mode::Research);
    s.tactics = Tactics::new(Arc::new(world), 1.0);
    s.tactics.set_routes(rows.iter().map(|points| row(points)).collect());
    s.tuning.spacing.objective_way = Some(ObjectiveWayTuning::default());
    s.bot(0, 0, START);
    s
}

/// For the plays' own tests, on their walled field: bot 0 at (8, 20) with a route round the wall's end, 47 m from the far side's
/// units. The field is too small for a way 15 m off the direct one, so one 4 m off counts here.
pub(in super::super) fn round_the_wall(s: &mut Scenario) {
    let round = [Vec3::new(24.0, 0.0, 31.0), Vec3::new(40.0, 0.0, 34.0), Vec3::new(52.0, 0.0, 30.0)];
    s.tactics.set_routes(vec![row(&round)]);
    s.tuning.spacing.objective_way = Some(ObjectiveWayTuning { away_m: Metres::of(4.0), ..ObjectiveWayTuning::default() });
    s.bot(0, 0, Vec3::new(8.0, 0.0, 20.0));
}

/// How many of `DRAWS` draws took the direct way, and how many each of the two first routes.
fn drawn(s: &Scenario, goal: Vec3) -> (usize, [usize; 2]) {
    let cx = s.cx(0);
    let mut out = (0, [0; 2]);
    for seed in 0..DRAWS {
        match objective_way(&cx, goal, &mut Rng::new(seed)) {
            Some(via) => out.1[via.claim().0] += 1,
            None => out.0 += 1,
        }
    }
    out
}
const DRAWS: u64 = 600;

/// A route past the goal is drawn as often as the live humans walk a lane so much dearer, against the direct way's 1; its waypoints
/// are the route's, in order.
#[test]
fn a_route_to_the_goal_is_drawn_by_the_humans_weight_of_its_cost() {
    let s = field(&[&WIDE]);
    let cx = s.cx(0);
    let cost = |stops: &[Vec3]| way_through(&s.tactics, stops, &|_| true).expect("a way").cost;
    let (direct, wide) = (cost(&[START, GOAL]), cost(&[START, WIDE[0], WIDE[1], WIDE[2], GOAL]));
    let ratio = wide / direct;
    assert!((1.05..1.3).contains(&ratio), "{direct} {wide}");
    let weight = human_weight(ratio);
    let (kept, took) = drawn(&s, GOAL);
    assert_eq!(kept + took[0], DRAWS as usize);
    let share = took[0] as f32 / DRAWS as f32;
    assert!((share - weight / (1.0 + weight)).abs() < 0.06, "{share} at {ratio}");
    let via = (0..DRAWS).find_map(|seed| objective_way(&cx, GOAL, &mut Rng::new(seed))).expect("drawn once at least");
    assert!(via.at.distance_xz(WIDE[0]) < 0.5 && via.rest.len() == 2, "{via:?}");
    assert!(via.rest.iter().zip(&WIDE[1..]).all(|(at, point)| at.distance_xz(*point) < 0.5), "{via:?}");
    assert_eq!(via.claim(), (0, s.view.clock));
}

/// Nothing is drawn, and no number is taken: a goal under 35 m off, no route within 30 m of the goal, no side's route, the switch off.
#[test]
fn a_near_goal_no_route_by_it_and_the_switch_off_keep_the_direct_way() {
    let none = |s: &Scenario, goal: Vec3| {
        let mut rng = Rng::new(5);
        assert_eq!(objective_way(&s.cx(0), goal, &mut rng), None);
        assert_eq!(rng.next_u64(), Rng::new(5).next_u64(), "no number taken");
    };
    none(&field(&[&WIDE]), Vec3::new(60.0, 0.0, 36.0));
    none(&field(&[&[Vec3::new(40.0, 0.0, 60.0), Vec3::new(50.0, 0.0, 60.0)]]), GOAL);
    let mut s = field(&[&WIDE]);
    s.tactics.set_routes(vec![HumanRoute { team: 1, ..row(&WIDE) }]);
    none(&s, GOAL);
    let mut s = field(&[&WIDE]);
    s.tuning.spacing.objective_way = None;
    none(&s, GOAL);
}

/// A route's points behind the bot are no waypoints, nor those by the bot or by the goal.
#[test]
fn the_waypoints_lie_ahead_of_the_bot_and_off_both_ends() {
    let mut s = field(&[]);
    s.bot(0, 0, Vec3::new(40.0, 0.0, 36.0));
    let ahead = Vec3::new(75.0, 0.0, 50.0);
    let behind = Vec3::new(30.0, 0.0, 36.0);
    let way = |points: &[Vec3]| waypoints(&s.cx(0), &row(points), GOAL);
    assert_eq!(way(&[behind, ahead]), Some(vec![ahead]), "one 10 m behind");
    assert_eq!(way(&[Vec3::new(44.0, 0.0, 36.0), ahead]), Some(vec![ahead]), "one 4 m off");
    assert_eq!(way(&[ahead, Vec3::new(94.0, 0.0, 39.0)]), Some(vec![ahead]), "one 3 m from the goal");
    assert_eq!(way(&[behind]), None, "not by the goal");
    // Of many, three, the last among them.
    let many: Vec<Vec3> = (0..7).map(|k| Vec3::new(62.0 + 2.0 * k as f32, 0.0, 46.0)).collect();
    assert_eq!(way(&many), Some(vec![many[0], many[3], many[6]]));
}

/// A route that follows the direct way, or keeps within `away_m` (15 m) of it, is never drawn, and no number is taken; one farther
/// off is, whatever the lane draw's own numbers and with it off.
#[test]
fn a_route_along_the_direct_way_is_no_way_of_its_own() {
    let off = |m: f32| [44.0, 60.0, 76.0].map(|x| Vec3::new(x, 0.0, 36.0 + m));
    for m in [0.0, 6.0, 13.0] {
        let s = field(&[&off(m)]);
        assert!(waypoints(&s.cx(0), &row(&off(m)), GOAL).is_some(), "{m} m off: a route by the goal");
        assert_eq!(drawn(&s, GOAL).1[0], 0, "{m} m off");
        let mut rng = Rng::new(5);
        assert_eq!(objective_way(&s.cx(0), GOAL, &mut rng), None);
        assert_eq!(rng.next_u64(), Rng::new(5).next_u64(), "no number taken");
    }
    let mut s = field(&[&off(17.0)]);
    assert!(drawn(&s, GOAL).1[0] > 0, "17 m off");
    s.tuning.spacing.lane_draw = None;
    assert!(drawn(&s, GOAL).1[0] > 0, "17 m off, the lane draw off");
    let mut s = field(&[&off(13.0)]);
    s.tuning.spacing.objective_way = Some(ObjectiveWayTuning { away_m: Metres::of(10.0), ..ObjectiveWayTuning::default() });
    assert!(drawn(&s, GOAL).1[0] > 0, "13 m off at an away_m of 10");
}

/// The limits: 1.3 times the direct way's cost, 10 s more at the bots' walking speed, whichever is less. A route over the
/// limit is never drawn.
#[test]
fn a_way_costs_no_more_than_the_limits() {
    let set = ObjectiveWayTuning::default();
    assert!((most_m(40.0, &set) - 52.0).abs() < 1e-3);
    assert!((most_m(200.0, &set) - (200.0 + 10.0 * pincer::SPEED_MPS)).abs() < 1e-3);
    let mut s = field(&[&WIDE]);
    assert!(drawn(&s, GOAL).1[0] > 0);
    s.tuning.spacing.objective_way = Some(ObjectiveWayTuning { dearer: Positive::of(1.02), ..set });
    assert_eq!(drawn(&s, GOAL).1[0], 0, "over 1.02 times");
    s.tuning.spacing.objective_way = Some(ObjectiveWayTuning { extra_s: Positive::of(0.5), ..set });
    assert_eq!(drawn(&s, GOAL).1[0], 0, "over half a second more");
}

/// A known enemy by a waypoint takes the route out while the direct way has none by it; with one by the direct way too, it stays.
#[test]
fn a_known_enemy_by_the_route_keeps_the_direct_way() {
    let mut s = field(&[&WIDE]);
    s.enemy(9, 1, Vec3::new(61.0, 0.0, 68.0), Some(Source::Seen));
    assert_eq!(drawn(&s, GOAL).1[0], 0);
    s.enemy(10, 1, GOAL, Some(Source::Seen));
    assert!(drawn(&s, GOAL).1[0] > 0);
    // One no sense of the team's gave is no reason.
    let mut s = field(&[&WIDE]);
    s.enemy(9, 1, Vec3::new(61.0, 0.0, 68.0), None);
    assert!(drawn(&s, GOAL).1[0] > 0);
}

/// Of two equal routes a bot draws the one no mate was drawn on lately more often; an old claim counts for nothing. A mate killed by a
/// route's waypoints makes it rarer against the direct way.
#[test]
fn mates_on_a_route_and_killed_by_it_make_it_rarer() {
    let claimed = |ago_ms: u32| {
        let mut s = field(&[&WIDE, &WIDE]);
        s.bot(4, 0, Vec3::new(10.0, 0.0, 30.0));
        let now = s.view.clock;
        s.team.claim_route(4, 0, 0, now - ago_ms, now);
        drawn(&s, GOAL).1
    };
    let [with, without] = claimed(1_000);
    assert!(with + 30 < without, "{with} {without}");
    let [old, other] = claimed(16_000);
    assert!(old.abs_diff(other) < 60, "{old} {other}");
    let mut s = field(&[&WIDE]);
    let before = drawn(&s, GOAL).1[0];
    let time = s.view.clock - 1_000;
    s.team.combat.danger.push(DangerSpot { at: WIDE[1], time, victim: 4 });
    let after = drawn(&s, GOAL).1[0];
    assert!(after > 0 && after + 30 < before, "{before} {after}");
}

/// The routes left for a walk of bot 0 from `from` to `goal` and the direct way's share of the draw ([`choices`], no enemy known and no
/// mate), each leg's length the floors' route's in place of the regions' cost.
fn by_the_floors(s: &Scenario, from: Vec3, goal: Vec3) -> (usize, f32) {
    let (cx, set) = (s.cx(0), ObjectiveWayTuning::default());
    let side = cx.bot.side.expect("a side");
    let regions = way_through(cx.tactics, &[from, goal], &|_| true).map(|way| way.points).unwrap_or_default();
    let leg_m = |leg: &[Vec3]| Some(cx.tactics.route(leg[0], leg[1], cx.now, Some(side))?.length());
    let floors = |stops: &[Vec3]| stops.windows(2).map(leg_m).sum::<Option<f32>>();
    let Some(direct) = floors(&[from, goal]) else {
        return (0, 1.0);
    };
    let weights: Vec<f32> = cx
        .tactics
        .routes_of(side)
        .filter_map(|row| waypoints(&cx, row, goal))
        .filter(|way| farthest_off(way, &regions) >= set.away_m.get())
        .filter_map(|way| floors(&std::iter::once(from).chain(way).chain([goal]).collect::<Vec<_>>()))
        .filter(|&length| length <= most_m(direct, &set))
        .map(|length| human_weight(length / direct))
        .collect();
    (weights.len(), 1.0 / (1.0 + weights.iter().sum::<f32>()))
}

/// The draw on the built Research maps with the real table (`SRP_BOT_ROUTES`), from each side's spawns (the one nearest their middle) to
/// each unit's best stand of no price: a line each with the routes that fit, those left by `away_m`, the direct way's share of
/// the draw and its walk; the same two with every leg's length the floors' route's in place of the regions' cost (the regions' error at
/// the waypoints); and the draw's thread CPU time. Then the means and the worst draw. Nothing is asserted but that every map was read.
#[test]
#[ignore = "needs SRP_GAME_DATA, SRP_BOT_ROUTES, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps); run alone"]
fn the_draws_shares_on_the_real_maps() {
    use crate::v026g::bots::maps::{AT_ONCE, AtLoad, KEEP};
    use crate::v026g::bots::routes::RouteTable;
    use crate::v026g::bots::unit_spots::{Ground, UnitSpot, UnitSpots, built_tactics};
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
    let table = RouteTable::load(std::env::var_os("SRP_BOT_ROUTES").expect("SRP_BOT_ROUTES").as_ref()).unwrap();
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
    let tuning = crate::v026g::bots::tuning::Tuning::default();
    eprintln!("map\tside\tgoal\tdirect_m\tdirect_s\tfit\tleft\tdirect_share\tfloors_left\tfloors_share\tcpu_us");
    let mode = Mode::Research;
    // Of each objective-side 35 m off or more: the routes that fit, those left, the direct way's share; the last two by the floors.
    let mut all: Vec<(usize, usize, f32, usize, f32)> = Vec::new();
    let mut worst_us = 0;
    for level in 1..=8u8 {
        let project = format!("level_{level:02}/day_{}", mode.rules().number());
        let tactics = built
            .split(':')
            .filter(|folder| !folder.is_empty())
            .find_map(|folder| {
                let store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(folder.into()), &tuning, AtLoad::Refuse);
                built_tactics(&store, &project).ok()
            })
            .unwrap_or_else(|| panic!("{project}: built in none of the folders"));
        let map = survarium::v026g::maps::all().iter().find(|map| map.project == project).expect("a map of the server's");
        let units = UnitSpots::build(&tactics, map.research.expect("its units"));
        let free = |unit: &UnitSpot| unit.stands.iter().find(|stand| !matches!(stand.ground, Ground::Priced { .. })).map(|stand| stand.at);
        let goals: Vec<Vec3> = units.units().iter().filter_map(free).collect();
        let mut s = Scenario::field(mode);
        s.tuning.spacing.objective_way = Some(ObjectiveWayTuning::default());
        s.tactics = tactics;
        s.tactics.set_routes(table.for_map(level, mode.rules()));
        let spawns = s.tactics.world.map.spawns.clone();
        for side in [0, 1] {
            let own: Vec<Vec3> = spawns.iter().filter(|spawn| spawn.team == side).map(|spawn| spawn.position).collect();
            let middle = own.iter().fold(Vec3::ZERO, |sum, &at| sum + at) * (1.0 / own.len().max(1) as f32);
            let from = own.iter().copied().min_by(|a, b| a.distance_xz(middle).total_cmp(&b.distance_xz(middle))).expect("spawns");
            s.side = Some(side);
            s.view.places.clear();
            s.bot(0, 0, from);
            for (goal, &at) in goals.iter().enumerate() {
                if from.distance_xz(at) < APPROACH_MIN_M {
                    continue;
                }
                let count = |s: &Scenario| choices(&s.cx(0), at).unwrap_or_default();
                let direct = way_through(&s.tactics, &[from, at], &|_| true).map_or(f32::NAN, |way| way.cost);
                let began = crate::v026g::bots::cpu_time::thread();
                let left = count(&s);
                let cpu_us = (crate::v026g::bots::cpu_time::thread() - began).as_micros();
                worst_us = worst_us.max(cpu_us);
                let share = 1.0 / (1.0 + left.iter().map(|choice| choice.weight).sum::<f32>());
                let (floors, floors_share) = by_the_floors(&s, from, at);
                s.tuning.spacing.objective_way = Some(ObjectiveWayTuning { away_m: Metres::of(0.0), ..ObjectiveWayTuning::default() });
                let fit = count(&s).len();
                s.tuning.spacing.objective_way = Some(ObjectiveWayTuning::default());
                let direct_s = direct / pincer::SPEED_MPS;
                let left_n = left.len();
                eprintln!(
                    "{project}\t{side}\t{goal}\t{direct:.0}\t{direct_s:.0}\t{fit}\t{left_n}\t{share:.2}\t{floors}\t{floors_share:.2}\t{cpu_us}"
                );
                all.push((fit, left.len(), share, floors, floors_share));
            }
        }
    }
    let mean = |of: Vec<f32>| of.iter().sum::<f32>() / of.len().max(1) as f32;
    for (how, left, share) in [
        ("regions", all.iter().map(|a| a.1).collect::<Vec<_>>(), all.iter().map(|a| a.2).collect::<Vec<_>>()),
        ("floors", all.iter().map(|a| a.3).collect(), all.iter().map(|a| a.4).collect()),
    ] {
        let with: Vec<f32> = left.iter().zip(&share).filter(|(left, _)| **left > 0).map(|(_, &share)| share).collect();
        eprintln!(
            "by the {how}: {} objective-sides, {:.1} routes left; the direct way's share {:.2}, {:.2} on the {} with a route left",
            all.len(),
            mean(left.iter().map(|&left| left as f32).collect()),
            mean(share.clone()),
            mean(with.clone()),
            with.len()
        );
    }
    eprintln!("{:.1} routes fit; the worst draw {worst_us} us of thread CPU", mean(all.iter().map(|a| a.0 as f32).collect()));
}

/// The walk goes from waypoint to waypoint, its legs marked (`Intent::way_drawn`), and is the play's own near the goal. A waypoint
/// turned bad (a search proved no way to it, a held shooter's lane over it) or no nearer the goal than the bot is passed by.
#[test]
fn the_walk_goes_by_its_waypoints_and_past_the_bad_ones() {
    let via = Via { at: WIDE[0], rest: WIDE[1..].to_vec(), route: 0, drawn: 0 };
    let next = |s: &Scenario| {
        let cx = s.cx(0);
        via.clone().onward(&cx, GOAL).map(|via| {
            let leg = via.leg(&cx);
            assert!(leg.way_drawn && matches!(leg.go, Go::To { at, .. } if at == via.at), "{leg:?}");
            via.at
        })
    };
    let mut s = field(&[]);
    assert_eq!(next(&s), Some(WIDE[0]));
    s.no_way_to = vec![(WIDE[0], s.view.clock + 1_000)];
    assert_eq!(next(&s), Some(WIDE[1]), "no way to the first");
    s.no_way_to.clear();
    let line = HeldLine::for_test(7, 15, Vec3::new(46.0, 0.0, 70.0), &[WIDE[0]], Some(s.view.clock));
    assert!(line.covers(WIDE[0]) && !line.covers(WIDE[1]));
    s.team.orders.threat = Arc::new(Picture { held: vec![line], ..Picture::default() });
    assert_eq!(next(&s), Some(WIDE[1]), "the first in a held shooter's lane");
    s.team.orders.threat = Arc::default();
    s.bot(0, 0, WIDE[0]);
    assert_eq!(next(&s), Some(WIDE[1]), "at the first");
    s.bot(0, 0, Vec3::new(50.0, 0.0, 40.0));
    assert_eq!(next(&s), Some(WIDE[1]), "nearer the goal than the first");
    s.bot(0, 0, Vec3::new(80.0, 0.0, 36.0));
    assert_eq!(next(&s), None, "near the goal: the play's own walk");
}

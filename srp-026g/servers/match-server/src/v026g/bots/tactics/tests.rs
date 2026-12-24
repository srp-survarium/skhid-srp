use super::super::path::{self, Route};
use super::super::rng::Rng;
use super::super::route_filter::RouteFilter;
use super::super::tuning::Exposure;
use super::super::view::still_eye;
use super::carrier::CARRIER_PIT_FLOORS;
use super::carrier::CARRIER_PIT_WALK_M;
use super::route_search::ROUTE_ALL_MATCH_KEPT_TEAM;
use super::spots::EXPOSURE_POINTS;
use super::spots::HIGH_CREDIT_M;
use super::spots::spots_keep_staggered;
use super::walk_up::WALK_UP_MAX_FLOORS;
use super::way_out::ESCAPE_PLAN_ITERS;
use super::way_out::EscapeScratch;
use super::way_out::STEP_OUT_CANDIDATES;
use super::way_out::mild;
use super::*;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};
use mapdata::{MapData, RayTree, Spawn, Triangle, WalkGrid};

use crate::v026g::bots::body::tests::{floor, wall_x};

/// An 80 x 40 m field: side 0 spawns at x = 5, side 1 at x = 75, a
/// wall across x = 40 from z = 0 to 25 (the way round is past z = 25).
pub(crate) fn field() -> Arc<World> {
    field_with(|_| {})
}

/// [`field`] with its map data changed by `edit` (containers,
/// batteries).
pub(crate) fn field_with(edit: impl FnOnce(&mut MapData)) -> Arc<World> {
    field_with_solids(&[], edit)
}

/// [`field_with`] with `solids` (more triangles) in its geometry.
pub(crate) fn field_with_solids(solids: &[Triangle], edit: impl FnOnce(&mut MapData)) -> Arc<World> {
    static GRIDS: LazyLock<MadeOnce> = LazyLock::new(MadeOnce::default);
    let triangles = field_triangles(solids);
    field_on(GRIDS.get(&triangles, |grid| grid), &triangles, edit)
}

/// [`field_with_solids`] with a grid that keeps the walkers' level, as every map's does (`mapdata::GridExtras::apply`): the use of an
/// artefact asks it (`WalkGrid::walkers_level_along`).
pub(crate) fn field_with_level(solids: &[Triangle], edit: impl FnOnce(&mut MapData)) -> Arc<World> {
    static GRIDS: LazyLock<MadeOnce> = LazyLock::new(MadeOnce::default);
    let triangles = field_triangles(solids);
    field_on(GRIDS.get(&triangles, |grid| grid.with_client_walker(&triangles)), &triangles, edit)
}

/// The field's ground and wall, and `solids`.
fn field_triangles(solids: &[Triangle]) -> Vec<Triangle> {
    let mut triangles = floor(0.0, 0.0, 80.0, 40.0, 0.0).to_vec();
    triangles.extend(wall_x(40.0, 0.0, 25.0));
    triangles.extend_from_slice(solids);
    triangles
}

/// The field's walk grids by their geometry ([`mapdata::grid_key`]), each made once for all the tests of a run: one takes a hundred seconds
/// of processor time, and hundreds of tests stand on the same.
#[derive(Default)]
struct MadeOnce(Mutex<HashMap<u64, Arc<OnceLock<Arc<WalkGrid>>>>>);

impl MadeOnce {
    /// The grid of `triangles`, finished by `finish`, which is the same for every grid kept here.
    fn get(&self, triangles: &[Triangle], finish: impl FnOnce(WalkGrid) -> WalkGrid) -> Arc<WalkGrid> {
        let (area, cell, body) = ([0.0, 0.0, 80.0, 40.0], 0.25, mapdata::Body::default());
        let key = mapdata::grid_key(triangles, area, cell, body, &[]);
        // The list is free again while a grid is made: others are made beside it.
        let grid = self.0.lock().expect("no test fails while it has the list").entry(key).or_default().clone();
        grid.get_or_init(|| finish(WalkGrid::build(triangles, area, cell, body)).into()).clone()
    }
}

/// The field on `grid`, which is made of `triangles`.
fn field_on(grid: Arc<WalkGrid>, triangles: &[Triangle], edit: impl FnOnce(&mut MapData)) -> Arc<World> {
    let spawn = |team: i32, x: f32, z: f32| Spawn {
        position: Vec3::new(x, 0.0, z),
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    let mut map = MapData {
        spawns: vec![
            spawn(0, 5.0, 10.0),
            spawn(0, 5.0, 20.0),
            spawn(1, 75.0, 10.0),
            spawn(1, 75.0, 20.0),
        ],
        ..MapData::default()
    };
    edit(&mut map);
    Arc::new(World::assemble(map, grid, RayTree::build(triangles).into()))
}

/// The walkers' level is a wall they bump into, and nothing that only bullets meet.
#[test]
fn the_walkers_level_has_none_of_what_only_bullets_meet() {
    let field = Arc::try_unwrap(field_with_level(&wall_x(20.0, 10.0, 20.0), |_| {})).ok().expect("a new world");
    let bush = RayTree::build(&wall_x(20.0, 25.0, 35.0));
    let world = World::assemble(field.map, field.grid, bush.into());
    let along = |z: f32| world.grid.walkers_level_along(Vec3::new(18.0, 1.0, z), Vec3::new(1.0, 0.0, 0.0), 3.0);
    assert!(along(15.0).is_some_and(|m| (m - 2.0).abs() < 0.01), "{:?}", along(15.0));
    assert!(world.sight.ray_hits(Vec3::new(18.0, 1.0, 30.0), Vec3::new(1.0, 0.0, 0.0), 3.0) && along(30.0).is_none(), "{:?}", along(30.0));
    assert_eq!(world.grid.walkers_level_along(Vec3::new(18.0, 1.0, 15.0), Vec3::new(1.0, 0.0, 0.0), 1.5), None, "out of reach");
}

/// An edit of [`field_with`] for a match where every player is alone: the two teams' spawn points are solo points.
pub(crate) fn solo_points(map: &mut MapData) {
    for spawn in &mut map.spawns {
        spawn.team = survarium::v026g::maps::SOLO_TEAM;
    }
}

/// [`field_with_solids`] with the grid's table of open sides (`kin::Edge::ClientWalksOff`, at the support
/// [`crate::v026g::bots::body::SUPPORT_M`]).
pub(crate) fn field_with_open_sides(solids: &[Triangle]) -> Arc<World> {
    static GRIDS: LazyLock<MadeOnce> = LazyLock::new(MadeOnce::default);
    let triangles = field_triangles(solids);
    let open = |grid: WalkGrid| grid.with_open_sides(&triangles, crate::v026g::bots::body::SUPPORT_M);
    field_on(GRIDS.get(&triangles, open), &triangles, |_| {})
}

/// [`MILD_HIT_PS`] is of a body's health, `[0, 1]`: a zone that kills
/// a whole body within a crossing of 2 s (Vostok Radar Station's and
/// Cologne's 1.2 a second, Tarakanovsky Fort's 0.8) is not mild; one that
/// takes under a tenth of it (Mamayev Kurgan's fire soft damage, 0.04)
/// is.
#[test]
fn a_mild_zone_takes_under_a_tenth_of_health_in_a_crossing_of_2_s() {
    let per_s = |max_hit: f32| {
        mapdata::Damage {
            max_hit,
            parts: 2,
            continuous: true,
            ..mapdata::Damage::default()
        }
        .raw()
    };
    for deadly in [0.6, 0.4] {
        assert!(2.0 * per_s(deadly) >= 1.0);
        assert!(!mild(per_s(deadly)), "{}", per_s(deadly));
    }
    assert!(2.0 * per_s(0.02) <= 0.1);
    assert!(mild(per_s(0.02)));
}

/// [bot CPU] A soft-filtered search answered from a kept one that ended over the whole grid with no way equals a fresh
/// search, on every start asked (inside the shut ring, where a way is found, and outside it, where none is), asked again,
/// and after the zone in the ring's gap switched. The world: a ring of floors 4-5 m round the goal shut by the filter's soft
/// part but for its gap toward electric zone b, which shuts the gap while it is on.
#[test]
fn a_kept_soft_no_way_is_the_fresh_search_on_every_start_and_after_a_switch() {
    use crate::v026g::bots::anomalies::Anomalies;
    use crate::v026g::bots::anomalies::tests::electric_map;
    let grid = WalkGrid::build(&floor(0.0, 0.0, 40.0, 40.0, 0.0), [0.0, 0.0, 40.0, 40.0], 0.25, mapdata::Body::default());
    let world = Arc::new(World::assemble(electric_map(), grid.into(), RayTree::build(&[]).into()));
    let (goal_at, zone_b) = (Vec3::new(30.0, 0.0, 26.0), Vec3::new(30.0, 0.0, 20.0));
    let ring_world = world.clone();
    let filter = RouteFilter::open().avoiding_floors(move |n| {
        let at = ring_world.grid.position(n);
        let d = at.distance_xz(goal_at);
        !(4.0..=5.0).contains(&d) || at.distance_xz(zone_b) <= 2.0
    });
    assert!(filter.has_soft() && !filter.weighs());
    let kept = Tactics::new(world.clone(), 0.5);
    let fresh = |time: u32| {
        let mut t = Tactics::new(world.clone(), 0.5);
        t.hazards.attach(Anomalies::new(&world.map, 0x8000_0042));
        t.hazards.advance(time);
        t
    };
    let mut kept = kept;
    kept.hazards.attach(Anomalies::new(&world.map, 0x8000_0042));
    kept.hazards.advance(2_000);
    let grid = &world.grid;
    let goal = grid.locate(goal_at, 0.3).unwrap();
    let answer = |t: &Tactics, start: NodeId, time: u32| {
        let mut iters = usize::MAX;
        let route = t.start_route(start, goal, Access { time, side: Some(0), objective: false }, &filter, &mut iters).ok().expect("ends within its floors");
        (route.map(|r| format!("{r:?}")), path::last_end())
    };
    let switch = kept.hazards.next_switch(grid.locate(zone_b, 0.3).unwrap()).unwrap();
    let starts: Vec<NodeId> = (0..grid.len() as NodeId).step_by(97).chain([grid.locate(Vec3::new(5.0, 0.0, 5.0), 0.3).unwrap()]).collect();
    let (mut none, mut found) = (0, 0);
    let hits_before = path::noway_memo::counts()[path::noway_memo::HITS];
    for (phase, time) in [(0, 2_000), (1, switch + crate::v026g::bots::hazards::SWITCH_MARGIN_MS + 500)] {
        if phase == 1 {
            kept.hazards.advance(time);
        }
        let reference = fresh(time);
        for &start in &starts {
            let want = answer(&reference, start, time);
            none += usize::from(want.0.is_none());
            found += usize::from(want.0.is_some());
            assert_eq!(answer(&kept, start, time), want, "phase {phase} start {start}: first ask");
            assert_eq!(answer(&kept, start, time), want, "phase {phase} start {start}: asked again");
        }
    }
    assert!(none > 0 && found > 0, "{none} without a way, {found} with one");
    assert!(path::noway_memo::counts()[path::noway_memo::HITS] > hits_before, "a start asked again was answered from the kept search");
}

/// The set of floors a walk up gets to is the hash set's, floor for
/// floor, for points across the grid and radii (the spot lists made
/// from it are then the same), and the kept set is the one made.
#[test]
fn the_walk_up_set_is_the_reference_set_floor_for_floor() {
    let t = Tactics::new(tests::platform_world(), 1.0);
    let grid = &t.world.grid;
    let mut rng = Rng::new(7);
    let mut nonempty = 0;
    for i in 0..300 {
        let around = Vec3::new(rng.range(0.0, 70.0), rng.range(-1.0, 6.0), rng.range(0.0, 45.0));
        let radius = [4.0, 12.0, 30.0, 80.0][i % 4];
        let reference = t.walk_up_reference(around, radius);
        let set = t.walk_up_set(around, radius);
        nonempty += usize::from(!reference.is_empty());
        for node in 0..grid.len() as NodeId {
            assert_eq!(t.walk_up_has(&set, node), reference.contains(&node), "{around:?} {radius} {node}");
        }
        assert!(Arc::ptr_eq(&set, &t.walk_up_set(around, radius)));
    }
    assert!(nonempty > 20, "{nonempty}");
}

/// [bot CPU] M4: the set asked a floor at a time, the search going only as far as each answer needs, in any order (here
/// last floor first, then a shuffled order), is the whole search's set; a floor of another part of the Walk links than the
/// start is never in it.
#[test]
fn the_walk_up_set_asked_in_any_order_is_the_whole_search() {
    let t = Tactics::new(tests::platform_world(), 1.0);
    let grid = &t.world.grid;
    let mut rng = Rng::new(11);
    let mut other_part = 0;
    for i in 0..120 {
        let around = Vec3::new(rng.range(0.0, 70.0), rng.range(-1.0, 6.0), rng.range(0.0, 45.0));
        let radius = [4.0, 12.0, 30.0, 80.0][i % 4];
        let reference = t.walk_up_reference(around, radius);
        let backwards = t.walk_up_start(around, radius);
        for node in (0..grid.len() as NodeId).rev() {
            assert_eq!(t.walk_up_has(&backwards, node), reference.contains(&node), "{around:?} {radius} {node}");
        }
        let shuffled = t.walk_up_start(around, radius);
        let mut order: Vec<NodeId> = (0..grid.len() as NodeId).collect();
        for k in (1..order.len()).rev() {
            order.swap(k, (rng.next_u64() % (k as u64 + 1)) as usize);
        }
        for node in order {
            assert_eq!(t.walk_up_has(&shuffled, node), reference.contains(&node), "{around:?} {radius} {node}");
        }
        if let Some(start) = grid.locate(around, LOCATE_M) {
            for node in 0..grid.len() as NodeId {
                if t.base.walk_parts.of(node) != t.base.walk_parts.of(start) {
                    other_part += 1;
                    assert!(!reference.contains(&node));
                }
            }
        }
    }
    assert!(other_part > 0, "the platform world has floors in other parts");
}

/// The same on the real maps, where the search is cut by its cap too.
/// Run with `SRP_MAPDATA_DIR` set, in release.
#[test]
#[ignore = "needs the private map files"]
fn the_walk_up_set_is_the_reference_set_on_the_real_maps() {
    let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
        panic!("set SRP_MAPDATA_DIR");
    };
    let (mut cut, mut checked) = (0, 0);
    let (mut old_t, mut new_t, mut kept_t) = (std::time::Duration::ZERO, std::time::Duration::ZERO, std::time::Duration::ZERO);
    for level in 1..=8u8 {
        for mode in [2u8, 4] {
            let path = std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
            let map = mapdata::MapData::read(&path).unwrap();
            let world = Arc::new(World::build(map, mapdata::CELL, mapdata::Body::default()));
            let t = Tactics::new(world, 1.0);
            let grid = &t.world.grid;
            let mut rng = Rng::new(u64::from(level) * 10 + u64::from(mode));
            for i in 0..25 {
                let Some(spawn) = t.world.map.spawns.get(i % t.world.map.spawns.len().max(1)) else {
                    break;
                };
                let around = spawn.position
                    + Vec3::new(rng.range(-60.0, 60.0), 0.0, rng.range(-60.0, 60.0));
                let radius = [30.0, 45.0, 65.0][i % 3];
                let start = std::time::Instant::now();
                let reference = t.walk_up_reference(around, radius);
                old_t += start.elapsed();
                let start = std::time::Instant::now();
                let set = t.walk_up_set(around, radius);
                new_t += start.elapsed();
                let start = std::time::Instant::now();
                let _ = t.walk_up_set(around, radius);
                kept_t += start.elapsed();
                cut += usize::from(reference.len() >= WALK_UP_MAX_FLOORS);
                checked += 1;
                let in_set = (0..grid.len() as NodeId).filter(|&n| t.walk_up_has(&set, n)).count();
                assert_eq!(in_set, reference.len(), "{level} {mode} {around:?} {radius}");
                assert!(reference.iter().all(|&n| t.walk_up_has(&set, n)));
            }
        }
    }
    eprintln!("walk-up sets checked {checked}, cut by the cap {cut}");
    eprintln!(
        "per set: old {:?}, new (made) {:?}, kept {:?}",
        old_t / checked as u32,
        new_t / checked as u32,
        kept_t / checked as u32
    );
}

/// [A276] The progress table is made with the base, off the match loop, as its first ask would have made it: a
/// poll never builds it (the opening commander tick's first Roam start did, 104-214 ms of a poll).
#[test]
fn the_progress_table_is_made_with_the_base() {
    let world = field();
    let tactics = Tactics::new(world.clone(), 1.0);
    let built = progress::Progress::build(&world.grid, &tactics.base.regions, &world.map.spawns);
    assert_eq!(tactics.base.progress, built);
    let a = tactics.progress_at(Vec3::new(5.0, 0.0, 10.0), 0);
    assert_eq!(a, built.at(&world.grid, &tactics.base.regions, Vec3::new(5.0, 0.0, 10.0), 0));
}

/// What the progress table (R2: two grid floods) costs next to the whole
/// base, per offered map. Run with `SRP_MAPDATA_DIR` set, in release:
/// `cargo test -p match-server --release progress_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement; needs the private map files"]
fn progress_cost_on_the_real_maps() {
    let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
        panic!("set SRP_MAPDATA_DIR");
    };
    for level in 1..=8u8 {
        for mode in [2u8, 4] {
            let path = std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
            let map = mapdata::MapData::read(&path).unwrap();
            let world = Arc::new(World::build(map, mapdata::CELL, mapdata::Body::default()));
            let start = std::time::Instant::now();
            let base = TacticsBase::build(world.clone(), 1.0);
            let whole = start.elapsed();
            let mut each = Vec::new();
            for _ in 0..5 {
                let start = std::time::Instant::now();
                let again = progress::Progress::build(&world.grid, &base.regions, &world.map.spawns);
                each.push(start.elapsed());
                assert_eq!(&again, base.progress());
            }
            each.sort();
            let known = (0..base.regions.len() as u32)
                .filter(|&r| base.progress().of_region(r, 0) != progress::UNKNOWN)
                .count();
            if known == 0 {
                for sp in &world.map.spawns {
                    eprintln!(
                        "  no numbers, spawn team {} at {:?}: locate 1.5 {:?}, 3 {:?}, 8 {:?}",
                        sp.team,
                        sp.position,
                        world.grid.locate(sp.position, 1.5),
                        world.grid.locate(sp.position, 3.0),
                        world.grid.locate(sp.position, 8.0)
                    );
                }
            }
            let teams: std::collections::BTreeSet<i32> = world.map.spawns.iter().map(|s| s.team).collect();
            eprintln!(
                "progress level {level} day {mode}: teams {teams:?} known regions {known} floors {} regions {} progress median {:?} min {:?} max {:?}, whole base {:?}",
                world.grid.len(),
                base.regions.len(),
                each[2],
                each[0],
                each[4],
                whole
            );
        }
    }
}

/// F4: a stuck body finds the ledge it can jump up (more than the
/// client's step of 0.6 m, at most 0.95 m) a metre ahead of it along its
/// facing, and nothing else: not a step it walks up, not a ledge over
/// the standing jump, not one behind it or far to a side.
#[test]
fn ledge_ahead_finds_only_a_ledge_a_standing_jump_gets_up() {
    let at_east = -std::f32::consts::FRAC_PI_2; // `kin::forward` = +x
    let ledge = |rise: f32| {
        let platform = floor(30.0, 0.0, 40.0, 40.0, rise);
        Tactics::new(field_with_solids(&platform, |_| {}), 1.0)
    };
    let feet = Vec3::new(29.4, 0.0, 10.0);
    let near = |rise: f32| ledge(rise).ledge_ahead(feet, at_east);
    let got = near(0.8).expect("a ledge of 0.8 m");
    assert!((got - 0.8).abs() < 0.05, "{got}");
    assert!(near(0.5).is_none(), "a step the client walks up");
    assert!(near(1.2).is_none(), "over the standing jump");
    assert!(near(3.0).is_none(), "a wall");
    let tactics = ledge(0.8);
    let west = std::f32::consts::FRAC_PI_2;
    assert!(tactics.ledge_ahead(feet, west).is_none(), "behind it");
    assert!(
        tactics
            .ledge_ahead(Vec3::new(27.0, 0.0, 10.0), at_east)
            .is_none(),
        "2.6 m off"
    );
    assert!(
        tactics.ledge_ahead(feet, std::f32::consts::PI).is_none(),
        "to the side of its facing"
    );
}

/// A271: a stuck body's escape has a floor under its way on a top it walks along, and none where the way goes over the
/// top's edge (a 3 m drop) or along a 0.25 m rail off its side.
#[test]
fn a_floor_free_step_keeps_to_the_floor_under_it() {
    let top = floor(30.0, 0.0, 40.0, 40.0, 3.0);
    let tactics = Tactics::new(field_with_solids(&top, |_| {}), 1.0);
    let feet = Vec3::new(31.0, 3.0, 10.0);
    assert!(tactics.floor_free_step(feet, feet + Vec3::new(3.0, 0.0, 0.0)), "along the top");
    assert!(tactics.floor_free_step(feet, feet + Vec3::new(0.0, 0.0, 3.0)), "across it");
    assert!(!tactics.floor_free_step(feet, feet + Vec3::new(-3.0, 0.0, 0.0)), "over its edge");
    let rail = floor(50.0, 0.0, 50.25, 40.0, 3.0);
    let tactics = Tactics::new(field_with_solids(&rail, |_| {}), 1.0);
    let feet = Vec3::new(50.12, 3.0, 10.0);
    assert!(tactics.floor_free_step(feet, feet + Vec3::new(0.0, 0.0, 3.0)), "along the rail");
    assert!(!tactics.floor_free_step(feet, feet + Vec3::new(-2.1, 0.0, 2.1)), "back-diagonal off it");
}

/// [ledge-drop escape] The same top, 3 m over the field: the way over its edge is a drop within the harmless fall onto the
/// field the routes go on from; a way along the top is no drop (the floor-kept escape's).
#[test]
fn a_drop_free_step_takes_the_way_down_off_a_top() {
    let top = floor(30.0, 0.0, 40.0, 40.0, 3.0);
    let tactics = Tactics::new(field_with_solids(&top, |_| {}), 1.0);
    let feet = Vec3::new(31.0, 3.0, 10.0);
    let fall = tactics.drop_free_step(feet, feet + Vec3::new(-2.0, 0.0, 0.0)).expect("down off the edge");
    assert!((fall - 3.0).abs() < 0.1, "{fall}");
    assert_eq!(tactics.drop_free_step(feet, feet + Vec3::new(2.0, 0.0, 0.0)), None, "along the top");
}

#[test]
fn routes_keep_out_of_the_other_sides_spawn_area_unless_bound_for_its_container() {
    let tactics = Tactics::new(field(), 1.0);
    // From side 0's spawn to beside side 1's area: out of its own, never
    // into theirs.
    let route = tactics
        .route(
            Vec3::new(5.0, 0.0, 10.0),
            Vec3::new(52.0, 0.0, 10.0),
            0,
            Some(0),
        )
        .unwrap();
    let mut s = 0.0;
    while s < route.length() {
        let at = route.point_at(s);
        assert!(!tactics.in_spawn_area(at, Some(1)), "{at:?}");
        s += 0.5;
    }
    // Bound for their container (inside their area): it may go in.
    let into = tactics
        .route_for(
            Vec3::new(5.0, 0.0, 10.0),
            Vec3::new(72.0, 0.0, 12.0),
            Access { time: 0, side: Some(0), objective: true },
        )
        .unwrap();
    assert!(into.end().distance_xz(Vec3::new(72.0, 0.0, 12.0)) < 1.0);
    assert!(
        tactics
            .route(
                Vec3::new(5.0, 0.0, 10.0),
                Vec3::new(72.0, 0.0, 12.0),
                0,
                Some(0)
            )
            .is_none()
    );
    // A goal in their spawn area is no goal.
    assert!(!tactics.fine_goal(Vec3::new(75.0, 0.0, 15.0), 0, Some(0)));
    assert!(tactics.fine_goal(Vec3::new(40.0, 0.0, 35.0), 0, Some(0)));
    // The exits of side 1 are out of every spawn area, 30-60 m from it.
    let exits = tactics.exits(1);
    assert!(!exits.is_empty());
    for exit in exits {
        assert!(!tactics.in_spawn_area(*exit, None));
        assert!(exit.distance_xz(Vec3::new(75.0, 0.0, 15.0)) < 62.0);
    }
}

/// The base's build is fixed: a change to it (or to the searches its
/// exits come from) fails here until [`TACTICS_ALGO`] is raised and
/// the pin updated, so a stored base of the old build is never read.
#[test]
fn the_base_and_its_digest_are_fixed() {
    let base = TacticsBase::build(field(), 1.0);
    assert_eq!(base.digest(), PINNED_FIELD);
    assert_eq!(TACTICS_ALGO, 6);
}

const PINNED_FIELD: u64 = 12_819_751_969_917_451_692;

/// A side's exits when their spawns' centre is a floor no walk reaches: side 1 spawns on a block 3 m high (as level_05/day_2's
/// raised spawn, left by a drop no way climbs), so no way from side 0 ends there. Side 0's way out still heads toward them
/// as far as the ground goes: its exits are there (before, a side with every such walk failed had none, and the other
/// team's bots had no exit of it to hold).
#[test]
fn a_side_has_exits_when_their_spawns_centre_is_out_of_reach() {
    let swap = |t: mapdata::Triangle| mapdata::Triangle { v: t.v.map(|p| Vec3::new(p.z, p.y, p.x)), walker: t.walker };
    let wall_z = |z: f32, x0: f32, x1: f32| wall_x(z, x0, x1).map(swap);
    let mut block: Vec<mapdata::Triangle> = floor(72.0, 8.0, 78.0, 22.0, 3.0).to_vec();
    block.extend(wall_x(72.0, 8.0, 22.0));
    block.extend(wall_x(78.0, 8.0, 22.0));
    block.extend(wall_z(8.0, 72.0, 78.0));
    block.extend(wall_z(22.0, 72.0, 78.0));
    let raise = |map: &mut MapData| map.spawns.iter_mut().filter(|s| s.team == 1).for_each(|s| s.position.y = 3.0);
    let base = TacticsBase::build(field_with_solids(&block, raise), 1.0);
    let grid = &base.world.grid;
    let from = grid.locate(Vec3::new(5.0, 0.0, 10.0), 1.5).expect("side 0's spawn floor");
    let centre = grid.locate(Vec3::new(75.0, 3.0, 15.0), LOCATE_M).expect("a floor on the block");
    assert!(grid.position(centre).y > 2.5, "the centre is on the block");
    assert!(path::plan_where(grid, from, centre, |_| true).is_none(), "no way climbs the block");
    let exits = base.exits(0);
    assert!(!exits.is_empty(), "side 0 has no exits");
    for exit in exits {
        assert!(!base.in_spawn_area(*exit));
        assert!(exit.distance_xz(Vec3::new(5.0, 0.0, 15.0)) < 62.0, "{exit:?}");
    }
    // Side 1's own way out (off the block, to side 0's open spawns) is the plain search's, as before.
    assert!(!base.exits(1).is_empty());
}

#[test]
fn a_written_base_reads_back_the_same_and_a_damaged_one_is_refused() {
    let dir = std::env::temp_dir().join(format!("srp-tactics-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(mapdata::built::tactics_file_name(9));
    let base = TacticsBase::build(field(), 1.0);
    base.write(&path, 9).unwrap();
    let read = TacticsBase::read(&path, 9, base.world.clone(), 1.0).unwrap();
    assert_eq!(read.digest(), base.digest());
    assert_eq!(read.exits(1), base.exits(1));
    assert!(TacticsBase::read(&path, 10, base.world.clone(), 1.0).is_err());
    // Read for another margin: the digest tells.
    assert!(TacticsBase::read(&path, 9, base.world.clone(), 2.0).is_err());
    let bytes = std::fs::read(&path).unwrap();
    for at in (0..bytes.len()).step_by(997).chain([bytes.len() - 1]) {
        let mut damaged = bytes.clone();
        damaged[at] ^= 0x41;
        std::fs::write(&path, &damaged).unwrap();
        assert!(
            TacticsBase::read(&path, 9, base.world.clone(), 1.0).is_err(),
            "byte {at}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn matches_share_one_base_and_keep_their_own_clocks() {
    let world = field();
    let base = Arc::new(TacticsBase::build(world.clone(), 1.0));
    assert_eq!(base.digest(), TacticsBase::build(world, 1.0).digest());
    assert_ne!(
        base.digest(),
        TacticsBase::build(base.world.clone(), 2.0).digest()
    );
    let (mut one, two) = (Tactics::of(base.clone(), MatchShape::Teams), Tactics::of(base.clone(), MatchShape::Teams));
    assert!(Arc::ptr_eq(one.base(), two.base()));
    assert_eq!(Arc::strong_count(&base), 3);
    // One match's clock is its own.
    one.hazards.pass_ms += 1;
    assert_ne!(one.hazards.pass_ms, two.hazards.pass_ms);
    // A match built alone answers as one on the shared base.
    let alone = Tactics::new(base.world.clone(), 1.0);
    assert_eq!(alone.base().digest(), base.digest());
    assert_eq!(alone.exits(1), two.exits(1));
}

/// A slab 6 m over the field (deeper than the harmless drop), its edges
/// kept: the side step keeps off them, inside it steps.
#[test]
fn no_side_step_onto_an_edge_over_a_fall() {
    let world = field_with_solids(&floor(50.0, 30.0, 56.0, 36.0, 6.0), |_| {});
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let middle = Vec3::new(53.0, 6.0, 33.0);
    let edge = Vec3::new(55.9, 6.0, 33.0);
    assert!(grid.near_fall(grid.locate(edge, 0.3).unwrap()));
    assert!(!grid.near_fall(grid.locate(middle, 0.3).unwrap()));
    assert!(!tactics.clear_step_for(middle, edge, 0, Some(0), false));
    assert!(tactics.clear_step_for(middle, Vec3::new(54.0, 6.0, 33.0), 0, Some(0), false));
    // The walk there is still a line on allowed floors.
    assert!(tactics.clear_line_for(middle, edge, 0, Some(0), false));
}

/// A slab 2 m over the field, its edges no wall (a lip: a drop the body
/// makes, no fall): the lip's band is the floors a body's width in from
/// its east edge.
fn lip_slab() -> Arc<World> {
    field_with_solids(&floor(50.0, 30.0, 56.0, 36.0, 2.0), |_| {})
}

/// The side step ends on a floor in a lip's band, and a stride there goes
/// over the lip: it is refused (the other side is clear), the line along
/// the band too; a body already in the band steps out of it over the
/// band's floors. With `clear_step_sees_lip` off every one is clear, as
/// it was.
#[test]
fn no_side_step_onto_a_lips_band() {
    let world = lip_slab();
    let grid = &world.grid;
    let mut tactics = Tactics::new(world.clone(), 1.0);
    let at = |x: f32, z: f32| Vec3::new(x, 2.0, z);
    let floor_at = |x: f32, z: f32| grid.locate(at(x, z), 0.3).unwrap();
    let (inside, band) = (floor_at(54.2, 33.0), floor_at(55.7, 33.0));
    assert!(grid.is_lip(floor_at(55.9, 33.0)));
    assert!(grid.near_lip(band) && !grid.near_lip(inside));
    assert!(!grid.near_fall(band), "a lip, not a fall");
    let step =
        |tactics: &Tactics, a: Vec3, b: Vec3| tactics.clear_step_for(a, b, 0, Some(0), false);
    // OFF by default (the merge switched off): the old step.
    assert!(!tactics.clear_step_sees_lip);
    tactics.clear_step_sees_lip = true;
    // Toward the lip: the end is in the band; away from it: clear.
    assert!(!step(&tactics, at(54.2, 33.0), at(55.7, 33.0)));
    assert!(step(&tactics, at(54.2, 33.0), at(52.7, 33.0)));
    // In the band: out of it (over its floors) is clear, along it or
    // further in is not.
    assert!(step(&tactics, at(55.7, 33.0), at(54.2, 33.0)));
    assert!(!step(&tactics, at(55.7, 33.0), at(55.7, 34.5)));
    assert!(!step(&tactics, at(55.7, 33.0), at(55.7, 31.5)));
    tactics.clear_step_sees_lip = false;
    assert!(step(&tactics, at(54.2, 33.0), at(55.7, 33.0)));
    assert!(step(&tactics, at(54.2, 33.0), at(52.7, 33.0)));
    assert!(step(&tactics, at(55.7, 33.0), at(54.2, 33.0)));
    assert!(step(&tactics, at(55.7, 33.0), at(55.7, 34.5)));
}

/// With the switch off the step is the old one exactly (falls and
/// pockets, the end floor and the line); on, it only refuses more: from
/// every floor of the slab and the field around it, in eight ways.
#[test]
fn the_lip_switch_off_is_the_old_step_and_on_refuses_more() {
    let world = lip_slab();
    let grid = &world.grid;
    let mut on = Tactics::new(world.clone(), 1.0);
    on.clear_step_sees_lip = true;
    let off = Tactics::new(world.clone(), 1.0);
    let old = |a: Vec3, b: Vec3| {
        let (Some(from), Some(to)) = (grid.locate(a, 1.0), grid.locate(b, 0.6)) else {
            return false;
        };
        let home = grid.pocket_of(from);
        let trap = |node: NodeId| {
            grid.near_fall(node)
                || grid.pocket_of(node).is_some_and(|pocket| {
                    Some(pocket) != home
                        && !crate::v026g::bots::escape::standing_exit(
                            grid,
                            &off.escapes,
                            pocket,
                        )
                })
        };
        !trap(to)
            && path::straight_where(grid, from, to, |node| {
                off.allowed(node, 0, Some(0), false) && !trap(node)
            })
    };
    let (mut asked, mut refused, mut cleared) = (0, 0, 0);
    for node in grid.floors_in([46.0, 26.0, 60.0, 40.0]) {
        let a = grid.position(node);
        for d in 0..8 {
            let angle = d as f32 * std::f32::consts::FRAC_PI_4;
            let b = a + Vec3::new(angle.cos(), 0.0, angle.sin()) * 1.5;
            let before = off.clear_step_for(a, b, 0, Some(0), false);
            assert_eq!(before, old(a, b), "{a:?} to {b:?}");
            let after = on.clear_step_for(a, b, 0, Some(0), false);
            assert!(
                before || !after,
                "on cleared what off refused: {a:?} to {b:?}"
            );
            asked += 1;
            refused += usize::from(before && !after);
            cleared += usize::from(after);
        }
    }
    // The slab's edges refuse some, and plenty stay clear.
    assert!(
        refused > 20 && cleared > refused,
        "{refused} refused, {cleared} clear of {asked}"
    );
}

/// The slide in the world: a body facing north-west of the lip so that its left side step ends in the band
/// is turned to its right (the side step `drive::choose_step` asks `clear_step_for` about, over the move of
/// its keys); in the band, facing the lip, both sides run along it and both are refused, so it stands.
#[test]
fn a_side_step_toward_a_lip_slides_to_the_other_side() {
    use super::super::drive::{Step, choose_step, side_step};
    use crate::v026g::drive::key;
    use super::super::kin;
    let world = lip_slab();
    let mut tactics = Tactics::new(world.clone(), 1.0);
    tactics.clear_step_sees_lip = true;
    // Facing so that the body's left is +x, toward the slab's east lip at x = 56.
    let yaw = kin::yaw_of([1.0, 0.0]) - std::f32::consts::FRAC_PI_2;
    let [lx, lz] = kin::forward(yaw + std::f32::consts::FRAC_PI_2);
    assert!((lx - 1.0).abs() < 1e-4 && lz.abs() < 1e-4, "{lx} {lz}");
    let choose = |tactics: &Tactics, at: Vec3, keys: u32, strafe: u32, slides: bool| {
        let ask = |keys: u32, strafe: u32| {
            let to = at + side_step(keys, strafe, yaw, tactics.clear_step_sees_lip);
            tactics.clear_step_for(at, to, 0, Some(0), false)
        };
        choose_step(
            keys,
            strafe,
            false,
            tactics.clear_step_sees_lip,
            slides,
            ask,
        )
    };
    let from = Vec3::new(54.2, 2.0, 33.0);
    for walk in [0, key::FORWARD] {
        let (own, other) = (walk | key::LEFT, walk | key::RIGHT);
        // Left (east) ends in the band: refused; right (west) is clear.
        assert_eq!(
            choose(&tactics, from, own, key::LEFT, true),
            Step::Slid(other),
            "walk {walk:#x}"
        );
        assert_eq!(choose(&tactics, from, own, key::LEFT, false), Step::Stand);
        // The right side first is clear and taken as it is.
        assert_eq!(
            choose(&tactics, from, other, key::RIGHT, true),
            Step::Own(other)
        );
        // With the lip switch off the left side is clear: the old step.
        tactics.clear_step_sees_lip = false;
        assert_eq!(choose(&tactics, from, own, key::LEFT, true), Step::Own(own));
        tactics.clear_step_sees_lip = true;
    }
    // In the band, facing the lip (yaw toward +x): the sides run along it, both ends in the band.
    let facing = kin::yaw_of([1.0, 0.0]);
    let in_band = Vec3::new(55.7, 2.0, 33.0);
    let ask_along = |keys: u32, strafe: u32| {
        let to = in_band + side_step(keys, strafe, facing, true);
        tactics.clear_step_for(in_band, to, 0, Some(0), false)
    };
    assert!(!ask_along(key::LEFT, key::LEFT) && !ask_along(key::RIGHT, key::RIGHT));
    assert_eq!(
        choose_step(key::LEFT, key::LEFT, false, true, true, ask_along),
        Step::Stand
    );
}

/// A line's end over no floor is not clear, though a floor is within
/// the 0.6 m `locate` looks: a jump's run-up off the floors was walked
/// at for every try (level_06 day 4's pocket at (92.1, 139.4)).
#[test]
fn a_line_to_a_point_over_no_floor_is_not_clear() {
    let world = field_with_solids(&floor(50.0, 30.0, 56.0, 36.0, 6.0), |_| {});
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let middle = Vec3::new(53.0, 6.0, 33.0);
    let past = Vec3::new(56.3, 6.0, 33.0);
    let by = grid
        .locate(past, 0.6)
        .expect("the slab's edge is within reach");
    assert!(grid.position(by).x < 56.0);
    assert!(!tactics.clear_line_for(middle, past, 0, Some(0), false));
    assert!(tactics.clear_line_for(middle, Vec3::new(55.9, 6.0, 33.0), 0, Some(0), false));
}

#[test]
fn spots_see_their_point_and_hide_from_another() {
    let tactics = Tactics::new(field(), 1.0);
    let target = Vec3::new(30.0, 0.0, 10.0);
    let from = Vec3::new(50.0, 0.0, 10.0);
    let query = SpotQuery {
        sight_to: Some(target),
        unseen_by: Some(from),
        samples: 200,
        ..SpotQuery::ring(target, 10.0, 25.0)
    };
    let spots = tactics.spots(&query, 0, 5, &mut Rng::new(5));
    assert!(!spots.is_empty());
    for spot in &spots {
        let d = spot.at.distance_xz(target);
        assert!((10.0..=25.0).contains(&d));
        // Behind the wall from the enemy's side: x < 40.
        assert!(spot.at.x < 40.0, "{spot:?}");
    }
}

/// A hiding spot is weighed by the share of the enemy's bullet that reaches it (A142), not only filtered: behind a
/// crate a third of the bullet goes through (under the rule's 0.5) the spot is allowed, and a spot behind a wall
/// that stops it is better. With `spot_cost` off the nearest allowed spot is the answer, as it was.
#[test]
fn a_hiding_spot_behind_what_stops_the_bullet_beats_one_behind_what_lets_a_third_through() {
    use crate::v026g::bots::tuning::{CoverRule, SpotCost};
    use mapdata::{Armor, FaceArmor, RayTree, World};
    let base = field();
    let (points, triangles) = mapdata::library::PrimitiveShape::Box { half: Vec3::new(0.3, 2.0, 3.0) }.tessellate();
    let boxes = [
        (Vec3::new(38.0, 2.0, 20.0), FaceArmor::Material(Armor::new(0.28).unwrap())),
        (Vec3::new(38.0, 2.0, 28.0), FaceArmor::Material(Armor::new(5.0).unwrap())),
    ];
    let tree = RayTree::from_armored_corners(boxes.iter().flat_map(|&(centre, armor)| {
        let points = &points;
        triangles.iter().map(move |t| (t.map(|i| points[i as usize] + centre), armor))
    }));
    let tactics = Tactics::new(Arc::new(World::assemble(base.map.clone(), base.grid.clone(), tree.into())), 1.0);
    let rule = |spot_cost| CoverRule {
        pierce: mapdata::Pierce::new(0.3125).unwrap(),
        max_share: 0.5,
        spot_cost,
    };
    let enemy = Vec3::new(50.0, 0.0, 22.0);
    let query = |cover| SpotQuery {
        out_of_fire_of: Some(enemy),
        cover: Some(cover),
        samples: 96,
        ..SpotQuery::ring(Vec3::new(30.0, 0.0, 22.0), 2.0, 12.0)
    };
    let share = |spot: &Spot| {
        tactics.line_of_fire_exact(Some(rule(SpotCost::of(1e-6))), still_eye(enemy, false), still_eye(spot.at, false)).share
    };
    let (mut lower, mut partial_filter_picks) = (0, 0);
    for seed in 0..24 {
        let filter = tactics.spots(&query(rule(SpotCost::of(1e-6))), 0, 1, &mut Rng::new(seed));
        let weighed = tactics.spots(&query(rule(SpotCost::of(0.5))), 0, 1, &mut Rng::new(seed));
        let (Some(filter), Some(weighed)) = (filter.first(), weighed.first()) else { continue };
        assert!(share(weighed) <= share(filter) + 1e-4, "seed {seed}: the weighed spot is never more exposed");
        if share(filter) > 0.05 {
            partial_filter_picks += 1;
            if share(weighed) < share(filter) - 0.05 {
                lower += 1;
            }
        }
    }
    assert!(partial_filter_picks > 0, "the filter alone picks a spot a part of the bullet reaches");
    assert!(lower > 0, "and the weighed answer is a less exposed one");
}

fn end_node_y(tactics: &Tactics, node: NodeId) -> f32 {
    tactics.world.grid.position(node).y
}

/// A box zone on the flat field of [`field_with`] that always hits
/// `per_s` of a body's health a second (a continuous hit on two parts).
pub(crate) fn box_zone(name: &str, centre: Vec3, half: Vec3, per_s: f32) -> mapdata::Zone {
    use mapdata::{Rotation, Shape, ShapeKind, Zone, ZoneKind};
    Zone {
        kind: ZoneKind::Damage,
        name: name.into(),
        team: -1,
        position: centre,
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
            center: Vec3::new(centre.x, 1.0, centre.z),
            rotation: Rotation::IDENTITY,
            half,
        }],
    }
}

/// A stuck body in a slow zone (x 15 to 25) beside a deadly one (x 27 to 33) steps about in the slow one, whose every floor
/// [`Tactics::zone_free_step`] refuses, not into the deadly one; from outside it steps into neither. A team's body keeps to the old rule.
#[test]
fn a_body_that_stands_in_a_zone_may_step_where_it_is_no_worse() {
    use super::super::side::Side;
    let tactics = Tactics::new(
        field_with(|map| {
            map.zones.push(box_zone("slow", Vec3::new(20.0, 0.0, 20.0), Vec3::new(5.0, 1.0, 10.0), 0.02));
            map.zones.push(box_zone("deadly", Vec3::new(30.0, 0.0, 20.0), Vec3::new(3.0, 1.0, 10.0), 1.0));
        }),
        1.0,
    );
    let step = |rule: ZoneRule, x: f32, by: f32| {
        let from = Vec3::new(x, 0.0, 20.0);
        rule.lets_step(&tactics, from, from + Vec3::new(by, 0.0, 0.0), 0)
    };
    for by in [-2.0, 2.0] {
        assert!(!step(ZoneRule::Free, 20.0, by), "every way steps into the zone");
        assert!(step(ZoneRule::NoWorse, 20.0, by), "{by}: the zone it stands in");
    }
    assert!(!step(ZoneRule::NoWorse, 24.5, 3.0), "on into the deadly one");
    assert!(!step(ZoneRule::NoWorse, 10.0, 6.0), "from outside into the slow one");
    assert!(step(ZoneRule::Free, 10.0, -2.0) && step(ZoneRule::NoWorse, 10.0, -2.0), "in the open");
    // From the band beside the deadly one no step leads in: there it was not hurt.
    let edge = (0..40).map(|k| 25.0 + 0.05 * k as f32).find(|&x| {
        let node = tactics.world.grid.locate(Vec3::new(x, 0.0, 20.0), 1.0).expect("the field's floor");
        tactics.hazards.shutting_zones(node, 0).any(|(zone, hurts)| zone.name == "deadly" && !hurts)
    });
    assert!(!step(ZoneRule::NoWorse, edge.expect("a band"), 2.0), "{edge:?}");
    assert_eq!(ZoneRule::stuck_rules(Side::FIRST), [ZoneRule::Free]);
    for side in [Side::party(1), Side::Lone(3)] {
        assert_eq!(ZoneRule::stuck_rules(side), [ZoneRule::Free, ZoneRule::NoWorse], "{side}");
    }
}

/// The hit a second of the zones on the floor a point of `route` is on.
fn hits_along(tactics: &Tactics, route: &Route) -> Vec<f32> {
    let grid = &tactics.world.grid;
    let mut hits = Vec::new();
    let mut s = 0.0;
    while s <= route.length() {
        if let Some(node) = grid.locate(route.point_at(s), 1.0) {
            hits.push(tactics.hazards.hit_per_s(node));
        }
        s += 0.5;
    }
    hits
}

/// A step out of a blast of 10.5 m at `rest`, at the match's start.
fn blast_ask(from: NodeId, rest: Vec3, reach_m: f32, filter: &RouteFilter) -> StepOut<'_> {
    StepOut { from, rest, radius: 10.5, reach_m, access: Access { time: 0, side: Some(0), objective: false }, filter }
}

/// A step out of a grenade's blast: the nearest floor whose chest is 10.5 m from the
/// rest point; the floor as far as it gets when none is in reach (and none when it already
/// stands at the best of it); its own floor from outside.
#[test]
fn a_step_out_of_a_blast_goes_to_the_nearest_floor_outside_or_as_far_as_it_gets() {
    let world = field_with(|_| {});
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let rest = Vec3::new(20.0, 0.0, 20.0);
    let open = RouteFilter::open();
    let from = grid.locate(Vec3::new(23.0, 0.0, 20.0), 1.0).unwrap();
    let out = tactics
        .step_out(&blast_ask(from, rest, 20.0, &open))
        .expect("a floor outside");
    let chest = Vec3::new(0.0, 1.3, 0.0);
    let reach = (out + chest - rest).length();
    assert!((10.5..12.0).contains(&reach), "the nearest outside, not far past: {out:?} {reach}");
    // A walk of 3 m only: no floor outside; the farthest in reach, about 3 m on from 3 m.
    let near = tactics
        .step_out(&blast_ask(from, rest, 3.0, &open))
        .expect("as far as it gets");
    let went = near.distance_xz(grid.position(from));
    assert!((2.0..3.2).contains(&went), "{near:?} {went}");
    assert!((near + chest - rest).length() > 3.0 + 1.5);
    // With no reach at all it stays where it is: none.
    assert_eq!(tactics.step_out(&blast_ask(from, rest, 0.0, &open)), None);
    // Standing outside already, its own floor.
    let outside = grid.locate(Vec3::new(33.0, 0.0, 20.0), 1.0).unwrap();
    let stay = tactics
        .step_out(&blast_ask(outside, rest, 20.0, &open))
        .unwrap();
    assert_eq!(stay, grid.position(outside));
}

/// [`Tactics::step_out_routes`] is [`Tactics::step_out`] checked by the planned route: on the open field the same floor,
/// the nearest by link distance; a reach too short for any floor outside gives the farthest in reach (the third pick); a
/// reach too short for the nearest floor's route but not the link distance is not a floor it can count on.
#[test]
fn a_step_out_by_route_is_the_nearest_floor_whose_route_fits_the_reach() {
    let world = field_with(|_| {});
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let rest = Vec3::new(20.0, 0.0, 20.0);
    let open = RouteFilter::open();
    let from = grid.locate(Vec3::new(23.0, 0.0, 20.0), 1.0).unwrap();
    let plain = tactics.step_out(&blast_ask(from, rest, 20.0, &open)).unwrap();
    let (routed, pick) = tactics.step_out_routes(&blast_ask(from, rest, 20.0, &open), 20.0).unwrap();
    assert_eq!((routed, pick), (plain, StepOutPick::Nearest));
    // Too short for any floor outside: the farthest in reach, as step_out gives it.
    let near = tactics.step_out(&blast_ask(from, rest, 3.0, &open)).unwrap();
    let (routed, pick) = tactics.step_out_routes(&blast_ask(from, rest, 3.0, &open), 3.0).unwrap();
    assert_eq!((routed, pick), (near, StepOutPick::Farthest));
    // A reach of 1 m by route but 3 m at the most: none outside, the farthest floor within the 3 m, as far as it gets.
    let (far, pick) = tactics.step_out_routes(&blast_ask(from, rest, 1.0, &open), 3.0).unwrap();
    assert_eq!((far, pick), (near, StepOutPick::Farthest));
    // Standing outside already: its own floor.
    let outside = grid.locate(Vec3::new(33.0, 0.0, 20.0), 1.0).unwrap();
    let (stay, pick) = tactics.step_out_routes(&blast_ask(outside, rest, 20.0, &open), 20.0).unwrap();
    assert_eq!((stay, pick), (grid.position(outside), StepOutPick::Nearest));
    // The planned route of the floor found is within the reach asked.
    let to = grid.locate(routed_floor(&tactics, from, rest), 1.0).unwrap();
    assert!(tactics.route_nodes(from, to, Access { time: 0, side: Some(0), objective: false }, &open).unwrap().length() <= 3.0 + 1.0);
}

/// The floor [`Tactics::step_out_routes`] gives for a reach of 3 m from `from`.
fn routed_floor(tactics: &Tactics, from: NodeId, rest: Vec3) -> Vec3 {
    tactics.step_out_routes(&blast_ask(from, rest, 3.0, &RouteFilter::open()), 3.0).unwrap().0
}

/// [A195] `Tactics::spot_exposure` counts the 30-degree sectors the enemy's route points 20-60 m off can see a spot from, not
/// the anchor's own; behind the wall none, in the open some. A query with an `Exposure` ranks the spots seen from fewer
/// bearings first and counts the lists; without one the order is as it was.
#[test]
fn a_spot_seen_from_fewer_bearings_ranks_first_with_an_exposure_term() {
    let world = field_with(|_| {});
    let mut tactics = Tactics::new(world, 1.0);
    // The enemy's (side 1) human route: east of the wall across x = 40 (z 0..25), along z = 10 and z = 35.
    let points: Vec<Vec3> = (0..=15)
        .flat_map(|k| {
            let x = 60.0 + k as f32;
            [Vec3::new(x, 0.0, 10.0), Vec3::new(x, 0.0, 35.0)]
        })
        .collect();
    tactics.set_routes(vec![super::super::routes::HumanRoute {
        team: 1,
        lives: 5,
        points: points.clone(),
        ..Default::default()
    }]);
    let exposure = Exposure::measured();
    let anchor = Vec3::new(30.0, 0.0, 30.0);
    let behind = tactics.spot_exposure(Vec3::new(30.0, 0.0, 10.0), anchor, &points, &exposure);
    let open = tactics.spot_exposure(Vec3::new(30.0, 0.0, 35.0), anchor, &points, &exposure);
    assert!(open > behind, "open {open} against behind the wall {behind}");
    // The ranking: the best given is seen from no more bearings than the best by nearness alone.
    let plain = SpotQuery {
        side: Some(0),
        ..SpotQuery::ring(Vec3::new(30.0, 0.0, 20.0), 6.0, 14.0)
    };
    let weighed = SpotQuery {
        exposure: Some(exposure),
        ..plain
    };
    let seen = |at: Vec3| tactics.spot_exposure(at, plain.around, &points, &exposure);
    let by_nearness = tactics.spots(&plain, 0, 6, &mut Rng::new(4));
    assert_eq!(tactics.cover_tally.exposure_lists.load(std::sync::atomic::Ordering::Relaxed), 0);
    let ranked = tactics.spots(&weighed, 0, 6, &mut Rng::new(4));
    assert_eq!(tactics.cover_tally.exposure_lists.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(!by_nearness.is_empty() && ranked.len() == by_nearness.len());
    assert!(seen(ranked[0].at) <= seen(by_nearness[0].at));
    assert!(seen(ranked[0].at) < seen(by_nearness.iter().map(|s| s.at).max_by_key(|at| seen(*at)).unwrap()) || by_nearness.iter().all(|s| seen(s.at) == seen(ranked[0].at)));
    // Every candidate is weighed, not the first n to pass: the list is the best n of them, so it is no worse in bearings.
    let total = |spots: &[Spot]| spots.iter().map(|s| u32::from(seen(s.at))).sum::<u32>();
    assert!(total(&ranked) <= total(&by_nearness));
    // No route points of the enemy: the order is as it was.
    let mut bare = Tactics::new(field_with(|_| {}), 1.0);
    bare.set_routes(Vec::new());
    let same: Vec<_> = bare.spots(&weighed, 0, 6, &mut Rng::new(4)).iter().map(|s| s.node).collect();
    let plain_order: Vec<_> = bare.spots(&plain, 0, 6, &mut Rng::new(4)).iter().map(|s| s.node).collect();
    assert_eq!(same, plain_order);
}

#[test]
fn spot_exposure_precomputed_sector_mask_matches_naive_reference() {
    let world = field_with(|_| {});
    let tactics = Tactics::new(world, 1.0);
    // Dense ring of points across all 12 sectors (exceeds EXPOSURE_POINTS so stride > 1)
    // plus out-of-range points to exercise the exact filter + stride sampling.
    let spot = Vec3::new(30.0, 0.0, 20.0);
    let mut approach = Vec::new();
    for k in 0..360 {
        let rad = (k as f32).to_radians();
        let r = if k % 5 == 0 { 5.0 } else { 25.0 + (k % 30) as f32 };
        approach.push(Vec3::new(spot.x + r * rad.cos(), 0.0, spot.z + r * rad.sin()));
    }
    let naive = |spot: Vec3, anchor: Vec3, approach: &[Vec3], exposure: &Exposure| -> u8 {
        const SECTORS: usize = 12;
        let eye = still_eye(spot, true);
        let in_range: Vec<Vec3> = approach
            .iter()
            .copied()
            .filter(|p| (exposure.near_m..=exposure.far_m).contains(&p.distance_xz(spot)))
            .collect();
        let stride = in_range.len().div_ceil(EXPOSURE_POINTS).max(1);
        let mut seen = [false; SECTORS];
        for p in in_range.iter().step_by(stride) {
            if tactics.sees(eye, still_eye(*p, false)) {
                let angle = (p.z - spot.z).atan2(p.x - spot.x).to_degrees().rem_euclid(360.0);
                seen[((angle / (360.0 / SECTORS as f32)) as usize).min(SECTORS - 1)] = true;
            }
        }
        let anchor_deg = (anchor.z - spot.z).atan2(anchor.x - spot.x).to_degrees().rem_euclid(360.0);
        seen.iter()
            .enumerate()
            .filter(|&(i, &seen)| {
                let centre = (i as f32 + 0.5) * (360.0 / SECTORS as f32);
                let off = (centre - anchor_deg).rem_euclid(360.0);
                seen && off.min(360.0 - off) > exposure.anchor_deg
            })
            .count() as u8
    };
    let base = Exposure::measured();
    for anchor_deg in [0.0, 30.0, 60.0, 120.0, 180.0] {
        let exposure = Exposure { anchor_deg, ..base };
        for anchor in [Vec3::new(40.0, 0.0, 20.0), Vec3::new(30.0, 0.0, 35.0), Vec3::new(20.0, 0.0, 10.0)] {
            for probe in [Vec3::new(30.0, 0.0, 10.0), Vec3::new(30.0, 0.0, 20.0), Vec3::new(30.0, 0.0, 35.0)] {
                assert_eq!(
                    tactics.spot_exposure(probe, anchor, &approach, &exposure),
                    naive(probe, anchor, &approach, &exposure),
                    "anchor_deg={anchor_deg} anchor={anchor:?} probe={probe:?}",
                );
            }
        }
    }
    // Full-circle exclusion returns 0 immediately.
    assert_eq!(tactics.spot_exposure(spot, Vec3::new(40.0, 0.0, 20.0), &approach, &Exposure { anchor_deg: 180.0, ..base }), 0);
}

/// From a mild zone the way out costs what it takes: not the nearest
/// way, over a strong zone beside it, but the longer way out round it
/// (the 0.90 stretch: a way out of a mild zone led down into a strong
/// one).
#[test]
fn a_way_out_of_a_mild_zone_does_not_cross_a_strong_one() {
    let world = field_with(|map| {
        // The mild zone x 8-20, z 0-20, the strong one x 20-24 on its east
        // side: out east is the nearest (8.5 m) but 4 m of it in the strong
        // zone; out west is 9.5 m, north or south 11 m, in the mild one.
        map.zones.push(box_zone("mild", Vec3::new(14.0, 0.0, 10.0), Vec3::new(6.0, 3.0, 10.0), 0.02));
        map.zones.push(box_zone("strong", Vec3::new(22.0, 0.0, 10.0), Vec3::new(2.0, 3.0, 10.0), 0.8));
    });
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let inside = grid.locate(Vec3::new(17.0, 0.0, 10.0), 1.0).unwrap();
    assert!(!tactics.allowed(inside, 0, Some(0), false));
    let out = tactics
        .escape(inside, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open())
        .unwrap();
    let end = out.point_at(out.length());
    assert!(end.x < 20.0, "not east through the strong zone: {end:?}");
    let hits = hits_along(&tactics, &out);
    assert!(hits.iter().all(|&h| h <= 0.05 + 1e-4), "{hits:?}");
}

/// [zone exit clear] A zone wider than the escape search reaches (x 3-77 across the whole field: about 47,000 floors):
/// the way out is the exit field's at once, and it ends clear of the zone by the motor's arrival radius, from deep
/// inside and from the floor next to the edge (Cologne batteries s1: the edge's own floor, 0.25 m off, was "arrived"
/// at from the zone's floor and the body stood in it 48 s).
#[test]
fn a_way_out_of_a_zone_wider_than_the_search_ends_clear_of_it() {
    let world = field_with(|map| {
        map.zones.push(box_zone("wide", Vec3::new(40.0, 0.0, 20.0), Vec3::new(37.0, 3.0, 25.0), 0.6));
    });
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let arrived_out = |end: Vec3| {
        let mut floors = 0;
        for k in 0..=16 {
            for r in [0.0, 0.3, super::ARRIVE_M] {
                let a = k as f32 * std::f32::consts::TAU / 16.0;
                if let Some(n) = grid.locate(end + Vec3::new(r * a.cos(), 0.0, r * a.sin()), 0.3) {
                    floors += 1;
                    // Any route end's rule: no zone on and no spawn area of the other side (side 1's, x 75).
                    assert!(tactics.allowed(n, 0, Some(0), false), "a floor within the arrival radius of {end:?} is refused");
                }
            }
        }
        assert!(floors > 0);
    };
    for start in [Vec3::new(40.0, 0.0, 30.0), Vec3::new(3.2, 0.0, 30.0), Vec3::new(76.8, 0.0, 30.0)] {
        let inside = grid.locate(start, 1.0).unwrap();
        assert!(!tactics.allowed(inside, 0, Some(0), false), "{start:?}");
        let (out, end) = tactics
            .escape_way(inside, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open(), None)
            .expect("a way out");
        // A searched way out ends ESCAPE_MIN_M on with every neighbour out, and the next search from where the body
        // arrives goes on; the field's way is the same from anywhere near, so it must end clear.
        if end != EscapeEnd::Searched {
            arrived_out(out.point_at(out.length()));
        }
        if start.x == 40.0 {
            assert_eq!(end, EscapeEnd::FieldPastSearch);
        }
    }
    // The edge field alone ends one link out: within the arrival radius of the zone's floor.
    let edge = grid.locate(Vec3::new(3.2, 0.0, 30.0), 1.0).unwrap();
    let near_out = tactics.base.exit_field_edge()[&edge];
    assert!(!tactics.clear_of(near_out, |n| tactics.hazards.set_of(n).baked() != 0));
    assert!(tactics.clear_of(tactics.exit_of(edge, Some(0), false).unwrap(), |n| tactics.hazards.set_of(n).baked() != 0));
}

/// A ring of zones on all match round a dry floor 5.6 x 1.6 m (School's fruit cloud makes such at y 13.6): no route
/// leaves the island. The way out ends on the floors the spawns reach, and a body on the island walks off it over the
/// ring (the walk's lines may cross it: [`Tactics::zone_exit`]).
#[test]
fn a_way_out_of_zones_never_ends_on_a_dry_island_and_a_body_on_one_walks_off_it() {
    let world = field_with(|map| {
        for (x, z, hx, hz) in [(20.1, 32.0, 1.1, 5.0), (29.9, 32.0, 1.1, 5.0), (25.0, 34.9, 6.0, 1.1), (25.0, 29.1, 6.0, 1.1)] {
            map.zones.push(box_zone("ring", Vec3::new(x, 0.0, z), Vec3::new(hx, 3.0, hz), 0.1));
        }
    });
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let on_island = Vec3::new(25.0, 0.0, 32.0);
    let island = grid.locate(on_island, 0.3).unwrap();
    let outside = grid.locate(Vec3::new(10.0, 0.0, 30.0), 0.3).unwrap();
    let in_ring = grid.locate(Vec3::new(21.0, 0.0, 32.0), 0.3).unwrap();
    assert!(tactics.allowed(island, 0, Some(0), false) && !tactics.allowed(in_ring, 0, Some(0), false));
    assert!(tactics.dry_island(island) && !tactics.dry_island(outside));
    // No route leaves the island.
    assert!(tactics.route_nodes(island, outside, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open()).is_none());
    let end_of = |tactics: &Tactics, from: NodeId| {
        let out = tactics.escape(from, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open()).unwrap();
        grid.locate(out.point_at(out.length()), 0.3).unwrap()
    };
    assert!(tactics.on_island(island) && !tactics.on_island(outside));
    for from in [in_ring, island] {
        let end = end_of(&tactics, from);
        assert!(!tactics.dry_island(end) && tactics.allowed(end, 0, Some(0), false), "{:?}", grid.position(end));
        assert!(tactics.route_nodes(end, outside, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open()).is_some());
    }
    let exit = tactics.zone_exit(on_island, 0).expect("the island is walked off");
    assert!(matches!(exit, ZoneExit::Out { .. }), "{exit:?}");
    assert!((2.0..=8.0).contains(&exit.reach()), "{exit:?}");
}

/// [goal check] The field with a ring of zones round a dry floor 5.6 x 1.6 m at (25, 32) (as
/// [`a_way_out_of_zones_never_ends_on_a_dry_island_and_a_body_on_one_walks_off_it`]'s).
pub(crate) fn ringed_island() -> Arc<World> {
    field_with(|map| {
        for (x, z, hx, hz) in [(20.1, 32.0, 1.1, 5.0), (29.9, 32.0, 1.1, 5.0), (25.0, 34.9, 6.0, 1.1), (25.0, 29.1, 6.0, 1.1)] {
            map.zones.push(box_zone("ring", Vec3::new(x, 0.0, z), Vec3::new(hx, 3.0, hz), 0.1));
        }
    })
}

/// [goal check] The bug: a play's goal on the island inside a ring of zones passed the plays' goal check (a walkable
/// floor, allowed now, entered from allowed floors) while the drive's search ended at once, "the regions rule it out": no
/// chain of allowed regions joins the start's to the goal's (the bench's "corridor" refusals, level_03's island goals).
/// A goal deep in the ring's floors is refused by its entry (no floor let through links into it). [`Tactics::search_rules_out`]
/// says so before the search, by the same case, and it agrees with the drive's search ([`Tactics::start_route`]) on every
/// goal of the field every 1 m: ruled out exactly when the search ends "the regions rule it out".
#[test]
fn a_goal_the_regions_rule_out_is_known_before_the_search() {
    let world = ringed_island();
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let start = grid.locate(Vec3::new(10.0, 0.0, 30.0), 0.3).unwrap();
    let island = grid.locate(Vec3::new(25.0, 0.0, 32.0), 0.3).unwrap();
    let in_ring = grid.locate(Vec3::new(20.1, 0.0, 32.0), 0.3).unwrap();
    let open = grid.locate(Vec3::new(30.0, 0.0, 10.0), 0.3).unwrap();
    // The plays' old test let the island through: walkable, allowed, entered from allowed floors.
    assert!(tactics.walkable(island) && tactics.allowed(island, 0, Some(0), false));
    assert!(grid.entered_from(island, |b| tactics.allowed(b, 0, Some(0), false)));
    let search = |goal: NodeId| {
        let _ = path::last_end();
        let mut iters = usize::MAX;
        match tactics.start_route(start, goal, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open(), &mut iters) {
            Ok(route) => (route.is_some(), path::last_end()),
            Err(_) => panic!("an unbounded search ends"),
        }
    };
    assert_eq!(search(island), (false, Some(path::SearchEnd::Regions)));
    assert_eq!(tactics.search_rules_out(start, island, 0, Some(0), false), Some(RuledOut::Corridor));
    assert_eq!(search(in_ring), (false, Some(path::SearchEnd::Regions)));
    assert_eq!(tactics.search_rules_out(start, in_ring, 0, Some(0), false), Some(RuledOut::Entry));
    assert!(search(open).0);
    assert_eq!(tactics.search_rules_out(start, open, 0, Some(0), false), None);
    // Every goal of the field, every metre: the same answer as the search.
    let mut ruled = 0;
    for x in 0..80 {
        for z in 0..40 {
            let Some(goal) = grid.locate(Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5), 0.3) else {
                continue;
            };
            let (found, end) = search(goal);
            let out = tactics.search_rules_out(start, goal, 0, Some(0), false);
            ruled += usize::from(out.is_some());
            assert_eq!(out.is_some(), !found && end == Some(path::SearchEnd::Regions), "{:?}: {out:?}, {end:?}", grid.position(goal));
        }
    }
    assert!(ruled >= 20, "the ring and the island: {ruled}");
}

/// [A395a] Under the capsule's marking a goal on the margin's band, 4 m in over a zone's flat top the client hurts no
/// body on, is a stand and a route gets to it, entering the band only by its shortest walk in; a start there gets
/// out the same way. Under the margin's the goal is refused.
#[test]
fn a_goal_on_a_zones_band_is_reached_by_the_bands_shortest_walk_in() {
    use mapdata::{Rotation, ShapeKind};
    let slab = Shape {
        kind: ShapeKind::Box,
        center: Vec3::new(20.0, -0.27 - 1.0, 20.0),
        rotation: Rotation::IDENTITY,
        half: Vec3::new(4.0, 1.0, 4.0),
    };
    let world = field_with(|map| map.zones.push(crate::v026g::bots::anomalies::tests::zone("slab", slab, 0.1)));
    let grid = &world.grid;
    let goal = grid.locate(Vec3::new(20.0, 0.0, 20.0), 0.3).unwrap();
    let start = grid.locate(Vec3::new(5.0, 0.0, 20.0), 0.3).unwrap();
    let margin = Tactics::new(world.clone(), 1.0);
    assert!(!margin.stand_allowed(goal, 0, None, false) && margin.band_way(goal, BandEnd::In).is_none());
    assert!(margin.route_nodes(start, goal, Access { time: 0, side: None, objective: false }, &RouteFilter::open()).is_none(), "the margin refuses it");
    let capsule = Tactics::new(world.clone(), Marking::Capsule { band: 1.0, uses: crate::v026g::bots::hazards::CapsuleUse::Both });
    assert!(capsule.stand_allowed(goal, 0, None, false) && !capsule.allowed(goal, 0, None, false));
    let way = capsule.band_way(goal, BandEnd::In).expect("a goal on the band");
    // The slab is x and z 16-24, its band out to 15 and 25; the goal at (20, 20) is 5 m in from each side: the way
    // is about 5 m of 0.25 m floors, its last a band floor next to one out of the margin.
    assert!((18..=24).contains(&way.len()), "{}", way.len());
    let last = *way.last().unwrap();
    let out = grid.position(last);
    assert!(capsule.hazards.in_band(last) && (4.5..=5.5).contains(&out.distance_xz(Vec3::new(20.0, 0.0, 20.0))), "{out:?}");
    assert!(grid.entered_from(last, |b| capsule.hazards.zone_of(b).is_none()), "entered from a floor out of the margin");
    assert!(way.iter().all(|&n| capsule.hazards.in_band(n)), "band floors only");
    let way_out = capsule.band_way(goal, BandEnd::Out).expect("a start on the band");
    assert_eq!(way_out.len(), way.len(), "a flat band: out the way it is in");
    for (from, to, way) in [(start, goal, &way), (goal, start, &way_out)] {
        let on_way = |p: Vec3| way.iter().any(|&n| grid.position(n).distance_xz(p) <= 0.5);
        let route = capsule.route_nodes(from, to, Access { time: 0, side: None, objective: false }, &RouteFilter::open()).expect("a way to and from the band");
        let mut s = 0.0;
        while s <= route.length() {
            let p = route.floor_point(s);
            if let Some(node) = grid.locate(p, 0.6)
                && capsule.hazards.zone_of(node).is_some()
            {
                assert!(on_way(p), "on the band only by its shortest walk: {p:?}");
            }
            s += 0.25;
        }
    }
}

/// A body in a zone that every way out of crosses a stronger one of
/// still gets out, the cheapest way: the ceiling is lifted.
#[test]
fn a_body_shut_in_by_a_stronger_zone_still_walks_out_the_cheapest_way() {
    let world = field_with(|map| {
        map.zones.push(box_zone("weak", Vec3::new(12.0, 0.0, 10.0), Vec3::new(2.0, 3.0, 2.0), 0.1));
        // A ring of strong zones about it, close enough that no floor
        // between is clear of both.
        for (x, z, hx, hz) in [
            (7.1, 10.0, 1.1, 5.0),
            (16.9, 10.0, 1.1, 5.0),
            (12.0, 12.9, 6.0, 1.1),
            (12.0, 7.1, 6.0, 1.1),
        ] {
            map.zones.push(box_zone("ring", Vec3::new(x, 0.0, z), Vec3::new(hx, 3.0, hz), 0.8));
        }
    });
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let inside = grid.locate(Vec3::new(12.0, 0.0, 10.0), 1.0).unwrap();
    let out = tactics
        .escape(inside, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open())
        .expect("a way out, over the ring");
    let end = out.point_at(out.length());
    let end_node = grid.locate(end, 0.5).unwrap();
    assert!(tactics.allowed(end_node, 0, Some(0), false));
    assert!(end.distance_xz(Vec3::new(12.0, 0.0, 10.0)) > 5.0, "{end:?}");
}

/// A body inside a zone (always on) has no route to anywhere, but a
/// way out: to the nearest floor it may walk on, a few metres off.
#[test]
fn a_body_in_a_fire_walks_out_to_the_nearest_floor_it_may() {
    use mapdata::{Rotation, Shape, ShapeKind, Zone, ZoneKind};
    let world = field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "fire".into(),
            team: -1,
            position: Vec3::new(25.0, 0.0, 32.0),
            protection: None,
            damage_type: "fire".into(),
            damage: None,
            shapes: vec![Shape {
                kind: ShapeKind::Sphere,
                center: Vec3::new(25.0, 1.0, 32.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(3.0, 3.0, 3.0),
            }],
        });
    });
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let inside = grid.locate(Vec3::new(25.0, 0.0, 32.0), 1.0).unwrap();
    assert!(!tactics.allowed(inside, 0, Some(0), false));
    let goal = Vec3::new(10.0, 0.0, 30.0);
    let to = grid.locate(goal, 1.0).unwrap();
    assert!(
        tactics
            .route_nodes(inside, to, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open())
            .is_none()
    );
    let out = tactics.escape(inside, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open()).unwrap();
    let end = out.point_at(out.length());
    let end_node = grid.locate(end, 0.3).unwrap();
    assert!(tactics.allowed(end_node, 0, Some(0), false));
    // The zone and its margin are 4 m round its centre: out within 5 m.
    assert!(out.length() < 5.0, "{}", out.length());
    // A landing the body gave up jumping to is kept off, by the search
    // for the way out and by the route to it.
    let shut = [Vec3::new(end.x, end_node_y(&tactics, end_node), end.z)];
    let other = tactics
        .escape(inside, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::shutting_landings(shut.iter().map(|&at| crate::v026g::bots::stuck::Shut::jump(at)).collect()))
        .unwrap();
    let end2 = other.point_at(other.length());
    assert!(end2.distance_xz(end) >= 0.35, "{end2:?} against {end:?}");
    assert!(
        other.points().iter().all(|p| p.at.distance_xz(end) >= 0.3),
        "{:?}",
        other.points()
    );
    // From there the goal has a way.
    assert!(
        tactics
            .route_nodes(end_node, to, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open())
            .is_some()
    );
}

/// [map tables] The region tables are the map's: a match's walk estimate is the one a match on its own base gives, and
/// the table its first ask made serves the next match on the same base without being made again (the match's own hits
/// and misses, the map's tables kept).
#[test]
fn the_region_tables_are_the_maps_and_serve_its_next_match() {
    let world = field();
    let base = Arc::new(TacticsBase::build(world.clone(), 1.0));
    let (first, second) = (Tactics::of(base.clone(), MatchShape::Teams), Tactics::of(base, MatchShape::Teams));
    let alone = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let floor = |x: f32, z: f32| grid.locate(Vec3::new(x, 0.0, z), 0.5).unwrap();
    // Across the wall at x = 40 (the way round is past z = 25), and along one side.
    let asks = [(floor(10.0, 10.0), floor(70.0, 10.0)), (floor(70.0, 35.0), floor(10.0, 5.0)), (floor(20.0, 5.0), floor(30.0, 30.0))];
    for &(from, to) in &asks {
        let made = first.walk_estimate(from, to);
        assert!(made.is_some());
        assert_eq!(made, alone.walk_estimate(from, to), "the same as a match on its own base");
        assert_eq!(second.walk_estimate(from, to), made, "the next match reads the same table");
    }
    let (a, b) = (first.walk_stats(), second.walk_stats());
    assert_eq!((a.misses, b.hits, b.misses), (asks.len() as u64, asks.len() as u64, 0));
    assert_eq!(a.kept, b.kept, "one table a goal, the map's");
}

/// A route for a body that cannot sprint (a battery carrier) takes no plain jump
/// link above the standing jump (`RouteFilter::without_sprint`); the rim jumps'
/// flown presses (GapJumps, every grid since S10c step 3) are not capped by it:
/// a 1.0 m platform is a way for both, the carrier's by a flown slow press, and a
/// 0.9 m one is a way for both.
#[test]
fn a_carriers_route_takes_no_jump_above_the_standing_jump() {
    let route = |rise: f32, filter: &RouteFilter| {
        let solids = floor(10.0, 5.0, 14.0, 9.0, rise).to_vec();
        let world = field_with_solids(&solids, |_| {});
        let tactics = Tactics::new(world.clone(), 1.0);
        let grid = &world.grid;
        let from = grid.locate(Vec3::new(7.0, 0.0, 7.0), 0.5).unwrap();
        let to = grid.locate(Vec3::new(12.0, rise, 7.0), 0.3).unwrap();
        tactics.route_nodes(from, to, Access { time: 0, side: Some(0), objective: false }, filter)
    };
    let carrier = RouteFilter::open().without_sprint(Some(mapdata::grid::STANDING_JUMP_M));
    assert!(route(1.0, &RouteFilter::open()).is_some(), "the walker jumps onto 1.0 m");
    assert!(route(1.0, &carrier).is_some(), "the carrier goes onto 1.0 m by the flown press");
    assert!(route(0.9, &carrier).is_some(), "the carrier jumps onto 0.9 m");
}

/// [Rudnya perch] The camper job's search for a way in (`route_all_match`) past the floors the old cap cut it at
/// ([`ROUTE_ALL_MATCH_SLICE`]: one ask of that many was the old search, and found nothing) ends with its route, and asked in
/// slices ([`Tactics::route_all_match_ask`]) it ends with the same route after the same floors: across the field from
/// x = 15 to x = 65 through a serpentine of walls. An ask with nothing left to pop starts no search.
#[test]
fn a_way_in_search_past_the_old_cap_ends_and_its_slices_give_the_whole_searchs_route() {
    let serpentine = || {
        let walls = [
            (10.0, 0.0, 35.0),
            (20.0, 5.0, 40.0),
            (30.0, 0.0, 35.0),
            (50.0, 5.0, 40.0),
            (60.0, 0.0, 35.0),
            (70.0, 5.0, 40.0),
        ];
        let solids: Vec<mapdata::Triangle> = walls
            .iter()
            .flat_map(|&(x, z0, z1)| wall_x(x, z0, z1))
            .collect();
        Tactics::new(field_with_solids(&solids, |_| {}), 1.0)
    };
    let tactics = serpentine();
    let grid = &tactics.world.grid;
    let (start, goal) = (
        grid.locate(Vec3::new(15.0, 0.0, 1.0), 0.5).unwrap(),
        grid.locate(Vec3::new(65.0, 0.0, 1.0), 0.5).unwrap(),
    );
    let mut old = ROUTE_ALL_MATCH_SLICE;
    assert!(
        matches!(
            serpentine().route_all_match_ask(start, goal, None, 0, &mut old),
            AllMatchAsk::Pending
        ),
        "past the old cap"
    );
    let mut iters = usize::MAX;
    let AllMatchAsk::Ended {
        route: Some(whole),
        asks: 1,
        popped,
    } = tactics.route_all_match_ask(start, goal, None, 0, &mut iters)
    else {
        panic!("one whole search ends with a route");
    };
    assert!(popped > ROUTE_ALL_MATCH_SLICE, "past the old cap: {popped}");
    assert!(
        whole.length() > 140.0,
        "through the serpentine: {}",
        whole.length()
    );
    let points = |route: &Route| route.points().iter().map(|w| w.at).collect::<Vec<_>>();
    let sliced = serpentine();
    let mut none = 0;
    assert!(matches!(
        sliced.route_all_match_ask(start, goal, None, 0, &mut none),
        AllMatchAsk::Pending
    ));
    let mut asks = 0;
    let route = loop {
        let mut iters = 10_000;
        asks += 1;
        match sliced.route_all_match_ask(start, goal, None, 0, &mut iters) {
            AllMatchAsk::Ended {
                route,
                asks: counted,
                popped: sum,
            } => {
                assert_eq!((counted, sum), (asks, popped));
                break route.expect("a route");
            }
            AllMatchAsk::Pending => assert!(asks < 100, "{asks} asks"),
            AllMatchAsk::Waiting => panic!("one search, a free slot"),
        }
    };
    assert!(asks as usize >= popped / 10_000, "{asks} asks");
    assert_eq!(points(&route), points(&whole));
}

/// [sliced way-in] The field with the serpentine of walls of
/// [`a_way_in_search_past_the_old_cap_ends_and_its_slices_give_the_whole_searchs_route`].
fn serpentine_field() -> Tactics {
    let walls = [
        (10.0, 0.0, 35.0),
        (20.0, 5.0, 40.0),
        (30.0, 0.0, 35.0),
        (50.0, 5.0, 40.0),
        (60.0, 0.0, 35.0),
        (70.0, 5.0, 40.0),
    ];
    let solids: Vec<mapdata::Triangle> = walls
        .iter()
        .flat_map(|&(x, z0, z1)| wall_x(x, z0, z1))
        .collect();
    Tactics::new(field_with_solids(&solids, |_| {}), 1.0)
}

/// [sliced way-in] More long searches of one team at once than its slots ([`ROUTE_ALL_MATCH_KEPT_TEAM`]), asked in turn in
/// slices as the camper passes ask them: none under way is dropped (a new one with no free slot is not kept,
/// [`AllMatchAsk::Waiting`]), so each kept one ends with the route and the floors of one whole search, and those that waited start
/// once a slot is free. The other team still starts its own meanwhile. A team's searches it no longer asks are freed
/// ([`Tactics::route_all_match_keep`]); the other team's are kept.
#[test]
fn more_way_in_searches_than_the_store_keeps_all_end_and_none_starts_over() {
    let n = ROUTE_ALL_MATCH_KEPT_TEAM + 3;
    let whole = serpentine_field();
    let grid = &whole.world.grid;
    let goal = grid.locate(Vec3::new(65.0, 0.0, 1.0), 0.5).unwrap();
    let starts: Vec<NodeId> = (0..n)
        .map(|k| grid.locate(Vec3::new(15.0, 0.0, 1.0 + k as f32), 0.5).unwrap())
        .collect();
    let alone: Vec<(f32, usize)> = starts
        .iter()
        .map(|&start| {
            let mut iters = usize::MAX;
            let AllMatchAsk::Ended { route: Some(route), popped, .. } =
                serpentine_field().route_all_match_ask(start, goal, None, 0, &mut iters)
            else {
                panic!("a whole search ends with a route");
            };
            (route.length(), popped)
        })
        .collect();
    assert!(alone.iter().all(|&(_, popped)| popped > 3 * 5_000), "{alone:?}");
    let sliced = serpentine_field();
    let mut ended: Vec<Option<(f32, usize)>> = vec![None; n];
    let mut waited = 0;
    for round in 0..200 {
        for (k, &start) in starts.iter().enumerate() {
            if ended[k].is_some() {
                continue;
            }
            let mut iters = 5_000;
            match sliced.route_all_match_ask(start, goal, None, 0, &mut iters) {
                AllMatchAsk::Ended { route, popped, .. } => {
                    ended[k] = Some((route.expect("a route").length(), popped));
                }
                AllMatchAsk::Pending => {}
                AllMatchAsk::Waiting => {
                    assert!(k >= ROUTE_ALL_MATCH_KEPT_TEAM, "only those with no slot wait (search {k}, round {round})");
                    waited += 1;
                }
            }
        }
        if round == 0 {
            // The team's slots are full: the other team's search still starts.
            let mut iters = 5_000;
            let other = grid.locate(Vec3::new(15.0, 0.0, 30.0), 0.5).unwrap();
            assert!(matches!(sliced.route_all_match_ask(other, goal, None, 1, &mut iters), AllMatchAsk::Pending));
            assert_eq!(sliced.route_all_match_keep(1, &[]), 1);
        }
        if ended.iter().all(Option::is_some) {
            break;
        }
    }
    assert!(waited > 0, "those with no slot waited");
    for (k, got) in ended.iter().enumerate() {
        let (length, popped) = got.expect("every search ends");
        assert_eq!(popped, alone[k].1, "search {k}: the floors of one whole search, none popped twice");
        assert!((length - alone[k].0).abs() < 1e-3, "search {k}: the whole search's route");
    }
    // Team 1's search is kept when team 0 frees the ones it no longer asks.
    let teams = serpentine_field();
    for (owner, &start) in [0u8, 0, 1].iter().zip(&starts) {
        let mut iters = 5_000;
        assert!(matches!(teams.route_all_match_ask(start, goal, None, *owner, &mut iters), AllMatchAsk::Pending));
    }
    assert_eq!(teams.route_all_match_keep(0, &[(starts[0], goal)]), 1, "team 0's second search is freed");
    assert_eq!(teams.route_all_match_keep(0, &[]), 1);
    assert_eq!(teams.route_all_match_keep(1, &[(starts[2], goal)]), 0, "team 1's is kept");
}

/// [sliced way-in] A new search of a team whose slots are full runs one ask's floors; not ended, it then waits with no floors
/// popped (not the same share redone every pass) until its share grows or a slot is free. The wait count of the trace
/// grows on waits and is not reset by a pass that popped floors.
#[test]
fn a_way_in_search_with_no_slot_waits_with_no_floors_after_its_first_try() {
    let tactics = serpentine_field();
    let grid = &tactics.world.grid;
    let goal = grid.locate(Vec3::new(65.0, 0.0, 1.0), 0.5).unwrap();
    let start = |z: f32| grid.locate(Vec3::new(15.0, 0.0, z), 0.5).unwrap();
    for z in [1.0, 2.0] {
        let mut iters = 5_000;
        assert!(matches!(tactics.route_all_match_ask(start(z), goal, None, 0, &mut iters), AllMatchAsk::Pending));
    }
    let third = start(3.0);
    let mut iters = 5_000;
    assert!(matches!(tactics.route_all_match_ask(third, goal, None, 0, &mut iters), AllMatchAsk::Waiting));
    assert_eq!(iters, 0, "its first try runs its share");
    let mut iters = 5_000;
    assert!(matches!(tactics.route_all_match_ask(third, goal, None, 0, &mut iters), AllMatchAsk::Waiting));
    assert_eq!(iters, 5_000, "then no floors at the same share");
    let mut iters = 8_000;
    assert!(matches!(tactics.route_all_match_ask(third, goal, None, 0, &mut iters), AllMatchAsk::Waiting));
    assert_eq!(iters, 0, "a larger share runs");
    assert_eq!(tactics.route_all_match_keep(0, &[(start(1.0), goal), (third, goal)]), 1, "a slot is free");
    let mut iters = 5_000;
    assert!(matches!(tactics.route_all_match_ask(third, goal, None, 0, &mut iters), AllMatchAsk::Pending));
    assert_eq!(iters, 0, "with a slot it runs and is kept");
    assert!(tactics.route_all_match_under_way(0, (third, goal)));
    let ends = (third, goal);
    assert_eq!(tactics.route_all_match_waits(0, ends, true), 1);
    assert_eq!(tactics.route_all_match_waits(0, ends, false), 1, "a pass with floors popped keeps the count");
    assert_eq!(tactics.route_all_match_waits(0, ends, true), 2);
}

/// [sliced way-in] A pass shares its floors fairly ([`way_in_share`]): two long searches asked ahead of a short one in the
/// same pass leave it its share, so the short way is found in the first pass. Before, the first two took a whole slice
/// each and the third got none.
#[test]
fn a_short_way_in_behind_two_long_ones_is_found_in_the_first_pass() {
    assert_eq!(way_in_share(1), (ROUTE_ALL_MATCH_SLICE, 2));
    assert_eq!(way_in_share(3), (16_000, 3));
    assert_eq!(way_in_share(40), (ROUTE_ALL_MATCH_MIN_SHARE, 12));
    let tactics = serpentine_field();
    let grid = &tactics.world.grid;
    let far = grid.locate(Vec3::new(65.0, 0.0, 1.0), 0.5).unwrap();
    let near = grid.locate(Vec3::new(15.0, 0.0, 30.0), 0.5).unwrap();
    let long = |z: f32| grid.locate(Vec3::new(15.0, 0.0, z), 0.5).unwrap();
    let asks = [(long(1.0), far), (long(2.0), far), (long(3.0), near)];
    let (share, turns) = way_in_share(asks.len());
    assert!(turns >= asks.len());
    let mut ended = Vec::new();
    for &(start, goal) in &asks {
        let mut iters = share;
        ended.push(matches!(
            tactics.route_all_match_ask(start, goal, None, 0, &mut iters),
            AllMatchAsk::Ended { route: Some(_), .. }
        ));
    }
    assert_eq!(ended, [false, false, true], "the short one ends in the first pass");
    // The old pass: a whole slice each in order, out of two slices for the pass.
    let old = serpentine_field();
    let mut left = ROUTE_ALL_MATCH_PASS;
    let mut answered = Vec::new();
    for &(start, goal) in &asks {
        let given = ROUTE_ALL_MATCH_SLICE.min(left);
        let mut iters = given;
        let ask = old.route_all_match_ask(start, goal, None, 0, &mut iters);
        left -= given - iters;
        answered.push(matches!(ask, AllMatchAsk::Ended { .. }));
    }
    assert_eq!(answered, [false, false, false], "the old order held the short one at none");
}

/// [bot traps] A carrier's forecast (`Tactics::carrier_forecast`): refused with no static way when a zone on all match
/// covers its home's floors; open, home after the way's length at its walk, without it, and up a 1.0 m platform too (above the
/// carrier's standing jump, gone up by the rim jumps' flown press, which `max_rise` does not cap). None before the way is searched; the way kept is read without a search.
#[test]
fn a_carriers_forecast_needs_a_way_over_the_floors_open_all_match() {
    use crate::v026g::bots::carrier_home::Forecast;
    let ask = |tactics: &Tactics, stand: Vec3, home: Vec3| {
        let unasked = tactics.carrier_forecast(&HomeCarry { stand, home, taken: 0, side: Some(0), speed: 2.0, max_hold_ms: 90_000 }, false);
        let asked = tactics.carrier_forecast(&HomeCarry { stand, home, taken: 0, side: Some(0), speed: 2.0, max_hold_ms: 90_000 }, true);
        let kept = tactics.carrier_forecast(&HomeCarry { stand, home, taken: 0, side: Some(0), speed: 2.0, max_hold_ms: 90_000 }, false);
        assert_eq!(asked, kept);
        (unasked, asked)
    };
    let (stand, home) = (Vec3::new(10.0, 0.0, 10.0), Vec3::new(30.0, 0.0, 20.0));
    let zoned = Tactics::new(
        field_with(|map| map.zones.push(box_zone("home", Vec3::new(30.0, 0.0, 20.0), Vec3::new(4.0, 3.0, 4.0), 0.5))),
        1.0,
    );
    assert_eq!(ask(&zoned, stand, home), (None, Some(Forecast::Refuse { at: None, reached: 0, opens: None, why: crate::v026g::bots::carrier_home::RefuseWhy::Way })));
    let open = Tactics::new(field_with(|_| {}), 1.0);
    let (unasked, asked) = ask(&open, stand, home);
    assert_eq!(unasked, None);
    let Some(Forecast::Open { home_at, detour: false }) = asked else { panic!("{asked:?}") };
    // About 22 m at 2 m/s: the way's floors, not a line.
    assert!((10_000..14_000).contains(&home_at), "{home_at}");
    for (rise, refused) in [(1.0, false), (0.9, false)] {
        let solids = floor(10.0, 5.0, 14.0, 9.0, rise).to_vec();
        let tactics = Tactics::new(field_with_solids(&solids, |_| {}), 1.0);
        let asked = ask(&tactics, Vec3::new(7.0, 0.0, 7.0), Vec3::new(12.0, rise, 7.0)).1;
        assert_eq!(asked.is_some_and(|f| f.refused()), refused, "{rise} m: {asked:?}");
    }
}

/// [School pit] A carrier whose stand lies in a zone on all match walks out of it, as the human carrier did at School's pit
/// (58a6ff4d, 889-891 s): the way starts at the stand, leaves the zone by its near side (1 m to its +x edge, not 7 m to the
/// others) and never enters it again, and the forecast is open. The queue ahead makes the same way in slices. A stand deeper
/// in a zone than its pit reaches ([`CARRIER_PIT_FLOORS`]), or whose walk out is longer than [`CARRIER_PIT_WALK_M`], has no
/// way home, as before.
#[test]
fn a_carrier_walks_out_of_the_zone_on_all_match_its_stand_lies_in() {
    use crate::v026g::bots::carrier_home::Forecast;
    let (stand, home) = (Vec3::new(21.0, 0.0, 10.0), Vec3::new(30.0, 0.0, 20.0));
    let zone = || {
        box_zone(
            "pit",
            Vec3::new(18.0, 0.0, 10.0),
            Vec3::new(4.0, 3.0, 4.0),
            0.2,
        )
    };
    let tactics = Tactics::new(field_with(|map| map.zones.push(zone())), 1.0);
    let grid = &tactics.world.grid;
    let stand_floor = grid.locate(stand, 1.5).unwrap();
    assert!(
        tactics.hazards.fixed_at(stand_floor),
        "the stand lies in the zone"
    );
    let way = tactics
        .carrier_static_way(stand, home, Some(0), true)
        .unwrap()
        .expect("a way home");
    assert_eq!(
        grid.locate(way[0], 0.5),
        Some(stand_floor),
        "the way starts at the stand"
    );
    let inside = |p: &Vec3| {
        grid.locate(*p, 0.5)
            .is_some_and(|n| tactics.hazards.fixed_at(n))
    };
    let out = way
        .iter()
        .position(|p| !inside(p))
        .expect("the way leaves the zone");
    assert!(
        way[out].x >= 22.0 && (way[out].z - 10.0).abs() < 1.5,
        "out by the near edge: {:?}",
        way[out]
    );
    assert!(way[out..].iter().all(|p| !inside(p)), "never in again");
    let forecast = tactics.carrier_forecast(&HomeCarry { stand, home, taken: 0, side: Some(0), speed: 2.0, max_hold_ms: 90_000 }, false);
    assert!(
        matches!(forecast, Some(Forecast::Open { detour: false, .. })),
        "{forecast:?}"
    );
    assert!(
        tactics
            .carrier_ways_line()
            .contains("from stands in zones on all match 1 ("),
        "{}",
        tactics.carrier_ways_line()
    );
    // The queue ahead: the same way.
    let ahead = Tactics::new(field_with(|map| map.zones.push(zone())), 1.0);
    let key = ahead.carrier_key(stand, home, Some(0)).unwrap();
    let Ok(mut search) = ahead.carrier_search_begin(key) else {
        panic!("a search")
    };
    // With less than a poll's floors left, a pit not worked out yet waits for the next poll: none worked out now.
    let mut few = crate::v026g::bots::carrier_ahead::POPS_A_POLL - 1;
    assert!(ahead.carrier_search_step(key, &mut search, &mut few).is_none());
    assert_eq!(few, 0);
    assert!(ahead.carrier_start_known(key).is_none(), "no pit worked out");
    let mut iters = usize::MAX;
    let found = ahead
        .carrier_search_step(key, &mut search, &mut iters)
        .expect("ends");
    ahead.keep_carrier_ahead(key, found);
    assert_eq!(
        ahead.carrier_static_way(stand, home, Some(0), false),
        Some(Some(way.clone()))
    );
    // Deep in a zone 38 m across: no floor out next to its pit, no way home.
    let deep = Tactics::new(
        field_with(|map| {
            map.zones.push(box_zone(
                "deep",
                Vec3::new(20.0, 0.0, 20.0),
                Vec3::new(19.0, 3.0, 19.0),
                0.2,
            ))
        }),
        1.0,
    );
    let at = Vec3::new(20.0, 0.0, 20.0);
    assert_eq!(
        deep.carrier_static_way(at, Vec3::new(60.0, 0.0, 20.0), Some(0), true),
        Some(None)
    );
    assert!(
        deep.carrier_ways_line().contains("none 1;"),
        "{}",
        deep.carrier_ways_line()
    );
    // A walled corridor 2 m wide (x 10-12) open to the field past z = 36, the zone filling it to z = 34: few floors, so the
    // walk's bound decides. 20 m in: a way out of its mouth. 32 m in: longer than the crossings' bound, no way.
    let corridor = || {
        // Each wall with both its faces, as a map's wall: the flown presses cross a lone face from its back (S10c step 3: every
        // grid has the rim jumps' flights).
        let both = |x: f32| {
            let front = wall_x(x, 0.0, 36.0);
            let back = front.map(|mut t| {
                t.v.swap(1, 2);
                t
            });
            front.into_iter().chain(back)
        };
        let mut solids: Vec<mapdata::Triangle> = both(10.0).collect();
        solids.extend(both(12.0));
        Tactics::new(
            field_with_solids(&solids, |map| {
                map.zones.push(box_zone(
                    "corridor",
                    Vec3::new(11.0, 0.0, 17.0),
                    Vec3::new(5.0, 3.0, 17.0),
                    0.2,
                ))
            }),
            1.0,
        )
    };
    let home = Vec3::new(30.0, 0.0, 38.0);
    let near = corridor();
    let way = near
        .carrier_static_way(Vec3::new(11.0, 0.0, 14.0), home, Some(0), true)
        .unwrap()
        .expect("20 m in: a way out");
    assert!(way.iter().any(|p| p.z > 34.0), "out by the mouth: {way:?}");
    let far = corridor();
    const { assert!(CARRIER_PIT_WALK_M < 32.0) };
    assert_eq!(
        far.carrier_static_way(Vec3::new(11.0, 0.0, 2.0), home, Some(0), true),
        Some(None),
        "32 m in: no way"
    );
    let floors = far
        .carrier_pit(
            far.world.grid.locate(Vec3::new(11.0, 0.0, 2.0), 1.0).unwrap(),
            Some(0),
        )
        .unwrap()
        .len();
    assert!(floors < CARRIER_PIT_FLOORS, "the walk's bound, not the floors': {floors}");
}

/// A world with a platform 4 m up over x 20..32, z 28..38, a ramp to it
/// from the ground at x 10..20, and a roof 4 m up no walk gets to at
/// x 50..60, z 28..38.
pub(crate) fn platform_world() -> Arc<World> {
    let walker = mapdata::WalkerBehaviour::BySlope;
    let quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
        [
            mapdata::Triangle { v: [a, b, c], walker },
            mapdata::Triangle { v: [a, c, d], walker },
        ]
    };
    let mut triangles = floor(0.0, 0.0, 80.0, 40.0, 0.0).to_vec();
    triangles.extend(floor(20.0, 28.0, 32.0, 38.0, 4.0));
    triangles.extend(quad(
        Vec3::new(10.0, 0.0, 28.0),
        Vec3::new(20.0, 4.0, 28.0),
        Vec3::new(20.0, 4.0, 38.0),
        Vec3::new(10.0, 0.0, 38.0),
    ));
    triangles.extend(floor(50.0, 28.0, 60.0, 38.0, 4.0));
    // A step of 1.2 m (a jump up from the ground) and a second one
    // 1.2 m over it (2.4 m up): a ledge only a jump chain gets onto.
    triangles.extend(floor(42.0, 28.0, 47.0, 38.0, 1.2));
    triangles.extend(floor(47.0, 28.0, 51.0, 38.0, 2.4));
    let grid = WalkGrid::build(
        &triangles,
        [0.0, 0.0, 80.0, 40.0],
        0.25,
        mapdata::Body::default(),
    );
    let map = field().map.clone();
    Arc::new(World::assemble(
        map,
        grid.into(),
        RayTree::build(&triangles).into(),
    ))
}

/// V-S2a: a spot search looks at the storeys over the ring (up to
/// `up_m`) only when asked and only with a sight line to keep; what it
/// finds there is a floor a walk gets to, never the roof beside it.
#[test]
fn a_spot_search_finds_the_platform_over_the_ring_only_with_up_m() {
    let tactics = Tactics::new(platform_world(), 1.0);
    let anchor = Vec3::new(26.0, 0.0, 24.0);
    let query = |up_m: f32, sight_to: Option<Vec3>| SpotQuery {
        prefer_high: 1.0,
        up_m,
        sight_to,
        side: Some(0),
        samples: 600,
        ..SpotQuery::ring(anchor, 0.0, 14.0)
    };
    let ys = |q: &SpotQuery| -> Vec<f32> {
        tactics
            .spots(q, 0, 40, &mut Rng::new(3))
            .iter()
            .map(|s| s.at.y)
            .collect()
    };
    // The old search: the ground and the foot of the ramp (2 m).
    let before = ys(&query(0.0, None));
    assert!(!before.is_empty() && before.iter().all(|&y| y <= 2.01), "{before:?}");
    // Without a sight line to keep the storeys are not looked at.
    let blind = ys(&query(8.0, None));
    assert!(blind.iter().all(|&y| y <= 2.01), "{blind:?}");
    // With one (the ground and the platform's edge see the anchor).
    let seen = ys(&query(8.0, Some(anchor)));
    assert!(seen.iter().any(|&y| y > 3.5), "{seen:?}");
    // The platform ranks with the best of the ground (its credit is
    // capped), so the ground spots are still offered.
    assert!(seen.iter().any(|&y| y < 1.0), "{seen:?}");
    // And none of the spots up there is at the platform's edge.
    let grid = &tactics.world.grid;
    for spot in tactics.spots(&query(8.0, Some(anchor)), 0, 40, &mut Rng::new(3)) {
        if spot.at.y > 3.5 {
            assert!(!grid.near_fall(spot.node) && !grid.near_lip(spot.node), "{spot:?}");
        }
    }
    // The roof is no walk's, in or out of the window.
    let roof = SpotQuery {
        prefer_high: 1.0,
        up_m: 8.0,
        sight_to: Some(Vec3::new(55.0, 4.0, 33.0)),
        side: Some(0),
        ..SpotQuery::ring(Vec3::new(55.0, 0.0, 33.0), 0.0, 4.0)
    };
    let on_roof = tactics
        .spots(&roof, 0, 40, &mut Rng::new(3))
        .iter()
        .filter(|s| s.at.y > 3.0)
        .count();
    assert_eq!(on_roof, 0);
}

#[test]
fn prefer_high_ranks_4m_platform_above_lower_ramp_and_crate_heights() {
    let tactics = Tactics::new(platform_world(), 1.0);
    let anchor = Vec3::new(26.0, 0.0, 24.0);
    let query = SpotQuery {
        prefer_high: 0.5,
        up_m: 8.0,
        sight_to: Some(anchor),
        side: Some(0),
        samples: 600,
        ..SpotQuery::ring(anchor, 0.0, 14.0)
    };
    let spots = tactics.spots(&query, 0, 40, &mut Rng::new(3));
    let best_high = spots
        .iter()
        .filter(|s| s.at.y > 3.5)
        .map(|s| s.score)
        .fold(f32::NEG_INFINITY, f32::max);
    let best_low = spots
        .iter()
        .filter(|s| s.at.y <= 2.0)
        .map(|s| s.score)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        best_high > best_low + 0.5,
        "4 m platform ({best_high:.2}) must clearly outscore <= 2 m crate/ramp ({best_low:.2}) with HIGH_CREDIT_M={HIGH_CREDIT_M}"
    );
}

/// A ring round a point on the platform (4 m up) finds only the platform's own floor, and with `down_m` the ground
/// under it too (`threat.job_spot_levels`: a camper up a storey left a job's ring with no floor).
#[test]
fn a_spot_search_finds_the_ground_under_the_ring_only_with_down_m() {
    let tactics = Tactics::new(platform_world(), 1.0);
    // By the platform's edge: the ground past it sees his point over the edge.
    let anchor = Vec3::new(31.0, 4.0, 33.0);
    let query = |down_m: f32| SpotQuery {
        down_m,
        sight_to: Some(anchor),
        side: Some(0),
        samples: 600,
        ..SpotQuery::ring(anchor, 4.0, 14.0)
    };
    let ys = |q: &SpotQuery| -> Vec<f32> { tactics.spots(q, 0, 60, &mut Rng::new(3)).iter().map(|s| s.at.y).collect() };
    let level = ys(&query(0.0));
    assert!(level.iter().all(|&y| y > 2.0), "{level:?}");
    let under = ys(&query(8.0));
    assert!(under.iter().any(|&y| y < 1.0), "{under:?}");
}

/// A storey only a jump chain gets onto is not offered over the ring:
/// the bots' jumps are the weak part of their climbing (V-S2a smoke).
#[test]
fn a_storey_only_jumps_get_onto_is_not_offered_over_the_ring() {
    let tactics = Tactics::new(platform_world(), 1.0);
    let anchor = Vec3::new(47.0, 0.0, 24.0);
    let query = SpotQuery {
        prefer_high: 1.0,
        up_m: 8.0,
        sight_to: Some(anchor),
        side: Some(0),
        ..SpotQuery::ring(anchor, 0.0, 14.0)
    };
    let ys: Vec<f32> = tactics
        .spots(&query, 0, 60, &mut Rng::new(5))
        .iter()
        .map(|s| s.at.y)
        .collect();
    assert!(!ys.is_empty());
    assert!(ys.iter().all(|&y| y <= 2.0), "{ys:?}");
}

/// [CPU] The walk-up set is made only for a storey spot that passes the sight tests: with his point under the ground
/// no spot is in sight, so none is offered and no set is made (before, the first storey spot made one); with it by the
/// ramp's foot, the platform's spots in sight make the one set and are offered.
#[test]
fn the_walk_up_set_is_made_only_for_a_storey_spot_in_sight() {
    let tactics = Tactics::new(platform_world(), 1.0);
    let anchor = Vec3::new(26.0, 0.0, 24.0);
    let query = |sight_to: Vec3| SpotQuery {
        prefer_high: 1.0,
        up_m: 8.0,
        sight_to: Some(sight_to),
        side: Some(0),
        samples: 600,
        ..SpotQuery::ring(anchor, 0.0, 14.0)
    };
    let made = |t: &Tactics| t.walk_ups.lock().unwrap().len();
    assert!(tactics.spots(&query(Vec3::new(26.0, -20.0, 24.0)), 0, 40, &mut Rng::new(3)).is_empty());
    assert_eq!(made(&tactics), 0);
    let seen = tactics.spots(&query(anchor), 0, 40, &mut Rng::new(3));
    assert!(seen.iter().any(|s| s.at.y > 3.5), "{seen:?}");
    assert_eq!(made(&tactics), 1);
}

/// Decisions with no storey over the ring are the old search's: the
/// same spots from the same stream.
#[test]
fn up_m_changes_nothing_where_no_storey_lies_over_the_ring() {
    let tactics = Tactics::new(field(), 1.0);
    let base = SpotQuery {
        prefer_high: 0.5,
        sight_to: Some(Vec3::new(30.0, 0.0, 30.0)),
        side: Some(0),
        ..SpotQuery::ring(Vec3::new(30.0, 0.0, 30.0), 5.0, 15.0)
    };
    let up = SpotQuery { up_m: 8.0, ..base };
    let a = tactics.spots(&base, 0, 20, &mut Rng::new(9));
    let b = tactics.spots(&up, 0, 20, &mut Rng::new(9));
    assert!(!a.is_empty());
    assert_eq!(a, b);
}

/// A roof one only drops from (3 m up; the jump is 1.3 m) is no goal:
/// not walkable, no spot on it even preferring height, `fine_goal`
/// says no; the ground beside it is all three.
#[test]
fn a_roof_no_walk_gets_to_is_no_goal() {
    let mut triangles = floor(0.0, 0.0, 80.0, 40.0, 0.0).to_vec();
    triangles.extend(floor(50.0, 10.0, 60.0, 20.0, 3.0));
    let grid = WalkGrid::build(
        &triangles,
        [0.0, 0.0, 80.0, 40.0],
        0.25,
        mapdata::Body::default(),
    );
    let world = field_with(|_| {});
    let map = world.map.clone();
    let world = Arc::new(World::assemble(
        map,
        grid.into(),
        RayTree::build(&triangles).into(),
    ));
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let roof = grid.locate(Vec3::new(55.0, 3.0, 15.0), 1.0).unwrap();
    let ground = grid.locate(Vec3::new(40.0, 0.0, 30.0), 1.0).unwrap();
    assert!(!tactics.walkable(roof));
    assert!(tactics.walkable(ground));
    assert!(grid.path(roof, ground).is_some(), "one drops from it");
    assert!(!tactics.fine_goal(Vec3::new(55.0, 3.0, 15.0), 0, Some(0)));
    assert!(tactics.fine_goal(Vec3::new(40.0, 0.0, 30.0), 0, Some(0)));
    let query = SpotQuery {
        prefer_high: 1.0,
        side: Some(0),
        ..SpotQuery::ring(Vec3::new(55.0, 1.5, 15.0), 0.0, 8.0)
    };
    let spots = tactics.spots(&query, 0, 10, &mut Rng::new(1));
    assert!(!spots.is_empty());
    assert!(spots.iter().all(|spot| spot.at.y < 1.0), "{spots:?}");
}

/// The walk cache keeps the most recent goals only: the oldest goes out
/// at the limit, and a goal asked again is not made twice.
#[test]
fn the_walk_cache_keeps_a_bounded_number_of_goals() {
    let mut cache = WalkCache::default();
    for goal in 0..5u32 {
        cache.keep(goal, Arc::new(vec![0.0; 10]), 3);
    }
    assert_eq!(cache.kept.len(), 3);
    assert!(cache.kept.contains_key(&4) && cache.kept.contains_key(&2));
    assert!(!cache.kept.contains_key(&0) && !cache.kept.contains_key(&1));
    cache.keep(4, Arc::new(vec![0.0; 10]), 3);
    assert_eq!(cache.order.len(), 3, "a goal kept again is not queued twice");
}

// The live zones (`live_zones.rs`): a world's anomaly fields next to the baked zones.

fn live_field(id: u32, at: Vec3, radius: f32, phase: super::super::live_zones::FieldPhase) -> super::super::live_zones::WorldField {
    use super::super::live_zones::{FieldId, FieldKind, WorldField};
    use mapdata::{Rotation, Shape, ShapeKind};
    WorldField {
        id: FieldId(id),
        kind: FieldKind::Spring,
        shape: Shape {
            kind: ShapeKind::Cylinder,
            center: Vec3::new(at.x, 1.0, at.z),
            rotation: Rotation::IDENTITY,
            half: Vec3::new(radius, 2.0, radius),
        },
        phase,
        hit: super::super::tests::standin_fields::standin_hit(),
    }
}

const LIVE_ON: super::super::live_zones::FieldPhase = super::super::live_zones::FieldPhase::Damaging { until: None };

/// Floors only: a region is not shut because a live field lies on a few of its floors (its test is the baked
/// zone's), while the floors' own test shuts them.
#[test]
fn a_live_field_shuts_floors_and_not_regions() {
    let world = field();
    let mut tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let inside = grid.locate(Vec3::new(20.0, 0.0, 20.0), 1.0).unwrap();
    let from = Vec3::new(5.0, 0.0, 20.0);
    let region = tactics.base.regions.of(inside);
    assert!(tactics.allowed(inside, 0, Some(0), false));
    let c = tactics.world.clone();
    tactics.hazards.set_fields(&[live_field(1, Vec3::new(20.0, 0.0, 20.0), 3.0, LIVE_ON)], &c.grid, 0);
    assert!(!tactics.allowed(inside, 0, Some(0), false), "the floor is shut");
    assert!(!tactics.allowed_from(inside, 0, Some(0), false, from), "and by the arrival test");
    assert!(tactics.region_allowed_from(region, 0, Some(0), false, from), "the region is open");
    assert!(tactics.hazards.zone_of(tactics.base.regions.middle(region)).is_none());
}

/// A body inside a live field gets out to the nearest floor that is open, and the route to it does not cross a
/// second field.
#[test]
fn a_body_in_a_live_field_walks_out_and_not_through_a_second() {
    let world = field();
    let mut tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let c = tactics.world.clone();
    tactics.hazards.set_fields(
        &[
            live_field(1, Vec3::new(20.0, 0.0, 20.0), 3.0, LIVE_ON),
            live_field(2, Vec3::new(28.0, 0.0, 20.0), 3.0, LIVE_ON),
        ],
        &c.grid,
        0,
    );
    let inside = grid.locate(Vec3::new(20.0, 0.0, 20.0), 1.0).unwrap();
    let second = grid.locate(Vec3::new(28.0, 0.0, 20.0), 1.0).unwrap();
    assert!(!tactics.hazards.set_of(inside).is_none());
    assert_ne!(tactics.hazards.set_of(inside), tactics.hazards.set_of(second));
    let out = tactics
        .escape(inside, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open())
        .expect("a way out");
    let end = out.point_at(out.length());
    let end_node = grid.locate(end, 0.5).unwrap();
    assert!(tactics.allowed(end_node, 0, Some(0), false), "out onto an open floor: {end:?}");
    let mut s = 0.0;
    while s <= out.length() {
        let node = grid.locate(out.point_at(s), 1.0).unwrap();
        assert!(tactics.hazards.live.at(node).all(|f| f.id.0 != 2), "not over the second field");
        s += 0.5;
    }
}

/// A body deeper in a live field than the breadth-first search reaches ([`ESCAPE_FLOORS`]) still gets out: the
/// board has its own way out, since the exit field is the baked zones'.
#[test]
fn a_body_deep_in_a_wide_live_field_still_gets_out() {
    let world = field();
    let mut tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let c = tactics.world.clone();
    // 25 m round, on a floor 40 m across: the nearest open floor is 26 m off, past the 20,000 floors the escape
    // search expands before it gives up, so the way out is the board's own (`Tactics::live_exit_of`).
    tactics.hazards.set_fields(&[live_field(1, Vec3::new(30.0, 0.0, 20.0), 25.0, LIVE_ON)], &c.grid, 0);
    let inside = grid.locate(Vec3::new(30.0, 0.0, 20.0), 1.0).unwrap();
    assert!(tactics.exit_of(inside, Some(0), false).is_some_and(|n| tactics.hazards.set_of(n).is_none()));
    let out = tactics
        .escape(inside, None, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open())
        .expect("a way out");
    let end_node = grid.locate(out.point_at(out.length()), 0.5).unwrap();
    assert!(tactics.allowed(end_node, 0, Some(0), false));
}

/// A step out of a blast does not end on a live field's floor: the nearest floor outside the radius that is
/// open, round the field.
#[test]
fn a_step_out_of_a_blast_avoids_a_live_field() {
    let world = field();
    let mut tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    let rest = Vec3::new(20.0, 0.0, 20.0);
    let from = grid.locate(Vec3::new(23.0, 0.0, 20.0), 1.0).unwrap();
    let open = RouteFilter::open();
    let plain = tactics.step_out(&blast_ask(from, rest, 20.0, &open)).unwrap();
    let c = tactics.world.clone();
    // A field right on where the step would end.
    tactics.hazards.set_fields(&[live_field(1, plain, 2.5, LIVE_ON)], &c.grid, 0);
    let plain_node = grid.locate(plain, 0.5).unwrap();
    assert!(!tactics.allowed(plain_node, 0, Some(0), false), "the plain step now ends on the field");
    let out = tactics.step_out(&blast_ask(from, rest, 20.0, &open)).unwrap();
    let node = grid.locate(out, 0.5).unwrap();
    assert!(tactics.allowed(node, 0, Some(0), false), "not onto the field: {out:?}");
    assert!(out.distance_xz(plain) > 2.0, "{out:?} against {plain:?}");
}

#[test]
fn spot_key_preserves_full_u32_tag() {
    let p = Vec3::new(12.0, 0.0, 24.0);
    let a = Tactics::spot_key(1, Some(0), p);
    let b = Tactics::spot_key(257, Some(0), p);
    let c = Tactics::spot_key(1_001, Some(0), p);
    assert_eq!(a, Tactics::spot_key(1, Some(0), p));
    assert_ne!(a, b, "tags differing by 256 must not collide");
    assert_ne!(a, c);
    assert_ne!(b, c);
    assert_ne!(a, Tactics::spot_key(1, Some(1), p), "side must distinguish keys");
}

#[test]
fn spot_exposure_cache_matches_uncached_across_anchors_and_invalidates_on_route_change() {
    use super::super::routes::HumanRoute;
    let world = field_with(|_| {});
    let mut tactics = Tactics::new(world, 1.0);
    let route_pts: Vec<Vec3> = (0..12)
        .map(|i| {
            let a = i as f32 * (std::f32::consts::TAU / 12.0);
            Vec3::new(30.0 + 25.0 * a.cos(), 0.0, 20.0 + 25.0 * a.sin())
        })
        .collect();
    tactics.set_routes(vec![HumanRoute {
        team: 1,
        lives: 10,
        reward: 1.0,
        fight: 1.0,
        points: route_pts.clone(),
        ..Default::default()
    }]);
    let approach = tactics.exposure_approach_arc(Some(0));
    let approach2 = tactics.exposure_approach_arc(Some(0));
    assert!(Arc::ptr_eq(&approach, &approach2), "exposure_approach_arc caches per side");
    assert!(!approach.is_empty());

    let node = tactics.world.grid.locate(Vec3::new(30.0, 0.0, 15.0), 1.0).unwrap();
    let spot = tactics.world.grid.position(node);
    let base_exp = Exposure::measured();
    let anchors = [
        Vec3::new(30.0, 0.0, 30.0),
        Vec3::new(50.0, 0.0, 15.0),
        Vec3::new(10.0, 0.0, 15.0),
        Vec3::new(30.0, 0.0, 5.0),
    ];
    for &anchor in &anchors {
        for &anchor_deg in &[0.0, 30.0, 60.0, 120.0, 180.0] {
            let exp = Exposure {
                near_m: 10.0,
                far_m: 45.0,
                anchor_deg,
                ..base_exp
            };
            let direct = tactics.spot_exposure(spot, anchor, &approach, &exp);
            let cached = tactics.spot_exposure_for_node(node, spot, anchor, Some(0), &approach, &exp);
            assert_eq!(cached, direct, "anchor={anchor:?} deg={anchor_deg}");
        }
    }
    assert_eq!(
        tactics.exposure_cache.lock().unwrap().masks.len(),
        1,
        "all anchors and anchor_degs share one 12-bit sector mask entry for (node, side, near, far)"
    );

    // Replacing routes invalidates both cached approaches and sector masks.
    tactics.set_routes(vec![HumanRoute {
        team: 1,
        lives: 5,
        reward: 1.0,
        fight: 1.0,
        points: vec![Vec3::new(50.0, 0.0, 15.0)],
        ..Default::default()
    }]);
    assert!(tactics.exposure_cache.lock().unwrap().masks.is_empty());
    let new_approach = tactics.exposure_approach_arc(Some(0));
    assert!(!Arc::ptr_eq(&approach, &new_approach));
    let exp = Exposure { near_m: 10.0, far_m: 45.0, anchor_deg: 30.0, ..base_exp };
    assert_eq!(
        tactics.spot_exposure_for_node(node, spot, anchors[0], Some(0), &new_approach, &exp),
        tactics.spot_exposure(spot, anchors[0], &new_approach, &exp),
    );
}

#[test]
fn spots_kept_staggered_ttl_respects_floor_and_spreads_keys() {
    let keep_ms = 15_000;
    let mut ttls = std::collections::BTreeSet::new();
    for tag in 0..32u32 {
        let key = Tactics::spot_key(tag, Some(0), Vec3::new(tag as f32 * 5.0, 0.0, 12.0));
        let ttl = spots_keep_staggered(key, keep_ms);
        assert!(
            (keep_ms..=keep_ms + keep_ms / 2).contains(&ttl),
            "ttl {ttl} outside [{keep_ms}, {}]",
            keep_ms + keep_ms / 2
        );
        assert_eq!(ttl, spots_keep_staggered(key, keep_ms), "deterministic per key");
        ttls.insert(ttl);
    }
    assert!(ttls.len() >= 16, "keys must spread across distinct expiry ticks, got {} distinct", ttls.len());
    assert_eq!(spots_keep_staggered(Tactics::spot_key(1, Some(0), Vec3::ZERO), 0), 0);
}

#[test]
fn bounded_escape_and_route_helpers_respect_iter_cap() {
    let world = field();
    let tactics = Tactics::new(world, 1.0);
    let grid = &tactics.world.grid;
    let from = grid.locate(Vec3::new(20.0, 0.0, 10.0), 1.5).unwrap();
    let to = grid.locate(Vec3::new(55.0, 0.0, 30.0), 1.5).unwrap();
    assert!(tactics.plan_escape_bounded(from, to, |_| true, ESCAPE_PLAN_ITERS).is_some());
    assert!(tactics.plan_escape_bounded(from, to, |_| true, 1).is_none(), "tiny iter cap stops early");
    assert!(tactics.route_nodes_bounded(from, to, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open(), 16_000).is_some());
    assert!(tactics.route_nodes_bounded(from, to, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open(), 1).is_none());
}

#[test]
fn step_out_scan_does_not_expand_through_active_zone_and_drops_unreachable_outside() {
    let world = field();
    let mut tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;
    // Put a wide live anomaly wall at x = 26..34 across z = 0..60 (blocking direct +x flee from x = 23).
    let fields: Vec<_> = (0..10)
        .map(|i| live_field(i + 1, Vec3::new(30.0, 0.0, 6.0 * i as f32), 4.0, LIVE_ON))
        .collect();
    tactics.hazards.set_fields(&fields, &world.grid, 0);
    let from = grid.locate(Vec3::new(23.0, 0.0, 20.0), 1.0).unwrap();
    assert!(tactics.allowed(from, 0, Some(0), false), "start must be open");
    let rest = Vec3::new(21.0, 0.0, 20.0);
    let open = RouteFilter::open();
    // With the active zone wall at x = 26..34, step_out_scan must not expand through the wall to x > 34.
    let scan = tactics.step_out_scan(&blast_ask(from, rest, 20.0, &open), STEP_OUT_CANDIDATES, false);
    assert!(
        scan.outside.iter().all(|&n| grid.position(n).x < 26.5),
        "step_out_scan expanded through active zone wall: {:?}",
        scan.outside.iter().map(|&n| grid.position(n)).collect::<Vec<_>>()
    );
    // When reach_m is tiny so no outside node's route fits AND no farthest gain exists, step_out_routes returns None
    // instead of handing back an already-rejected unreachable outside[0].
    let near_rest = Vec3::new(22.5, 0.0, 20.0);
    let res = tactics.step_out_routes(&StepOut { radius: 2.0, ..blast_ask(from, near_rest, 0.1, &open) }, 0.1);
    assert!(res.is_none(), "must not fall back to rejected unreachable outside[0]: {res:?}");
}

#[test]
fn route_shut_ahead_detects_live_anomaly_field_without_baked_zones() {
    let world = field();
    let mut tactics = Tactics::new(world.clone(), 1.0);
    assert!(tactics.hazards.zones.is_empty(), "field has no baked zones");
    let grid = &world.grid;
    let from = grid.locate(Vec3::new(15.0, 0.0, 20.0), 1.0).unwrap();
    let to = grid.locate(Vec3::new(35.0, 0.0, 20.0), 1.0).unwrap();
    let mut route = tactics
        .route_nodes(from, to, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open())
        .expect("plain route before live field");
    assert!(!tactics.route_shut_ahead(&mut route, Vec3::new(15.0, 0.0, 20.0), 0, false, None));
    // Spawn a damaging live anomaly field directly on the route ahead at x = 22.
    tactics.hazards.set_fields(&[live_field(1, Vec3::new(22.0, 0.0, 20.0), 3.0, LIVE_ON)], &world.grid, 0);
    assert!(
        tactics.route_shut_ahead(&mut route, Vec3::new(15.0, 0.0, 20.0), 0, false, None),
        "route_shut_ahead must detect live anomaly fields even with zero baked zones"
    );
}

#[test]
fn clear_escape_scratch_frees_allocated_buffers() {
    EscapeScratch::with(256, 0, |seen, queue| {
        seen.insert(1);
        queue.push_back((1, 1.0));
    });
    let freed = clear_escape_scratch();
    assert!(freed >= 256 * std::mem::size_of::<u32>(), "expected freed scratch bytes, got {freed}");
    assert_eq!(clear_escape_scratch(), 0, "second clear has nothing left to free");
}

#[test]
fn spots_kept_cold_cap_returns_uncached_empty_and_populates_next_tick() {
    let tactics = Tactics::new(field(), 1.0);
    let key = |tag: u32| Tactics::spot_key(tag, Some(0), Vec3::new(tag as f32 * 5.0, 0.0, 10.0));
    let now = 2_000;
    {
        let _cap = tactics.spots_cold_cap_scope(SPOTS_KEPT_COLD_CAP_PER_TICK);
        for i in 0..SPOTS_KEPT_COLD_CAP_PER_TICK as u32 {
            let pt = Vec3::new(i as f32 * 5.0, 0.0, 10.0);
            let got = tactics.spots_kept(key(i), now, 60_000, || vec![pt]);
            assert_eq!(got.as_slice(), &[pt]);
        }
        assert_eq!(tactics.spot_lists_len(), SPOTS_KEPT_COLD_CAP_PER_TICK);

        // Cache hits must not consume cold budget or trigger `find`.
        let mut hit_ran = false;
        let warm = tactics.spots_kept(key(0), now, 60_000, || {
            hit_ran = true;
            vec![Vec3::ZERO]
        });
        assert!(!hit_ran);
        assert_eq!(warm.as_slice(), &[Vec3::new(0.0, 0.0, 10.0)]);

        // Cold key beyond the cap returns an uncached empty Arc without poisoning `spot_lists`.
        let mut deferred_ran = false;
        let deferred = tactics.spots_kept(key(99), now, 60_000, || {
            deferred_ran = true;
            vec![Vec3::new(99.0, 0.0, 10.0)]
        });
        assert!(!deferred_ran);
        assert!(deferred.is_empty());
        assert_eq!(tactics.spot_lists_len(), SPOTS_KEPT_COLD_CAP_PER_TICK);
    }

    // Next commander tick: earlier keys stay warm, and the deferred key populates cleanly.
    let _next_cap = tactics.spots_cold_cap_scope(SPOTS_KEPT_COLD_CAP_PER_TICK);
    let mut deferred_ran = false;
    let populated = tactics.spots_kept(key(99), now + 1_000, 60_000, || {
        deferred_ran = true;
        vec![Vec3::new(99.0, 0.0, 10.0)]
    });
    assert!(deferred_ran);
    assert_eq!(populated.as_slice(), &[Vec3::new(99.0, 0.0, 10.0)]);
    assert_eq!(tactics.spot_lists_len(), SPOTS_KEPT_COLD_CAP_PER_TICK + 1);
}

/// CD-1: `Tactics::spots()` must skip one-way pockets (`in_pocket`) and fixed-zone dry islands (`!past_fixed_zones`),
/// while still returning normal open-ground spots.
#[test]
fn spots_excludes_pockets_and_dry_islands() {
    // 1. Sunken one-way pit at x = 20..26, z = 20..26, y = -2.0 surrounded by main floor at y = 0.0:
    //    2.0 m deep, no press of the rim jumps flies out: a shut pocket (1.2 m was left by a flown GapJump since S10c step 3; a
    //    pocket a way is planned into, as 1.2 m was before, no plain pit makes now).
    let mut triangles = Vec::new();
    triangles.extend(floor(0.0, 0.0, 20.0, 40.0, 0.0));
    triangles.extend(floor(26.0, 0.0, 60.0, 40.0, 0.0));
    triangles.extend(floor(20.0, 0.0, 26.0, 20.0, 0.0));
    triangles.extend(floor(20.0, 26.0, 26.0, 40.0, 0.0));
    triangles.extend(floor(20.0, 20.0, 26.0, 26.0, -2.0));
    // Its walls (both faces of each).
    for (a, b) in [((20.0, 20.0), (26.0, 20.0)), ((20.0, 26.0), (26.0, 26.0)), ((20.0, 20.0), (20.0, 26.0)), ((26.0, 20.0), (26.0, 26.0))] {
        let walker = mapdata::WalkerBehaviour::BySlope;
        let (p, q) = (Vec3::new(a.0, -2.0, a.1), Vec3::new(b.0, -2.0, b.1));
        let (r, s) = (Vec3::new(b.0, 0.0, b.1), Vec3::new(a.0, 0.0, a.1));
        for v in [[p, q, r], [p, r, s], [p, r, q], [p, s, r]] {
            triangles.push(mapdata::Triangle { v, walker });
        }
    }
    let spawn = |team: i32, x: f32, z: f32| Spawn {
        position: Vec3::new(x, 0.0, z),
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    let spawns = vec![spawn(0, 5.0, 10.0), spawn(1, 55.0, 10.0)];
    let spawn_pts: Vec<Vec3> = spawns.iter().map(|s| s.position).collect();
    let body = mapdata::Body::default();
    let grid = WalkGrid::build_kept(&triangles, [0.0, 0.0, 60.0, 40.0], 0.25, body, &[], &spawn_pts);
    let sight = RayTree::build(&triangles);
    let mut map = MapData { spawns, ..MapData::default() };
    // 2. Dry island at x = 38..44, z = 28..34 ringed on all four sides by fixed damage zones.
    for (x, z, hx, hz) in [
        (36.1, 31.0, 1.1, 5.0),
        (45.9, 31.0, 1.1, 5.0),
        (41.0, 35.9, 6.0, 1.1),
        (41.0, 26.1, 6.0, 1.1),
    ] {
        map.zones.push(box_zone("ring", Vec3::new(x, 0.0, z), Vec3::new(hx, 3.0, hz), 0.2));
    }
    let world = Arc::new(World::assemble(map, grid.into(), sight.into()));
    let tactics = Tactics::new(world.clone(), 1.0);
    let grid = &world.grid;

    let pit_node = grid.locate(Vec3::new(23.0, -2.0, 23.0), 0.5).expect("pit floor");
    // Shut (no exit, no press flies out): no way is planned into it, so it is not walkable either.
    assert!(grid.in_pocket(pit_node) && grid.in_shut_pocket(pit_node), "pit is a shut pocket");
    assert!(!tactics.walkable(pit_node), "no way is planned into a shut pocket");

    let island_node = grid.locate(Vec3::new(41.0, 0.0, 31.0), 0.5).expect("island floor");
    assert!(tactics.walkable(island_node), "island is walkable ignoring zones");
    assert!(tactics.allowed(island_node, 0, Some(0), false), "island itself is dry");
    assert!(!tactics.past_fixed_zones(island_node), "island is cut off behind fixed zones");

    let mut rng = Rng::new(7);
    let pit_spots = tactics.spots(
        &SpotQuery { samples: 80, side: Some(0), ..SpotQuery::ring(Vec3::new(23.0, -2.0, 23.0), 0.0, 2.5) },
        0,
        8,
        &mut rng,
    );
    assert!(
        pit_spots.iter().all(|s| !grid.in_pocket(s.node)),
        "spots() must never return in_pocket floors: {pit_spots:?}"
    );

    let island_spots = tactics.spots(
        &SpotQuery { samples: 80, side: Some(0), ..SpotQuery::ring(Vec3::new(41.0, 0.0, 31.0), 0.0, 2.5) },
        0,
        8,
        &mut rng,
    );
    assert!(
        island_spots.is_empty(),
        "spots() must never return fixed-zone dry islands: {island_spots:?}"
    );

    let open_spots = tactics.spots(
        &SpotQuery { samples: 40, side: Some(0), ..SpotQuery::ring(Vec3::new(12.0, 0.0, 12.0), 1.0, 5.0) },
        0,
        4,
        &mut rng,
    );
    assert!(!open_spots.is_empty(), "normal open ground still yields spots");
}

/// CE-1 (a): Floors adjacent to a fixed lethal damage zone (`rate_per_s >= 1.0`) and drop-off lips above it
/// are flagged `near_lethal_zone`, while non-lethal radiation (`rate_per_s < 1.0`) is not.
#[test]
fn near_lethal_zone_flags_lethal_rim_and_drops_but_not_mild_radiation() {
    // Elevated deck at y = 2.5 next to a fixed lethal pit at x = 30..34, z = 20..24.
    let deck = floor(26.0, 19.0, 30.25, 25.0, 2.5);
    let world = field_with_solids(&deck, |map| {
        map.zones.push(box_zone("death_damage_zone", Vec3::new(32.0, 0.0, 22.0), Vec3::new(2.0, 1.0, 2.0), 1.6));
        map.zones.push(box_zone("mild_radiation", Vec3::new(52.0, 0.0, 22.0), Vec3::new(2.0, 1.0, 2.0), 0.2));
    });
    let tactics = Tactics::new(world.clone(), 0.5);
    let grid = &world.grid;

    // Adjacent ground floor just outside lethal zone's 0.5 m margin (x = 34.0 + 0.5 + 0.5 = 35.0): flagged.
    let lethal_rim = grid.locate(Vec3::new(35.0, 0.0, 22.0), 0.4).expect("lethal rim floor");
    assert!(tactics.allowed(lethal_rim, 0, Some(0), false), "rim floor itself is walkable");
    assert!(tactics.near_lethal_zone(lethal_rim), "floor within LETHAL_RIM_M of lethal zone must be flagged");

    // Ground floor well clear of the lethal zone: not flagged.
    let far_safe = grid.locate(Vec3::new(38.0, 0.0, 22.0), 0.4).expect("far floor");
    assert!(!tactics.near_lethal_zone(far_safe), "floor outside LETHAL_RIM_M must not be flagged");

    // Ground floor adjacent to non-lethal radiation (0.2/s < 1.0): not flagged.
    let mild_rim = grid.locate(Vec3::new(55.0, 0.0, 22.0), 0.4).expect("mild rim floor");
    assert!(!tactics.near_lethal_zone(mild_rim), "non-lethal radiation (< 1.0/s) must not flag near_lethal_zone");

    // Elevated deck lip overlooking the lethal pit (2.5 m drop into the lethal zone): flagged.
    let deck_lip = grid.locate(Vec3::new(30.0, 2.5, 22.0), 0.4).expect("deck lip floor");
    assert!(tactics.near_lethal_zone(deck_lip), "elevated lip dropping into lethal zone must be flagged");
}

/// CE-1 (b): `Tactics::spots()` excludes `near_lethal_zone` rim floors while routes still traverse a
/// narrow sole bridge flagged `near_lethal_zone` (keeping A* unweighted with zero CPU overhead).
#[test]
fn spots_excludes_near_lethal_zone_while_routes_cross_sole_bridge() {
    let open_world = field_with(|map| {
        map.zones.push(box_zone("fire_dead_damage", Vec3::new(30.0, 0.0, 20.0), Vec3::new(2.0, 1.0, 2.0), 2.0));
    });
    let open_tactics = Tactics::new(open_world.clone(), 0.5);
    let mut rng = Rng::new(7);
    let spots = open_tactics.spots(
        &SpotQuery {
            samples: 120,
            side: Some(0),
            ..SpotQuery::ring(Vec3::new(30.0, 0.0, 20.0), 1.5, 8.0)
        },
        0,
        20,
        &mut rng,
    );
    assert!(!spots.is_empty(), "safe spots outside lethal rim must be returned");
    assert!(
        spots.iter().all(|s| !open_tactics.near_lethal_zone(s.node)),
        "Tactics::spots() must never return near_lethal_zone rim floors"
    );

    // Narrow bridge (x = 18..26, z = 19.5..20.5) as the ONLY link between two platforms, flanked by a fixed lethal zone
    // so every floor on the bridge is `near_lethal_zone`. A* must still route across the bridge.
    let mut bridge_tris = Vec::new();
    bridge_tris.extend(floor(0.0, 10.0, 18.0, 30.0, 0.0));
    bridge_tris.extend(floor(18.0, 19.5, 26.0, 20.5, 0.0));
    bridge_tris.extend(floor(26.0, 10.0, 56.0, 30.0, 0.0));
    let spawn = |team: i32, x: f32, z: f32| Spawn {
        position: Vec3::new(x, 0.0, z),
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    let bgrid = WalkGrid::build(&bridge_tris, [0.0, 10.0, 56.0, 30.0], 0.25, mapdata::Body::default());
    let bsight = RayTree::build(&bridge_tris);
    let bmap = MapData {
        spawns: vec![spawn(0, 4.0, 20.0), spawn(1, 52.0, 20.0)],
        zones: vec![box_zone("bridge_fire", Vec3::new(22.0, 0.0, 17.8), Vec3::new(4.0, 1.0, 1.0), 2.0)],
        ..MapData::default()
    };
    let bridge_world = Arc::new(World::assemble(bmap, bgrid.into(), bsight.into()));
    let bridge_tactics = Tactics::new(bridge_world.clone(), 0.5);
    let bridge_mid = bridge_world.grid.locate(Vec3::new(22.0, 0.0, 20.0), 0.3).expect("bridge mid");
    assert!(bridge_tactics.allowed(bridge_mid, 0, Some(0), false), "bridge itself stays open");
    assert!(bridge_tactics.near_lethal_zone(bridge_mid), "bridge is flagged near_lethal_zone");
    let bfrom = bridge_world.grid.locate(Vec3::new(10.0, 0.0, 20.0), 0.4).unwrap();
    let bto = bridge_world.grid.locate(Vec3::new(30.0, 0.0, 20.0), 0.4).unwrap();
    assert!(
        bridge_tactics.route_nodes(bfrom, bto, Access { time: 0, side: Some(0), objective: false }, &RouteFilter::open()).is_some(),
        "sole bridge flagged near_lethal_zone must remain traversable"
    );
}

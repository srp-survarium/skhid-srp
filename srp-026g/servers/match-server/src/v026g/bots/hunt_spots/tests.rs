//! The unit tests of `hunt_spots.rs`, and the check run over built maps ([`real_hunt_maps`]).

use super::*;
use crate::v026g::bots::body::tests::wall_x;
use crate::v026g::bots::maps::AtLoad;
use crate::v026g::bots::tactics::tests::{box_zone, field_with_level};
use mapdata::{RayTree, World};

/// Where the bases stand on the test field (80 by 40 m, side 0 spawning at x 5, side 1 at x 75, a wall across x 40 from z 0 to 25): each in its
/// own side's spawn area.
const BASES: [Vec3; 2] = [Vec3::new(12.0, 0.0, 15.0), Vec3::new(68.0, 0.0, 15.0)];
/// The artefact's places there: one on open ground, one by the wall.
const PLACES: [Vec3; 2] = [Vec3::new(40.0, 0.13, 32.0), Vec3::new(37.0, 0.13, 10.0)];

/// The field with `solids` in its level.
fn field(solids: &[mapdata::Triangle]) -> Tactics {
    Tactics::new(field_with_level(solids, |_| {}), 1.0)
}

/// A square of walls round `at`, `half_m` from it. They reach a little past each other: where two only touch, a view along the diagonal may pass
/// between them, by the rounding of its numbers.
pub(crate) fn walls_round(at: Vec3, half_m: f32) -> Vec<mapdata::Triangle> {
    const PAST_M: f32 = 0.05;
    let turned = |triangle: mapdata::Triangle| mapdata::Triangle { v: triangle.v.map(|v| Vec3::new(v.z, v.y, v.x)), ..triangle };
    let [x, z] = [at.x, at.z].map(|c| [c - half_m, c + half_m]);
    let walls = |ats: [f32; 2], [from, to]: [f32; 2]| ats.into_iter().flat_map(move |wall| wall_x(wall, from - PAST_M, to + PAST_M));
    walls(x, z).chain(walls(z, x).map(turned)).collect()
}

/// The check of a map whose artefact slows its carrier as the eight maps' does.
fn check(tactics: &Tactics, rule: TakeRule) -> Result<Vec<String>, String> {
    super::check(tactics, rule, 0.8)
}

fn hunt(places: &[Vec3], bases: [Vec3; 2]) -> TakeRule {
    TakeRule::hunt_for_test(0.3, places, bases)
}

/// On the field each side reaches every place and its own base, and has a way home from each place, whose length the report says. The bases
/// lie in ground closed to the other side; the places do not. From open ground every man there is seen.
#[test]
fn a_field_with_two_bases_is_a_map_for_the_bots() {
    let report = check(&field(&[]), hunt(&PLACES, BASES)).expect("a map for the bots");
    let line = |start: &str| report.iter().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("{start}: {report:#?}"));
    for k in 0..PLACES.len() {
        assert!(!line(&format!("place {k} at ")).contains("closed"), "{report:#?}");
        for (team, base) in TEAMS.into_iter().zip(BASES) {
            let home = line(&format!("home from place {k} for side {}: ", team.index()));
            let metres: f32 = home.split(": ").nth(1).and_then(|said| said.split(" m").next()).and_then(|said| said.parse().ok()).expect("metres");
            assert!(metres >= PLACES[k].distance_xz(base) - 2.0 * TakeRule::REACH_M && metres < 100.0, "{home}");
        }
    }
    for team in TEAMS {
        let base = line(&format!("base {} at ", team.index()));
        assert!(base.ends_with(&format!("closed to side {}", team.other().index())), "{base}");
        let ground = line(&format!("the ground of side {} ", team.index()));
        assert!(ground.contains(" on 0 of them seen from no open ground"), "{ground}");
    }
}

/// The ground at a base is beside its box, where its men walk to, though the floor nearest to the box lies inside it: no way and no lane leads
/// there. Home is that ground, so the map is one for the bots.
#[test]
fn the_ground_at_a_base_is_beside_its_box() {
    // The sides of the base's own box.
    const HALF_M: f32 = 0.6;
    let tactics = field(&walls_round(BASES[0], HALF_M));
    let (grid, side) = (&tactics.world.grid, Some(PutRule::side_of(Team::First)));
    let put = hunt(&PLACES, BASES).put_by(Team::First).expect("a base");
    let floor = |at: Vec3| grid.locate(at, 3.0).expect("a floor");
    let from_box = |at: Vec3| (at.x - BASES[0].x).abs().max((at.z - BASES[0].z).abs());
    let nearest = floor(put.base());
    assert!(from_box(grid.position(nearest)) < HALF_M, "{:?}", grid.position(nearest));
    let ground = base_ground(&tactics, put, &stands_for(&tactics, PressFor::Put(put))).expect("ground at the base");
    assert!(from_box(ground) > HALF_M && from_box(ground) <= TakeRule::REACH_M, "{ground:?}");
    let lanes_from = |place: Vec3, to: NodeId| lane_draw::carrier_lanes(&tactics, [floor(place), to], side).is_some();
    assert_eq!(PLACES.map(|place| (lanes_from(place, nearest), lanes_from(place, floor(ground)))), [(false, true); 2]);
    check(&tactics, hunt(&PLACES, BASES)).expect("a map for the bots");
}

/// A place that no floor of the bots' takes, here one high over all of them, is a line in the report: nobody goes there. More than one such
/// place in three fails the check, and so does a base like that.
#[test]
fn a_place_out_of_reach_is_left_and_a_base_out_of_reach_is_a_fault() {
    let (up, third) = (Vec3::new(0.0, 20.0, 0.0), Vec3::new(30.0, 0.13, 36.0));
    let out = PLACES[1] + up;
    let report = check(&field(&[]), hunt(&[PLACES[0], out, third], BASES)).expect("one of three left");
    let said: Vec<&str> = report.iter().map(String::as_str).filter(|line| line.contains("place 1")).collect();
    let left = "place 1: no bot goes there, for no floor that a side walks to takes it";
    assert_eq!(said, ["place 1 at (37.0, 20.1, 10.0): 0 stands (0 sure), side 0 reaches 0, side 1 reaches 0", left]);
    let why = check(&field(&[]), hunt(&[PLACES[0], out], BASES)).unwrap_err();
    assert!(why.starts_with("no bot goes for 1 of the 2 places. The report: "), "{why}");
    let why = check(&field(&[]), hunt(&PLACES, [BASES[0], BASES[1] + up])).unwrap_err();
    assert!(why.starts_with("side 1 reaches none of the 0 stands of base 1 at (68.0, 20.6, 15.0). The report: "), "{why}");
}

/// With the one gap in the field's wall shut a side reaches no place on the other half, and has no way home from it.
#[test]
fn a_place_one_side_cannot_reach_fails_the_check() {
    let why = check(&field(&wall_x(40.0, 25.0, 40.0)), hunt(&[Vec3::new(30.0, 0.13, 30.0)], BASES)).unwrap_err();
    assert!(why.starts_with("side 1 reaches none of the ") && why.contains("; no way home from place 0 for side 1. The report: "), "{why}");
    assert!(!why.contains("side 0 reaches none") && !why.contains("no way home from place 0 for side 0"), "{why}");
}

/// A place in gas that is on all match is one for the bots where a man in full health comes home from it. Where none does nobody goes for it: the
/// report says so, and only more than one such place in three fails the check.
#[test]
fn a_place_in_gas_is_judged_by_who_comes_home_from_it() {
    let far = Vec3::new(30.0, 0.13, 36.0);
    let checked = |places: &[Vec3], per_s: f32| {
        let gas = |map: &mut mapdata::MapData| map.zones.push(box_zone("gas", PLACES[0], Vec3::new(5.0, 3.0, 5.0), per_s));
        check(&Tactics::new(field_with_level(&[], gas), 1.0), hunt(places, BASES))
    };
    let three = [PLACES[0], PLACES[1], far];
    let kits = bots_armours().len();
    let said = |report: &[String], fetched: usize| {
        let line = format!("place 0 fetched by a man in full health: side 0 in {fetched} of {kits} kits, side 1 in {fetched}");
        assert!(report.contains(&line), "{line}: {report:#?}");
        assert!(!report.iter().any(|line| line.starts_with("place 1 fetched")), "on open ground: {report:#?}");
    };
    said(&checked(&three, 0.01).expect("a map for the bots"), kits);
    said(&checked(&three, 5.0).expect("one of three left"), 0);
    let why = checked(&three[..2], 5.0).unwrap_err();
    assert!(why.starts_with("no bot goes for 1 of the 2 places. The report: "), "{why}");
}

/// Of a place's stands in gas those nearest to its edge may be the only ones near enough to it for a carrier's search: the way home is theirs.
#[test]
fn the_way_home_out_of_gas_is_from_any_stand_that_has_one() {
    let rule = hunt(&PLACES, BASES);
    let (put, side) = (rule.put_by(Team::First).expect("a base"), Some(PutRule::side_of(Team::First)));
    let mut only_later_stands = 0;
    for half_m in 10..18 {
        let gas = |map: &mut mapdata::MapData| map.zones.push(box_zone("gas", PLACES[0], Vec3::new(half_m as f32, 3.0, 20.0), 0.001));
        let tactics = Tactics::new(field_with_level(&[], gas), 1.0);
        let ground = base_ground(&tactics, put, &stands_for(&tactics, PressFor::Put(put))).expect("ground at the base");
        let place = Spot::of(&tactics, PressFor::Take { at: PLACES[0], rule });
        let leads_home = |(_, stand): &(NodeId, Stand)| tactics.carrier_static_way(stand.feet, ground, side, true).flatten().is_some();
        let has_way: Vec<bool> = place.stands.iter().map(leads_home).collect();
        assert_eq!(way_home(&tactics, Team::First, &place, ground).is_some(), has_way.contains(&true), "gas of {half_m} m: {has_way:?}");
        only_later_stands += usize::from(!has_way[0] && has_way.contains(&true));
    }
    assert!(only_later_stands > 0, "no gas of which only later stands lead home");
}

/// A place with more gas round it than a carrier's search walks out of is one that no bot goes for, however little the gas hurts: a line in the
/// report, and no fault of the map while the bots go for two places in three.
#[test]
fn a_place_deep_in_gas_is_left_and_no_fault_of_the_map() {
    let dry = [Vec3::new(20.0, 0.13, 20.0), Vec3::new(60.0, 0.13, 20.0)];
    let checked = |places: &[Vec3]| {
        let gas = |map: &mut mapdata::MapData| map.zones.push(box_zone("gas", PLACES[0], Vec3::new(17.0, 3.0, 20.0), 0.001));
        check(&Tactics::new(field_with_level(&[], gas), 1.0), hunt(places, BASES))
    };
    let report = checked(&[PLACES[0], dry[0], dry[1]]).expect("one of three left");
    for side in 0..2 {
        let line = format!("home from place 0 for side {side}: only through more of the zones that are on all match than a carrier walks through");
        assert!(report.contains(&line), "{line}: {report:#?}");
    }
    let why = checked(&[PLACES[0], dry[0]]).unwrap_err();
    assert!(why.starts_with("no bot goes for 1 of the 2 places. The report: "), "{why}");
}

/// Where a man who sprints has a way round the gas from one of the stands and the carrier has none, a jump keeps him from home, a fault of the
/// map, though another stand has only a way through the gas. No way at all is a fault too.
#[test]
fn a_way_home_that_a_jump_shuts_is_a_fault_beside_stands_in_gas() {
    use WayTo::{CrossingOnly, Never, Plain};
    let judged = [&[CrossingOnly][..], &[CrossingOnly, Never], &[CrossingOnly, Plain], &[Plain], &[Never], &[]].map(only_zones_shut);
    assert_eq!(judged, [true, true, false, false, false, false]);
}

/// The slower the artefact makes its carrier, the longer the gas takes from him on the way out: there is gas from which a man comes home at
/// everyone's walk and not at half of it, and never the other way round.
#[test]
fn a_slower_carrier_comes_home_from_less_gas() {
    let (tuning, armour) = (Tuning::default(), Arc::new(ZoneArmour::default()));
    let put = hunt(&PLACES, BASES).put_by(Team::First).expect("a base");
    let side = Some(PutRule::side_of(Team::First));
    let comes_home = |k: i32| {
        let gas = |map: &mut mapdata::MapData| map.zones.push(box_zone("gas", PLACES[0], Vec3::new(5.0, 3.0, 5.0), k as f32 * 0.02));
        let tactics = Tactics::new(field_with_level(&[], gas), 1.0);
        let home = base_ground(&tactics, put, &stands_for(&tactics, PressFor::Put(put))).expect("ground at the base");
        let stands = stands_for(&tactics, PressFor::Take { at: PLACES[0], rule: hunt(&PLACES, BASES) });
        assert!(stands.iter().all(|stand| stand.through_zones));
        [1.0, 0.5].map(|pace| {
            let man = HealthyMan { armour: &armour, tuning: &tuning, pace };
            stands.iter().any(|stand| man.fetches(&Memo::default(), &tactics, stand.feet, home, side))
        })
    };
    let asked: Vec<[bool; 2]> = (1..15).map(comes_home).collect();
    assert!(asked[0] == [true, true] && asked.contains(&[true, false]) && asked.ends_with(&[[false, false]]), "{asked:?}");
    assert!(!asked.contains(&[false, true]), "{asked:?}");
}

/// The game's ray for USE meets the walkers' level: walls close round a base leave it no stand outside them, and what only bullets meet, as a
/// bush, takes none away.
#[test]
fn walls_take_a_bases_stands_and_a_bush_takes_none() {
    let walls = walls_round(BASES[0], 1.0);
    let count = |tactics: &Tactics| {
        let press = PressFor::Put(hunt(&PLACES, BASES).put_by(Team::First).expect("a base"));
        stands_for(tactics, press).iter().filter(|stand| stand.feet.distance_xz(BASES[0]) > 1.5).count()
    };
    let open = count(&field(&[]));
    assert!(open > 0);
    assert_eq!(count(&field(&walls)), 0, "walls");
    let bare = Arc::try_unwrap(field_with_level(&[], |_| {})).ok().expect("a new world");
    let bush = World::assemble(bare.map, bare.grid, RayTree::build(&walls).into());
    assert_eq!(count(&Tactics::new(Arc::new(bush), 1.0)), open, "a bush");
}

/// In a walled yard of a side's spawn area, whose door leads away from the open ground, a man is seen from none of it; before the yard he is.
/// The report says how many places are so.
#[test]
fn closed_ground_nobody_sees_is_in_the_report() {
    let yard = Vec3::new(8.0, 0.0, 30.0);
    // Its wall at x 5 has a door from z 29 to 31.
    let mut walls = walls_round(yard, 3.0);
    walls.retain(|wall| !wall.v.iter().all(|v| v.x == 5.0));
    walls.extend(wall_x(5.0, 27.0, 29.0).into_iter().chain(wall_x(5.0, 31.0, 33.0)));
    let ground = closed_ground(&field(&walls), Team::First);
    let inside = |at: &Vec3| (at.x - yard.x).abs() < 3.0 && (at.z - yard.z).abs() < 3.0;
    assert!(ground.unseen.iter().any(inside) && !ground.unseen.iter().any(|at| at.x > 13.0), "{:?}", ground.unseen);
    let said = format!("on {} of them seen from no open ground within 60 m, most of them (", ground.unseen.len());
    assert!(ground.men > ground.unseen.len() && ground.line(Team::First).contains(&said), "{}", ground.line(Team::First));
}

/// Shows `look` every Artifact Hunt map of the game data whose map file is in `SRP_MAPDATA_DIR`, or those named in `SRP_HUNT_CHECK`
/// (`,`-joined projects), one at a time, built: from the first folder of `SRP_MAPDATA_BUILT` (`:`-joined) that holds its built files. Nothing is
/// built here.
pub(crate) fn each_built_map(mut look: impl FnMut(&'static MapMode, TakeRule, Result<Tactics, String>)) {
    let maps = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
    let named = std::env::var("SRP_HUNT_CHECK").ok();
    let asked = |project: &str| match &named {
        Some(named) => named.split(',').any(|name| name == project),
        None => maps.join(mapdata::format::file_name(project)).exists(),
    };
    let mut looked = 0;
    for map in survarium::v026g::maps::all().iter().filter(|map| asked(map.project)) {
        let Some(params) = map.artefact_hunt else { continue };
        looked += 1;
        let mut answer = Err("no folder of SRP_MAPDATA_BUILT".to_owned());
        for folder in built.split(':').filter(|folder| !folder.is_empty()) {
            // A store of its own a map, so one map is held at a time.
            let store = crate::v026g::bot_maps(maps.clone(), 1, 1, Some(folder.into()), &Tuning::default(), AtLoad::Refuse);
            answer = built_tactics(&store, map.project);
            if !answer.as_ref().is_err_and(|why| why.starts_with(super::super::unit_spots::NOT_PREBUILT)) {
                break;
            }
        }
        look(map, TakeRule::Hunt(params), answer);
    }
    assert!(looked > 0, "no map of the mode");
}

/// How many of the map's jumps and cracks the carrier's routes keep off (`path::strenuous_links`), and what a poll spends on them: once a match
/// on the list, and for a search with shut steps of its own on joining the two.
fn strenuous_links_line(tactics: &Tactics) -> String {
    use crate::v026g::bots::{RouteFilter, path::strenuous_links};
    use mapdata::regions::ShutWalks;
    let ms = |since: std::time::Instant| since.elapsed().as_secs_f32() * 1000.0;
    let grid = &tactics.world.grid;
    let began = std::time::Instant::now();
    let links = strenuous_links(grid);
    let (listed_ms, count) = (ms(began), links.shut_walk_pairs().len());
    let own = ShutWalks::shut_walks_of(vec![(0, 1)]);
    let filter = RouteFilter::open().shutting_walks(Some(own.into())).shutting_strenuous_links(Some(links.into()));
    let began = std::time::Instant::now();
    let joined = filter.walks().expect("its own step at least").shut_walk_pairs().len();
    let joined_ms = ms(began);
    assert_eq!(joined, count + 1);
    format!("{count} of {} links too much for the carrier, listed in {listed_ms:.2} ms, joined in {joined_ms:.2} ms", grid.off_links().len())
}

/// How far a carrier goes home from each place for each side, over everything that a body without a sprint is routed over and then off what is
/// too much for him (`path::strenuous_links`), of which the way over everything takes those named: from the first stand that a route leads home
/// from, at a match's start; out of zones that the stand lies in, from the first floor off them. Where no way is left he takes the last resort,
/// after a search over so many floors as the line says, each time he looks for a way.
fn ways_round_lines(tactics: &Tactics, rule: TakeRule) -> Vec<String> {
    use crate::v026g::bots::tactics::Access;
    use crate::v026g::bots::{RouteFilter, nav_log, path};
    let everything = RouteFilter::open().without_sprint(Some(mapdata::grid::STANDING_JUMP_M));
    let too_much = std::sync::Arc::new(path::strenuous_links(&tactics.world.grid));
    let his = everything.clone().shutting_strenuous_links(Some(too_much.clone()));
    let taken_by = |route: &path::Route| {
        let steps = route.points().windows(2).filter(|step| too_much.shut_walk_is(step[0].node, step[1].node));
        steps.map(|step| format!("{} to {}", nav_log::at(step[0].at), nav_log::at(step[1].at))).collect::<Vec<_>>().join(", ")
    };
    let places = rule.places().into_iter().enumerate();
    let asked = places.flat_map(|(k, at)| TEAMS.map(|team| (k, Spot::of(tactics, PressFor::Take { at, rule }), team)));
    asked
        .map(|(k, place, team)| {
            let (put, side) = (rule.put_by(team).expect("a base"), Some(PutRule::side_of(team)));
            let ground = base_ground(tactics, put, &stands_for(tactics, PressFor::Put(put))).expect("ground at the base");
            let way_and_floors = |from: Vec3, filter: &RouteFilter| {
                let (access, mut left) = (Access { time: 0, side, objective: false }, usize::MAX);
                let ends = tactics.route_endpoints(from, ground);
                let route = ends.and_then(|(from, home)| tactics.start_route(from, home, access, filter, &mut left).ok()?);
                (route, usize::MAX - left)
            };
            let grid = &tactics.world.grid;
            let no_zone_on = |at: Vec3| grid.locate(at, 0.1).is_some_and(|floor| tactics.allowed(floor, 0, side, false));
            let mut starts = place.open_to(tactics, team).filter_map(|(_, stand)| {
                let way = tactics.carrier_static_way(stand.feet, ground, side, true)??;
                way.iter().copied().find(|&at| no_zone_on(at))
            });
            let from = starts.find_map(|from| Some((from, way_and_floors(from, &everything).0?)));
            let name = format!("place {k}, side {}: ", team.index());
            let Some((from, way)) = from else { return name + "no route home from it" };
            let (all, taken) = (way.length(), taken_by(&way));
            let round = match way_and_floors(from, &his) {
                (Some(round), _) => format!("{:.0} m ({:+.0} %)", round.length(), (round.length() / all - 1.0) * 100.0),
                (None, floors) => format!("NONE, told by {floors} floors,"),
            };
            format!("{name}home in {all:.0} m, {round} off what is too much for its carrier: {taken}")
        })
        .collect()
}

/// The check over the built maps ([`each_built_map`]): prints each map's report, and fails for a map that is no map for the bots.
///
/// ```text
/// SRP_GAME_DATA=<server game data> SRP_MAPDATA_DIR=<maps> SRP_MAPDATA_BUILT=<built>[:<built>...] [SRP_HUNT_CHECK=<project>,...] \
///     cargo test -p match-server --release --lib real_hunt_maps -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a measurement; needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps); run alone"]
fn real_hunt_maps() {
    let mut wrong = Vec::new();
    each_built_map(|map, rule, tactics| {
        let began = std::time::Instant::now();
        let pace = HuntMap::of_map(map).expect("the mode's numbers").carrier_pace();
        let answer = tactics.and_then(|tactics| {
            let report = super::check(&tactics, rule, pace)?;
            Ok([report, vec![strenuous_links_line(&tactics)], ways_round_lines(&tactics, rule)].concat())
        });
        println!("{} (map {}), in {:.1} s:", map.project, map.id, began.elapsed().as_secs_f32());
        match answer {
            Ok(report) => report.iter().for_each(|line| println!("  {line}")),
            Err(why) => {
                println!("  WRONG: {}", why.replace("; ", "\n    "));
                wrong.push(map.project);
            }
        }
    });
    assert!(wrong.is_empty(), "no map for the bots: {wrong:?}");
}

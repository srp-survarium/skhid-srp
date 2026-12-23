//! The unit tests of `spawn_check.rs`, and the check run over built maps ([`real_spawn_points`]).

use std::path::Path;

use mapdata::{RayTree, Rotation, Shape, ShapeKind, Triangle, World, Zone, ZoneKind};
use survarium::v026g::maps::{RuleMode, SOLO_TEAM};

use super::*;
use crate::v026g::bots::body::tests::floor;
use crate::v026g::bots::hazards::Marking;
use crate::v026g::bots::maps::AtLoad;
use crate::v026g::bots::tuning::Tuning;
use crate::v026g::bots::unit_spots::built_tactics;

fn spawn(team: i32, x: f32, y: f32, z: f32) -> Spawn {
    Spawn { position: Vec3::new(x, y, z), rotation: Vec3::ZERO, team, priority: 0, point_id: 7, layer: String::new() }
}

/// The ground, 40 m by 40 m, with a shelf 3 m up over its corner (a drop off it, no way up) and an island 20 m up (no way off).
fn field(project: &str, spawns: Vec<Spawn>, zones: Vec<Zone>) -> Tactics {
    let mut faces: Vec<Triangle> = floor(0.0, 0.0, 40.0, 40.0, 0.0).to_vec();
    faces.extend(floor(4.0, 4.0, 8.0, 8.0, 3.0));
    faces.extend(floor(28.0, 28.0, 32.0, 32.0, 20.0));
    let grid = WalkGrid::build(&faces, [0.0, 0.0, 40.0, 40.0], 0.25, mapdata::Body::default());
    let map = MapData { project: project.into(), spawns, zones, ..MapData::default() };
    let world = World::assemble(map, grid.into(), RayTree::build(&[]).into());
    Tactics::new(world.into(), Marking::of(&Tuning::default().hazard))
}

fn way_at(tactics: &Tactics, index: usize) -> WayOut {
    let check = SpawnCheck::of(tactics);
    check.points.into_iter().find(|point| point.index == index).expect("the point is looked at").way
}

#[test]
fn a_point_on_the_ground_stands_on_the_main_part() {
    let tactics = field("f/day_8", vec![spawn(SOLO_TEAM, 20.0, 0.0, 20.0)], Vec::new());
    assert_eq!(way_at(&tactics, 0), WayOut::Stands);
}

/// Nothing leads up to the shelf, and that is fine: the way out is the drop off it.
#[test]
fn a_point_on_a_shelf_has_a_way_down_that_ends_on_the_ground() {
    let tactics = field("f/day_8", vec![spawn(SOLO_TEAM, 6.0, 3.0, 6.0)], Vec::new());
    let grid = &tactics.world.grid;
    let WayOut::Way(way) = way_at(&tactics, 0) else { panic!("a way off the shelf") };
    assert!(way.windows(2).all(|steps| steps[0].to == steps[1].from));
    assert!(way.iter().all(|step| grid.plans(step.from, step.to) && grid.links(step.from).any(|link| link == (step.to, step.kind))));
    let last = way.last().unwrap();
    assert_eq!(grid.position(last.to).y, 0.0, "the way ends at the first floor of the main part");
    assert!((last.fall(grid) - 3.0).abs() < 0.01 && !last.hurts(grid));
}

#[test]
fn a_point_on_an_island_has_no_way_and_the_fall_is_told() {
    let tactics = field("f/day_8", vec![spawn(SOLO_TEAM, 30.0, 20.0, 30.0), spawn(SOLO_TEAM, 20.0, 0.0, 20.0)], Vec::new());
    let WayOut::NoWay { reached, miss } = way_at(&tactics, 0) else { panic!("no way off 20 m") };
    assert!(reached > 50, "the island's floors, {reached}");
    let miss = miss.expect("the ground lies under it");
    assert!((miss.from.y - miss.to.y - 20.0).abs() < 0.01, "{miss:?}");
    let lines = SpawnCheck::of(&tactics).lines(&tactics.world.grid);
    assert!(lines[0].contains("1 with NO WAY") && lines[2].contains("NO WAY") && lines[2].contains("20.00 m down"), "{lines:#?}");
}

/// The team points of the project an own-sides one was copied from may stand on more ground than the solo points lead to
/// (Training Camp, whose arena is fenced off): the ways are looked for where the solo points lead, and that is told.
#[test]
fn the_main_part_is_where_the_points_lead_not_the_maps_largest() {
    let tactics = field("f/day_8", vec![spawn(0, 20.0, 0.0, 20.0), spawn(SOLO_TEAM, 30.0, 20.0, 30.0)], Vec::new());
    assert_eq!(way_at(&tactics, 1), WayOut::Stands);
    let check = SpawnCheck::of(&tactics);
    assert!(check.main < check.largest, "{} of {}", check.main, check.largest);
    assert!(check.lines(&tactics.world.grid)[1].contains("NOT the map's largest"));
}

#[test]
fn a_point_over_no_floor_is_told() {
    let tactics = field("f/day_8", vec![spawn(SOLO_TEAM, 20.0, 9.0, 20.0)], Vec::new());
    assert_eq!(way_at(&tactics, 0), WayOut::NoFloor);
}

/// The ground round the shelf is under a zone that is on all match: a route keeps off it, a crossing may take it.
#[test]
fn a_way_through_a_zone_on_all_match_is_told_apart() {
    let zone = Zone {
        kind: ZoneKind::Damage,
        name: "logic/fire".into(),
        team: -1,
        position: Vec3::new(6.0, 0.0, 6.0),
        protection: None,
        damage_type: "fire".into(),
        damage: None,
        shapes: vec![Shape { kind: ShapeKind::Sphere, center: Vec3::new(6.0, 0.0, 6.0), rotation: Rotation::IDENTITY, half: Vec3::new(9.0, 9.0, 9.0) }],
    };
    let tactics = field("f/day_8", vec![spawn(SOLO_TEAM, 6.0, 3.0, 6.0)], vec![zone]);
    assert!(matches!(way_at(&tactics, 0), WayOut::ThroughZones(_)));
}

/// An own-sides project is a copy of a team one with the solo points added: only those are looked at. Of a team map, all are.
#[test]
fn only_the_solo_points_of_an_own_sides_project_are_looked_at() {
    let spawns = || vec![spawn(0, 20.0, 0.0, 20.0), spawn(SOLO_TEAM, 22.0, 0.0, 20.0), spawn(1, 24.0, 0.0, 20.0)];
    let looked_at = |project: &str| SpawnCheck::of(&field(project, spawns(), Vec::new())).points.iter().map(|point| point.index).collect::<Vec<_>>();
    assert_eq!(looked_at("v010b_cs_mp_bath/day_8"), [1]);
    assert_eq!(looked_at("level_02/day_4"), [0, 1, 2]);
}

/// Training Camp as it was first dumped, with the team points of the project it was copied from on more ground than the arena
/// has: the grid's main area is theirs, the solo points stand in a pocket, and the map fails. Without those points it passes.
#[test]
fn a_map_whose_grid_marks_the_solo_points_ground_a_pocket_fails() {
    let faces: Vec<Triangle> = [floor(0.0, 0.0, 40.0, 40.0, 0.0), floor(60.0, 0.0, 80.0, 20.0, 0.0)].concat();
    let built = |spawns: Vec<Spawn>| {
        let at: Vec<Vec3> = spawns.iter().map(|spawn| spawn.position).collect();
        let grid = WalkGrid::build_kept(&faces, [0.0, 0.0, 80.0, 40.0], 0.25, mapdata::Body::default(), &at, &at);
        let world = World::assemble(MapData { project: "f/day_8".into(), spawns, ..MapData::default() }, grid.into(), RayTree::build(&[]).into());
        TacticsBase::build(world.into(), Marking::of(&Tuning::default().hazard))
    };
    let why = check_built(built(vec![spawn(0, 20.0, 0.0, 20.0), spawn(SOLO_TEAM, 70.0, 0.0, 10.0)])).err().expect("a pocket");
    assert!(why.contains("FAIL") && why.contains("pocket"), "{why}");
    assert!(check_built(built(vec![spawn(SOLO_TEAM, 70.0, 0.0, 10.0)])).is_ok());
}

#[test]
fn the_shares_near_a_point_count_the_main_parts_floors() {
    let check = SpawnCheck::of(&field("f/day_8", vec![spawn(SOLO_TEAM, 20.0, 0.0, 20.0)], Vec::new()));
    // Discs of 5 m and 20 m on the 40 m square of ground, less a rim at its edges.
    assert!((check.near[0] - 0.049).abs() < 0.01, "{:?}", check.near);
    assert!((check.near[1] - 0.785).abs() < 0.05, "{:?}", check.near);
}

/// The check of `project` read from the first of `folders` that holds its built files.
fn of_built(maps: &Path, folders: &[&str], project: &str) -> Result<(SpawnCheck, Vec<String>), String> {
    let mut whys = Vec::new();
    for &folder in folders {
        // A store of its own a map, so one map is held at a time.
        let store = crate::v026g::bot_maps(maps.into(), 1, 1, Some(folder.into()), &Tuning::default(), AtLoad::Refuse);
        match built_tactics(&store, project) {
            Ok(tactics) => {
                let check = SpawnCheck::of(&tactics);
                let lines = check.lines(&tactics.world.grid);
                return Ok((check, lines));
            }
            Err(why) => whys.push(why),
        }
    }
    Err(whys.join("; "))
}

/// The regions and their memory against the level's Team Deathmatch set (`_4`): the spawn areas' labels cut regions.
fn regions_against(check: &SpawnCheck, other: &SpawnCheck) -> String {
    let times = |a: usize, b: usize| a as f32 / b.max(1) as f32;
    format!(
        "{}: {:.2} times the regions of {} ({}), {:.2} times their memory ({:.2} MB)",
        check.project,
        times(check.regions, other.regions),
        other.project,
        other.regions,
        times(check.region_bytes, other.region_bytes),
        other.region_bytes as f32 / 1e6,
    )
}

/// The own-sides projects of the map files in `maps`, by name.
fn own_sides_projects(maps: &Path) -> Vec<String> {
    let files = std::fs::read_dir(maps).expect("the maps' folder").filter_map(|entry| entry.ok()?.file_name().into_string().ok());
    // `level_01_day_8.mapdata` is `level_01/day_8` (`mapdata::format::file_name`).
    let project = |file: String| {
        let (level, weather_mode) = file.strip_suffix(".mapdata")?.rsplit_once('_').and_then(|(rest, mode)| {
            let (level, weather) = rest.rsplit_once('_')?;
            Some((level.to_owned(), format!("{weather}_{mode}")))
        })?;
        Some(format!("{level}/{weather_mode}"))
    };
    let mut projects: Vec<String> = files.filter_map(project).filter(|project| own_sides(project)).collect();
    projects.sort();
    projects
}

/// The check over built maps, nothing built (the module's documentation has the command). Prints; fails for a map that is not whole
/// in the built folders or that the bots cannot play on ([`SpawnCheck::failure`]).
#[test]
#[ignore = "a measurement; needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps); run alone"]
fn real_spawn_points() {
    let maps = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
    let folders: Vec<&str> = built.split(':').filter(|folder| !folder.is_empty()).collect();
    let projects = match std::env::var("SRP_SPAWN_CHECK") {
        Ok(named) => named.split(',').map(str::to_owned).collect(),
        Err(_) => own_sides_projects(&maps),
    };
    assert!(!projects.is_empty(), "no own-sides map in {}", maps.display());
    let mut failed = Vec::new();
    for project in &projects {
        let (check, lines) = match of_built(&maps, &folders, project) {
            Ok(found) => found,
            Err(why) => {
                failed.push(format!("{project}: {why}"));
                continue;
            }
        };
        lines.iter().for_each(|line| eprintln!("{line}"));
        failed.extend(check.failure());
        if let Some((level, _)) = project.rsplit_once('_').filter(|_| own_sides(project)) {
            match of_built(&maps, &folders, &format!("{level}_{}", RuleMode::TeamDeathmatch.number())) {
                Ok((team, _)) => eprintln!("{}", regions_against(&check, &team)),
                Err(why) => eprintln!("{project}: no Team Deathmatch set to compare the regions with: {why}"),
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

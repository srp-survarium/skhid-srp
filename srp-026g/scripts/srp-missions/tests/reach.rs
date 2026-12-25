//! `srp-missions reach` as an author runs it, on a small map built as the real ones are.

mod small;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use mapdata::grid::STANDING_JUMP_M;
use mapdata::math::Rotation;
use mapdata::project::{Damage, MapData, Shape, ShapeKind, Zone, ZoneKind};
use mapdata::{Body, Triangle, Vec3, WalkGrid, WalkerBehaviour};

use small::{missions, told};

const POINTS: &str = "missions/maps/meadow/points.kdl";

/// Two triangles between four corners.
fn face([a, b, c, d]: [[f32; 3]; 4]) -> [Triangle; 2] {
    let corner = |[x, y, z]: [f32; 3]| Vec3::new(x, y, z);
    [[a, b, c], [a, c, d]].map(|corners| Triangle {
        v: corners.map(corner),
        walker: WalkerBehaviour::BySlope,
    })
}

/// A wall 3 m high.
fn wall([x, z]: [f32; 2], [to_x, to_z]: [f32; 2]) -> [Triangle; 2] {
    face([
        [x, 0.0, z],
        [to_x, 0.0, to_z],
        [to_x, 3.0, to_z],
        [x, 3.0, z],
    ])
}

/// The grid of a yard, 8 m long, in which walls without a door stand round a shed from x = 3 to x = 6.
static YARD: LazyLock<PathBuf> = LazyLock::new(|| {
    let ground = [[-1.0, -1.0], [7.0, -1.0], [7.0, 4.0], [-1.0, 4.0]];
    let mut yard = face(ground.map(|[x, z]| [x, 0.0, z])).to_vec();
    let shed = [[3.0, 0.0], [6.0, 0.0], [6.0, 3.0], [3.0, 3.0]];
    for (corner, next) in shed.iter().zip(shed.iter().cycle().skip(1)) {
        yard.extend(wall(*corner, *next));
    }
    let body = Body {
        max_jump: STANDING_JUMP_M,
        ..Body::client()
    };
    let grid = WalkGrid::build(&yard, [-1.0, -1.0, 7.0, 4.0], 0.25, body);
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("grid-00000000000000a8.bin");
    grid.write(&file, 0xa8).unwrap();
    file
});

/// The small mission, whose players can also begin at a point `second` at this place.
fn with_a_second_point(test: &str, place: &str) -> PathBuf {
    let group = "    tree_1\n}\n";
    let more = format!("    tree_1\n    second\n}}\npoint second {place}\n");
    missions(test, Some([POINTS, group, &more]))
}

/// A fire that burns whoever is nearer than 0.8 m to this place.
fn fire(center: Vec3) -> Zone {
    let burns = Damage {
        max_hit: 0.1,
        interval_ms: 1000,
        continuous: true,
        parts: 2,
        hit_curve: vec![(0.0, 1.0), (1.0, 1.0)],
        ..Damage::default()
    };
    let shape = Shape {
        kind: ShapeKind::Sphere,
        center,
        rotation: Rotation::IDENTITY,
        half: Vec3::new(0.8, 0.8, 0.8),
    };
    Zone {
        kind: ZoneKind::Damage,
        name: "logic/fire".into(),
        team: -1,
        position: center,
        protection: None,
        damage_type: "burn".into(),
        damage: Some(burns),
        shapes: vec![shape],
    }
}

/// Of the yard, whose only fire is in its corner.
fn reach(root: &Path, grid: &Path) -> Result<String, String> {
    let map = root.join("yard.mapdata");
    let yard = MapData {
        project: "valley/day".into(),
        zones: vec![fire(Vec3::new(1.1, 0.0, 3.5))],
        ..MapData::default()
    };
    yard.write(&map).unwrap();
    let arguments = [Path::new("--grid"), grid, Path::new("--map"), &map];
    told(root, "first", "reach", &arguments)
}

#[test]
fn a_mission_that_fits_its_map_is_told_so() {
    let root = with_a_second_point("fits", "x=1.1 y=0.1 z=3.0");
    let told = "first version 1: people can come to every place where it needs them\n";
    assert_eq!(reach(&root, &YARD), Ok(told.to_owned()));
}

#[test]
fn a_place_where_a_man_stays_in_the_fire_is_told() {
    for (z, burns) in [(2.0, false), (3.3, true)] {
        let root = with_a_second_point("in_the_fire", &format!("x=1.1 y=0.0 z={z:.1}"));
        let route = "format 1\nmap \"meadow\"\nroute walk {\n    stop at=second\n}\n";
        fs::write(root.join("missions/maps/meadow/routes.kdl"), route).unwrap();
        let told = "maps/meadow/points.kdl:8: a man stays at 'second', and what is there hurts him\n";
        assert_eq!(reach(&root, &YARD).err(), burns.then(|| told.to_owned()), "z={z}");
    }
}

#[test]
fn a_point_over_the_floor_is_told_with_the_nearest_floor() {
    let root = with_a_second_point("over_the_floor", "x=1.1 y=2.0 z=3.1");
    let told = "maps/meadow/points.kdl:8: there is no floor at 'second': the nearest is 2.0 m away, x=1.1 y=0.0 z=3.1\n";
    assert_eq!(reach(&root, &YARD), Err(told.to_owned()));
}

#[test]
fn a_point_in_a_room_without_a_door_is_told_with_the_nearest_floor_outside() {
    let root = with_a_second_point("no_door", "x=4.6 y=0.0 z=1.6");
    let told = "maps/meadow/points.kdl:8: no way leads from the players' start to 'second': the nearest floor with one is 1.8 m away, x=6.4 y=0.0 z=1.6\n";
    assert_eq!(reach(&root, &YARD), Err(told.to_owned()));
}

#[test]
fn a_file_that_is_no_walk_grid_is_told_by_its_path() {
    let root = missions("no_grid", None);
    let named_otherwise = root.join("yard.bin");
    fs::copy(&*YARD, &named_otherwise).unwrap();
    let of_another_map = root.join("grid-00000000000000a9.bin");
    fs::copy(&named_otherwise, &of_another_map).unwrap();
    for file in [&named_otherwise, &of_another_map, &root.join("grid-1.bin")] {
        let told = reach(&root, file).unwrap_err();
        assert!(told.starts_with(&format!("{}: ", file.display())), "{told}");
    }
}

//! `srp-missions reach` as an author runs it, on a small map built as the real ones are.

mod small;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use binary_config_parser::ConfigValue;
use mapdata::grid::STANDING_JUMP_M;
use mapdata::{Body, Triangle, Vec3, WalkGrid, WalkerBehaviour};

use small::{missions, told};

const POINTS: &str = "missions/maps/meadow/points.kdl";

/// The time limit of the small mission, which has no restart and no scene.
const LONG_ENOUGH: i32 = 60;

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

/// Writes the config of a mode whose matches last so many seconds.
fn mode(root: &Path, match_time: i32) -> PathBuf {
    let table = |name: &str, inner| ConfigValue::Named(vec![(name.to_owned(), inner)]);
    let time = table("match_time", ConfigValue::Integer(match_time));
    let config = table("mode", table("parameters", time));
    let file = root.join("mode.options");
    fs::write(&file, config.to_bytes().unwrap()).unwrap();
    file
}

/// The small mission, whose players can also begin at a point `second` at this place.
fn with_a_second_point(test: &str, place: &str) -> PathBuf {
    let group = "    tree_1\n}\n";
    let more = format!("    tree_1\n    second\n}}\npoint second {place}\n");
    missions(test, Some([POINTS, group, &more]))
}

fn reach(root: &Path, grid: &Path, mode: &Path) -> Result<String, String> {
    let arguments = [Path::new("--grid"), grid, Path::new("--mode"), mode];
    told(root, "first", "reach", &arguments)
}

/// What is told with the yard and a match that is long enough.
fn in_the_yard(root: &Path) -> Result<String, String> {
    reach(root, &YARD, &mode(root, LONG_ENOUGH))
}

#[test]
fn a_mission_that_fits_its_map_is_told_so() {
    let root = with_a_second_point("fits", "x=1.1 y=0.1 z=3.0");
    let told = "first version 1: people can come to every place where it needs them, and a match on its map is long enough\n";
    assert_eq!(in_the_yard(&root), Ok(told.to_owned()));
}

#[test]
fn a_point_over_the_floor_is_told_with_the_nearest_floor() {
    let root = with_a_second_point("over_the_floor", "x=1.1 y=2.0 z=3.1");
    let told = "maps/meadow/points.kdl:8: there is no floor at 'second': the nearest is 2.0 m away, x=1.1 y=0.0 z=3.1\n";
    assert_eq!(in_the_yard(&root), Err(told.to_owned()));
}

#[test]
fn a_point_in_a_room_without_a_door_is_told_with_the_nearest_floor_outside() {
    let root = with_a_second_point("no_door", "x=4.6 y=0.0 z=1.6");
    let told = "maps/meadow/points.kdl:8: no way leads from the players' start to 'second': the nearest floor with one is 1.8 m away, x=6.4 y=0.0 z=1.6\n";
    assert_eq!(in_the_yard(&root), Err(told.to_owned()));
}

#[test]
fn a_match_that_ends_before_the_mission_can_is_told() {
    let root = missions("cut_short", None);
    let told = reach(&root, &YARD, &mode(&root, LONG_ENOUGH - 1)).unwrap_err();
    assert!(told.starts_with("first/mission.kdl:7: "), "{told}");
}

#[test]
fn a_file_that_is_no_walk_grid_is_told_by_its_path() {
    let root = missions("no_grid", None);
    let mode = mode(&root, LONG_ENOUGH);
    let named_otherwise = root.join("yard.bin");
    fs::copy(&*YARD, &named_otherwise).unwrap();
    let of_another_map = root.join("grid-00000000000000a9.bin");
    fs::copy(&named_otherwise, &of_another_map).unwrap();
    for file in [&named_otherwise, &of_another_map, &root.join("grid-1.bin")] {
        let told = reach(&root, file, &mode).unwrap_err();
        assert!(told.starts_with(&format!("{}: ", file.display())), "{told}");
    }
}

#[test]
fn a_config_that_gives_no_time_is_told_by_its_path() {
    let root = missions("no_time", None);
    let config = root.join("names.tsv");
    let told = reach(&root, &YARD, &config).unwrap_err();
    assert!(
        told.starts_with(&format!("{}: ", config.display())),
        "{told}"
    );
}

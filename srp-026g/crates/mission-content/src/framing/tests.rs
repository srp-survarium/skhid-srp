use std::collections::BTreeMap;

use mission::map::Position;

use super::*;
use crate::files::read;
use crate::Gait;
use crate::files::tests::{Game, files};

/// Flat ground at the height 0, and if `wall`, a wall along x = `WALL_AT`.
struct Ground {
    /// A wall along x, or across the way north along z.
    wall: Option<f64>,
    across: Option<f64>,
}

impl Floors for Ground {
    fn nearest(&self, place: Position) -> Position {
        place
    }

    fn nearest_with_a_way(&self, place: Position) -> Position {
        place
    }

    fn is_any_with_a_way(&self, _: &dyn Fn(Position) -> bool) -> bool {
        true
    }

    fn hurts(&self, _: Position) -> bool {
        false
    }

    fn meets(&self, from: Position, to: Position) -> Option<Position> {
        let cross = |from: f64, to: f64, at: f64| ((from - at) * (to - at) <= 0.0).then(|| (from - at) / (from - to));
        let ground = cross(from.y, to.y, 0.0);
        let wall = self.wall.and_then(|at| cross(from.x, to.x, at));
        let across = self.across.and_then(|at| cross(from.z, to.z, at));
        let share = [ground, wall, across].into_iter().flatten().reduce(f64::min)?;
        let at = |from: f64, to: f64| from + (to - from) * share;
        Some(Position { x: at(from.x, to.x), y: at(from.y, to.y), z: at(from.z, to.z) })
    }

    fn on_foot(&self, _: Position, _: Position) -> Option<f64> {
        None
    }

    fn way(&self, _: Position, _: Position, _: Gait, _: &[Position]) -> Option<Vec<Position>> {
        None
    }
}

const SCENE: &str = "format 1
cutscene look most=20 always=#true {
    shot from=cam_high look-at=mark for=4
    shot from=cam_low look-at=mark for=4
}
";

/// The small mission with a scene of two shots of a point 10 m north: from 2 m over the ground, and from 1 m.
fn told(wall: Option<f64>) -> Vec<String> {
    seen(Ground { wall, across: None })
}

fn told_across(z: f64) -> Vec<String> {
    seen(Ground { wall: None, across: Some(z) })
}

fn seen(ground: Ground) -> Vec<String> {
    seen_with(ground, 1.0, "shot from=cam_low look-at=mark for=4")
}

/// The same with the low camera `y` over the ground and the second shot as written.
fn seen_with(ground: Ground, y: f64, second: &str) -> Vec<String> {
    seen_of(files(), ground, y, second)
}

/// The same of a mission whose texts are `texts`.
fn seen_of(mut texts: BTreeMap<String, String>, ground: Ground, y: f64, second: &str) -> Vec<String> {
    let points = texts.get_mut("maps/meadow/points.kdl").expect("points");
    points.push_str("point mark x=0 y=0 z=10\n");
    let cameras = format!(
        "format 1\nmap \"meadow\"\ncamera cam_high x=0 y=2 z=0\ncamera cam_low x=1 y={y} z=0\ncamera cam_far x=5 y={y} z=0\n"
    );
    texts.insert("maps/meadow/cameras.kdl".to_owned(), cameras);
    let scene = SCENE.replace("shot from=cam_low look-at=mark for=4", second);
    texts.insert("first/scenes/look.kdl".to_owned(), scene);
    let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    answer(&sources, &ground).faults.iter().map(ToString::to_string).collect()
}

#[test]
fn a_low_camera_is_told_at_its_shot() {
    let low = "first/scenes/look.kdl:4: the camera comes lower than 1.5 m over the ground (a shot that is meant to \
               be so low says low-camera=#true)";
    assert_eq!(told(None), [low]);
}

#[test]
fn a_shot_that_is_low_on_purpose_comes_down_to_a_quarter_of_a_metre_and_no_lower() {
    let low = "shot from=cam_low look-at=mark for=4 low-camera=#true";
    let shots = |y: f64| seen_with(Ground { wall: None, across: None }, y, low);
    assert_eq!(shots(1.0), Vec::<String>::new());
    assert_eq!(shots(0.3), Vec::<String>::new());
    let too = "first/scenes/look.kdl:4: the camera of this low shot comes lower than 0.25 m over the ground";
    assert_eq!(shots(0.2), [too]);
}

#[test]
fn a_low_camera_that_goes_through_a_wall_on_its_way_is_told() {
    // from the near side of the wall to the far one, in one move
    let glide = "shot from=cam_low to=cam_far look-at=mark for=4 low-camera=#true";
    let found = seen_with(Ground { wall: Some(3.0), across: None }, 1.0, glide);
    let near = "first/scenes/look.kdl:4: the camera comes within 0.3 m of a wall or another solid thing";
    assert!(found.iter().any(|line| line == near), "{found:?}");
}

#[test]
fn a_camera_at_a_wall_and_a_place_behind_one_are_told() {
    let near = "first/scenes/look.kdl:4: the camera comes within 0.3 m of a wall or another solid thing";
    assert!(told(Some(1.1)).iter().any(|line| line == near), "{:?}", told(Some(1.1)));
    let hidden = "first/scenes/look.kdl:3: a wall or another solid thing hides 'mark' from the camera";
    // Between the two camera places and the mark, which the wall crosses on the way north.
    assert!(told_across(5.0).iter().any(|line| line == hidden), "{:?}", told_across(5.0));
}

#[test]
fn a_face_that_the_black_bars_cut_is_told() {
    let flat = || Ground { wall: None, across: None };
    let shot = |lens: u8| seen_with(flat(), 2.0, &format!("actors baker\n    shot close=baker for=4 lens={lens}"));
    // a close shot's own lens leaves his head between the bars, a longer one does not
    assert_eq!(shot(28), Vec::<String>::new());
    let cut = "first/scenes/look.kdl:5: the black bars or the picture's edge cut the head of baker";
    assert_eq!(shot(25), [cut]);
}

#[test]
fn a_character_who_says_how_high_his_head_is_is_judged_by_it() {
    let flat = || Ground { wall: None, across: None };
    // hair or a hood that stands higher than most: the lens that left the others whole cuts it
    let mut texts = files();
    let cast = texts.get_mut("first/cast.kdl").expect("cast");
    *cast = cast.replacen("character baker ", "character baker head-top=0.4 ", 1);
    let cut = "first/scenes/look.kdl:5: the black bars or the picture's edge cut the head of baker";
    assert_eq!(seen_of(texts, flat(), 2.0, "actors baker\n    shot close=baker for=4 lens=28"), [cut]);
}

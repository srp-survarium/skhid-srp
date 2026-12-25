use mission::map::Position;

use super::{Floors, need, players_start, unreached};
use crate::files::tests::{Game, files, with};
use crate::files::{Sources, Texts, read};
use crate::lists::{Thing, lists};

/// A map of the floors at these places; the first few are those that a way leads to.
struct Map {
    floors: &'static [[f64; 3]],
    with_a_way: usize,
    /// The numbers of the floors that are in a fire.
    fires: &'static [usize],
    /// Level plates, as wide as a table: the middle of each. Under all is the ground, at the height 0.
    tables: &'static [[f64; 3]],
    /// So far to the east the ground goes.
    rim: f64,
    /// So far to the east stands a wall, higher than anybody.
    wall: f64,
}

/// Under the two points of the small mission.
const MEADOW: Map = Map {
    floors: &[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]],
    with_a_way: 2,
    fires: &[],
    tables: &[],
    rim: f64::INFINITY,
    wall: f64::INFINITY,
};

const POINTS: &str = "maps/meadow/points.kdl";

impl Floors for Map {
    fn nearest(&self, place: Position) -> Position {
        nearest(self.floors, place)
    }

    fn nearest_with_a_way(&self, place: Position) -> Position {
        nearest(&self.floors[..self.with_a_way], place)
    }

    fn is_any_with_a_way(&self, holds: &dyn Fn(Position) -> bool) -> bool {
        let floors = self.floors[..self.with_a_way].iter();
        floors.map(|&[x, y, z]| Position { x, y, z }).any(holds)
    }

    fn hurts(&self, place: Position) -> bool {
        self.is_among(self.fires, place)
    }

    fn meets(&self, from: Position, to: Position) -> Option<Position> {
        const HALF: f64 = 0.4;
        // How much of the line lies before a plate at this height, and where it comes to it.
        let comes_to = |height: f64| {
            let part = (height - from.y) / (to.y - from.y);
            let along = |from: f64, to: f64| from + (to - from) * part;
            let at = Position { x: along(from.x, to.x), y: height, z: along(from.z, to.z) };
            (0.0..=1.0).contains(&part).then_some((part, at))
        };
        let tables = self.tables.iter().filter_map(|&[x, y, z]| {
            comes_to(y).filter(|(_, at)| (at.x - x).abs() <= HALF && (at.z - z).abs() <= HALF)
        });
        let ground = comes_to(0.0).filter(|(_, at)| at.x <= self.rim);
        let part = (self.wall - from.x) / (to.x - from.x);
        let at_the_wall = Position { x: self.wall, y: from.y + (to.y - from.y) * part, z: from.z + (to.z - from.z) * part };
        let wall = (0.0..=1.0).contains(&part).then_some((part, at_the_wall));
        let met = tables.chain(ground).chain(wall).min_by(|(one, _), (other, _)| one.total_cmp(other));
        met.map(|(_, at)| at)
    }
}

impl Map {
    fn is_among(&self, floors: &[usize], place: Position) -> bool {
        let floor = nearest(self.floors, place);
        floors.iter().any(|&number| self.floors[number] == [floor.x, floor.y, floor.z])
    }
}

fn nearest(floors: &[[f64; 3]], place: Position) -> Position {
    let floors = floors.iter().map(|&[x, y, z]| Position { x, y, z });
    let nearer =
        |one: &Position, other: &Position| one.distance(place).total_cmp(&other.distance(place));
    floors.min_by(nearer).unwrap()
}

fn sources(texts: &Texts) -> Sources {
    read(texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"))
}

fn told(texts: &Texts, map: &Map) -> Vec<String> {
    let faults = unreached(&sources(texts), map);
    faults.iter().map(ToString::to_string).collect()
}

/// The small mission with a point `hill` 20 m from any floor, and this line in the file at `path` in place of `old`.
fn with_a_hill(path: &str, old: &str, new: &str) -> Texts {
    let mut texts = with(path, old, new);
    let points = texts.get_mut(POINTS).unwrap();
    points.push_str("point hill x=25 y=0 z=0\n");
    texts
}

const NO_FLOOR_ON_THE_HILL: &str = "maps/meadow/points.kdl:9: there is no floor at 'hill': the nearest is 20.0 m away, x=5.0 y=0.0 z=0.0";

#[test]
fn nothing_is_told_of_a_map_with_a_way_to_every_point() {
    assert_eq!(told(&files(), &MEADOW), [""; 0]);
}

#[test]
fn a_point_over_the_floor_is_told_where_it_is_given() {
    let texts = with(POINTS, "bridge x=5 y=0", "bridge x=5 y=2");
    let no_floor = "maps/meadow/points.kdl:4: there is no floor at 'bridge': the nearest is 2.0 m away, x=5.0 y=0.0 z=0.0";
    assert_eq!(told(&texts, &MEADOW), [no_floor]);
}

#[test]
fn a_floor_that_no_way_leads_to_is_told_with_the_nearest_one_that_has_a_way() {
    let map = Map {
        with_a_way: 1,
        ..MEADOW
    };
    let no_way = "maps/meadow/points.kdl:4: no way leads from the players' start to 'bridge': the nearest floor with one is 5.0 m away, x=0.0 y=0.0 z=0.0";
    assert_eq!(told(&files(), &map), [no_way]);
}

#[test]
fn only_a_point_that_people_go_to_is_asked_about() {
    let stage = "first/stages/crossing.kdl";
    let heard = with_a_hill(stage, "sound \"crow\" at=bridge", "sound \"crow\" at=hill");
    assert_eq!(told(&heard, &MEADOW), [""; 0]);
    let stood_at = with_a_hill(stage, "attack target=humans", "stay at=hill");
    assert_eq!(told(&stood_at, &MEADOW), [NO_FLOOR_ON_THE_HILL]);
}

#[test]
fn a_man_does_not_stay_in_a_fire() {
    let in_a_fire = Map { fires: &[1], ..MEADOW };
    let stage = "first/stages/crossing.kdl";
    let stays = with(stage, "attack target=humans", "stay at=bridge");
    assert_eq!(told(&stays, &MEADOW), [""; 0]);
    let hurts = "maps/meadow/points.kdl:4: a man stays at 'bridge', and what is there hurts him";
    assert_eq!(told(&stays, &in_a_fire), [hurts]);
}

/// The bridge lies at 5 m.
#[test]
fn a_man_does_not_stay_where_the_ground_falls_away_beside_him() {
    let stays = with("first/stages/crossing.kdl", "attack target=humans", "stay at=bridge");
    let falls = "maps/meadow/points.kdl:4: a man stays at 'bridge', and the ground falls away beside him: his place is at least half a metre from a rim, and on no steep bank";
    for (rim, is_told) in [(4.9, true), (5.4, true), (5.5, false)] {
        let told = told(&stays, &Map { rim, ..MEADOW });
        assert_eq!(told, if is_told { vec![falls] } else { vec![] }, "{rim}");
    }
    // The floor ends at a wall, 0.4 m from him.
    assert_eq!(told(&stays, &Map { rim: 5.4, wall: 5.4, ..MEADOW }), [""; 0]);
    // Somebody who only goes by stands well there.
    let goes = "go baker to=sill timeout=5";
    let mut goes_by = with("first/stages/crossing.kdl", "timer brew 20", goes);
    goes_by.get_mut(POINTS).unwrap().push_str("point sill x=5.3 y=0 z=0\n");
    assert_eq!(told(&goes_by, &Map { rim: 5.6, ..MEADOW }), [""; 0]);
}

/// The desk stands a metre from the floor where a player comes to it.
#[test]
fn a_player_lays_a_hand_on_something_that_he_sees_and_not_on_the_ground_beside_it() {
    let stage = "first/stages/crossing.kdl";
    let at_a_desk = |place: &str| {
        let takes = "stage crossing {\n    on use=desk prompt=\"Take it\" {\n        win\n    }\n";
        let mut texts = with(stage, "stage crossing {\n", takes);
        texts.get_mut(POINTS).unwrap().push_str(&format!("point desk {place}\n"));
        told(&texts, &Map { tables: &[[6.0, 0.9, 0.0]], ..MEADOW })
    };
    let nothing = "maps/meadow/points.kdl:9: a player lays a hand on 'desk', and whoever stands before it sees nothing there but the ground: put the point on the thing itself, or say on-ground=#true if it lies there on purpose";
    assert_eq!(at_a_desk("x=5.9 y=0.95 z=0"), [""; 0]);
    assert_eq!(at_a_desk("x=5 y=0 z=0.9"), [nothing], "on the ground beside it");
    assert_eq!(at_a_desk("x=5 y=1.2 z=0.9"), [nothing], "in the air beside it");
    assert_eq!(at_a_desk("x=6 y=0 z=0"), [nothing], "under it");
    assert_eq!(at_a_desk("x=5 y=0 z=0.9 on-ground=#true"), [""; 0], "a hatch");
}

/// From the step he looks down at ground that is not the height of his own floor.
#[test]
fn the_ground_beside_a_step_is_ground() {
    let takes = "stage crossing {\n    on use=bridge prompt=\"Take it\" {\n        win\n    }\n";
    let texts = with("first/stages/crossing.kdl", "stage crossing {\n", takes);
    let with_a_step = Map { floors: &[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [5.0, 0.6, 0.9]], with_a_way: 3, ..MEADOW };
    let nothing = "maps/meadow/points.kdl:4: a player lays a hand on 'bridge', and whoever stands before it sees nothing there but the ground: put the point on the thing itself, or say on-ground=#true if it lies there on purpose";
    assert_eq!(told(&texts, &with_a_step), [nothing]);
}

#[test]
fn an_alias_asks_about_the_point_of_every_option() {
    let head = "first/mission.kdl";
    let texts = with_a_hill(head, "let meeting tree_1", "let meeting hill");
    assert_eq!(told(&texts, &MEADOW), [NO_FLOOR_ON_THE_HILL]);
}

#[test]
fn a_seat_that_nobody_takes_yet_is_asked_about_too() {
    let mut texts = files();
    let seats = "format 1\nmap \"meadow\"\nseat log x=0 y=0 z=9 facing=180 height=0.4 kind=seat\n";
    texts.insert("maps/meadow/seats.kdl".to_owned(), seats.to_owned());
    let no_floor = "maps/meadow/seats.kdl:3: there is no floor at 'log': the nearest is 9.0 m away, x=0.0 y=0.0 z=0.0";
    assert_eq!(told(&texts, &MEADOW), [no_floor]);
}

#[test]
fn what_is_used_may_stand_where_nobody_can() {
    let mut texts = files();
    let points = texts.get_mut(POINTS).unwrap();
    points.push_str("point corner x=6.5 y=0 z=0\ncrate supplies at=corner\n");
    assert_eq!(told(&texts, &MEADOW), [""; 0]);
    let stage = "first/stages/crossing.kdl";
    let texts = with_text(texts, stage, "attack target=humans", "stay at=corner");
    let no_floor = "maps/meadow/points.kdl:9: there is no floor at 'corner': the nearest is 1.5 m away, x=5.0 y=0.0 z=0.0";
    assert_eq!(told(&texts, &MEADOW), [no_floor]);
}

#[test]
fn an_area_that_nobody_can_get_into_is_told() {
    let areas = "maps/meadow/areas.kdl";
    let high = with(areas, "at=bridge r=5", "at=bridge r=5 low=3");
    let empty = "maps/meadow/areas.kdl:3: nobody can get into the area 'bridge_end': no floor with a way from the players' start lies inside it";
    assert_eq!(told(&high, &MEADOW), [empty]);
    let corners = "area bridge_end polygon low=-1 high=1 {\n    v 4 -1\n    v 6 -1\n    v 6 1\n}";
    let over_a_floor = with(areas, "area bridge_end circle at=bridge r=5", corners);
    assert_eq!(told(&over_a_floor, &MEADOW), [""; 0]);
}

#[test]
fn the_players_begin_at_the_first_point_of_their_group() {
    let group = "respawn-group meadow_start {\n    tree_1\n";
    let start = |points: &str| {
        let start = players_start(&sources(&with(POINTS, group, points)));
        start.map_err(|faults| faults[0].to_string())
    };
    let first = start("respawn-group meadow_start {\n    bridge\n    tree_1\n");
    assert_eq!(first.map(|at| [at.x, at.y, at.z]), Ok([5.0, 0.0, 0.0]));
    let no_point =
        "maps/meadow/points.kdl:5: the players begin at 'meadow_start', and it has no point";
    assert_eq!(
        start("respawn-group meadow_start {\n"),
        Err(no_point.to_owned())
    );
}

/// A new line that names a point stops here until somebody has said what people do there.
#[test]
fn every_line_that_names_a_point_says_whether_people_go_there() {
    let names_a_point = |things: &[Thing]| things.contains(&super::POINT);
    let mut asked = 0;
    let lines = lists().lines().map(|line| (line.word, line));
    let on_events = lists().lines().filter(|line| line.on_event);
    let events = on_events.flat_map(|line| {
        let events = lists().events();
        events.map(|event| (line.word, &event.line))
    });
    for (word, line) in lines.chain(events) {
        let positional = line.values.iter().map(|slot| (None, &slot.kind));
        let named = line.named.iter().map(|slot| (Some(slot.name), &slot.kind));
        for (key, _) in positional
            .chain(named)
            .filter(|(_, kind)| names_a_point(kind.things()))
        {
            need(word, key);
            asked += 1;
        }
    }
    assert!(asked > 40, "{asked}");
}

fn with_text(mut texts: Texts, path: &str, old: &str, new: &str) -> Texts {
    let text = texts.get_mut(path).unwrap();
    assert_eq!(text.matches(old).count(), 1, "{path}: {old}");
    *text = text.replace(old, new);
    texts
}

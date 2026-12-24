//! The tables of a mission's match: what a life's two numbers mean to its games ([`mission_rule::tables`]).
//!
//! The rows are a contract between the server, which commands lives by them, and whoever reads a recording:
//! - a point of the mission's map is the row of its place among the map's points in the order of their names;
//! - a character is the row of his kit's number.

use std::fmt;

use mission::Name;
use mission::map::{Map, Point as MapPoint};
use mission_rule::tables::{Character, Kit, Point};
use mission_rule::{CharacterRow, Life, PointRow, Tables};

/// Of [`Kit::ALL`].
const FIRST_KIT: CharacterRow = CharacterRow::new(0).expect("a row");

/// Why a map's points make no table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// It lies farther from the map's middle than a game can be told.
    TooFar(Name),
    /// None at all, or more than a life can name.
    Points(usize),
}

pub fn tables_of(map: &Map) -> Result<Tables, Unfit> {
    let points = map
        .points
        .iter()
        .map(|(name, point)| told(point).ok_or_else(|| Unfit::TooFar(name.clone())));
    let points = points.collect::<Result<Vec<Point>, Unfit>>()?;
    let characters = Kit::ALL.map(|kit| Character { kit });
    Tables::of(&points, &characters).ok_or(Unfit::Points(points.len()))
}

/// A life in the first kit that begins at this point of the map. The map is one that has tables and the point one of
/// its own, as a loaded mission's is.
pub fn life_at(map: &Map, point: &Name) -> Life {
    let row = map.points.keys().position(|name| name == point);
    let row = row.and_then(|row| PointRow::new(u16::try_from(row).ok()?));
    Life {
        point: row.unwrap_or_else(|| panic!("the map's tables have no point '{point}'")),
        character: FIRST_KIT,
    }
}

/// A point as the games are told it; none if it lies too far out. A life that begins at one without a yaw looks north.
fn told(point: &MapPoint) -> Option<Point> {
    let position =
        [point.position.x, point.position.y, point.position.z].map(|metres| metres as f32);
    // A mission's yaw goes from north by east, the game's from north by west.
    let yaw = point.yaw.map_or(0.0, |yaw| -yaw.0.to_radians());
    Point::at(position, yaw as f32)
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unfit::TooFar(name) => write!(
                f,
                "the point '{name}' lies too far from the middle of its map"
            ),
            Unfit::Points(count) => write!(
                f,
                "its map has {count} points, and a match can have 1 to 1024"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use mission::Degrees;
    use mission::map::Position;

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    fn point(x: f64, yaw: Option<f64>) -> MapPoint {
        MapPoint {
            position: Position {
                x,
                y: 21.5,
                z: -40.0,
            },
            yaw: yaw.map(Degrees),
            entry: None,
            seat: None,
        }
    }

    fn map(points: impl IntoIterator<Item = (Name, MapPoint)>) -> Map {
        Map {
            project: "valley/day".to_owned(),
            points: points.into_iter().collect(),
            respawn_groups: Default::default(),
            crates: Default::default(),
            cameras: Default::default(),
            areas: Default::default(),
            routes: Default::default(),
            sites: Default::default(),
        }
    }

    /// What the rows mean is written in the recordings of matches: another order would read them wrongly.
    #[test]
    fn the_points_are_in_the_order_of_their_names_and_the_characters_are_the_kits() {
        let map = map([
            (name("well"), point(3.0, None)),
            (name("barn"), point(1.0, Some(90.0))),
            (name("mill"), point(2.0, None)),
        ]);
        let tables = tables_of(&map).expect("tables");
        let rows = |point: u16, character: u8| {
            let (point, character) = (
                PointRow::new(point).expect("a row"),
                CharacterRow::new(character).expect("a row"),
            );
            tables
                .rows(Life { point, character })
                .map(|(point, character)| (point.position()[0], character.kit.get()))
        };
        assert_eq!(
            [rows(0, 0), rows(1, 1), rows(2, 2)],
            [Some((1.0, 0)), Some((2.0, 1)), Some((3.0, 2))]
        );
        assert_eq!((rows(3, 0), rows(0, 3)), (None, None));
        let mill = Life {
            point: PointRow::new(1).expect("a row"),
            character: CharacterRow::new(0).expect("a row"),
        };
        assert_eq!(life_at(&map, &name("mill")), mill);
    }

    /// The game turns by `(-sin yaw, 0, cos yaw)` from north, a mission's file by `(sin yaw, 0, cos yaw)`.
    #[test]
    fn a_man_looks_where_the_file_says() {
        for (says, yaw) in [
            (Some(90.0), -FRAC_PI_2),
            (Some(270.0), FRAC_PI_2),
            (Some(0.0), 0.0),
            (None, 0.0),
        ] {
            let told = told(&point(1.0, says)).expect("a point");
            assert!(
                (told.yaw() - yaw).abs() < 1e-4,
                "{says:?} became {}",
                told.yaw()
            );
        }
    }

    #[test]
    fn a_map_whose_points_cannot_be_told_is_refused() {
        let far = map([
            (name("barn"), point(1.0, None)),
            (name("island"), point(700.0, None)),
        ]);
        assert_eq!(tables_of(&far), Err(Unfit::TooFar(name("island"))));
        let numbered =
            |count: usize| map((0..count).map(|n| (name(&format!("p{n}")), point(1.0, None))));
        for count in [0, 1025] {
            assert_eq!(tables_of(&numbered(count)), Err(Unfit::Points(count)));
        }
        assert!(tables_of(&numbered(1024)).is_ok());
    }
}

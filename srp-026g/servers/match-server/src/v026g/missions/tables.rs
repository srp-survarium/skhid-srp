//! The tables of a mission's match: what a life's two numbers mean to its games ([`mission_rule::tables`]).
//!
//! The rows are a contract between the server, which commands lives by them, and whoever reads a recording:
//! - a point of the mission's map is the row of its place among the map's points in the order of their names;
//! - a character is a kit on a side: the kits of the players' side by their numbers, then those of the next side, and so on.
//!
//! A mission's own traps are in none of them yet: the server commands none.

use std::fmt;

use mission::Name;
use mission::map::{Map, Point as MapPoint};
use mission_rule::tables::{Character, Kit, Point};
use mission_rule::{CharacterRow, Life, Places, PointRow, Side, Tables};
use survarium::v026g::match_msgs::static_info::MatchProfile;

/// The kit that a man of a mission brings.
const FIRST: Kit = Kit::ALL[0];

/// The characters that a life can name, in the order of their rows.
fn characters() -> impl Iterator<Item = Character> {
    let sides = (0..Side::COUNT).filter_map(Side::new);
    sides.flat_map(|side| Kit::ALL.map(|kit| Character { kit, side }))
}

fn row_of(character: Character) -> Option<CharacterRow> {
    let row = characters().position(|one| one == character)?;
    CharacterRow::new(u8::try_from(row).ok()?)
}

/// Why a map's points make no table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// It lies farther from the map's middle than a game can be told.
    TooFar(Name),
    /// None at all, or more than a life can name.
    Points(usize),
}

/// Of a match that has no bodies yet: which of its places they are is each match's own.
pub(super) fn tables_of(map: &Map) -> Result<Tables, Unfit> {
    let points = map
        .points
        .iter()
        .map(|(name, point)| told(point).ok_or_else(|| Unfit::TooFar(name.clone())));
    let points = points.collect::<Result<Vec<Point>, Unfit>>()?;
    let characters: Vec<Character> = characters().collect();
    Tables::of(Places::default(), &points, &characters, &[]).ok_or(Unfit::Points(points.len()))
}

/// Why a match has no such life: its games could not begin it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoLife {
    /// The map's tables have no such point.
    UnknownPoint(Name),
    /// The place has no first kit, so the games have made no body for it.
    NoKit,
    /// The place's team is that of no side.
    UnknownSide(u8),
}

/// A life in the first kit that begins at this point of the map, for the place with this profile. He is of the side
/// whose team his place is in: the game goes by the place's team, a mission's trap by his side, and so they agree.
pub fn life_at(map: &Map, point: &Name, profile: &MatchProfile) -> Result<Life, NoLife> {
    let row = map.points.keys().position(|name| name == point);
    let row = row.and_then(|row| PointRow::new(u16::try_from(row).ok()?));
    let point = row.ok_or_else(|| NoLife::UnknownPoint(point.clone()))?;
    let kit = profile.loaded_kit(usize::from(FIRST.get()));
    kit.ok_or(NoLife::NoKit)?;
    let side = Side::of_team(profile.team);
    let character = side.and_then(|side| row_of(Character { kit: FIRST, side }));
    let character = character.ok_or(NoLife::UnknownSide(profile.team))?;
    Ok(Life { point, character })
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

impl fmt::Display for NoLife {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoLife::UnknownPoint(name) => write!(f, "the map's tables have no point '{name}'"),
            NoLife::NoKit => f.write_str("its place has no first kit"),
            NoLife::UnknownSide(team) => write!(f, "its place is in team {team}, which is no side's"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use mission::Degrees;
    use mission::map::Position;
    use survarium::v026g::faces::Face;
    use survarium::v026g::match_msgs::static_info::{
        KIT_NOT_LOADED, KIT_USABLE, MatchKit, NO_PROTECTION, Notice,
    };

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
    fn the_points_are_in_the_order_of_their_names_and_the_characters_are_each_sides_kits() {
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
                .map(|(point, character)| (point.position()[0], character.side.get(), character.kit.get()))
        };
        assert_eq!(
            [rows(0, 0), rows(1, 1), rows(2, 2), rows(0, 3), rows(0, 23)],
            [Some((1.0, 0, 0)), Some((2.0, 0, 1)), Some((3.0, 0, 2)), Some((1.0, 1, 0)), Some((1.0, 7, 2))]
        );
        assert_eq!((rows(3, 0), rows(0, 24)), (None, None));
    }

    /// The profile of a place in this team that has kits in these states.
    fn profile(team: u8, states: &[u8]) -> MatchProfile {
        let kits = states.iter().zip(0..);
        let kits = kits.map(|(&state, id)| MatchKit {
            state,
            ..MatchKit::empty(id, "")
        });
        MatchProfile {
            team,
            name: String::new(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits: kits.collect(),
            items: Vec::new(),
            squad: 0,
            face: Face::DEFAULT,
            notice: Notice::Skipped,
        }
    }

    #[test]
    fn a_life_that_the_games_could_not_begin_is_refused() {
        let map = map([
            (name("barn"), point(1.0, None)),
            (name("mill"), point(2.0, None)),
        ]);
        let life_at = |point, kits| life_at(&map, &name(point), &profile(1, kits));
        assert!(life_at("mill", &[KIT_USABLE]).is_ok());
        let no_point = NoLife::UnknownPoint(name("well"));
        assert_eq!(life_at("well", &[KIT_USABLE]), Err(no_point));
        let second_kit_alone = [KIT_NOT_LOADED, KIT_USABLE];
        assert_eq!(life_at("mill", &second_kit_alone), Err(NoLife::NoKit));
        assert_eq!(life_at("mill", &[]), Err(NoLife::NoKit));
    }

    /// A trap that spares the players' side would let a foe pass whose life named a character of theirs.
    #[test]
    fn a_man_is_of_the_side_whose_team_his_place_is_in() {
        let map = map([
            (name("barn"), point(1.0, None)),
            (name("mill"), point(2.0, None)),
        ]);
        let tables = tables_of(&map).expect("tables");
        let lives_as = |team| -> Result<(f32, u8, Kit), NoLife> {
            let life = life_at(&map, &name("mill"), &profile(team, &[KIT_USABLE]))?;
            let (point, character) = tables.rows(life).expect("the rows of a life");
            Ok((point.position()[0], character.side.team(), character.kit))
        };
        for team in [0, 1, 4, 9] {
            assert_eq!(lives_as(team), Ok((2.0, team, FIRST)));
        }
        assert_eq!(lives_as(2), Err(NoLife::UnknownSide(2)));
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

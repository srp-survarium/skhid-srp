//! The tables of a mission's match: what a life's two numbers mean to its games ([`mission_rule::tables`]).
//!
//! The rows are a contract between the server, which commands lives by them, and whoever reads a recording:
//! - the first rows are the players': a run for each respawn group of the map's file, one row for each player whom the
//!   mission takes, the group where the mission starts first, as the rule begins the players at the first row;
//! - a point of the mission's map is the row, after the players', of its place among the map's points in the order of
//!   their names;
//! - a character is a kit on a side: the kits of the players' side by their numbers, then those of the next side, and so on;
//! - a trap is one place of a trap of the mission: the traps in the order of their names, and each one's places as its file
//!   has them;
//! - a sound is the bell of a site: in the order of the sites' names, one that several sites have once;
//! - a motion is one of the mission's shared ones that the game has clips for ([`super::motions`]);
//! - a row of scenery is a target that has a model ([`super::scenery`]).

use std::fmt;

use mapdata::Vec3;

use mission::map::{Doorway, Leaf, Map, Point as MapPoint, Position};
use mission::words;
use mission::{Degrees, Drawn, Mission, Name};
use mission_rule::tables::{Character, Kit, Point, Trap};
use mission_rule::{
    CharacterRow, DOORS, Door, LeafModel, Life, MOTIONS, Places, PointRow, SCENERY, SOUNDS, Side, Sides, Sound, SoundKind, SoundRow, Swing, TRAPS, Tables, TrapRow,
};
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::{bots, motions, scenery};

/// The characters that a life can name, in the order of their rows.
fn characters() -> impl Iterator<Item = Character> {
    let sides = (0..Side::COUNT).filter_map(Side::new);
    sides.flat_map(|side| Kit::ALL.map(|kit| Character { kit, side }))
}

fn row_of(character: Character) -> Option<CharacterRow> {
    let row = characters().position(|one| one == character)?;
    CharacterRow::new(u8::try_from(row).ok()?)
}

/// Why a mission's match cannot have its tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// It lies farther from the map's middle than a game can be told.
    TooFar(Name),
    /// None at all, or more than a life can name.
    Points(usize),
    /// It lies at a point that the map has not, or spares a side that no match has.
    Trap(Name),
    /// More places for traps than a match has traps.
    Traps(usize),
    /// The point of a site's bell that the map has not.
    Bell(Name),
    /// More bells than a match has sounds.
    Bells(usize),
    /// More motions than a match's table has room for.
    Motions(usize),
    /// A find that lies at a point that the map has not, or whose model no game can show.
    Find(Name),
    /// More finds with a model than a match's table has rows for.
    Finds(usize),
    /// A target's model that the game has not, or one at a point that the map has not.
    Model(Name),
    /// More shown things than a match's table has room for, in all or of those that fire hurts.
    Scenery(usize),
    /// Its point has no leaf of the map in reach, or the leaf is one that no game can be told.
    Door(Name),
    /// A leaf of the map, by its number in the order of the files, is one that no game can be told.
    Leaf(usize),
    /// More doors than a match has.
    Doors(usize),
}

/// The tables of a match that plays the mission so, which has no bodies yet: which of its places they are is each
/// match's own. A trap can lie at a point that is drawn for the match.
/// The map's respawn groups in the order of their runs of rows.
fn runs(mission: &Mission) -> impl Iterator<Item = (&Name, &Vec<Name>)> {
    let start = &mission.head.start;
    let groups = &mission.map.respawn_groups;
    groups.get_key_value(start).into_iter().chain(groups.iter().filter(move |(group, _)| *group != start))
}

/// How many rows a run has: one for each player whom the mission takes.
fn run_rows(mission: &Mission) -> usize {
    usize::try_from(mission.head.humans.most).unwrap_or(0)
}

/// The first row of this respawn group's run.
pub(crate) fn run_of(mission: &Mission, group: &Name) -> Option<PointRow> {
    let run = runs(mission).position(|(name, _)| name == group)?;
    PointRow::new(u16::try_from(run * run_rows(mission)).ok()?)
}

pub fn tables_of(mission: &Drawn) -> Result<Tables, Unfit> {
    // A group with fewer points than the mission has players gives one point to several of them.
    let players = runs(mission).flat_map(|(_, points)| points.iter().cycle().take(run_rows(mission)));
    let players = players.map(|name| (name, &mission.map.points[name]));
    let points = players
        .chain(&mission.map.points)
        .map(|(name, point)| told(point).ok_or_else(|| Unfit::TooFar(name.clone())));
    let points = points.collect::<Result<Vec<Point>, Unfit>>()?;
    let characters: Vec<Character> = characters().collect();
    let traps = traps_of(mission)?;
    let mut tables = Tables::of(Places::default(), &points, &characters, &traps).ok_or(Unfit::Points(points.len()))?;
    if !mission.map.respawn_groups.is_empty() {
        let rows = u8::try_from(run_rows(mission)).ok().and_then(|rows| tables.with_player_rows(rows));
        tables = rows.ok_or(Unfit::Points(points.len()))?;
    }
    let bells = bells(&mission.map);
    let sound = |bell: &&Name| {
        let point = row_at(mission, bell).ok_or_else(|| Unfit::Bell((*bell).clone()))?;
        Ok(Sound { point, kind: SoundKind::Bell })
    };
    let sounds = bells.iter().map(sound).collect::<Result<Vec<Sound>, Unfit>>()?;
    let tables = tables.with_sounds(&sounds).ok_or(Unfit::Bells(sounds.len()))?;
    let lying = scenery::rows_of(mission)?.into_iter().map(|(_, row)| row);
    let shown: Vec<_> = lying.chain(scenery::target_rows(mission)?).collect();
    let tables = tables.with_scenery(&shown).ok_or(Unfit::Scenery(shown.len()))?;
    let doors = doors_of(mission)?;
    let tables = tables.with_doors(&doors).ok_or(Unfit::Doors(doors.len()))?;
    let motions = motions::rows_of(&mission.shared.motions);
    tables.with_motions(&motions).ok_or(Unfit::Motions(motions.len()))
}

/// The points at which the sites' bells hang, in the order of their rows.
fn bells(map: &Map) -> Vec<&Name> {
    let mut bells = Vec::new();
    for bell in map.sites.values().filter_map(|site| site.alarm.as_ref()) {
        if !bells.contains(&bell) {
            bells.push(bell);
        }
    }
    bells
}

/// The sound of the bell that hangs there.
pub(crate) fn sound_of_bell(map: &Map, hangs_at: Vec3) -> Option<SoundRow> {
    let row = bells(map).into_iter().position(|bell| bots::at(map, bell) == hangs_at)?;
    SoundRow::new(u8::try_from(row).ok()?)
}

/// The rows of the mission's traps, in their order.
fn traps_of(mission: &Drawn) -> Result<Vec<Trap>, Unfit> {
    let mut traps = Vec::new();
    for (name, trap) in &mission.traps {
        let spares = trap.spares.iter().map(|side| Side::new(mission.cast.side_number(side)));
        let spares: Option<Sides> = spares.collect();
        for point in &trap.at {
            let row = row_at(mission, point).zip(spares);
            let (point, spares) = row.ok_or_else(|| Unfit::Trap(name.clone()))?;
            traps.push(Trap { point, spares });
        }
    }
    if traps.len() > usize::from(TRAPS) {
        return Err(Unfit::Traps(traps.len()));
    }
    Ok(traps)
}

/// The mission's doors in the order of their names, and after them the map's doorways that none of them names, standing
/// open: the map holds every leaf as a body in each of its poses, and only a door's row lets all but one of them be.
fn doors_of(mission: &Mission) -> Result<Vec<Door>, Unfit> {
    let map = &mission.map;
    let mut unnamed = map.doorways();
    let mut doors = Vec::new();
    for (name, door) in &mission.doors {
        let told = door.doorway(map).and_then(|doorway| {
            unnamed.retain(|other| *other != doorway);
            told_door(map, doorway, door.starts_open)
        });
        doors.push(told.ok_or_else(|| Unfit::Door(name.clone()))?);
    }
    for doorway in unnamed {
        doors.push(told_door(map, doorway, true).ok_or(Unfit::Leaf(doorway.first + 1))?);
    }
    Ok(doors)
}

/// The door of this doorway as the games are told it; none if a leaf of it does not fit their numbers.
fn told_door(map: &Map, doorway: Doorway, starts_open: bool) -> Option<Door> {
    let second = match doorway.second {
        Some(second) => Some(told_leaf(&map.leaves[second])?),
        None => None,
    };
    Some(Door { leaf: told_leaf(&map.leaves[doorway.first])?, second, starts_open })
}

/// The leaf as the games are told it; none for one that does not fit their numbers.
fn told_leaf(leaf: &Leaf) -> Option<Swing> {
    // The game's heading goes the other way round than a compass.
    let pose = |place: Position, heading: Degrees| {
        let place = [place.x, place.y, place.z].map(|metres| metres as f32);
        Point::at(place, -heading.0.to_radians() as f32)
    };
    Some(Swing {
        hinge: pose(leaf.hinge, leaf.shut)?,
        shut: pose(leaf.middle(false), leaf.shut)?,
        open: pose(leaf.middle(true), leaf.open)?,
        high: u8::try_from((leaf.height.0 / f64::from(Door::HEIGHT_STEP_M)).round() as i64).ok()?,
        model: told_model(leaf.model),
    })
}

fn told_model(model: words::LeafModel) -> LeafModel {
    match model {
        words::LeafModel::Pale => LeafModel::Pale,
        words::LeafModel::OldLeft => LeafModel::OldLeft,
        words::LeafModel::OldRight => LeafModel::OldRight,
    }
}

/// The traps that lie in a mission's match from its start: all of them.
pub fn laid_at_the_start(mission: &Mission) -> impl Iterator<Item = TrapRow> {
    let places: usize = mission.traps.values().map(|trap| trap.at.len()).sum();
    (0..TRAPS).filter_map(TrapRow::new).take(places)
}

/// The row of the tables that this point of the map is.
pub(crate) fn row_at(mission: &Mission, point: &Name) -> Option<PointRow> {
    let place = mission.map.points.keys().position(|name| name == point)?;
    let players = runs(mission).count() * run_rows(mission);
    PointRow::new(u16::try_from(players + place).ok()?)
}

/// Why a match has no such life: its games could not begin it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoLife {
    /// The map's tables have no such point.
    UnknownPoint(Name),
    /// The place has no outfit of this number, so the games have made no body for it.
    NoOutfit(usize),
    /// The place's team is that of no side.
    UnknownSide(u8),
}

/// A life in the outfit of this number that begins at this point of the map, for the place with this profile. He is of the
/// side whose team his place is in: the game goes by the place's team, a mission's trap by his side, and so they agree.
pub fn life_at(mission: &Mission, point: &Name, outfit: usize, profile: &MatchProfile) -> Result<Life, NoLife> {
    let point = row_at(mission, point).ok_or_else(|| NoLife::UnknownPoint(point.clone()))?;
    let kit = Kit::ALL.into_iter().nth(outfit).filter(|_| profile.loaded_kit(outfit).is_some());
    let kit = kit.ok_or(NoLife::NoOutfit(outfit))?;
    let side = Side::of_team(profile.team);
    let character = side.and_then(|side| row_of(Character { kit, side }));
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
                "its map has {count} points, and a match can have 1 to {}",
                PointRow::COUNT
            ),
            Unfit::Trap(name) => write!(
                f,
                "the trap '{name}' lies at a point that its map has not, or spares a side that no match has"
            ),
            Unfit::Traps(count) => {
                write!(f, "its traps have {count} places, and a match has {TRAPS} traps")
            }
            Unfit::Bell(point) => write!(f, "a bell hangs at the point '{point}', which its map has not"),
            Unfit::Model(prop) => {
                write!(f, "the game has no model for the target's prop '{prop}', or its map not the point")
            }
            Unfit::Scenery(count) => write!(f, "it has {count} shown things, more than a match has room for"),
            Unfit::Bells(count) => write!(f, "its sites have {count} bells, and a match has {SOUNDS} sounds"),
            Unfit::Door(name) => write!(f, "the door '{name}' has no leaf of its map near its point, or one that no game can be told"),
            Unfit::Leaf(number) => write!(f, "leaf {number} of the map is one that no game can be told"),
            Unfit::Doors(count) => write!(f, "it has {count} doors, and a match has {DOORS}"),
            Unfit::Motions(count) => write!(
                f,
                "its shared motions are {count} with a clip of the game's, and a match has room for {MOTIONS}: take out those that \
                 no mission uses (shared/motions.kdl)"
            ),
            Unfit::Find(name) => write!(
                f,
                "the find '{name}' lies at a point that its map has not, or its model is none of 'papers', 'pass' and 'key'"
            ),
            Unfit::Finds(count) => write!(f, "{count} of its finds have a model, and a match has room for {SCENERY}"),
        }
    }
}

impl fmt::Display for NoLife {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoLife::UnknownPoint(name) => write!(f, "the map's tables have no point '{name}'"),
            NoLife::NoOutfit(outfit) => write!(f, "its place has no outfit {outfit}, counted from 0"),
            NoLife::UnknownSide(team) => write!(f, "its place is in team {team}, which is no side's"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use mission::{Degrees, Metres};
    use mission::map::{Position, Site};
    use mission::things::Trap as MissionsTrap;
    use mission_rule::MotionRow;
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
            on_ground: false,
        }
    }

    /// A mission without traps on the map with these points.
    fn on(points: impl IntoIterator<Item = (Name, MapPoint)>) -> Mission {
        let mut mission = mission::kept_mission();
        mission.map = map(points);
        mission.traps.clear();
        mission
    }

    /// `mission` with its men of one player and the first options drawn, as a match has it.
    fn drawn(mission: Mission) -> Drawn {
        let level = mission.head.difficulties.first().expect("a level").clone();
        mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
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
            leaves: Default::default(),
        }
    }

    #[test]
    fn a_leaf_that_no_door_of_the_mission_names_is_a_door_that_stands_open() {
        let mut mission = on([(name("barn"), point(1.0, None))]);
        mission.doors.clear();
        let hinge = Position { x: 4.0, y: 0.0, z: 2.0 };
        mission.map.leaves = vec![Leaf { hinge, shut: Degrees(90.0), open: Degrees(0.0), width: Metres(1.0), height: Metres(2.0), model: LeafModel::Pale }];
        let doors = doors_of(&mission).expect("doors");
        assert_eq!(doors.len(), 1);
        assert!(doors[0].starts_open);
        assert_eq!(doors[0].leaf.hinge.position(), [4.0, 0.0, 2.0]);
    }

    #[test]
    fn two_leaves_that_meet_are_one_row_of_the_tables() {
        let mut mission = on([(name("barn"), point(1.0, None))]);
        mission.doors.clear();
        let leaf = |x, shut, model| {
            let hinge = Position { x, y: 0.0, z: 2.0 };
            Leaf { hinge, shut: Degrees(shut), open: Degrees(0.0), width: Metres(1.0), height: Metres(2.0), model }
        };
        mission.map.leaves = vec![leaf(4.0, 90.0, words::LeafModel::OldLeft), leaf(6.0, 270.0, words::LeafModel::OldRight)];
        let doors = doors_of(&mission).expect("doors");
        assert_eq!(doors.len(), 1);
        let leaves: Vec<_> = doors[0].leaves().map(|leaf| (leaf.hinge.position()[0], leaf.model)).collect();
        assert_eq!(leaves, [(4.0, LeafModel::OldLeft), (6.0, LeafModel::OldRight)]);
    }

    #[test]
    fn the_players_rows_come_first_the_starts_group_before_the_others() {
        let mut mission = on([(name("barn"), point(1.0, None)), (name("mill"), point(2.0, None)), (name("well"), point(3.0, None))]);
        mission.head.humans.most = 3;
        mission.head.start = name("yard");
        mission.map.respawn_groups = [
            (name("camp"), vec![name("barn")]),
            (name("yard"), vec![name("well"), name("mill")]),
        ]
        .into_iter()
        .collect();
        let tables = tables_of(&drawn(mission.clone())).expect("tables");
        assert_eq!(tables.player_rows().map(|rows| rows.get()), Some(3));
        let row = |row: u16| tables.point(PointRow::new(row).expect("a row"));
        let there = |point: &str| told(&mission.map.points[&name(point)]);
        for (at, point) in ["well", "mill", "well", "barn", "barn", "barn", "barn", "mill", "well"].into_iter().enumerate() {
            assert_eq!(row(at as u16), there(point), "row {at}");
        }
        assert_eq!(run_of(&mission, &name("yard")), PointRow::new(0));
        assert_eq!(run_of(&mission, &name("camp")), PointRow::new(3));
        assert_eq!(row_at(&mission, &name("barn")), PointRow::new(6));
    }

    /// What the rows mean is written in the recordings of matches: another order would read them wrongly.
    #[test]
    fn the_points_are_in_the_order_of_their_names_and_the_characters_are_each_sides_kits() {
        let mission = on([
            (name("well"), point(3.0, None)),
            (name("barn"), point(1.0, Some(90.0))),
            (name("mill"), point(2.0, None)),
        ]);
        let tables = tables_of(&drawn(mission.clone())).expect("tables");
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
        let mission = on([
            (name("barn"), point(1.0, None)),
            (name("mill"), point(2.0, None)),
        ]);
        let life_at = |point, outfit, kits| life_at(&mission, &name(point), outfit, &profile(1, kits));
        assert!(life_at("mill", 0, &[KIT_USABLE]).is_ok());
        let no_point = NoLife::UnknownPoint(name("well"));
        assert_eq!(life_at("well", 0, &[KIT_USABLE]), Err(no_point));
        let second_kit_alone = [KIT_NOT_LOADED, KIT_USABLE];
        assert_eq!(life_at("mill", 0, &second_kit_alone), Err(NoLife::NoOutfit(0)));
        assert!(life_at("mill", 1, &second_kit_alone).is_ok());
        assert_eq!(life_at("mill", 2, &second_kit_alone), Err(NoLife::NoOutfit(2)));
        assert_eq!(life_at("mill", 3, &[KIT_USABLE; 4]), Err(NoLife::NoOutfit(3)), "no life can name it");
    }

    /// A trap that spares the players' side would let a foe pass whose life named a character of theirs.
    #[test]
    fn a_man_is_of_the_side_whose_team_his_place_is_in() {
        let mission = on([
            (name("barn"), point(1.0, None)),
            (name("mill"), point(2.0, None)),
        ]);
        let tables = tables_of(&drawn(mission.clone())).expect("tables");
        let lives_as = |team, outfit| -> Result<(f32, u8, Kit), NoLife> {
            let life = life_at(&mission, &name("mill"), outfit, &profile(team, &[KIT_USABLE; 3]))?;
            let (point, character) = tables.rows(life).expect("the rows of a life");
            Ok((point.position()[0], character.side.team(), character.kit))
        };
        for (team, outfit) in [(0, 0), (1, 2), (4, 1), (9, 0)] {
            assert_eq!(lives_as(team, outfit), Ok((2.0, team, Kit::ALL[outfit])));
        }
        assert_eq!(lives_as(2, 0), Err(NoLife::UnknownSide(2)));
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

    /// A trap spares the players' side, a side of the mission or nobody, and each of its places is a row.
    #[test]
    fn a_trap_is_a_row_for_each_of_its_places() {
        let mut mission = on([
            (name("barn"), point(1.0, None)),
            (name("mill"), point(2.0, None)),
            (name("well"), point(3.0, None)),
        ]);
        let players = mission.cast.players.clone();
        let foes = mission.cast.sides.iter().find(|side| **side != players);
        let foes = foes.expect("another side").clone();
        mission.traps = [
            (name("yard"), trap(["well", "barn"], [&players])),
            (name("gate"), trap(["mill"], [&players, &foes])),
        ]
        .into();
        let tables = tables_of(&drawn(mission.clone())).expect("tables");
        let rows: Vec<TrapRow> = laid_at_the_start(&mission).collect();
        let rows = rows.into_iter().map(|row| {
            let (point, spares) = tables.trap(row).expect("a row of the table");
            let spared = (0..Side::COUNT).filter_map(Side::new);
            let spared = spared.filter(|&side| spares.contains(side)).map(Side::get);
            (point.position()[0], spared.collect::<Vec<u8>>())
        });
        let foes = mission.cast.side_number(&foes);
        assert_eq!(
            rows.collect::<Vec<_>>(),
            [(2.0, vec![0, foes]), (3.0, vec![0]), (1.0, vec![0])]
        );
        assert_eq!(tables.trap(TrapRow::new(3).expect("a row")), None);
    }

    fn trap<const PLACES: usize, const SIDES: usize>(at: [&str; PLACES], spares: [&Name; SIDES]) -> MissionsTrap {
        MissionsTrap {
            at: at.map(name).into(),
            spares: spares.map(Name::clone).into(),
            told: Default::default(),
        }
    }

    #[test]
    fn traps_that_a_match_cannot_have_are_refused() {
        let with = |at: Vec<Name>| {
            let mut mission = on([(name("barn"), point(1.0, None))]);
            mission.traps = [(name("yard"), MissionsTrap { at, spares: Default::default(), told: Default::default() })].into();
            tables_of(&drawn(mission.clone()))
        };
        let most = usize::from(TRAPS);
        assert!(with(vec![name("barn"); most]).is_ok());
        assert_eq!(with(vec![name("barn"); most + 1]), Err(Unfit::Traps(most + 1)));
        assert_eq!(with(vec![name("well")]), Err(Unfit::Trap(name("yard"))));
    }

    /// `mission` with sites that have their bells at these points.
    fn with_bells(mut mission: Mission, bells: &[&str]) -> Mission {
        let site = mission::kept_mission().map.sites[&name("lodge")].clone();
        let sites = bells.iter().enumerate();
        let sites = sites.map(|(n, bell)| (name(&format!("camp_{n:02}")), Site { alarm: Some(name(bell)), ..site.clone() }));
        mission.map.sites = sites.collect();
        mission
    }

    #[test]
    fn a_bell_is_one_sound_for_all_its_sites() {
        let points = [("barn", 1.0), ("mill", 2.0), ("well", 3.0)].map(|(at, x)| (name(at), point(x, None)));
        let mission = with_bells(on(points), &["well", "barn", "well"]);
        let tables = tables_of(&drawn(mission.clone())).expect("tables");
        let hangs = |row: u8| {
            let (point, kind) = tables.sound(SoundRow::new(row).expect("a row"))?;
            Some((point.position()[0], kind))
        };
        assert_eq!([0, 1, 2].map(hangs), [Some((3.0, SoundKind::Bell)), Some((1.0, SoundKind::Bell)), None]);
        let row_of = |at: &str| sound_of_bell(&mission.map, bots::at(&mission.map, &name(at)));
        assert_eq!(["well", "barn", "mill"].map(row_of), [SoundRow::new(0), SoundRow::new(1), None]);
    }

    #[test]
    fn bells_that_a_match_cannot_have_are_refused() {
        let points: Vec<String> = (0..=SOUNDS).map(|n| format!("p{n}")).collect();
        let with = |bells: &[String]| {
            let map = points.iter().map(|at| (name(at), point(1.0, None)));
            let bells: Vec<&str> = bells.iter().map(String::as_str).collect();
            tables_of(&drawn(with_bells(on(map), &bells)))
        };
        assert!(with(&points[1..]).is_ok());
        assert_eq!(with(&points), Err(Unfit::Bells(points.len())));
        assert_eq!(with(&["island".to_owned()]), Err(Unfit::Bell(name("island"))));
    }

    #[test]
    fn motions_that_a_match_has_no_room_for_are_refused() {
        let with = |count: usize| {
            let mut mission = on([(name("barn"), point(1.0, None))]);
            let mut halt = mission.shared.motions.gestures.values().next().expect("a gesture").clone();
            halt.clip = Some("man_free_gesture_stand_halt".to_owned());
            mission.shared.motions.gestures = (0..count).map(|n| (name(&format!("g{n}")), halt.clone())).collect();
            tables_of(&drawn(mission))
        };
        let most = usize::from(MOTIONS);
        let last = MotionRow::new(MOTIONS - 1).expect("a row");
        assert!(with(most).expect("tables").motion(last).is_some());
        assert_eq!(with(most + 1), Err(Unfit::Motions(most + 1)));
    }

    #[test]
    fn a_map_whose_points_cannot_be_told_is_refused() {
        let far = on([
            (name("barn"), point(1.0, None)),
            (name("island"), point(700.0, None)),
        ]);
        assert_eq!(tables_of(&drawn(far)), Err(Unfit::TooFar(name("island"))));
        let numbered =
            |count: usize| on((0..count).map(|n| (name(&format!("p{n}")), point(1.0, None))));
        for count in [0, 1025] {
            assert_eq!(tables_of(&drawn(numbered(count))), Err(Unfit::Points(count)));
        }
        assert!(tables_of(&drawn(numbered(1024))).is_ok());
    }
}

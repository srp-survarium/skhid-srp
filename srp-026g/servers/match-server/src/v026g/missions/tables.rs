//! The tables of a mission's match: what a life's two numbers mean to its games ([`mission_rule::tables`]).
//!
//! The rows are a contract between the server, which commands lives by them, and whoever reads a recording:
//! - the first rows are the players': a run for each respawn group of the map's file, one row for each player whom the
//!   mission takes, the group where the mission starts first, as the rule begins the players at the first row;
//! - a point of the mission's map is the row, after the players', of its place among the map's points in the order of
//!   their names;
//! - a character is an outfit, a side and a name that a place of the match can have at some time: by side, then name, then
//!   outfit ([`Wardrobe::roles`]). The names over the heads are the rows of a table of their own, in the order in which
//!   the characters first go by them;
//! - a trap is one place of a trap of the mission: the traps in the order of their names, and each one's places as its file
//!   has them;
//! - a sound is the bell of a site, in the order of the sites' names, one that several sites have once; after the
//!   bells, each sound that a step plays at a point, in the order of the points' names and the sounds';
//! - a blast is a point at which a step sets one off with what it does there, in the order of the points' names
//!   and then of the harm;
//! - a motion is one of the mission's shared ones that the game has clips for ([`super::motions`]);
//! - a row of scenery is a find or a target that has a model ([`super::scenery`]), or after them a lamp, a fire or a
//!   smoke ([`super::effects`]).

use std::collections::BTreeSet;
use std::fmt;

use mapdata::Vec3;

use mission::bodies::{Role, Wardrobe};
use mission::cast::Man;
use mission::map::{Doorway, Leaf, Map, Point as MapPoint, Position};
use mission::story::{BlastHarm, Deed, Step};
use mission::words;
use mission::{Degrees, Drawn, Language, Mission, Name};
use mission_rule::tables::{Character, Kit, Point, Trap};
use mission_rule::{LIGHTS, LightIndex, LightRow, SHOTS};
use mission_rule::{
    BLASTS, Blast, BlastRow, CharacterRow, DOORS, Door, Harm, LeafModel, Life, MOTIONS, NameRow, Places, PointRow, SCENERY, SOUNDS, ShownName, Side, Sides,
    Sound, SoundKind, SoundRow, Swing, TRAPS, Tables, TrapRow,
};
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::{bots, effects, motions, scenery};

/// What a man of this shown name goes by, as the mission's files write it. None: a game cannot keep it.
fn name_of(mission: &Mission, shown_name: &Name) -> Option<ShownName> {
    // Nothing is counted when a man gets his name, and no name has a number.
    ShownName::new(&mission.shared.shown_names[shown_name].shown.forms(|_| String::new()).concat())
}

/// The names that these characters go by, each once, and the characters, each naming its row.
fn characters_of(mission: &Mission, roles: impl IntoIterator<Item = Role>) -> Result<(Vec<ShownName>, Vec<Character>), Unfit> {
    let (mut names, mut characters) = (Vec::new(), Vec::new());
    for Role { side, shown_name, outfit } in roles {
        let name = name_of(mission, &shown_name).ok_or_else(|| Unfit::Name(shown_name.clone()))?;
        let row = names.iter().position(|&one| one == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        let name = u8::try_from(row).ok().and_then(NameRow::new);
        let kit = Kit::ALL.get(outfit).copied();
        let character = Some(Character {
            kit: kit.expect("a body has no more outfits than a place has kits"),
            side: Side::new(side).expect("a mission has no more sides than its rule"),
            name: name.ok_or(Unfit::Characters(names.len()))?,
        });
        // Two men whose names read alike are one character.
        characters.extend(character.filter(|character| !characters.contains(character)));
    }
    Ok((names, characters))
}

/// The tables as the players of this language read them: the same rows, each name as the mission's translation has it.
/// None: no name of the match reads differently.
pub fn tables_in(mission: &Mission, tables: &Tables, language: Language) -> Option<Tables> {
    let lines = mission.translations.get(&language)?;
    let translations: Vec<(ShownName, ShownName)> = mission
        .shared
        .shown_names
        .iter()
        .filter_map(|(id, name)| {
            let translated = lines.get(name.shown.written())?.forms(|_| String::new()).concat();
            Some((name_of(mission, id)?, ShownName::new(&translated)?))
        })
        .collect();
    let read = |written: ShownName| translations.iter().find(|(from, _)| *from == written).map_or(written, |&(_, to)| to);
    let written: Vec<ShownName> = tables.names().collect();
    let theirs: Vec<ShownName> = written.iter().copied().map(read).collect();
    (theirs != written).then(|| tables.clone().with_names(&theirs).expect("as many names as before"))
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
    /// A step plays a sound that no game knows, or at a point that the map has not.
    Sound(Name),
    /// More bells and sounds of steps than a match has sounds.
    Sounds(usize),
    /// A step sets off a blast at a point that the map has not.
    Blast(Name),
    /// A step sets off at a point a blast whose range or damage no table keeps.
    Harm(Name),
    /// More blasts, each a point with one harm, than a match has.
    Blasts(usize),
    /// More motions than a match's table has room for.
    Motions(usize),
    /// A short scene with a shot that no match can show.
    Shot(Name),
    /// More shots than a match's table has room for.
    Shots(usize),
    /// A light whose values the match's rows cannot hold.
    Light(Name),
    /// More lights than a match has rows for.
    Lights(usize),
    /// A find that lies at a point that the map has not, or whose model no game can show.
    Find(Name),
    /// More finds with a model than a match's table has rows for.
    Finds(usize),
    /// More kinds of man than a match's table of characters, or of names, has room for.
    Characters(usize),
    /// A name over a head that a game cannot keep.
    Name(Name),
    /// A target's model that the game has not, or one at a point that the map has not.
    Model(Name),
    /// A lamp, a fire or a smoke at a point that the map has not.
    Effect(Name),
    /// More shown things than a match's table has room for, in all or of those that fire hurts.
    Scenery(usize),
    /// Its point has no leaf of the map in reach, or the leaf is one that no game can be told.
    Door(Name),
    /// A leaf of the map, by its number in the order of the files, is one that no game can be told.
    Leaf(usize),
    /// More doors than a match has.
    Doors(usize),
}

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

/// How many rows the players' runs take, behind which the map's points begin.
fn player_rows(mission: &Mission) -> usize {
    runs(mission).count() * run_rows(mission)
}

/// The first row of this respawn group's run.
pub(crate) fn run_of(mission: &Mission, group: &Name) -> Option<PointRow> {
    let run = runs(mission).position(|(name, _)| name == group)?;
    PointRow::new(u16::try_from(run * run_rows(mission)).ok()?)
}

/// The tables of a match that plays the mission so, with its bodies dealt as `wardrobe` has them, which has no bodies
/// yet: which of its places they are is each match's own. A trap can lie at a point that is drawn for the match.
pub fn tables_of(mission: &Drawn, wardrobe: &Wardrobe) -> Result<Tables, Unfit> {
    // A group with fewer points than the mission has players gives one point to several of them.
    let players = runs(mission).flat_map(|(_, points)| points.iter().cycle().take(run_rows(mission)));
    let players = players.map(|name| (name, &mission.map.points[name]));
    let points = players
        .chain(&mission.map.points)
        .map(|(name, point)| told(point).ok_or_else(|| Unfit::TooFar(name.clone())));
    // The short scenes' camera points stand behind the map's points ([`camera_row_at`]).
    let cameras = mission.map.cameras.iter().map(|(name, camera)| {
        let position = [camera.position.x, camera.position.y, camera.position.z].map(|metres| metres as f32);
        Point::at(position, 0.0).ok_or_else(|| Unfit::TooFar(name.clone()))
    });
    let points = points.chain(cameras).collect::<Result<Vec<Point>, Unfit>>()?;
    let (names, characters) = characters_of(mission, wardrobe.roles(&mission.cast))?;
    if characters.len() > CharacterRow::COUNT {
        return Err(Unfit::Characters(characters.len()));
    }
    let traps = traps_of(mission)?;
    let tables = Tables::of(Places::default(), &points, &characters, &traps).ok_or(Unfit::Points(points.len()))?;
    let mut tables = tables.with_names(&names).ok_or(Unfit::Characters(names.len()))?;
    if !mission.map.respawn_groups.is_empty() {
        let rows = u8::try_from(run_rows(mission)).ok().and_then(|rows| tables.with_player_rows(rows));
        tables = rows.ok_or(Unfit::Points(points.len()))?;
    }
    let bells = bells(&mission.map);
    let sound = |bell: &&Name| {
        let point = row_at(mission, bell).ok_or_else(|| Unfit::Bell((*bell).clone()))?;
        Ok(Sound { point, kind: SoundKind::Bell })
    };
    let mut sounds = bells.iter().map(sound).collect::<Result<Vec<Sound>, Unfit>>()?;
    for (at, name) in step_sounds(mission) {
        let unfit = || Unfit::Sound(name.clone());
        let point = row_at(mission, at).ok_or_else(unfit)?;
        let kind = SoundKind::named(name.as_str()).ok_or_else(unfit)?;
        sounds.push(Sound { point, kind });
    }
    let tables = tables.with_sounds(&sounds).ok_or(Unfit::Sounds(sounds.len()))?;
    let blast = |&(at, harm): &(&Name, BlastHarm)| {
        let point = row_at(mission, at).ok_or_else(|| Unfit::Blast(at.clone()))?;
        let harm = match harm {
            BlastHarm::Harmless => Harm::Harmless,
            BlastHarm::Hurts { range, damage } => Harm::hurts(range.0, damage).ok_or_else(|| Unfit::Harm(at.clone()))?,
        };
        Ok(Blast { point, harm })
    };
    let blasts = step_blasts(mission).iter().map(blast).collect::<Result<Vec<Blast>, Unfit>>()?;
    let tables = tables.with_blasts(&blasts).ok_or(Unfit::Blasts(blasts.len()))?;
    let lying = scenery::rows_of(mission)?.into_iter().map(|(_, row)| row);
    let targets = scenery::target_rows(mission)?;
    let shown: Vec<_> = lying.chain(targets).chain(effects::effect_rows(mission)?).collect();
    let tables = tables.with_scenery(&shown).ok_or(Unfit::Scenery(shown.len()))?;
    let doors = doors_of(mission)?;
    let tables = tables.with_doors(&doors).ok_or(Unfit::Doors(doors.len()))?;
    let motions = motions::rows_of(mission);
    let tables = tables.with_motions(&motions).ok_or(Unfit::Motions(motions.len()))?;
    let first_camera = player_rows(mission) + mission.map.points.len();
    let of_point = |name: &Name| row_at(mission, name);
    let shots = mission_shots::rows_of(&mission.map, &mission.doors, of_point, first_camera, &mission.cutscenes)
        .map_err(|name| Unfit::Shot(name.clone()))?;
    let tables = tables.with_shots(&shots).ok_or(Unfit::Shots(shots.len()))?;
    let lights = light_rows(mission)?;
    tables.with_lights(&lights).ok_or(Unfit::Lights(lights.len()))
}

/// The lights of the mission's sky in the order of their rows: the one it begins with first, none for a mission that
/// names none.
fn light_names(mission: &Mission) -> impl Iterator<Item = &Name> {
    let first = mission.head.light.as_ref();
    let others = first.map(|first| mission.shared.lights.keys().filter(move |name| *name != first));
    first.into_iter().chain(others.into_iter().flatten())
}

/// The row of the tables that this light is.
pub(crate) fn light_of_step(mission: &Mission, name: &Name) -> Option<LightIndex> {
    let row = light_names(mission).position(|one| one == name)?;
    LightIndex::new(u8::try_from(row).ok()?)
}

fn light_rows(mission: &Mission) -> Result<Vec<LightRow>, Unfit> {
    let row = |name: &Name| {
        let light = mission.shared.lights.get(name)?;
        let mut values = light.values();
        values.try_fold(LightRow::default(), |row, (knob, value)| row.with(LightRow::knob(knob)?, value as f32))
    };
    light_names(mission).map(|name| row(name).ok_or_else(|| Unfit::Light(name.clone()))).collect()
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

/// The points and names of the sounds that steps play, each once, in the order of their rows.
fn step_sounds(mission: &Mission) -> BTreeSet<(&Name, &Name)> {
    let mut sounds = BTreeSet::new();
    mission.every_step(|step| {
        if let Step::Deed(Deed::Sound { name, at } | Deed::SoundOff { name, at }) = step {
            sounds.insert((at, name));
        }
    });
    sounds
}

/// The row of the sound that a step plays so.
pub(crate) fn sound_of_step(mission: &Mission, at: &Name, name: &Name) -> Option<SoundRow> {
    let row = step_sounds(mission).iter().position(|&one| one == (at, name))?;
    SoundRow::new(u8::try_from(bells(&mission.map).len() + row).ok()?)
}

/// The points and harms of the blasts that steps set off, each once, in the order of their rows.
fn step_blasts(mission: &Mission) -> BTreeSet<(&Name, BlastHarm)> {
    let mut blasts = BTreeSet::new();
    mission.every_step(|step| {
        if let Step::Deed(Deed::Blast { at, harm }) = step {
            blasts.insert((at, *harm));
        }
    });
    blasts
}

/// The row of the blast that a step sets off so.
pub(crate) fn blast_of_step(mission: &Mission, at: &Name, harm: BlastHarm) -> Option<BlastRow> {
    let row = step_blasts(mission).iter().position(|&one| one == (at, harm))?;
    BlastRow::new(u8::try_from(row).ok()?)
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
    PointRow::new(u16::try_from(player_rows(mission) + place).ok()?)
}

/// The row of the tables that this camera point of the map is: behind the map's points, in the order of their names.
#[cfg(test)]
pub(crate) fn camera_row_at(mission: &Mission, camera: &Name) -> Option<PointRow> {
    let place = mission.map.cameras.keys().position(|name| name == camera)?;
    let before = player_rows(mission) + mission.map.points.len();
    PointRow::new(u16::try_from(before + place).ok()?)
}

/// Why a match has no such life: its games could not begin it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoLife {
    /// The map's tables have no such point.
    UnknownPoint(Name),
    /// The place has no outfit of this number, so the games have made no body for it.
    NoOutfit(usize),
    /// The match's tables have no such man, of this side and name.
    UnknownCharacter { side: u8, shown_name: Name },
}

/// A life of `man` in the outfit of this number that begins at this point of the map, at the place with this profile.
pub fn life_at(
    mission: &Mission,
    tables: &Tables,
    point: &Name,
    man: &Man,
    outfit: usize,
    profile: &MatchProfile,
) -> Result<Life, NoLife> {
    let point = row_at(mission, point).ok_or_else(|| NoLife::UnknownPoint(point.clone()))?;
    let kit = Kit::ALL.into_iter().nth(outfit).filter(|_| profile.loaded_kit(outfit).is_some());
    let kit = kit.ok_or(NoLife::NoOutfit(outfit))?;
    let shown_name = &man.person.shown_name;
    let character = name_of(mission, shown_name)
        .and_then(|name| tables.name_row(name))
        .zip(Side::new(man.side))
        .and_then(|(name, side)| tables.row_of(Character { kit, side, name }));
    let character = character.ok_or_else(|| NoLife::UnknownCharacter { side: man.side, shown_name: shown_name.clone() })?;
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
            Unfit::Characters(count) => write!(
                f,
                "its bodies are {count} kinds of man by side, name and outfit, and a match tells {} apart",
                CharacterRow::COUNT
            ),
            Unfit::Name(name) => write!(f, "the name '{name}' does not fit into a game's name of a place"),
            Unfit::Sound(name) => {
                write!(f, "a step plays the sound '{name}', which no game plays, or at a point that its map has not")
            }
            Unfit::Sounds(count) => {
                write!(f, "its sites' bells and its steps' sounds are {count}, and a match has {SOUNDS} sounds")
            }
            Unfit::Blast(point) => write!(f, "a blast goes off at the point '{point}', which its map has not"),
            Unfit::Harm(point) => write!(f, "the blast at the point '{point}' has a range or a damage that no match can keep"),
            Unfit::Blasts(count) => write!(f, "its steps set off {count} blasts that differ in point or harm, and a match has {BLASTS}"),
            Unfit::Model(prop) => {
                write!(f, "the game has no model for the target's prop '{prop}', or its map not the point")
            }
            Unfit::Effect(name) => write!(f, "the effect '{name}' is at a point that its map has not"),
            Unfit::Scenery(count) => write!(f, "it has {count} shown things, more than a match has room for"),
            Unfit::Door(name) => write!(f, "the door '{name}' has no leaf of its map near its point, or one that no game can be told"),
            Unfit::Leaf(number) => write!(f, "leaf {number} of the map is one that no game can be told"),
            Unfit::Doors(count) => write!(f, "it has {count} doors, and a match has {DOORS}"),
            Unfit::Motions(count) => write!(
                f,
                "its shared motions are {count} with a clip of the game's, and a match has room for {MOTIONS}: take out those that \
                 no mission uses (shared/motions.kdl)"
            ),
            Unfit::Shot(name) => write!(f, "the short scene '{name}' has a shot that no match can show"),
            Unfit::Light(name) => write!(f, "the light '{name}' has a value that a match cannot be told"),
            Unfit::Lights(count) => write!(f, "it has {count} lights, and a match has room for {LIGHTS}"),
            Unfit::Shots(count) => write!(f, "its short scenes have {count} shots together, and a match has room for {SHOTS}"),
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
            NoLife::UnknownCharacter { side, shown_name } => {
                write!(f, "the match's tables have no man of the side {side} who goes by '{shown_name}' there")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::f32::consts::FRAC_PI_2;

    use mission::{Degrees, Metres, words};
    use mission::text::Translated;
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
        // What names the kept map's points goes with them.
        mission.traps.clear();
        mission.carried.clear();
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
        mission.map.leaves = vec![Leaf { hinge, shut: Degrees(90.0), open: Degrees(0.0), width: Metres(1.0), height: Metres(2.0), model: words::LeafModel::Pale }];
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
        let tables = tables(mission.clone()).expect("tables");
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

    fn wardrobe(mission: &Drawn) -> Wardrobe {
        Wardrobe::deal(&mission.cast, 19).expect("a body for everybody")
    }

    fn tables(mission: Mission) -> Result<Tables, Unfit> {
        let mission = drawn(mission);
        let wardrobe = wardrobe(&mission);
        tables_of(&mission, &wardrobe)
    }

    /// What the rows mean is written in the recordings of matches: another order would read them wrongly.
    #[test]
    fn the_points_are_in_the_order_of_their_names_and_the_characters_are_those_of_the_bodies() {
        let mission = on([
            (name("well"), point(3.0, None)),
            (name("barn"), point(1.0, Some(90.0))),
            (name("mill"), point(2.0, None)),
        ]);
        let tables = tables(mission.clone()).expect("tables");
        let point_at = |row: u16| tables.point(PointRow::new(row).expect("a row")).expect("a point").position()[0];
        assert_eq!([0, 1, 2].map(point_at), [1.0, 2.0, 3.0]);
        let characters = (0..=u8::MAX).map_while(|row| tables.character(CharacterRow::new(row)?));
        let told: BTreeSet<(u8, String, usize)> = characters
            .map(|him| {
                let name = tables.name(him.name).expect("a name");
                (him.side.get(), format!("{name:?}"), usize::from(him.kit.get()))
            })
            .collect();
        let mission = drawn(mission);
        let roles = wardrobe(&mission).roles(&mission.cast).into_iter().map(|role| {
            let name = name_of(&mission, &role.shown_name).expect("a name");
            (role.side, format!("{name:?}"), role.outfit)
        });
        assert_eq!(told, roles.collect());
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
        let mission = on([(name("barn"), point(1.0, None)), (name("mill"), point(2.0, None))]);
        let tables = tables(mission.clone()).expect("tables");
        let man = mission.cast.men()[0];
        let life = |at, outfit, kits| life_at(&mission, &tables, &name(at), &man, outfit, &profile(1, kits));
        assert!(life("mill", 0, &[KIT_USABLE]).is_ok());
        let no_point = NoLife::UnknownPoint(name("well"));
        assert_eq!(life("well", 0, &[KIT_USABLE]), Err(no_point));
        let second_kit_alone = [KIT_NOT_LOADED, KIT_USABLE];
        assert_eq!(life("mill", 0, &second_kit_alone), Err(NoLife::NoOutfit(0)));
        assert_eq!(life("mill", 2, &second_kit_alone), Err(NoLife::NoOutfit(2)));
        assert_eq!(life("mill", 3, &[KIT_USABLE; 4]), Err(NoLife::NoOutfit(3)), "no life can name it");
    }

    /// A place is in the team of the side that it was dressed on; the man who comes into it brings his own.
    #[test]
    fn a_life_is_of_its_mans_side_and_name_whatever_the_place_was_before() {
        let mission = on([(name("barn"), point(1.0, None)), (name("mill"), point(2.0, None))]);
        let tables = tables(mission.clone()).expect("tables");
        let mission = drawn(mission);
        let wardrobe = wardrobe(&mission);
        for (number, man) in mission.cast.men().iter().enumerate() {
            let outfit = 0;
            assert!(wardrobe.own(number).is_some());
            let other_side = profile(1, &[KIT_USABLE; 3]);
            let life = life_at(&mission, &tables, &name("mill"), man, outfit, &other_side).expect("a life");
            let (_, character) = tables.rows(life).expect("the rows of a life");
            assert_eq!(character.side.get(), man.side);
            assert_eq!(tables.name(character.name), name_of(&mission, &man.person.shown_name));
        }
    }

    #[test]
    fn the_names_are_read_in_each_players_language() {
        let mut mission = on([(name("barn"), point(1.0, None))]);
        let man = mission.cast.men()[0];
        let written = mission.shared.shown_names[&man.person.shown_name].shown.written().to_owned();
        let theirs = Translated::read("Вартовий").expect("a line");
        mission.translations.entry(Language::Ukrainian).or_default().insert(written, theirs);
        let tables = tables(mission.clone()).expect("tables");
        let read = tables_in(&mission, &tables, Language::Ukrainian).expect("a name reads differently");
        let life = life_at(&mission, &tables, &name("barn"), &man, 0, &profile(0, &[KIT_USABLE; 3])).expect("a life");
        let (_, him) = read.rows(life).expect("the same rows");
        assert_eq!(read.name(him.name), ShownName::new("Вартовий"));
        assert_eq!(tables_in(&mission, &tables, Language::German), None, "the mission has no German");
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
        let tables = tables(mission.clone()).expect("tables");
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
            tables(mission.clone())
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
        let tables = tables(mission.clone()).expect("tables");
        let hangs = |row: u8| {
            let (point, kind) = tables.sound(SoundRow::new(row).expect("a row"))?;
            Some((point.position()[0], kind))
        };
        assert_eq!([0, 1, 2].map(hangs), [Some((3.0, SoundKind::Bell)), Some((1.0, SoundKind::Bell)), None]);
        let row_of = |at: &str| sound_of_bell(&mission.map, bots::at(&mission.map, &name(at)));
        assert_eq!(["well", "barn", "mill"].map(row_of), [SoundRow::new(0), SoundRow::new(1), None]);
    }

    /// The mission's story with these steps in place of the first rule's.
    fn with_steps(mut mission: Mission, steps: Vec<Step>) -> Mission {
        mission.chapters.values_mut().for_each(|chapter| chapter.rules.clear());
        mission.stages.values_mut().for_each(|stage| stage.rules.truncate(1));
        mission.tracks.clear();
        mission.talks.clear();
        mission.encounters.clear();
        let mut steps = Some(steps);
        let rules = mission.stages.values_mut().flat_map(|stage| &mut stage.rules);
        rules.for_each(|rule| rule.steps = steps.take().unwrap_or_default());
        mission
    }

    fn plays(sound: &str, at: &str) -> Step {
        Step::Deed(Deed::Sound { name: name(sound), at: name(at) })
    }

    #[test]
    fn a_sound_that_steps_play_is_a_row_after_the_bells() {
        let points = [("barn", 1.0), ("mill", 2.0), ("well", 3.0)].map(|(at, x)| (name(at), point(x, None)));
        let steps = vec![plays("cable_cut", "well"), plays("cable_cut", "barn"), plays("cable_cut", "well")];
        let mission = with_steps(with_bells(on(points), &["mill"]), steps);
        let tables = tables(mission.clone()).expect("tables");
        let row = |row: u8| {
            let (point, kind) = tables.sound(SoundRow::new(row).expect("a row"))?;
            Some((point.position()[0], kind))
        };
        let cut = SoundKind::CableCut;
        let rows = [Some((2.0, SoundKind::Bell)), Some((1.0, cut)), Some((3.0, cut)), None];
        assert_eq!([0, 1, 2, 3].map(row), rows);
        let row_of = |at: &str| sound_of_step(&mission, &name(at), &name("cable_cut"));
        assert_eq!(["barn", "well", "mill"].map(row_of), [SoundRow::new(1), SoundRow::new(2), None]);
    }

    #[test]
    fn a_point_with_blasts_is_one_row() {
        let points = [("barn", 1.0), ("well", 3.0)].map(|(at, x)| (name(at), point(x, None)));
        let goes_off = |at: &str, harm| Step::Deed(Deed::Blast { at: name(at), harm });
        let steps = ["well", "barn", "well"].map(|at| goes_off(at, BlastHarm::Harmless));
        let mission = with_steps(on(points), steps.to_vec());
        let tables = tables(mission.clone()).expect("tables");
        let at = |row: u8| Some(tables.blast(BlastRow::new(row).expect("a row"))?.0.position()[0]);
        assert_eq!([0, 1, 2].map(at), [Some(1.0), Some(3.0), None]);
        let row_of = |at: &str| blast_of_step(&mission, &name(at), BlastHarm::Harmless);
        assert_eq!(["barn", "well"].map(row_of), [BlastRow::new(0), BlastRow::new(1)]);
    }

    #[test]
    fn a_blast_that_hurts_is_a_row_of_its_own_and_the_games_are_told_its_reach() {
        let points = [(name("barn"), point(1.0, None))];
        let hurts = BlastHarm::Hurts { range: Metres(7.5), damage: 130 };
        let goes_off = |harm| Step::Deed(Deed::Blast { at: name("barn"), harm });
        let mission = with_steps(on(points), [hurts, BlastHarm::Harmless, hurts].map(goes_off).to_vec());
        let tables = tables(mission.clone()).expect("tables");
        let harm_of = |harm| {
            let row = blast_of_step(&mission, &name("barn"), harm)?;
            Some((row.get(), tables.blast(row)?.1))
        };
        assert_eq!(harm_of(BlastHarm::Harmless), Some((0, Harm::Harmless)));
        assert_eq!(harm_of(hurts), Some((1, Harm::hurts(7.5, 130).expect("a harm"))));
    }

    #[test]
    fn every_noise_of_the_language_is_a_sound_that_a_man_makes() {
        use ::mission::words::{Noise, Word};
        for &(word, _) in Noise::ALL {
            assert!(SoundKind::named(word).is_some_and(SoundKind::is_of_a_man), "{word}");
        }
    }

    #[test]
    fn a_sound_that_no_game_plays_is_refused() {
        let mission = with_steps(on([(name("barn"), point(1.0, None))]), vec![plays("crow", "barn")]);
        assert_eq!(tables(mission), Err(Unfit::Sound(name("crow"))));
    }

    #[test]
    fn bells_that_a_match_cannot_have_are_refused() {
        let points: Vec<String> = (0..=SOUNDS).map(|n| format!("p{n}")).collect();
        let with = |bells: &[String]| {
            let map = points.iter().map(|at| (name(at), point(1.0, None)));
            let bells: Vec<&str> = bells.iter().map(String::as_str).collect();
            tables(with_bells(on(map), &bells))
        };
        assert!(with(&points[1..]).is_ok());
        assert_eq!(with(&points), Err(Unfit::Sounds(points.len())));
        assert_eq!(with(&["island".to_owned()]), Err(Unfit::Bell(name("island"))));
    }

    #[test]
    fn motions_that_a_match_has_no_room_for_are_refused() {
        let with = |count: usize| {
            let mut mission = on([(name("barn"), point(1.0, None))]);
            let mut halt = mission.shared.motions.gestures.values().next().expect("a gesture").clone();
            halt.clip = Some("man_free_gesture_stand_halt".to_owned());
            mission.shared.motions.gestures = (0..count).map(|n| (name(&format!("g{n}")), halt.clone())).collect();
            tables(mission)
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
        assert_eq!(tables(far), Err(Unfit::TooFar(name("island"))));
        let numbered =
            |count: usize| on((0..count).map(|n| (name(&format!("p{n}")), point(1.0, None))));
        for count in [0, 1025] {
            assert_eq!(tables(numbered(count)), Err(Unfit::Points(count)));
        }
        assert!(tables(numbered(1024)).is_ok());
    }
}

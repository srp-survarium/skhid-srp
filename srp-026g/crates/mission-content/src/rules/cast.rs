//! Whose side the players are on, and whether a match has bodies for its people and can tell who is in them.

use std::fmt;
use std::iter;

use mission::bodies::NoBody;
use mission::{Mission, Name};
use mission_rule::{CharacterRow, NAME_BYTES, ShownName, Side};

use super::Breach;
use super::draws::Draws;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Mention};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CastSlip {
    /// No side is the players' own.
    NoPlayers,
    /// The side at this line is theirs already.
    TwoForPlayers { first: u32 },
    /// The first side for which there is no room, of so many.
    TooManySides { side: Name, sides: usize },
    /// A template group has a person of its own: waves make its people.
    PeopleInTemplate { group: Name },
    /// A mix in a group that no wave draws from.
    MixOfNoTemplate { group: Name },
    /// A wave of a group that has no mix to draw its people from.
    WaveOfNoMix { group: Name },
    /// A wave whose group is an alias: a match's men are counted before anything is drawn.
    WaveOfAlias { alias: Name },
    /// A wave in a talk's line that can be said again, and the men of a wave are in the cast once.
    WaveSaidAgain,
    /// In a match of so many players at this level somebody never gets a body.
    NoBody { players: u8, level: Name, why: Box<NoBody> },
    /// A match of so many players at this level has more kinds of man in its bodies than its table of characters.
    TooManyCharacters { players: u8, level: Name, characters: usize },
    /// A name over a head that a game cannot keep, in one of the mission's languages.
    NameTooLong { name: String },
}

/// The first match that the mission offers in which somebody never gets a body, or whose bodies are too many kinds of
/// man to be told apart.
pub(crate) fn without_bodies(mission: &Mission) -> Option<CastSlip> {
    let humans = mission.head.humans;
    let players = (humans.least..=humans.most).filter_map(|players| u8::try_from(players).ok());
    let mut matches = players.flat_map(|players| mission.head.difficulties.iter().map(move |level| (players, level)));
    matches.find_map(|(players, level)| {
        let of_match = mission.clone().for_match(level, players).ok()?;
        let wardrobe = match of_match.wardrobe() {
            Ok(wardrobe) => wardrobe,
            Err(why) => return Some(CastSlip::NoBody { players, level: level.clone(), why: Box::new(why) }),
        };
        let characters = wardrobe.roles(&of_match.cast).len();
        (characters > CharacterRow::COUNT).then(|| CastSlip::TooManyCharacters { players, level: level.clone(), characters })
    })
}

/// The first name over a head, in any language of the mission, that does not fit into a game's name of a place.
pub(crate) fn name_too_long(mission: &Mission) -> Option<CastSlip> {
    let shown_names = mission.shared.shown_names.values().map(|name| &name.shown);
    let mut names = shown_names.flat_map(|shown| {
        // Nothing is counted when a man gets his name, and no name has a number.
        let translated = mission.translations.values().filter_map(|lines| lines.get(shown.written()));
        let translated = translated.map(|line| line.forms(|_| String::new()).concat());
        iter::once(shown.forms(|_| String::new()).concat()).chain(translated)
    });
    names.find(|name| ShownName::new(name).is_none()).map(|name| CastSlip::NameTooLong { name })
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let casts = sources.own_files();
    let casts = casts.filter(|file| file.checked.block() == "cast");
    let sides = casts.flat_map(|file| {
        let sides = file.checked.lines().all("side");
        sides.map(move |side| (file, side))
    });
    let sides: Vec<_> = sides.collect();
    if let Some((file, side)) = sides.get(usize::from(Side::COUNT)) {
        let slip = CastSlip::TooManySides {
            side: side.one("id"),
            sides: sides.len(),
        };
        faults.push(file.fault(side.node.line, Breach::Cast(slip)));
    }
    faults.extend(templates(sources));
    faults.extend(waves(sources));
    faults.extend(waves_said_again(sources));
    let mut first = None;
    for (file, side) in sides.iter().filter(|(_, side)| side.flag("with-players")) {
        let line = side.node.line;
        match first {
            Some(first) => {
                let slip = CastSlip::TwoForPlayers { first };
                faults.push(file.fault(line, Breach::Cast(slip)));
            }
            None => first = Some(line),
        }
    }
    if first.is_none() {
        let head = sources.head_file();
        let line = head.checked.lines().once("mission").node.line;
        faults.push(head.fault(line, Breach::Cast(CastSlip::NoPlayers)));
    }
    faults
}

/// A template group has a mix and no people; any other group has people and no mix.
fn templates(sources: &Sources) -> Vec<FileFault> {
    let slips = sources.groups().filter_map(|(file, group)| {
        let name: Name = group.one("id");
        let block = group.block();
        let has = |word| block.all(word).next().is_some();
        let slip = match group.flag("template") {
            true if has("character") || has("characters") => {
                CastSlip::PeopleInTemplate { group: name }
            }
            false if has("mix") => CastSlip::MixOfNoTemplate { group: name },
            true | false => return None,
        };
        Some(file.fault(group.node.line, Breach::Cast(slip)))
    });
    slips.collect()
}

/// Every group that a wave can stand for has a mix.
fn waves(sources: &Sources) -> Vec<FileFault> {
    let mixed: Vec<Name> = sources
        .groups()
        .filter(|(_, group)| group.flag("template") && group.block().all("mix").next().is_some())
        .map(|(_, group)| group.one("id"))
        .collect();
    let draws = Draws(&sources.head().variants);
    let mut faults = Vec::new();
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        for wave in lines.filter(|line| line.step() == Some(StepKind::Wave)) {
            let slip = of_the_group(wave, &mixed, draws);
            faults.extend(slip.map(|slip| file.fault(wave.node.line, Breach::Cast(slip))));
        }
    }
    faults
}

/// A wave names a group itself, and one that has a mix.
fn of_the_group(wave: Given, mixed: &[Name], draws: Draws) -> Option<CastSlip> {
    let Mention(word) = wave.one("g");
    let name = Name::new(&word)?;
    if draws.names(&word) != [word.as_str()].into() {
        return Some(CastSlip::WaveOfAlias { alias: name });
    }
    let has_mix = mixed.contains(&name);
    (!has_mix).then_some(CastSlip::WaveOfNoMix { group: name })
}

/// A talk says its greeting every time it opens, its parting and what it leaves when cut whenever that comes, and a
/// question with `repeat` as often as players ask it.
fn waves_said_again(sources: &Sources) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let files = sources.own_files();
    for file in files.filter(|file| file.checked.block() == "talk-file") {
        let talks = file
            .checked
            .lines()
            .every()
            .filter(|line| line.word() == "talk");
        let parts = talks.flat_map(|talk| talk.block().every());
        let parts = parts.filter(|line| {
            matches!(line.word(), "greet" | "leave" | "cleanup")
                || line.word() == "topic" && line.flag("repeat")
        });
        let steps = parts.flat_map(|line| line.block().deep());
        let waves = steps.filter(|line| line.step() == Some(StepKind::Wave));
        faults.extend(
            waves.map(|wave| file.fault(wave.node.line, Breach::Cast(CastSlip::WaveSaidAgain))),
        );
    }
    faults
}

impl fmt::Display for CastSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CastSlip::NoPlayers => f.write_str(
                "no side of the cast is the players' own: one of them needs with-players=#true",
            ),
            CastSlip::TwoForPlayers { first } => write!(
                f,
                "the players have a side already, at line {first}: only one can be their own"
            ),
            CastSlip::TooManySides { side, sides } => write!(
                f,
                "no room for the side '{side}': the cast has {sides}, and a mission has {} at the most, the players' own among them",
                Side::COUNT
            ),
            CastSlip::PeopleInTemplate { group } => write!(
                f,
                "the template group '{group}' has nobody of its own: waves make its people, from its mix"
            ),
            CastSlip::MixOfNoTemplate { group } => write!(
                f,
                "mix is the people of a template group, and '{group}' is none: it needs template=#true"
            ),
            CastSlip::WaveOfAlias { alias } => write!(
                f,
                "a wave names its group itself: '{alias}' is an alias, and how many men a match has stands before anything is drawn"
            ),
            CastSlip::NoBody { players, level, why } => {
                write!(f, "with {players} players at the level '{level}' {why}")
            }
            CastSlip::TooManyCharacters { players, level, characters } => write!(
                f,
                "with {players} players at the level '{level}' the bodies are {characters} kinds of man, by side, name and outfit, and a match tells {} apart",
                CharacterRow::COUNT
            ),
            CastSlip::NameTooLong { name } => write!(f, "the name '{name}' is longer than the {NAME_BYTES} bytes a game keeps"),
            CastSlip::WaveSaidAgain => f.write_str(
                "this part of a talk can be said again, and a wave comes once: its men are in the cast once",
            ),
            CastSlip::WaveOfNoMix { group } => write!(
                f,
                "a wave brings new people of a template group with a mix, and '{group}' has none"
            ),
        }
    }
}

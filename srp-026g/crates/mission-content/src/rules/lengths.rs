//! A short scene's `most=` against the time that it takes in each language. A shot gives way to a line that takes
//! longer to read, and `most=` does not.

use std::cmp::Reverse;
use std::fmt;
use std::time::Duration;

use mission::cutscene::Cutscene;
use mission::reading::reading_time;
use mission::{Language, Mission, Name, Seconds, Text};

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::shown_text::DIGITS;

/// A short scene that takes longer than it says it may.
#[derive(Clone, Debug, PartialEq)]
pub struct TooLongScene {
    /// None: in English.
    pub language: Option<Language>,
    pub takes: Duration,
    pub most: Seconds,
}

impl fmt::Display for TooLongScene {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let TooLongScene {
            language,
            takes,
            most,
        } = self;
        let in_language = language.map_or("en", Language::code);
        write!(
            f,
            "the scene takes {:.1} s in {in_language}, and its most= is {:.1} s: shorten its lines or its shots",
            takes.as_secs_f64(),
            most.0
        )
    }
}

/// Of each scene that passes its `most=`, the language in which it takes longest.
pub(crate) fn faults(sources: &Sources, mission: &Mission) -> Vec<FileFault> {
    let files = sources.files().iter();
    let mut faults = Vec::new();
    for file in files.filter(|file| file.checked.block() == "scene-file") {
        for row in file.checked.lines().any("cutscene") {
            let name: Name = row.one("id");
            if let Some(slip) = too_long(&mission.cutscenes[&name], mission) {
                faults.push(file.fault(row.node.line, Breach::SceneLength(slip)));
            }
        }
    }
    faults
}

fn too_long(cutscene: &Cutscene, mission: &Mission) -> Option<TooLongScene> {
    let languages = std::iter::once(None).chain(mission.translations.keys().copied().map(Some));
    let takes = |language| {
        (
            cutscene.length(&|line| read_for(mission, language, line)),
            language,
        )
    };
    // Of two that take as long the first is told: English before the tables.
    let (takes, language) = languages
        .map(takes)
        .min_by_key(|&(takes, _)| Reverse(takes))?;
    let most = cutscene.most;
    (takes > most.duration()).then_some(TooLongScene {
        language,
        takes,
        most,
    })
}

/// Of each scene that has players as actors: how long each of its forms lasts, in the language in which it takes
/// longest.
pub(crate) fn forms(mission: &Mission) -> Vec<String> {
    let actors_scenes = mission.cutscenes.iter().filter(|(_, cutscene)| cutscene.players > 0);
    let told = |(name, cutscene): (&Name, &Cutscene)| {
        let languages = || std::iter::once(None).chain(mission.translations.keys().copied().map(Some));
        let forms = cutscene.forms().map(|actors| {
            let takes = languages().map(|language| cutscene.length_with(actors, &|line| read_for(mission, language, line)));
            let shots = cutscene.shown(actors).len();
            let takes = takes.max().unwrap_or_default().as_secs_f64();
            format!("{takes:.1} s ({shots} shots) with {actors}")
        });
        let forms: Vec<String> = forms.collect();
        format!("the scene '{name}' lasts by its number of players: {}", forms.join(", "))
    };
    actors_scenes.map(told).collect()
}

/// How long a line stays for a player of this language: in the longest of its forms.
fn read_for(mission: &Mission, language: Option<Language>, line: &Text) -> Duration {
    let own =
        language.and_then(|language| mission.translations.get(&language)?.get(line.written()));
    let number = || DIGITS.to_owned();
    let forms = match own {
        Some(said) => said.forms(|_| number()),
        None => line.forms(|_| number()),
    };
    let longest = forms.iter().map(|words| reading_time(words)).max();
    Duration::from_secs(longest.unwrap_or_default())
}

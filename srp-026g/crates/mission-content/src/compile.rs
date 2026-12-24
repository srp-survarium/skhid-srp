//! From a mission's files to the mission as it is played.

#[cfg(test)]
mod tests;

use mission::Mission;

use crate::definitions::Definitions;
use crate::files::{FileFault, Sources};
use crate::{Fault, GameData, Unfit, cast, map, rules, shared, story, talk, trial};

/// The kinds of file whose lines are not compiled yet.
const NOT_YET: [&str; 6] = [
    "things",
    "remarks",
    "chapter-file",
    "track-file",
    "scene-file",
    "encounters",
];

/// The tables whose rows are not compiled yet. Each is told once.
const TABLES_NOT_YET: [&str; 2] = ["barks", "text"];

/// A mission that breaks a rule is not compiled. In one that keeps them all, what the language has and nothing
/// plays yet is told, each form where it stands.
pub fn compile(sources: &Sources, game: &dyn GameData) -> Result<Mission, Vec<FileFault>> {
    let breaches = rules::faults(sources, game);
    if !breaches.is_empty() {
        return Err(breaches);
    }
    let mut definitions = sources.definitions();
    let mission = Mission {
        sources: sources.hash().clone(),
        head: sources.head().clone(),
        shared: shared::read(&mut definitions),
        map: map::read(&mut definitions),
        cast: cast::read(&mut definitions),
        objectives: story::objectives(&mut definitions),
        stages: story::stages(&mut definitions),
        talks: talk::read(&mut definitions),
        trials: trial::read(&mut definitions),
    };
    for block in NOT_YET {
        definitions.files(block, |reader, lines| {
            for line in lines.every().filter(|line| line.word() != "format") {
                reader.not_yet(line);
            }
        });
    }
    for table in TABLES_NOT_YET {
        definitions.files(table, |reader, _| {
            reader.fault(Fault::new(1, Unfit::NotYet(format!("table {table}"))));
        });
    }
    levels_with_a_count(&mut definitions, &mission);
    definitions.finish()?;
    Ok(mission)
}

/// The levels that the mission offers and that ask for more or fewer men: the cast is the same at every level, so
/// they would be played with its own numbers.
fn levels_with_a_count(definitions: &mut Definitions, mission: &Mission) {
    let levels = mission.head.difficulties.iter();
    let levels: Vec<_> = levels
        .filter(|level| mission.shared.difficulties[level].count != 1.0)
        .collect();
    definitions.files("mission-file", |reader, lines| {
        let offered = lines.once("mission").block().once("difficulties");
        for level in &levels {
            let form = Unfit::NotYet(format!("enemies count= of the level {level}"));
            reader.fault(Fault::new(offered.node.line, form));
        }
    });
}

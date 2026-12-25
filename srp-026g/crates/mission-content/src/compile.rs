//! From a mission's files to the mission as it is played.

#[cfg(test)]
pub(crate) mod tests;

use mission::Mission;

use crate::files::{FileFault, Sources};
use crate::rules::Breach;
use crate::{
    GameData, ambush, cast, encounter, map, remarks, rules, shared, story, talk, things, translations,
    trial,
};

/// The kinds of file whose lines are not compiled yet.
const NOT_YET: [&str; 1] = ["scene-file"];

/// A mission that breaks a rule is not compiled. In one that keeps them all, what the language has and nothing
/// plays yet is told, each form where it stands.
pub fn compile(sources: &Sources, game: &dyn GameData) -> Result<Mission, Vec<FileFault>> {
    let breaches = rules::faults(sources, game);
    if !breaches.is_empty() {
        return Err(breaches);
    }
    let mut definitions = sources.definitions();
    let chapters = story::chapters(&mut definitions);
    // One walk over the lines of the things, which tells what of them is not built yet.
    let things::ThingsOf { carried, finds, levers } = things::things(&mut definitions);
    let mut mission = Mission {
        sources: sources.hash().clone(),
        head: sources.head().clone(),
        shared: shared::read(&mut definitions),
        map: map::read(&mut definitions),
        cast: cast::read(&mut definitions),
        carried,
        traps: things::traps(&mut definitions),
        targets: things::targets(&mut definitions),
        finds,
        levers,
        doors: things::doors(&mut definitions),
        objectives: story::objectives(&mut definitions),
        stages: story::stages(&mut definitions, &chapters),
        chapters,
        tracks: story::tracks(&mut definitions),
        talks: talk::read(&mut definitions),
        remarks: remarks::read(&mut definitions),
        encounters: encounter::read(&mut definitions),
        ambushes: ambush::read(&mut definitions),
        trials: trial::read(&mut definitions, &sources.head().difficulties[0]),
        translations: translations::read(&mut definitions),
    };
    mission.number_waves();
    for block in NOT_YET {
        definitions.files(block, |reader, lines| {
            for line in lines.every().filter(|line| line.word() != "format") {
                reader.not_yet(line);
            }
        });
    }
    definitions.finish()?;
    let breaches = rules::of_the_compiled(sources, &mission);
    if !breaches.is_empty() {
        return Err(breaches);
    }
    let doors = rules::doors_of_mission(&mission, sources);
    if !doors.is_empty() {
        return Err(doors);
    }
    match rules::without_bodies(&mission) {
        Some(slip) => {
            let head = sources.head_file();
            let line = head.checked.lines().once("mission").node.line;
            Err(vec![head.fault(line, Breach::Cast(slip))])
        }
        None => Ok(mission),
    }
}

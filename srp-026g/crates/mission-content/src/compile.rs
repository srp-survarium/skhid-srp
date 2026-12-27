//! From a mission's files to the mission as it is played.

#[cfg(test)]
pub(crate) mod tests;

use mission::Mission;

use crate::files::{FileFault, Sources};
use crate::rules::Breach;
use crate::{
    GameData, ambush, cast, cutscene, encounter, head, map, remarks, rules, scene, shared, story, talk, things,
    translations, trial,
};

/// A mission that breaks a rule is not compiled. In one that keeps them all, what the language has and nothing
/// plays yet is told, each form where it stands.
pub fn compile(sources: &Sources, game: &dyn GameData) -> Result<Mission, Vec<FileFault>> {
    let breaches = rules::faults(sources, game);
    if !breaches.is_empty() {
        return Err(breaches);
    }
    let mut definitions = sources.definitions();
    definitions.learn_speakers();
    let chapters = story::chapters(&mut definitions);
    // One walk over the lines of the things, which tells what of them is not built yet.
    let things::ThingsOf { carried, finds, levers } = things::things(&mut definitions);
    let mut cutscenes = cutscene::read(&mut definitions);
    cutscene::opens_talks(&mut cutscenes, &talk::staged(&mut definitions));
    let mut head = sources.head().clone();
    head.outcomes = head::outcomes(&mut definitions);
    let mut mission = Mission {
        sources: sources.hash().clone(),
        head,
        shared: shared::read(&mut definitions),
        map: map::read(&mut definitions),
        cast: cast::read(&mut definitions),
        carried,
        traps: things::traps(&mut definitions),
        targets: things::targets(&mut definitions),
        finds,
        levers,
        effects: things::effects(&mut definitions),
        doors: things::doors(&mut definitions),
        objectives: story::objectives(&mut definitions),
        stages: story::stages(&mut definitions, &chapters),
        chapters,
        tracks: story::tracks(&mut definitions),
        clocks: story::clocks(&mut definitions),
        talks: talk::read(&mut definitions),
        scenes: scene::read(&mut definitions),
        cutscenes,
        remarks: remarks::read(&mut definitions),
        encounters: encounter::read(&mut definitions),
        ambushes: ambush::read(&mut definitions),
        trials: trial::read(&mut definitions, &sources.head().difficulties[0]),
        translations: translations::read(&mut definitions),
    };
    mission.number_waves();
    definitions.finish()?;
    let overlong = rules::lengths(sources, &mission);
    if !overlong.is_empty() {
        return Err(overlong);
    }
    let breaches = rules::of_the_compiled(sources, &mission);
    if !breaches.is_empty() {
        return Err(breaches);
    }
    let doors = rules::doors_of_mission(&mission, sources);
    if !doors.is_empty() {
        return Err(doors);
    }
    let bodies = rules::without_bodies(&mission).map(Breach::Cast);
    match bodies.or_else(|| rules::teleport_slip(&mission).map(Breach::Teleport)) {
        Some(breach) => {
            let head = sources.head_file();
            let line = head.checked.lines().once("mission").node.line;
            Err(vec![head.fault(line, breach)])
        }
        None => Ok(mission),
    }
}

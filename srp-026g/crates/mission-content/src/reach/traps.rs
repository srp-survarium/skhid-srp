//! The ways that stay open with the traps laid. A friend who is told of a trap walks on no floor near it, and in a narrow place that
//! can shut his way.

use std::collections::BTreeSet;

use mission::Name;
use mission::map::Position;

use super::legs::{Leg, legs, place};
use super::{Floors, Gait, Unreached, lines, points, stands_for};
use crate::files::{FileFault, Sources};
use crate::map::position;
use crate::read::Given;
use crate::things::spared;
use crate::walks::{ordered, walks};

pub(super) fn faults(sources: &Sources, floors: &dyn Floors) -> Vec<FileFault> {
    let mut told = BTreeSet::new();
    let mut faults = Vec::new();
    for walk in walks(sources) {
        let shut = shut_for(sources, &walk.who);
        if shut.is_empty() {
            continue;
        }
        for Leg { file, line, route, from, to } in legs(sources) {
            if route != walk.route {
                continue;
            }
            let [starts, ends] = [&from, &to].map(|point| place(sources, point));
            let is_open = |shut: &[Position]| floors.way(starts, ends, Gait::Foot, shut).is_some();
            if !told.contains(&(from.clone(), to.clone())) && is_open(&[]) && !is_open(&shut) {
                told.insert((from.clone(), to.clone()));
                faults.push(file.fault(line, Unreached::TrapShutsWay { who: walk.who.clone(), from, to }));
            }
        }
    }
    faults
}

/// Where the traps lie that one of those whom the name means knows and is not spared by.
fn shut_for(sources: &Sources, who: &str) -> Vec<Position> {
    let men: BTreeSet<Name> = ordered(sources, who).filter(|man| man.word() == "character").map(|man| man.one("id")).collect();
    let traps = sources.lines_of("things", "trap").map(|(_, trap)| trap);
    let known = traps.filter(|&trap| {
        let told: Vec<Name> = trap.at_most_one("told").unwrap_or_default();
        told.iter().any(|man| men.contains(man) && !is_spared(sources, trap, man))
    });
    let places = known.flat_map(|trap| trap.one::<Vec<Name>>("at"));
    let places: BTreeSet<Name> = places.flat_map(|name| stands_for(sources.head(), name)).collect();
    let lines = points(sources).filter(|(_, line)| places.contains(&line.one("id")));
    lines.map(|(_, line)| position(line)).collect()
}

fn is_spared(sources: &Sources, trap: Given, man: &Name) -> bool {
    let is_man = |line: Given| line.word() == "character" && line.one::<Name>("id") == *man;
    let mut groups = sources.groups().map(|(_, group)| group);
    let side = groups.find(|group| group.block().any("character").any(is_man)).map(|group| group.one::<Name>("side"));
    side.is_some_and(|side| spared(trap).contains(&side))
}

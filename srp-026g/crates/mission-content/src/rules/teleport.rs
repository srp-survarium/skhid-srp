//! `teleport`: whoever it moves has a point of his own, apart from the others'; and a move that a player may see is told of.

use std::fmt;

use mission::story::{Deed, Step};
use mission::words::Cut;
use mission::{Mission, Name, Who};

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Lines};

/// Two people whose points are nearer than this on the ground stand in each other.
const APART_M: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TeleportSlip {
    /// A step names fewer points than the people it may move.
    TooFew { points: Vec<Name>, people: usize },
    /// Two of a step's points are one place.
    OnePlace { one: Name, other: Name },
    /// A warning: outside a short scene's black.
    MayBeSeen,
}

/// The first `teleport` of the mission whose people have not a point each.
pub(crate) fn slip(mission: &Mission) -> Option<TeleportSlip> {
    let mut slip = None;
    mission.every_step(|step| {
        if let Step::Deed(Deed::Teleport { who, at, black: _ }) = step
            && slip.is_none()
        {
            slip = few(mission, who, at).or_else(|| one_place(mission, at));
        }
    });
    slip
}

/// So many as `who` can be, in the largest match that the mission offers.
fn people(mission: &Mission, who: &Who) -> usize {
    let humans = mission.head.humans;
    if *who == Who::Humans {
        return usize::try_from(humans.most).unwrap_or(0);
    }
    let players = u8::try_from(humans.most).unwrap_or(1);
    let matches = mission.head.difficulties.iter().filter_map(|level| mission.clone().for_match(level, players).ok());
    let men = matches.map(|of_match| of_match.cast.of(who).len()).max();
    men.unwrap_or_else(|| mission.cast.of(who).len())
}

fn few(mission: &Mission, who: &Who, at: &[Name]) -> Option<TeleportSlip> {
    let people = people(mission, who);
    (at.len() < people).then(|| TeleportSlip::TooFew { points: at.to_vec(), people })
}

fn one_place(mission: &Mission, at: &[Name]) -> Option<TeleportSlip> {
    let place = |name: &Name| mission.map.points.get(name).map(|point| point.position);
    let near = |one: &Name, other: &Name| {
        let both = place(one).zip(place(other));
        both.is_some_and(|(a, b)| (a.x - b.x).hypot(a.z - b.z) < APART_M && (a.y - b.y).abs() < 2.0)
    };
    at.iter().enumerate().find_map(|(first, one)| {
        let other = at[first + 1..].iter().find(|other| near(one, other))?;
        Some(TeleportSlip::OnePlace { one: one.clone(), other: other.clone() })
    })
}

/// The lines of a short scene's shots that are done while the picture is black: those of a shot that comes out of black, before
/// the first that takes time.
fn in_black(cutscene: Given) -> Vec<u32> {
    let shots = cutscene.block().every().filter(|line| line.word() == "shot");
    let takes_time = |line: &Given| matches!(line.step(), Some(StepKind::Say | StepKind::Wait | StepKind::Go | StepKind::Do));
    let black = shots.enumerate().filter(|(place, shot)| *place == 0 || shot.at_most_one::<Cut>("through") == Some(Cut::Black));
    black.flat_map(|(_, shot)| shot.block().every().take_while(|line| !takes_time(line)).map(|line| line.node.line)).collect()
}

pub(super) fn warnings(sources: &Sources) -> Vec<FileFault> {
    let mut warnings = Vec::new();
    for file in sources.own_files() {
        let lines: Lines = file.checked.lines();
        let unseen: Vec<u32> = lines.every().filter(|line| line.word() == "cutscene").flat_map(in_black).collect();
        let teleports = lines.deep().into_iter().filter(|line| line.step() == Some(StepKind::Teleport));
        let seen = teleports.filter(|line| !unseen.contains(&line.node.line));
        warnings.extend(seen.map(|line| file.fault(line.node.line, Breach::Teleport(TeleportSlip::MayBeSeen))));
    }
    warnings
}

impl fmt::Display for TeleportSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TeleportSlip::TooFew { points, people } => {
                let points: Vec<String> = points.iter().map(ToString::to_string).collect();
                write!(f, "teleport at=\"{}\" moves up to {people}: each needs a point of his own", points.join(" "))
            }
            TeleportSlip::OnePlace { one, other } => {
                write!(f, "teleport sets two people down at '{one}' and '{other}', which are one place: {APART_M} m apart or more")
            }
            TeleportSlip::MayBeSeen => {
                f.write_str("players may see somebody vanish or appear: this teleport is not in a short scene's black")
            }
        }
    }
}

#[cfg(test)]
mod tests;

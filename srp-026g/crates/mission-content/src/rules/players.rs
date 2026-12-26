//! A short scene's actors (`players most=`): where their names may stand, what can be told of them, and that every
//! shot can be shown with some number of them.

use std::fmt;

use mission::cutscene::{Cutscene, players_in_mission, players_in_step};
use mission::story::{Deed, Step};
use mission::{Mission, Name, Who};

use super::Breach;
use crate::files::{FileFault, Sources};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerSlip {
    /// A player's name outside the shots and the `after` of a scene that has so many actors.
    NoSuchActor { number: u8, has: u8 },
    /// Outside every scene's steps: a rule, a talk, a scene in the world, captions.
    OutsideAScene,
    /// A step that a player cannot be told.
    NotForAPlayer,
    /// With no number of its actors does the scene show the shot.
    NobodyFills,
    /// With so many actors the scene has no shot at all.
    NoShot { actors: u8 },
    /// `far-return` in a scene with no `mark` to measure from.
    FarFromNothing,
}

pub(super) fn faults(sources: &Sources, mission: &Mission) -> Vec<FileFault> {
    let mut faults = Vec::new();
    let mut in_scenes = 0;
    let files = sources.files().iter();
    for file in files.filter(|file| file.checked.block() == "scene-file") {
        for row in file.checked.lines().any("cutscene") {
            let name: Name = row.one("id");
            let cutscene = &mission.cutscenes[&name];
            if cutscene.far_return.is_some() && cutscene.mark.is_none() {
                faults.push(file.fault(row.node.line, Breach::Player(PlayerSlip::FarFromNothing)));
            }
            // A topic's shot stands in its talk's file: a slip in one is told at its scene.
            let shots: Vec<u32> = row.block().all("shot").map(|shot| shot.node.line).collect();
            for (line, slip) in of_scene(cutscene) {
                let line = line.and_then(|place| shots.get(place).copied()).unwrap_or(row.node.line);
                faults.push(file.fault(line, Breach::Player(slip)));
            }
            if cutscene.players > 0 {
                let after = cutscene.after.iter().map(named);
                let shots = cutscene.filmed().map(|shot| {
                    let camera = usize::from(shot.player_of_camera() > 0);
                    camera + shot.steps.iter().map(named).sum::<usize>()
                });
                in_scenes += after.chain(shots).sum::<usize>();
            }
        }
    }
    let mut everywhere = 0;
    players_in_mission(mission, |_| everywhere += 1);
    if everywhere > in_scenes && faults.is_empty() {
        let head = sources.head_file();
        let line = head.checked.lines().once("mission").node.line;
        faults.push(head.fault(line, Breach::Player(PlayerSlip::OutsideAScene)));
    }
    faults
}

/// How often players are named in the step.
fn named(step: &Step) -> usize {
    let mut named = 0;
    players_in_step(step, |_| named += 1);
    named
}

/// The scene's slips, each with the shot's place where it is one shot's.
fn of_scene(cutscene: &Cutscene) -> Vec<(Option<usize>, PlayerSlip)> {
    let mut slips = Vec::new();
    if cutscene.players == 0 {
        return slips;
    }
    for (place, shot) in cutscene.filmed().enumerate() {
        let mut highest = shot.player_of_camera();
        shot.steps.iter().for_each(|step| players_in_step(step, |number| highest = highest.max(number)));
        if highest > cutscene.players {
            slips.push((Some(place), PlayerSlip::NoSuchActor { number: highest, has: cutscene.players }));
        } else if !cutscene.forms().any(|actors| shot.is_shown_with(actors)) {
            slips.push((Some(place), PlayerSlip::NobodyFills));
        }
        if !shot.steps.iter().all(may_stand) {
            slips.push((Some(place), PlayerSlip::NotForAPlayer));
        }
    }
    if !cutscene.after.iter().all(may_stand) {
        slips.push((None, PlayerSlip::NotForAPlayer));
    }
    let empty = cutscene.forms().find(|&actors| cutscene.shown(actors).is_empty());
    slips.extend(empty.map(|actors| (None, PlayerSlip::NoShot { actors })));
    slips
}

/// Whether every step among these that names a player is one that he can be told.
fn may_stand(step: &Step) -> bool {
    match step {
        Step::Sequence(steps) | Step::Beside { after: _, steps } => steps.iter().all(may_stand),
        Step::If { only_if: _, then, otherwise } => then.iter().chain(otherwise).all(may_stand),
        Step::Go { on_timeout, .. } => on_timeout.iter().all(may_stand),
        Step::Deed(Deed::Say { speaker: _, line: _, gesture: _, shares }) => {
            shares.iter().all(|share| share.steps.iter().all(may_stand))
        }
        Step::Deed(
            Deed::Teleport { who: Who::Character(_), .. }
            | Deed::Go { .. }
            | Deed::Face { .. }
            | Deed::Act { .. }
            | Deed::Gesture { .. }
            | Deed::Pose { .. }
            | Deed::Pair(_),
        ) => true,
        step => named(step) == 0,
    }
}

impl fmt::Display for PlayerSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlayerSlip::NoSuchActor { number, has } => {
                write!(f, "player_{number} is named, and the scene has 'players most={has}'")
            }
            PlayerSlip::OutsideAScene => f.write_str(
                "player_1 to player_3 are the actors of a short scene that says 'players most=': they stand only in its shots and its 'after'",
            ),
            PlayerSlip::NotForAPlayer => f.write_str(
                "a player can be told only to 'teleport', 'go', 'face', 'act', 'gesture', 'pose' and take part in a 'pair'",
            ),
            PlayerSlip::NobodyFills => {
                f.write_str("no number of players shows this shot: its 'players-from', 'players-to' and the players that its camera names rule each other out")
            }
            PlayerSlip::FarFromNothing => f.write_str("'far-return' is measured from the scene's 'mark', which it has not"),
            PlayerSlip::NoShot { actors } => write!(f, "with {actors} players the scene has no shot"),
        }
    }
}

#[cfg(test)]
mod tests;

//! The players who are actors of a short scene: `player_1` to `player_3` in its file, as many of them as stand there
//! when it begins. Each form of a scene, one for each number of them, is the same file with the rest left out: a shot,
//! a motion or a step of one who is not there takes no time.

use std::ops::RangeInclusive;

use super::{Cutscene, Eye, Shot};
use crate::names::{Asks, NameKind};
use crate::story::{Deed, Step};
use crate::{Mission, Name, Spot};

/// So many actors can a scene have.
pub const MOST_ACTORS: u8 = 3;

const PREFIX: &str = "player_";

/// The name by which the file of a scene calls the actor of this number, from 1.
pub fn player_name(number: u8) -> Name {
    Name::new(&format!("{PREFIX}{number}")).unwrap_or_else(|| unreachable!("a word of small letters and digits"))
}

/// The number of the actor who goes by this name; None for anyone else's.
pub fn player_number(name: &Name) -> Option<u8> {
    let number = name.as_str().strip_prefix(PREFIX)?;
    (1..=MOST_ACTORS).find(|one| number == one.to_string())
}

/// Calls `each` with the number of every actor who is named in this step, as often as he is.
pub fn players_in_step(step: &Step, each: impl FnMut(u8)) {
    players_named(step, each);
}

/// The same of all of a shot: its camera, what it keeps sharp or lights, and its steps.
pub fn players_in_shot(shot: &Shot, each: impl FnMut(u8)) {
    players_named(shot, each);
}

/// The same of the whole mission.
pub fn players_in_mission(mission: &Mission, each: impl FnMut(u8)) {
    players_named(mission, each);
}

fn players_named<T: Asks + Clone>(what: &T, mut each: impl FnMut(u8)) {
    what.clone().asks(&mut |kind, name| {
        if kind == NameKind::Character
            && let Some(number) = player_number(name)
        {
            each(number);
        }
    });
}

fn highest_named<T: Asks + Clone>(what: &T) -> u8 {
    let mut highest = 0;
    players_named(what, |number| highest = highest.max(number));
    highest
}

impl Cutscene {
    /// The numbers of actors with which it can be shown: from 1 to all it has, or 0 for a scene that has none.
    pub fn forms(&self) -> RangeInclusive<u8> {
        self.players.min(1)..=self.players
    }

    /// The shots of the form with `actors` of them, each with its place in the scene, and with the steps that its
    /// actors can do.
    pub fn shown(&self, actors: u8) -> Vec<(usize, Shot)> {
        let shots = self.shots.iter().enumerate().filter(|(_, shot)| shot.is_shown_with(actors));
        shots.map(|(place, shot)| (place, Shot { steps: of_actors(&shot.steps, actors), ..shot.clone() })).collect()
    }

    /// What is done in its last black with `actors` of them.
    pub fn after_with(&self, actors: u8) -> Vec<Step> {
        of_actors(&self.after, actors)
    }
}

impl Shot {
    /// The highest number of an actor by whom its camera is taken; 0: by none.
    pub fn player_of_camera(&self) -> u8 {
        let by = match &self.eye {
            Eye::With { who, .. } | Eye::Close(who) => player_number(who),
            Eye::Along(_) | Eye::OwnEyes => None,
        };
        let at = match &self.look {
            Some(Spot::Character(who)) => player_number(who),
            _ => None,
        };
        by.max(at).unwrap_or(0)
    }

    pub fn is_shown_with(&self, actors: u8) -> bool {
        let is_asked_for = self.with_players.is_none_or(|[from, to]| (from..=to).contains(&actors));
        is_asked_for && self.player_of_camera() <= actors
    }
}

/// These steps without those that name an actor who is not among the first `actors`.
fn of_actors(steps: &[Step], actors: u8) -> Vec<Step> {
    let kept = |steps: &[Step]| of_actors(steps, actors);
    let is_there = |step: &Step| highest_named(step) <= actors;
    let one = |step: &Step| match step {
        Step::Sequence(steps) => Some(Step::Sequence(kept(steps))),
        Step::Beside { after, steps } => Some(Step::Beside { after: *after, steps: kept(steps) }),
        Step::If { only_if, then, otherwise } => {
            Some(Step::If { only_if: only_if.clone(), then: kept(then), otherwise: kept(otherwise) })
        }
        Step::Go { who, to, pace, timeout, on_timeout } => {
            player_number(who).is_none_or(|number| number <= actors).then(|| Step::Go {
                who: who.clone(),
                to: to.clone(),
                pace: *pace,
                timeout: *timeout,
                on_timeout: kept(on_timeout),
            })
        }
        // A line stays, without what is done under it for one who is not there.
        Step::Deed(Deed::Say { speaker, line, gesture, shares, low }) => {
            let mut shares = shares.clone();
            for share in &mut shares {
                share.steps = kept(&share.steps);
            }
            let gesture = gesture.clone();
            Some(Step::Deed(Deed::Say { speaker: speaker.clone(), line: line.clone(), gesture, shares, low: *low }))
        }
        step => is_there(step).then(|| step.clone()),
    };
    steps.iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests;

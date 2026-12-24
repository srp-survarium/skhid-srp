//! A mission as a match plays it: its story, what its players do and what their panels show, taken on together.
//!
//! The match looks at itself ten times a second and hands over what it sees, the [`Scene`]. What it has to do for the
//! mission comes back, the [`Due`].

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use mission::story::{Deed, Happening};
use mission::{Drawn, Played};

use super::run::{End, Happened, NoStage, Note, Round, Run, Use, World};
use super::scenes::{Pick, Scenes};
use super::tell::{Around, Moment, Teller, Told, says_language};
use super::watch::{Sight, Watch, offered};

/// The match around the mission at one moment.
pub struct Scene<'a> {
    pub sight: Sight<'a>,
    pub world: &'a dyn World,
    pub around: &'a dyn Around,
}

/// What the match does for the mission now.
#[derive(Debug, Default, PartialEq)]
pub struct Due {
    /// What the story has others do, in this order.
    pub deeds: Vec<Deed>,
    /// What the panels are told, in this order.
    pub told: Vec<Told>,
    /// For the timeline of the match.
    pub noted: Vec<Note>,
    /// The mission has ended just now.
    pub end: Option<End>,
}

/// A mission that is being played.
pub struct InPlay {
    run: Run,
    watch: Watch,
    teller: Teller,
    scenes: Scenes,
}

impl InPlay {
    pub fn begin(mission: Arc<Drawn>, scene: &Scene) -> Result<(InPlay, Due), NoStage> {
        let (run, round) = Run::begin(mission, scene.world)?;
        let mut play = InPlay {
            run,
            watch: Watch::default(),
            teller: Teller::default(),
            scenes: Scenes::default(),
        };
        let due = play.due(round, scene);
        Ok((play, due))
    }

    /// Takes the mission on to the moment of this scene. After its end nothing comes of it.
    pub fn round(&mut self, scene: &Scene) -> Due {
        let had_ended = self.run.state().end.is_some();
        let mut happened = self.watch.look(&scene.sight, &self.run, scene.world);
        happened.extend(self.scenes.ended().into_iter().map(|talk| Happened {
            at: scene.sight.at,
            what: Happening::Done(Played::Talk(talk)),
        }));
        let round = self.run.round(scene.sight.at, happened, scene.world);
        let due = self.due(round, scene);
        Due {
            end: due.end.filter(|_| !had_ended),
            ..due
        }
    }

    /// The panel of the player at this place in the match says a line.
    pub fn panel_says(&mut self, from: usize, line: &str, scene: &Scene) -> Due {
        if let Some(pick) = Pick::read(line) {
            let had_ended = self.run.state().end.is_some();
            self.scenes.hears(from, pick, &mut self.run, scene);
            let due = self.due(Round::default(), scene);
            return Due {
                end: due.end.filter(|_| !had_ended),
                ..due
            };
        }
        let offered = offered(&scene.sight, &self.run, scene.world);
        let moment = moment(&self.run, scene, &offered);
        let mut told = self.teller.hears(from, line, moment);
        if says_language(line) {
            told.extend(self.scenes.shown_to(from, &self.run, scene));
        }
        Due {
            told,
            ..Due::default()
        }
    }

    /// The panel of the player at this place is gone, or another has taken its place.
    pub fn panel_leaves(&mut self, from: usize) {
        self.teller.leaves(from);
    }

    fn due(&mut self, mut round: Round, scene: &Scene) -> Due {
        let mut told = self.scenes.round(&mut self.run, scene, &mut round);
        told.retain(|told| self.teller.has_panel(told.to));
        self.teller.talks_with(self.scenes.hearers());
        let offered = offered(&scene.sight, &self.run, scene.world);
        let moment = moment(&self.run, scene, &offered);
        // The talk's lines come first: what its speaker calls after it has to find the panel free of it.
        told.extend(self.teller.round(&round.deeds, moment));
        Due {
            deeds: round.deeds,
            told,
            noted: round.noted,
            end: self.run.state().end.clone(),
        }
    }
}

fn moment<'a>(
    run: &'a Run,
    scene: &Scene<'a>,
    offered: &'a BTreeMap<usize, Use<'a>>,
) -> Moment<'a> {
    Moment {
        run,
        world: scene.world,
        around: scene.around,
        offered,
    }
}

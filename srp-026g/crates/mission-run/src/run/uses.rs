//! What players can do with the use key.

use std::time::Duration;

use mission::story::{Event, Happening};
use mission::{Name, Seconds, Spot, Text};

use super::{Run, World};

/// A use of this spot, held for so long, fires a rule now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use<'a> {
    pub spot: &'a Spot,
    /// None: as long as every use takes.
    pub hold: Option<Seconds>,
    /// What the mission has players read there.
    pub prompt: Option<&'a Text>,
    /// The target that it gives a life back; None: it fires rules.
    pub mends: Option<&'a Name>,
}

impl Run {
    /// Every use that would do something at this time: fire a rule, each once, however many rules wait for it, with the words
    /// of the first one; or mend a target that has lost a life and is not destroyed.
    pub fn uses(&self, at: Duration, world: &dyn World) -> Vec<Use<'_>> {
        if self.state.end.is_some() {
            return Vec::new();
        }
        let asked = self.asked(world);
        let mut uses: Vec<Use> = Vec::new();
        let rules = &self.mission.stages[&self.state.stage].rules;
        for (place, rule) in rules.iter().enumerate() {
            let Event::Happening(Happening::Use { spot, hold }) = &rule.on else {
                continue;
            };
            let is_known = uses.iter().any(|one| (one.spot, one.hold) == (spot, *hold));
            if !is_known && asked.may_fire(place, rule, at) {
                uses.push(Use {
                    spot,
                    hold: *hold,
                    prompt: rule.prompt.as_ref(),
                    mends: None,
                });
            }
        }
        for (name, spot) in &self.mended_at {
            let (target, left) = (&self.mission.targets[name], self.state.lives[name]);
            if left > 0 && left < target.lives {
                uses.push(Use { spot, hold: target.mend, prompt: None, mends: Some(name) });
            }
        }
        // A stash offers itself until it is found, whatever the stage.
        for spot in &self.stashes {
            let Spot::Thing(name) = spot else { continue };
            if !self.state.found.contains(name) {
                let hold = Some(self.mission.stashes[name].seconds);
                uses.push(Use { spot, hold, prompt: None, mends: None });
            }
        }
        uses
    }
}

//! What players can do with the use key.

use std::time::Duration;

use mission::story::{Event, Happening};
use mission::{Name, Seconds, Spot, Text};

use super::{Run, World, live};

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
    /// The key or document without which it does not happen: players read that they need it.
    pub lacks: Option<&'a Name>,
    /// The motion of whoever holds the key for it; None: he holds it as he is.
    pub motion: Option<&'a Name>,
}

impl<'a> Use<'a> {
    /// A use of this spot that no rule of the story has words or a condition for.
    fn of(spot: &'a Spot) -> Use<'a> {
        Use { spot, hold: None, prompt: None, mends: None, lacks: None, motion: None }
    }
}

impl Run {
    /// Every use that would do something at this time: fire a rule, each once, however many rules wait for it, with the words
    /// of the first one; take what is found; or mend a target that has lost a life and is not destroyed. With them the uses
    /// that lack only what they need.
    pub fn uses(&self, at: Duration, world: &dyn World) -> Vec<Use<'_>> {
        if self.state.end.is_some() {
            return Vec::new();
        }
        let asked = self.asked(world);
        let mut uses: Vec<Use> = Vec::new();
        for live in live::rules(&self.mission, &self.state.stage, &self.state.tracks) {
            let Event::Happening(Happening::Use { spot, hold }) = &live.rule.on else {
                continue;
            };
            if !asked.would_fire(&live, at) {
                continue;
            }
            let one = Use {
                spot,
                hold: *hold,
                prompt: live.rule.prompt.as_ref(),
                mends: None,
                lacks: asked.lacks(live.rule),
                motion: live.rule.motion.as_ref(),
            };
            match uses.iter_mut().find(|known| (known.spot, known.hold) == (spot, *hold)) {
                None => uses.push(one),
                // A rule that lacks nothing goes before one that does.
                Some(known) if known.lacks.is_some() && one.lacks.is_none() => *known = one,
                Some(_) => {}
            }
        }
        for (name, spot) in &self.mended_at {
            let (target, left) = (&self.mission.targets[name], self.state.lives[name]);
            if left > 0 && left < target.lives {
                uses.push(Use { hold: target.mend, mends: Some(name), ..Use::of(spot) });
            }
        }
        // What is found offers itself until it is, whatever the stage.
        for spot in &self.finds {
            let Spot::Thing(name) = spot else { continue };
            if !self.state.found.contains(name) {
                uses.push(Use { hold: Some(self.mission.finds[name].seconds), ..Use::of(spot) });
            }
        }
        uses
    }
}

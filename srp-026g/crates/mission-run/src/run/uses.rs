//! What players can do with the use key.

use std::time::Duration;

use mission::story::{Deed, Event, Happening, Step};
use mission::{Drawn, Name, Seconds, Spot, Text};

use super::{Run, World, live};
use crate::carried::{ThingAt, Things};

/// A use of this spot, held for so long, fires a rule now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use<'a> {
    pub spot: &'a Spot,
    /// None: as long as every use takes.
    pub hold: Option<Seconds>,
    pub does: Does<'a>,
    /// A rule that waits for it opens a talk.
    pub opens_talk: bool,
}

/// What comes of a use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does<'a> {
    /// The rules that wait for it fire. With it, what the mission has players read there.
    Fires(Option<&'a Text>),
    /// The target gets a life back.
    Mends(&'a Name),
    /// Whoever does it takes up the carried thing of this name.
    TakesUp(&'a Name),
    /// Whoever carries the thing puts it down for good.
    PutsDown(&'a Name),
}

impl Use<'_> {
    /// Whether the player at this place could do it, with the things where they are: some are only for whoever has a thing in
    /// his hands, or while it lies.
    pub fn is_open_to(&self, place: usize, things: &Things) -> bool {
        match self.does {
            Does::Fires(_) | Does::Mends(_) => true,
            Does::TakesUp(thing) => matches!(things.get(thing), Some(ThingAt::Ground(_))),
            Does::PutsDown(thing) => things.get(thing).and_then(|thing| thing.carrier()) == Some(place),
        }
    }
}

/// A carried thing that players may carry, and where they use the key for it.
pub(super) struct PlayersThing {
    name: Name,
    lies: Spot,
    /// Where a player puts it down for good; None: nowhere.
    delivery: Option<Spot>,
    hold: Seconds,
}

impl PlayersThing {
    /// Those of the mission's things that players may carry.
    pub(super) fn all(mission: &Drawn) -> Vec<PlayersThing> {
        let theirs = mission.carried.iter().filter(|(_, carried)| carried.carriers.iter().any(|who| mission.cast.has_players(who)));
        let things = theirs.map(|(name, carried)| PlayersThing {
            name: name.clone(),
            lies: Spot::Thing(name.clone()),
            delivery: carried.deliver.clone().map(Spot::Point),
            hold: carried.seconds,
        });
        things.collect()
    }
}

impl Run {
    /// Every use that would do something at this time: fire a rule, each once, however many rules wait for it, with the words
    /// of the first one; mend a target that has lost a life and is not destroyed; or take up a carried thing and put it down.
    /// Which player may do which is [`Use::is_open_to`].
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
            if !asked.may_fire(&live, at) {
                continue;
            }
            let opens_talk = opens_talk(&live.rule.steps);
            match uses.iter_mut().find(|one| (one.spot, one.hold) == (spot, *hold)) {
                Some(known) => known.opens_talk |= opens_talk,
                None => uses.push(Use { spot, hold: *hold, does: Does::Fires(live.rule.prompt.as_ref()), opens_talk }),
            }
        }
        for (name, spot) in &self.mended_at {
            let (target, left) = (&self.mission.targets[name], self.state.lives[name]);
            if left > 0 && left < target.lives {
                uses.push(Use { spot, hold: target.mend, does: Does::Mends(name), opens_talk: false });
            }
        }
        for thing in &self.players_things {
            let hold = Some(thing.hold);
            uses.push(Use { spot: &thing.lies, hold, does: Does::TakesUp(&thing.name), opens_talk: false });
            if let Some(delivery) = &thing.delivery {
                uses.push(Use { spot: delivery, hold, does: Does::PutsDown(&thing.name), opens_talk: false });
            }
        }
        // A stash offers itself until it is found, whatever the stage.
        for spot in &self.stashes {
            let Spot::Thing(name) = spot else { continue };
            if !self.state.found.contains(name) {
                let hold = Some(self.mission.stashes[name].seconds);
                uses.push(Use { spot, hold, does: Does::Fires(None), opens_talk: false });
            }
        }
        uses
    }
}

fn opens_talk(steps: &[Step]) -> bool {
    let mut opens = false;
    Step::walk(steps, &mut |step| opens |= matches!(step, Step::Deed(Deed::Talk(_))));
    opens
}

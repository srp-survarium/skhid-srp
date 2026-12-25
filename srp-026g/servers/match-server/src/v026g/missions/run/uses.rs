//! What players can do with the use key.

use std::time::Duration;

use mission::story::{Event, Happening};
use mission::{Drawn, Name, Seconds, Spot, Text};

use super::{Run, World};
use crate::v026g::missions::carried::{ThingAt, Things};
use crate::v026g::missions::crowd::has_players;

/// A use of this spot, held for so long, fires a rule now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use<'a> {
    pub spot: &'a Spot,
    /// None: as long as every use takes.
    pub hold: Option<Seconds>,
    pub does: UseDoes<'a>,
}

/// What comes of a use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UseDoes<'a> {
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
            UseDoes::Fires(_) | UseDoes::Mends(_) => true,
            UseDoes::TakesUp(thing) => matches!(things.get(thing), Some(ThingAt::Ground(_))),
            UseDoes::PutsDown(thing) => things.get(thing).and_then(|thing| thing.carrier()) == Some(place),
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
        let theirs = mission.carried.iter().filter(|(_, carried)| carried.carriers.iter().any(|who| has_players(&mission.cast, who)));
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
                    does: UseDoes::Fires(rule.prompt.as_ref()),
                });
            }
        }
        for (name, spot) in &self.mended_at {
            let (target, left) = (&self.mission.targets[name], self.state.lives[name]);
            if left > 0 && left < target.lives {
                uses.push(Use { spot, hold: target.mend, does: UseDoes::Mends(name) });
            }
        }
        for thing in &self.players_things {
            let hold = Some(thing.hold);
            uses.push(Use { spot: &thing.lies, hold, does: UseDoes::TakesUp(&thing.name) });
            if let Some(delivery) = &thing.delivery {
                uses.push(Use { spot: delivery, hold, does: UseDoes::PutsDown(&thing.name) });
            }
        }
        uses
    }
}

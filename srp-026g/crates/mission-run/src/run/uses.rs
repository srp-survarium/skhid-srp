//! What players can do with the use key.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::story::{Event, Happening};
use mission::{Drawn, Name, Seconds, Spot, Text};

use super::round::Playing;
use super::state::Held;
use super::{Run, World, live};
use crate::carried::{ThingAt, Things};

/// A use of this spot, held for so long, fires a rule now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use<'a> {
    pub spot: &'a Spot,
    /// None: as long as every use takes.
    pub hold: Option<Seconds>,
    pub does: Does<'a>,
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
    /// Whoever does it takes hold of a lever of these.
    Pulls(&'a Name),
}

impl Use<'_> {
    /// Whether the player at this place could do it, with the things where they are: some are only for whoever has a thing in
    /// his hands, or while it lies.
    pub fn is_open_to(&self, place: usize, things: &Things) -> bool {
        match self.does {
            Does::Fires(_) | Does::Mends(_) | Does::Pulls(_) => true,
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

impl Playing<'_> {
    /// The player at this place takes hold of the lever at this point, and lets go of any other. True as that throws them.
    pub(super) fn pull(&mut self, levers: Name, point: Name, by: usize, standing: usize, at: Duration) -> bool {
        if self.state.thrown.contains(&levers) {
            return false;
        }
        let asked = &self.mission.levers[&levers];
        let until = at + asked.together.duration();
        self.state.pulled.insert(by, Held { levers: levers.clone(), at: point, until });
        let held = self.state.pulled.values().filter(|held| held.levers == levers && held.until > at);
        let held: BTreeSet<&Name> = held.map(|held| &held.at).collect();
        let is_thrown = held.len() >= asked.needed(standing);
        if is_thrown {
            self.state.pulled.retain(|_, held| held.levers != levers);
            self.state.thrown.insert(levers);
        }
        is_thrown
    }
}

impl Run {
    /// Every use that would do something at this time: fire a rule, each once, however many rules wait for it, with the words
    /// of the first one; mend a target that has lost a life and is not destroyed; take up a carried thing and put it down, or take hold of a lever.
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
            let is_known = uses.iter().any(|one| (one.spot, one.hold) == (spot, *hold));
            if !is_known && asked.may_fire(&live, at) {
                uses.push(Use {
                    spot,
                    hold: *hold,
                    does: Does::Fires(live.rule.prompt.as_ref()),
                });
            }
        }
        for (name, spot) in &self.mended_at {
            let (target, left) = (&self.mission.targets[name], self.state.lives[name]);
            if left > 0 && left < target.lives {
                uses.push(Use { spot, hold: target.mend, does: Does::Mends(name) });
            }
        }
        for thing in &self.players_things {
            let hold = Some(thing.hold);
            uses.push(Use { spot: &thing.lies, hold, does: Does::TakesUp(&thing.name) });
            if let Some(delivery) = &thing.delivery {
                uses.push(Use { spot: delivery, hold, does: Does::PutsDown(&thing.name) });
            }
        }
        for (name, spots) in &self.lever_spots {
            if !self.state.thrown.contains(name) {
                let hold = Some(self.mission.levers[name].seconds);
                uses.extend(spots.iter().map(|spot| Use { spot, hold, does: Does::Pulls(name) }));
            }
        }
        // A stash offers itself until it is found, whatever the stage.
        for spot in &self.stashes {
            let Spot::Thing(name) = spot else { continue };
            if !self.state.found.contains(name) {
                let hold = Some(self.mission.stashes[name].seconds);
                uses.push(Use { spot, hold, does: Does::Fires(None) });
            }
        }
        uses
    }
}

//! What players can do with the use key.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::story::{Deed, Event, Happening, PlayersPart, Step};
use mission::{Drawn, Name, Seconds, Spot, Text};

use super::round::Playing;
use super::state::Held;
use super::{Run, World, live};
use crate::carried::{ThingAt, Things};
use crate::doors::{self, Turn};

/// A use of this spot, held for so long, fires a rule now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use<'a> {
    pub spot: &'a Spot,
    /// None: as long as every use takes.
    pub hold: Option<Seconds>,
    pub does: UseDoes<'a>,
    /// The key or document without which it does not happen: players read that they need it.
    pub lacks: Option<&'a Name>,
    /// The motion of whoever holds the key for it; None: he holds it as he is.
    pub motion: Option<&'a Name>,
    /// A rule that waits for it opens a talk.
    pub opens_talk: bool,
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
    /// Whoever does it takes hold of a lever of these.
    Pulls(&'a Name),
    /// The door of this name is told to open or to shut, or says that it is locked.
    Turns(&'a Name, Turn),
    /// Whoever does it is the player of the motion of two that the man waits to make.
    Joins(PlayersPart),
}

impl<'a> Use<'a> {
    /// A use that needs nothing and has no motion of its own.
    fn of(spot: &'a Spot, hold: Option<Seconds>, does: UseDoes<'a>) -> Use<'a> {
        Use { spot, hold, does, lacks: None, motion: None, opens_talk: false }
    }

    /// The use at a man who waits for a player to make a motion of two with him. It takes a press.
    pub(crate) fn joining(man: &'a Spot, player: PlayersPart) -> Use<'a> {
        Use::of(man, None, UseDoes::Joins(player))
    }

    /// Whether anything comes of holding the key here: not for a use that lacks something, nor at a locked door.
    pub fn happens(&self) -> bool {
        self.lacks.is_none() && !matches!(self.does, UseDoes::Turns(_, Turn::Locked))
    }

    /// Whether the player at this place could do it, with the things where they are: some are only for whoever has a thing in
    /// his hands, or while it lies.
    pub fn is_open_to(&self, place: usize, things: &Things) -> bool {
        match self.does {
            UseDoes::Fires(_) | UseDoes::Mends(_) | UseDoes::Pulls(_) | UseDoes::Turns(..) | UseDoes::Joins(_) => true,
            UseDoes::TakesUp(thing) => things.get(thing).is_some_and(|thing| thing.to_take().is_some()),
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
    /// of the first one; take what is found; mend a target that has lost a life and is not destroyed; take up a carried thing
    /// and put it down; or take hold of a lever. With them the uses that lack only what they need. Which player may do which
    /// is [`Use::is_open_to`].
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
            let lacks = asked.lacks(live.rule);
            let one = Use {
                spot,
                hold: *hold,
                does: UseDoes::Fires(live.rule.prompt.as_ref()),
                lacks,
                motion: live.rule.motion.as_ref(),
                // A rule that lacks what its use needs opens nothing.
                opens_talk: lacks.is_none() && opens_talk(&live.rule.steps),
            };
            match uses.iter_mut().find(|known| (known.spot, known.hold) == (spot, *hold)) {
                None => uses.push(one),
                // A rule that lacks nothing goes before one that does.
                Some(known) if known.lacks.is_some() && one.lacks.is_none() => *known = one,
                Some(known) => known.opens_talk |= one.opens_talk,
            }
        }
        for (name, spot) in &self.mended_at {
            let (target, left) = (&self.mission.targets[name], self.state.lives[name]);
            if left > 0 && left < target.lives {
                uses.push(Use::of(spot, target.mend, UseDoes::Mends(name)));
            }
        }
        for thing in &self.players_things {
            let hold = Some(thing.hold);
            uses.push(Use::of(&thing.lies, hold, UseDoes::TakesUp(&thing.name)));
            if let Some(delivery) = &thing.delivery {
                uses.push(Use::of(delivery, hold, UseDoes::PutsDown(&thing.name)));
            }
        }
        for (name, spots) in &self.lever_spots {
            if !self.state.thrown.contains(name) {
                let hold = Some(self.mission.levers[name].seconds);
                uses.extend(spots.iter().map(|spot| Use::of(spot, hold, UseDoes::Pulls(name))));
            }
        }
        // A door offers itself for as long as the mission runs; the players are all of one side.
        for spot in &self.doors {
            let Spot::Door(name) = spot else { continue };
            let has_found = |key: &Name| self.state.found.contains(key);
            let turn = doors::turn(&self.mission.doors[name], world.door(name), &self.mission.cast.players, has_found);
            uses.extend(turn.map(|turn| Use::of(spot, None, UseDoes::Turns(name, turn))));
        }
        // What is found offers itself until it is, whatever the stage.
        for spot in &self.finds {
            let Spot::Thing(name) = spot else { continue };
            if !self.state.found.contains(name) {
                let hold = Some(self.mission.finds[name].seconds);
                uses.push(Use::of(spot, hold, UseDoes::Fires(None)));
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

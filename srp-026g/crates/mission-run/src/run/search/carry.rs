//! The carried things, as a match keeps them (`thing.rs` of the server): a thing is delivered once and for good, by the first of
//! its men whom an order sends to deliver it, wherever that is, or by a player at its own place of delivery. What has
//! been given is taken up and dropped no more, and no second delivery of it is ever told.

use std::collections::{BTreeMap, BTreeSet};

use mission::cast::Cast;
use mission::story::{CarryTo, Deed, Event, Fires, Happening, Order, Step};
use mission::{Drawn, Mission, Name, Who};

use super::matters::Matters;
use super::men::Gone;
use super::super::live::{self, Layer};

/// A rule that waits for the delivery of what its stage itself has carried to a point, though the thing can be given before
/// the stage begins: the rule then fires as the stage begins, and the thing is wherever it was put first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Early {
    /// The stage or chapter that the rule stands in, and its line.
    pub within: Name,
    pub line: u32,
    /// The stage that begins.
    pub stage: Name,
    pub thing: Name,
}

/// A man's order to carry a thing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Errand {
    thing: Name,
    /// He is to put it down for good; else he keeps it, or sets it where it is taken up again.
    delivers: bool,
}

/// Of the carried things that the story asks about: which are given, and who is under orders with one.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Carrying {
    given: BTreeSet<Name>,
    /// By a man's place in the cast.
    errands: BTreeMap<usize, Errand>,
}

impl Carrying {
    pub fn is_given(&self, thing: &Name) -> bool {
        self.given.contains(thing)
    }

    /// The rules that are early as the story comes into `stage` from `left` with this given. A chapter that goes on looks
    /// back at nothing, and what it has carried itself is in time for its stages.
    pub fn early(&self, mission: &Mission, left: &Name, stage: &Name) -> Vec<Early> {
        if self.given.is_empty() || left == stage {
            return Vec::new();
        }
        let chapter = mission.stages[stage].chapter.as_ref();
        let goes_on = chapter.is_some() && chapter == mission.stages[left].chapter.as_ref();
        let begins = live::rules(mission, stage, &[]).filter(|live| !(goes_on && live.at.layer == Layer::Chapter));
        let begins: Vec<_> = begins.collect();
        let mut ordered = BTreeSet::new();
        for live in &begins {
            Step::walk(&live.rule.steps, &mut |step| {
                if let Step::Deed(Deed::Order { who: _, order: Order::Carry { thing, to: Some(CarryTo::Deliver(_)), trail: _ } }) = step {
                    ordered.insert(thing.clone());
                }
            });
        }
        let early = begins.iter().filter_map(|live| match (&live.rule.on, &live.rule.fires) {
            (Event::Happening(Happening::Delivered { thing, .. }), Fires::Once) if ordered.contains(thing) && self.is_given(thing) => {
                Some(Early { within: live.within.clone(), line: live.rule.line, stage: stage.clone(), thing: thing.clone() })
            }
            _ => None,
        });
        early.collect()
    }

    /// These are told to do this from now on, or nothing any more.
    pub fn told(&mut self, cast: &Cast, matters: &Matters, who: &Who, order: Option<&Order>) {
        let errand = match order {
            Some(Order::Carry { thing, to, trail: _ }) if matters.carried.contains(thing) && !self.is_given(thing) => {
                Some(Errand { thing: thing.clone(), delivers: matches!(to, Some(CarryTo::Deliver(_))) })
            }
            _ => None,
        };
        for man in cast.of(who) {
            match &errand {
                Some(errand) => self.errands.insert(man, errand.clone()),
                None => self.errands.remove(&man),
            };
        }
    }

    pub fn give(&mut self, thing: &Name) {
        self.given.insert(thing.clone());
        self.errands.retain(|_, errand| errand.thing != *thing);
    }

    /// Whether anybody can have it in his hands: it is not given, and the players may carry it or a man is under orders to.
    pub fn can_be_taken(&self, mission: &Drawn, gone: Gone, thing: &Name) -> bool {
        !self.is_given(thing) && (players_may_carry(mission, thing) || self.has_a_man(mission, gone, thing, false))
    }

    /// Whether it can be given now.
    pub fn can_be_given(&self, mission: &Drawn, gone: Gone, thing: &Name) -> bool {
        let by_a_player = || players_may_carry(mission, thing) && mission.carried[thing].deliver.is_some();
        !self.is_given(thing) && (by_a_player() || self.has_a_man(mission, gone, thing, true))
    }

    /// Whether a man who is there is under orders with it; `delivers`: under orders to deliver it.
    fn has_a_man(&self, mission: &Drawn, gone: Gone, thing: &Name, delivers: bool) -> bool {
        let men = mission.cast.men();
        self.errands.iter().any(|(&man, errand)| {
            let is_there = men[man].character.is_none_or(|character| !gone.has(&character.name));
            errand.thing == *thing && (errand.delivers || !delivers) && is_there
        })
    }

    /// Each thing that is remembered here, by what it is called, and how it is.
    pub fn remembers(&self) -> impl Iterator<Item = (String, String)> + '_ {
        let given = self.given.iter().map(|thing| (format!("'{thing}' is delivered"), "so".to_owned()));
        let errands = self.errands.iter().map(|(man, errand)| (format!("the errand of man {man}"), errand.thing.to_string()));
        given.chain(errands)
    }
}

/// A thing that names no carriers is anybody's.
fn players_may_carry(mission: &Drawn, thing: &Name) -> bool {
    let carriers = &mission.carried[thing].carriers;
    carriers.is_empty() || carriers.iter().any(|who| mission.cast.has_players(who))
}

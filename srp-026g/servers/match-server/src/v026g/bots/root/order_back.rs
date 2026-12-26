//! A camp's order back between the groups of a match: what one camp takes with it, and whose shouts others hear.

use std::sync::Arc;

use camp_tactics::order_back;
use mapdata::Vec3;

use super::super::Bots;
use super::super::alert::Ground;
use super::super::know::Word;
use super::super::side::Scope;
use super::super::think::alert::{Stays, Terms, Watch};
use super::super::view::Place;

impl Bots {
    /// The camp of the group of the bot at `place` has this order back from now on, or none.
    pub(crate) fn has_order_back(&mut self, place: Place, terms: Option<Terms>) {
        let Some(bot) = &self.bots[place] else {
            return;
        };
        let slot = self.sides.slot_of(bot.scope());
        if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
            watch.has_order_back(terms);
        }
    }

    /// Which radios of the map work, and which men of the mission live, for the groups that have an order back.
    pub(crate) fn hears_of_radios(&mut self, works: impl Fn(&mission::Name) -> bool, lives: impl Fn(usize) -> bool) {
        for slot in self.sides.slots() {
            if let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() {
                watch.hears_of_radios(&works, &lives);
            }
        }
    }

    /// From now on the group `scope` does not walk out of this ground for a noise.
    pub(crate) fn leaves_outside_noises(&mut self, scope: Scope, ground: Arc<Ground>) {
        if let Some(watch) = self.group_watch(scope) {
            watch.leaves_outside_noises(ground);
        }
    }

    /// From now on nothing takes the men of the group `scope` off this ground.
    pub(crate) fn stays_home(&mut self, scope: Scope, home: Arc<Stays>) {
        if let Some(watch) = self.group_watch(scope) {
            watch.stays_home(home);
        }
    }

    /// Which group has heard a man of which other shout since this was last asked: the shouting one first.
    pub(crate) fn take_heard_shouts(&mut self) -> Vec<(Scope, Scope)> {
        std::mem::take(&mut self.heard_shouts)
    }

    /// The camps that have been ordered back since this was last asked, each with whether it was told over the radio.
    pub(crate) fn take_orders_back(&mut self) -> Vec<(Scope, bool)> {
        std::mem::take(&mut self.orders_back_given)
    }

    /// The shouts of each group reach the men of the others as far as a shout carries, and a camp that goes back takes with
    /// it those whom it calls. A step of every poll.
    pub(in super::super) fn camps_call_back_and_shouts_carry(&mut self) {
        let men: Vec<(Scope, Vec3)> = (0..self.bots.len())
            .filter_map(|place| Some((self.bots[place].as_ref()?.scope(), self.on_watch(place)?.0)))
            .collect();
        let mut scopes: Vec<Scope> = Vec::new();
        for &(scope, _) in &men {
            if !scopes.contains(&scope) {
                scopes.push(scope);
            }
        }
        for &shouter in &scopes {
            let shouted = self.group_watch(shouter).map(Watch::take_shouted).unwrap_or_default();
            if shouted.is_empty() {
                continue;
            }
            for &hearer in scopes.iter().filter(|&&hearer| hearer != shouter) {
                let knowledge = &self.sides.state(self.sides.slot_of(hearer)).knowledge;
                let mut ears = men.iter().filter(|&&(scope, _)| scope == hearer).map(|&(_, at)| at);
                let is_heard = ears.any(|ear| shouted.iter().any(|&from| knowledge.reach(Word::Call, from).reaches(ear)));
                if !is_heard {
                    continue;
                }
                if let Some(watch) = self.group_watch(shouter) {
                    watch.is_heard_by(hearer);
                }
                if !self.heard_shouts.contains(&(shouter, hearer)) {
                    self.heard_shouts.push((shouter, hearer));
                }
            }
        }
        for &camp in &scopes {
            if let Some(by_radio) = self.group_watch(camp).and_then(Watch::take_order_given) {
                let called = self.group_watch(camp).map(|watch| watch.calls().to_vec()).unwrap_or_default();
                let already = called.into_iter().map(|scope| self.group_watch(scope).is_some_and(|watch| watch.has_gone_back()));
                if order_back::is_news(already) {
                    self.orders_back_given.push((camp, by_radio));
                }
            }
            for (called, haven, from) in self.group_watch(camp).map(|watch| watch.calls_back()).unwrap_or_default() {
                if let Some(watch) = self.group_watch(called) {
                    watch.is_called_back(haven, from);
                }
            }
        }
    }

    fn group_watch(&mut self, scope: Scope) -> Option<&mut Watch> {
        let slot = self.sides.slot(scope)?;
        self.sides.state_mut(slot).features.alert.as_mut()
    }
}

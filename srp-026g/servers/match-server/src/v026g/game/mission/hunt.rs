//! The hunt for whoever carries the mission's thing: what the men who were told to hunt him are told, and where they know the thing to
//! be. It begins with where the thing is as the story orders them; from then on it moves only with what one of them senses of the carrier,
//! or is told of him. A thing that lies, or that they have lost, stays where they knew it last.

use std::time::Instant;

use ::mission::story::Order;
use mapdata::Vec3;

use super::super::Game;
use super::super::story::Story;
use super::People;
use crate::v026g::bots::Hunt;
use crate::v026g::missions::{Presence, bots};

/// Their word of where it is, is given them anew when it has moved this far, metres (chosen).
const MOVED_M: f32 = 2.0;

/// The hunt that is on.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hunting {
    /// What its men are told.
    pub(super) told: Hunt,
    /// When the newest of what they know of its place was learnt, match ms.
    learnt_ms: u32,
}

impl People {
    /// The story has given this order: a hunt that it begins starts from where the thing is by then.
    pub(super) fn hunt_anew(&mut self, order: Option<&Order>) {
        if matches!(order, Some(Order::Hunt(_))) {
            self.standing.hunting = None;
        }
    }

    fn is_hunter(&self, man: usize) -> bool {
        matches!(self.order_of(man), Some(Order::Hunt(_)))
    }

    /// Where whoever has `place` takes the thing, by his order or else by the thing's own delivery. None: nobody can say.
    fn takes_it_to(&self, place: usize) -> Option<Vec3> {
        let map = &self.mission.map;
        let by_order = self.men.man_at(place).and_then(|man| match self.order_of(man)? {
            Order::Carry { to, .. } => to.as_ref().map(|to| bots::at(map, to.point())),
            Order::Walk { route, .. } => bots::way_points(map, &map.routes[route]).pop(),
            _ => None,
        });
        by_order.or_else(|| self.thing.as_ref()?.delivery())
    }

    /// The hunt as it is at `now_ms`. None: nobody hunts, or the thing is not laid. `held` says where the man of a place stands,
    /// `knows` where one place last had another and when.
    fn hunt_now(
        &self,
        now_ms: u32,
        held: impl Fn(usize) -> Option<Vec3>,
        knows: impl Fn(usize, usize) -> Option<(Vec3, u32)>,
    ) -> Option<Hunting> {
        let men = 0..self.mission.cast.men().len();
        let hunters: Vec<usize> = men.filter(|&man| self.is_hunter(man)).collect();
        if hunters.is_empty() {
            return None;
        }
        let thing = self.thing.as_ref()?;
        let holder = thing.holder();
        let to = holder.and_then(|holder| self.takes_it_to(holder));
        let places = hunters.iter().filter(|&&man| self.presence(man) == Presence::Alive).filter_map(|&man| self.men.place_of(man));
        let news = holder.and_then(|holder| places.filter_map(|place| knows(place, holder)).max_by_key(|&(_, time)| time));
        match &self.standing.hunting {
            None => Some(Hunting::begins(now_ms, holder, to, thing.is_at(held)?)),
            Some(was) => Some(was.goes_on(holder, to, news)),
        }
    }
}

impl Hunting {
    /// The hunt that the story begins: its men are told where the thing is by then.
    fn begins(now_ms: u32, holder: Option<usize>, to: Option<Vec3>, at: Vec3) -> Hunting {
        Hunting { told: Hunt { holder, to, known: at }, learnt_ms: now_ms }
    }

    /// The hunt after this: who has the thing now and where he takes it, and the newest of what its men know of the carrier.
    fn goes_on(&self, holder: Option<usize>, to: Option<Vec3>, news: Option<(Vec3, u32)>) -> Hunting {
        let (at, learnt_ms) = news.filter(|&(_, time)| time > self.learnt_ms).unwrap_or((self.told.known, self.learnt_ms));
        let known = if at.distance_xz(self.told.known) > MOVED_M { at } else { self.told.known };
        Hunting { told: Hunt { holder, to, known }, learnt_ms }
    }
}

impl Game {
    /// Has the hunt go by what its men know now, and tells them when that has changed.
    pub(in super::super) fn run_the_hunt(&mut self, story: &mut Story, now: Instant) {
        let time = self.clock(now);
        let clock = self.bots_clock(time);
        if !clock.match_runs || !story.is_due(time) {
            return;
        }
        self.with_people(|game, people| {
            let Some(walkers) = game.walkers.as_mut() else {
                return;
            };
            let view = walkers.bots.view(&clock);
            let held = |place| view.place(place).map(|body| body.feet);
            let knows = |place, man| walkers.bots.last_knows(place, man);
            let next = people.hunt_now(time, held, knows);
            let is_news = next.as_ref().map(|hunting| &hunting.told) != people.standing.hunting.as_ref().map(|hunting| &hunting.told);
            people.standing.hunting = next;
            if !is_news {
                return;
            }
            for man in 0..people.mission.cast.men().len() {
                if let Some(entry) = people.standing.bodies.entry_of(man).filter(|_| people.is_hunter(man)).cloned() {
                    game.has_a_duty(people, man, &entry);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;

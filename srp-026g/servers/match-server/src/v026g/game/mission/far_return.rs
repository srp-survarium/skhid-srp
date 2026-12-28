//! A player whom a short scene found far from its mark: the games are told where he stands as it begins
//! ([`mission_rule::Command::Keep`]) and are to stand him there again when it is over
//! ([`mission_rule::Command::PutBack`]).

use std::time::Instant;

use mission_rule::{Command, Stood};

use super::{Game, named};

impl Game {
    /// The games keep where the living players at `places` stand now.
    pub(in crate::v026g::game) fn keeps_where_they_stand(&mut self, places: &[usize], now: Instant) {
        if places.is_empty() {
            return;
        }
        let bots_clock = self.bots_clock(self.clock(now));
        let Some(walkers) = self.walkers.as_ref() else {
            return;
        };
        let view = walkers.bots.view(&bots_clock);
        let is_there = |place: &usize| view.places.get(*place).is_some_and(|man| man.present && man.alive);
        let told: Vec<Stood> = places
            .iter()
            .copied()
            .filter(is_there)
            .flat_map(|place| {
                let man = &view.places[place];
                Stood::at(named(place), man.feet.to_array(), man.yaw)
            })
            .collect();
        self.with_people(|game, people| {
            for stood in told {
                game.command(people, Command::Keep(stood), now);
            }
        });
    }

    /// The games stand the players at `places` where they were kept.
    pub(in crate::v026g::game) fn puts_back(&mut self, places: &[usize], now: Instant) {
        if places.is_empty() {
            return;
        }
        let places = places.iter().copied().map(named).collect();
        self.with_people(|game, people| game.command(people, Command::PutBack(places), now));
    }
}

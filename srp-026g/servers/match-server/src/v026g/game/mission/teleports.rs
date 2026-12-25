//! The story's `teleport`: who is meant and where they stand, when the games are told ([`mission_run::teleport`]), and what
//! the man's bot and his pairs make of it.

use std::collections::BTreeMap;
use std::time::Instant;

use ::mission::{Mission, Name, Who};
use mission_run::teleport::{Feet, Move, Sight, Teleports};
use mission_rule::{Command, PLACES, PointRow};

use super::{Game, People, named};
use crate::v026g::missions::row_at;

/// A point a man is to stand at: the tables' row of it, and where that is.
#[derive(Clone, Copy, Debug)]
pub(in crate::v026g::game) struct Spot {
    row: PointRow,
    feet: Feet,
}

/// A step's `teleport`, as the story did it.
#[derive(Clone, Debug)]
pub(in crate::v026g::game) struct Ordered {
    pub who: Who,
    pub at: Vec<Name>,
    pub black: bool,
}

/// Those of the mission's matches who are to be set down, and those who have just been.
#[derive(Default)]
pub(in crate::v026g::game) struct Teleporting {
    waiting: Teleports<Spot>,
    /// The places whose men have been told of, and the tick at which each stands at his point.
    landing: BTreeMap<usize, u32>,
}

impl Teleporting {
    /// Nothing waits any more: the run begins anew.
    pub fn clear(&mut self) {
        self.waiting.clear();
        self.landing.clear();
    }
}

fn spot(mission: &Mission, point: &Name) -> Option<Spot> {
    let position = mission.map.points.get(point)?.position;
    Some(Spot { row: row_at(mission, point)?, feet: [position.x, position.y, position.z] })
}

impl Game {
    /// Takes the orders of this round, with what the players see after it, and tells the games of whoever goes now. `parts`: who
    /// plays each part.
    pub(in crate::v026g::game) fn do_teleports(
        &mut self,
        mission: &Mission,
        parts: &BTreeMap<Name, usize>,
        ordered: &[Ordered],
        sight: Sight,
        now: Instant,
    ) {
        let time = self.clock(now);
        let bots_clock = self.bots_clock(time);
        self.with_people(|game, people| {
            let Some(walkers) = game.walkers.as_ref() else { return };
            let view = walkers.bots.view(&bots_clock);
            let living: Vec<Option<Feet>> = (0..usize::from(PLACES))
                .map(|place| {
                    let seen = view.places.get(place).filter(|seen| seen.present && seen.alive)?;
                    Some([seen.feet.x, seen.feet.y, seen.feet.z].map(f64::from))
                })
                .collect();
            let bodies: Vec<usize> = people.men.bodies().collect();
            let players: Vec<usize> = (0..living.len()).filter(|place| living[*place].is_some() && !bodies.contains(place)).collect();
            for order in ordered {
                let places = match &order.who {
                    Who::Humans => players.clone(),
                    who => {
                        let men = super::super::story::meant(&mission.cast, parts, who);
                        let places = men.into_iter().filter_map(|man| people.men.place_of(man));
                        places.filter(|place| living.get(*place).is_some_and(Option::is_some)).collect()
                    }
                };
                let moves: Vec<Move<Spot>> = places
                    .into_iter()
                    .zip(&order.at)
                    .filter_map(|(place, point)| Some(Move { place, to: spot(mission, point)? }))
                    .collect();
                for place in people.teleporting.waiting.order(&moves, &players, order.black, sight, time) {
                    game.command(people, Command::Teleport { place: named(place), to: None }, now);
                }
            }
            for one in people.teleporting.waiting.due(time, &living, |spot| spot.feet) {
                log::info!("Match {:#x}: player {} is set down at the row {} of its points", game.id, one.place, one.to.row.get());
                game.part_pairs_of(people, one.place, now);
                let command = Command::Teleport { place: named(one.place), to: Some(one.to.row) };
                let lands = game.command(people, command, now);
                people.teleporting.landing.insert(one.place, lands);
            }
            // His bot forgets where he was going and what it saw there, once he stands there.
            let landed: Vec<usize> = people.teleporting.landing.iter().filter(|(_, at)| **at <= time).map(|(place, _)| *place).collect();
            for place in landed {
                people.teleporting.landing.remove(&place);
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.set_down(named(place));
                }
            }
        });
    }
}

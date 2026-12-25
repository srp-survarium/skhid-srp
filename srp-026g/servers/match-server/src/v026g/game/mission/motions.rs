//! What the story has a man of the mission do with his body as he stands: a gesture, a turn, an act.

use std::time::Instant;

use ::mission::Name;
use ::mission::story::Gesturing;
use ::mission::{Spot, Whereabouts};
use mission_rule::Command;

use super::commands::named;
use super::thing::CarriedThing;
use super::{Game, People};
use crate::v026g::bots::Faced;
use crate::v026g::missions::{act_row, gesture_row};
use crate::v026g::missions::unseen::on_map;

impl Game {
    /// Has the man at `place` make this gesture of the mission's as he stands there. The games play it only for a man whom they
    /// have calm; a mission whose motions lack it shows none.
    pub(crate) fn make_gesture(&mut self, place: usize, gesture: &str, now: Instant) {
        self.with_people(|game, people| match gesture_row(&people.mission.shared.motions, gesture) {
            Some((row, lasts)) => {
                game.plays_a_motion(people, place, row, lasts, now);
            }
            None => {
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.gives_a_signal_up(place);
                }
            }
        });
    }

    /// This man of the cast makes this gesture, if he is in the match. One that points at something has him turn to it first.
    pub(crate) fn has_him_make(&mut self, man: usize, told: &Gesturing, now: Instant) {
        let turned = self.own.people().and_then(|people| {
            let place = people.men.place_of(man)?;
            Some((place, told.at.as_ref().and_then(|at| people.faced(at))))
        });
        match turned {
            Some((place, Some(at))) => {
                self.with_people(|game, people| game.turns_and_gestures(people, place, at, &told.gesture, now));
            }
            Some((place, None)) => self.make_gesture(place, told.gesture.as_str(), now),
            None => {}
        }
    }

    /// The man at `place` turns to this and then makes the gesture. One that the mission has no length for is not made.
    pub(super) fn turns_and_gestures(&mut self, people: &People, place: usize, at: Faced, gesture: &Name, now: Instant) {
        let Some(lasts) = people.mission.shared.motions.gestures.get(gesture).map(|gesture| gesture.length.duration()) else {
            return;
        };
        let time = self.clock(now);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.points(place, at, gesture.clone(), time, lasts);
        }
    }

    /// This man of the cast is to face this for as long as he stands where he stands, if he is in the match.
    pub(crate) fn has_him_face(&mut self, man: usize, at: &Whereabouts) {
        let turned = self.own.people().and_then(|people| Some((people.men.place_of(man)?, people.faced(at)?)));
        if let (Some((place, at)), Some(walkers)) = (turned, self.walkers.as_mut()) {
            walkers.bots.faces(place, at);
        }
    }

    /// This man of the cast makes the motion of this act. One that leads from the pose that he is told to hold into another
    /// leaves him holding that one.
    pub(crate) fn has_him_act(&mut self, man: usize, act: &Name, now: Instant) {
        self.with_people(|game, people| {
            let Some(told) = people.mission.shared.motions.acts.get(act) else {
                return;
            };
            let before = people.standing.postures[man].clone();
            people.standing.postures[man].acts(told.from.as_ref(), told.to.as_ref());
            if people.standing.postures[man] != before {
                game.has_new_duties(people, &[man]);
            }
            let row = act_row(&people.mission.shared.motions, act.as_str());
            if let (Some(place), Some((row, lasts))) = (people.men.place_of(man), row) {
                game.plays_a_motion(people, place, row, lasts, now);
            }
        });
    }

    /// Tells the games to play this motion of a man whom they have calm, and his bot that it lasts so long.
    /// Gives the time of the match's clock from which the games have it. None: he is not one whom they show a motion.
    pub(super) fn plays_a_motion(&mut self, people: &mut People, place: usize, row: mission_rule::MotionRow, lasts: std::time::Duration, now: Instant) -> Option<u32> {
        let is_calm = self.walkers.as_ref().is_some_and(|walkers| walkers.bots.is_told_calm(place));
        if !is_calm || !people.has_body(place) {
            return None;
        }
        let time = self.clock(now);
        let after = self.command(people, Command::Motion { place: named(place), motion: Some(row) }, now);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.plays_a_gesture(place, time, after + lasts.as_millis() as u32);
        }
        Some(after)
    }
}

impl People {
    fn place_of_character(&self, man: &Name) -> Option<usize> {
        self.men.place_of(self.mission.cast.man(man))
    }

    /// What a man is turned to who is to face this. None: it is nowhere in this match.
    fn faced(&self, at: &Whereabouts) -> Option<Faced> {
        let point = |name: &Name| Some(Faced::Point(on_map(self.mission.map.points.get(name)?.position)));
        let spot = match at {
            Whereabouts::NearestHuman => return Some(Faced::NearestPlayer),
            Whereabouts::At(spot) => spot,
        };
        match spot {
            Spot::Point(name) => point(name),
            Spot::Character(man) => self.place_of_character(man).map(Faced::Man),
            Spot::Crate(name) => point(self.mission.map.crates.get(name)?),
            Spot::Door(name) => point(&self.mission.doors[name].at),
            Spot::Thing(name) => {
                let carried = self.thing.as_ref().map(CarriedThing::told).filter(|(carried, _)| carried == name);
                match carried {
                    Some((_, is)) => match is.carrier() {
                        Some(place) => Some(Faced::Man(place)),
                        None => is.lies().map(|at| Faced::Point(on_map(at))),
                    },
                    None => point(self.mission.finds.get(name)?.place()),
                }
            }
        }
    }
}

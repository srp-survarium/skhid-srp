//! The calm life of a mission's men as the games see it: what those at a gathering do for their pastime, and what a man does
//! at a stop of his round. The turns of it are drawn elsewhere (`missions/calm.rs`, `bots/plays/round.rs`); here the men
//! are told their motions and lines.
//!
//! Nothing of it has to be called off: a man who notices something is calm no more, and the games play no motion of his.

use std::time::Instant;

use ::mission::Name;
use ::mission::words::{Bark, Base};
use mapdata::Vec3;

use super::{Game, People};
use crate::v026g::bots::Faced;
use crate::v026g::missions::{CalmHappens, act_row};

/// So near is a man of his side who comes together with one that stands at a stop for it, metres.
const WORDS_M: f32 = 6.0;

/// The gestures of the two who come together at a stop: who speaks, and who hears him.
const SPEAKS: &str = "talk";
const HEARS: &str = "nod";

impl Game {
    /// Has the men at the sites' gatherings shown at what has come about there.
    pub(crate) fn shows_calm_life(&mut self, happenings: Vec<CalmHappens>, now: Instant) {
        self.with_people(|game, people| {
            for happens in happenings {
                log::debug!("Match {:#x}: at the sites: {happens:?}", game.id);
                match happens {
                    // How they hold themselves is their duty's: they are given it anew.
                    CalmHappens::Begins { men, .. } | CalmHappens::Ends { men, .. } => {
                        for man in men {
                            if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                                game.has_a_duty(people, man, &entry);
                            }
                        }
                    }
                    CalmHappens::Says { man, line, to, gesture } => {
                        let Some(place) = people.men.place_of(man) else { continue };
                        game.says_a_line(place, line);
                        let can_gesture = !people.is_low(place)
                            && game.walkers.as_ref().is_some_and(|w| {
                                !w.bots.sits(place) && !w.bots.is_in_scene(place) && w.bots.is_told_calm(place)
                            });
                        if can_gesture
                            && let (Some(gesture), Some(to)) = (gesture, to.and_then(|to| people.men.place_of(to)))
                        {
                            game.turns_and_gestures(people, place, Faced::Man(to), &gesture, now);
                        }
                    }
                    CalmHappens::Heard { man, noise } => {
                        if let Some(place) = people.men.place_of(man) {
                            game.makes_a_noise(people, place, noise, now);
                        }
                    }
                    CalmHappens::Acts { man, act } => {
                        if let Some(place) = people.men.place_of(man) {
                            game.shows_small_act(people, place, &act, now);
                        }
                    }
                }
            }
        });
    }

    /// Has each man who has come to a stop of his round do there what the route says. A step of every look of the story.
    pub(crate) fn shows_stops(&mut self, now: Instant) {
        self.with_people(|game, people| {
            let places: Vec<usize> = people.men.bodies().filter(|&place| people.has_body(place)).collect();
            for place in places {
                let stop = game.walkers.as_ref().and_then(|walkers| walkers.bots.stands_at_stop(place));
                let Some((at, act, meets)) = stop.map(|stop| (stop.at, stop.act.clone(), stop.meets)) else {
                    people.at_stops.remove(&place);
                    continue;
                };
                if people.at_stops.insert(place, at) == Some(at) {
                    continue;
                }
                // He who comes together with another has no hand for an act of his own.
                let has_met = meets && game.meets_a_mate(people, place, now);
                if let Some(act) = act.filter(|_| !has_met) {
                    game.shows_small_act(people, place, &act, now);
                }
            }
        });
    }

    /// The man of this place and the nearest calm man of his side who is not busy turn to each other for a few words.
    /// Whether there was one.
    fn meets_a_mate(&mut self, people: &mut People, place: usize, now: Instant) -> bool {
        let Some(mate) = self.nearest_mate(people, place, now) else {
            return false;
        };
        let name = |gesture| Name::new(gesture).expect("a name");
        self.says_a_line(place, Bark::Chat);
        self.turns_and_gestures(people, place, Faced::Man(mate), &name(SPEAKS), now);
        self.turns_and_gestures(people, mate, Faced::Man(place), &name(HEARS), now);
        true
    }

    fn nearest_mate(&mut self, people: &People, place: usize, now: Instant) -> Option<usize> {
        let time = self.clock(now);
        let bots = &self.walkers.as_ref()?.bots;
        let cast = &people.mission.cast;
        let side = |place: usize| people.men.man_at(place).map(|man| &cast.groups[cast.men()[man].group].side);
        let stands = |place: usize| bots.on_watch(place).map(|(stands, _)| stands);
        let (his_side, here) = (side(place)?, stands(place)?);
        let free = people.men.bodies().filter(|&other| {
            other != place && people.has_body(other) && side(other) == Some(his_side) && bots.is_told_calm(other) && !bots.plays_something(other, time)
        });
        let away = |at: Vec3| here.distance_xz(at);
        let near = free.filter_map(|other| Some((other, away(stands(other)?)))).filter(|&(_, metres)| metres <= WORDS_M);
        near.min_by(|one, other| one.1.total_cmp(&other.1)).map(|(other, _)| other)
    }

    /// The man of this place makes this small act, if he stands free for it: an act is for a man who stands.
    fn shows_small_act(&mut self, people: &mut People, place: usize, act: &Name, now: Instant) {
        let time = self.clock(now);
        let is_busy = self.walkers.as_ref().is_some_and(|walkers| walkers.bots.plays_something(place, time));
        if is_busy || people.is_low(place) {
            return;
        }
        if let Some((row, lasts)) = act_row(&people.mission.shared.motions, act.as_str()) {
            self.plays_a_motion(people, place, row, lasts, now);
        }
    }

    fn says_a_line(&mut self, place: usize, line: Bark) {
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.says(place, line);
        }
    }
}

impl People {
    /// Whether the man at this place is low for the pastime that he is at.
    fn is_low(&self, place: usize) -> bool {
        let bearing = self.men.man_at(place).and_then(|man| self.standing.calm.bearing_of(man));
        bearing.is_some_and(|bearing| self.mission.shared.motions.poses[&bearing.pose].base == Base::Crouch)
    }
}

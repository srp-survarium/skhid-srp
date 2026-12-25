//! The motions of two that the story asks for ([`crate::v026g::missions::Meetings`]), in the match: what is seen of each
//! pair goes in, and what comes of it is told to the story, the bots and the games.

use std::time::{Duration, Instant};

use ::mission::story::Pairing;
use ::mission::{Mission, Name};
use mapdata::{Vec3, World};
use mission_rule::Command;

use super::{Game, People, named};
use crate::v026g::bots::kin::yaw_of;
use crate::v026g::bots::view::{Clock, MatchView};
use crate::v026g::bots::{Bots, Duty, Post, STANDS_MPS};
use crate::v026g::game::story::Story;
use crate::v026g::missions::unseen::goes_on;
use crate::v026g::missions::{Does, Man, PairAct, Presence, Seen, pair_act};

/// How far ahead the spot is at which a man at his place of a pair looks, metres: toward the other.
const LOOKS_M: f32 = 3.0;

/// One time, on the clocks that a look reads.
struct When {
    story: Duration,
    /// The match's.
    bots: Clock,
    now: Instant,
}

impl People {
    /// What a man does for the pair that he is in, while it has places for its two.
    pub(super) fn meets(&self, man: usize) -> Option<Duty> {
        let stand = self.meetings.stand_of(man)?;
        Some(Duty::Meet(Post { at: stand.at, looks: vec![stand.at + stand.way * LOOKS_M], pace: None, pose: None, seat: None }))
    }

    /// What the games show of one of the two. None: he is dead or gone, and makes no motion any more. A man who is not in
    /// yet is as one who is not calm: he is waited for.
    fn partner(&self, man: usize, view: &MatchView, bots: &Bots, now: u32) -> Option<Man> {
        if matches!(self.standing.bodies.presence(man), Presence::Dead | Presence::Dismissed) {
            return None;
        }
        let Some((place, seen)) = self.men.place_of(man).and_then(|place| Some((place, view.places.get(place)?))) else {
            return Some(Man { feet: Vec3::ZERO, yaw: 0.0, stands_still: false, is_calm: false, health: 0.0 });
        };
        let is_calm = seen.alive && bots.is_told_calm(place) && bots.is_at_ease(place, now) == Some(true);
        Some(Man { feet: seen.feet, yaw: seen.yaw, stands_still: seen.speed() <= STANDS_MPS, is_calm, health: seen.health })
    }

    /// Where everybody stands but these two, players too.
    fn others(&self, two: [usize; 2], view: &MatchView) -> Vec<Vec3> {
        let places = two.map(|man| self.men.place_of(man));
        let is_other = |place: usize| !places.contains(&Some(place));
        view.places.iter().filter(|seen| seen.present && seen.alive && is_other(seen.place)).map(|seen| seen.feet).collect()
    }
}

impl Game {
    /// The step of a pair: the two are asked to make its motion. `at`: the story's time.
    pub(in crate::v026g::game) fn meet(&mut self, mission: &Mission, pairing: &Pairing, men: [usize; 2], at: Duration) {
        // the checker and the list of what is not met yet hold back a mission whose pair has no clips
        let act = pair_act(&mission.shared.motions, pairing.motion.as_ref(), pairing.thing.as_ref());
        let Some(act) = act else {
            return log::error!("Match {:#x}: its motions have no pair for {pairing:?}", self.id);
        };
        let until = at.saturating_add(pairing.within.duration());
        self.with_people(|game, people| {
            let dropped = people.meetings.ask(men, pairing.men.clone(), act, until);
            game.has_new_duties(people, &dropped);
        });
    }

    /// Takes each pair on: to its places, into its motion and out of it.
    pub(in crate::v026g::game) fn go_on_with_pairs(&mut self, story: &mut Story, now: Instant) {
        let time = self.clock(now);
        let when = When { story: story.clock().at(time).duration(), bots: self.bots_clock(time), now };
        let told = self.with_people(|game, people| {
            let Some(map) = people.map() else {
                return Vec::new();
            };
            let open: Vec<[usize; 2]> = people.meetings.pairs().collect();
            open.into_iter().filter_map(|two| game.go_on_with_pair(people, two, &map, &when)).collect()
        });
        for names in told.into_iter().flatten() {
            story.pair_is_over(&names, when.story);
        }
    }

    /// The two names, if the story is to go on.
    fn go_on_with_pair(&mut self, people: &mut People, two: [usize; 2], map: &World, when: &When) -> Option<[Name; 2]> {
        let (names, act) = people.meetings.of(two)?;
        let walkers = self.walkers.as_mut()?;
        let view = walkers.bots.view(&when.bots);
        let now_ms = when.bots.clock;
        let men = match two.map(|man| people.partner(man, &view, &walkers.bots, now_ms)) {
            [Some(first), Some(second)] => Some([first, second]),
            _ => None,
        };
        let others = people.others(two, &view);
        let steps = |from: Vec3, to: Vec3| goes_on(map, from, to - from);
        let does = people.meetings.look(two, &Seen { at: when.story, now_ms, men, others: &others, steps: &steps });
        let mut told = None;
        for does in does {
            match does {
                Does::Moves | Does::Ends => self.has_new_duties(people, &two),
                Does::Begins => self.begin_pair(people, two, &act, when),
                Does::Breaks => self.break_off(people, two, when.now),
                Does::Tells => told = Some(names.clone()),
            }
        }
        told
    }

    /// Both motions in one command, so that they begin on one tick.
    fn begin_pair(&mut self, people: &mut People, two: [usize; 2], act: &PairAct, when: &When) {
        let [Some(first), Some(second)] = two.map(|man| people.men.place_of(man)) else {
            return;
        };
        let stands = two.map(|man| people.meetings.stand_of(man));
        let pair = Command::Pair { places: [named(first), named(second)], motions: act.rows };
        let after = self.command(people, pair, when.now);
        people.meetings.began(two, after);
        for (place, stand) in [first, second].into_iter().zip(stands) {
            if let Some(stand) = stand {
                self.eases_onto(people, place, stand.at, yaw_of([stand.way.x, stand.way.z]), when.now);
            }
        }
        let until = after.saturating_add(u32::try_from(act.lasts.as_millis()).unwrap_or(u32::MAX));
        if let Some(walkers) = self.walkers.as_mut() {
            for place in [first, second] {
                walkers.bots.plays_a_gesture(place, when.bots.clock, until);
            }
        }
    }

    /// The pairs that the man at `place` is in are over: their motions end and each has his own duty again.
    pub(in crate::v026g::game) fn part_pairs_of(&mut self, people: &mut People, place: usize, now: Instant) {
        let is_him = |man: &usize| people.men.place_of(*man) == Some(place);
        let parted: Vec<[usize; 2]> = people.meetings.pairs().filter(|two| two.iter().any(is_him)).collect();
        for two in parted {
            people.meetings.end(two);
            self.break_off(people, two, now);
            self.has_new_duties(people, &two);
        }
    }

    /// Whatever of the motion the living of the two still play ends, and each has his gun back.
    fn break_off(&mut self, people: &mut People, two: [usize; 2], now: Instant) {
        for man in two {
            let is_alive = people.standing.bodies.presence(man) == Presence::Alive;
            if let Some(place) = people.men.place_of(man).filter(|_| is_alive) {
                self.command(people, Command::Motion { place: named(place), motion: None }, now);
            }
        }
    }
}

//! The motions of two that the story asks for ([`crate::v026g::missions::Meetings`]), in the match: what is seen of each
//! pair goes in, and what comes of it is told to the story, the bots and the games.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ::mission::{Mission, Name, Spot};
use ::mission::story::{Pairing, Partners, PlayersPart};
use mapdata::{Vec3, World};
use mission_rule::Command;
use mission_run::handover;

use super::{Game, People, named};
use crate::v026g::bots::kin::forward;
use crate::v026g::bots::kin::yaw_of;
use crate::v026g::bots::view::{Clock, MatchView};
use crate::v026g::bots::{Bots, Duty, Faced, Post, STANDS_MPS};
use crate::v026g::drive::key;
use crate::v026g::game::story::{Story, meant_man};
use crate::v026g::missions::unseen::goes_on;
use crate::v026g::missions::{Does, Man, PairAct, Presence, Seen, pair_act};

/// A place of the map as the pair with a player reads it.
fn coordinates(at: Vec3) -> [f32; 3] {
    [at.x, at.y, at.z]
}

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
        let with_an_actor = self.acting.stand_of(man);
        let (at, way) = with_an_actor.or_else(|| self.meetings.stand_of(man).map(|stand| (stand.at, stand.way)))?;
        Some(Duty::Meet(Post { at, looks: vec![at + way * LOOKS_M], pace: None, pose: None, seat: None }))
    }

    /// What the games show of one of the two. None: he is dead or gone, and makes no motion any more. A man who is not in
    /// yet is as one who is not calm: he is waited for.
    fn partner(&self, man: usize, view: &MatchView, bots: &Bots, now: u32) -> Option<Man> {
        if matches!(self.standing.bodies.presence(man), Presence::Dead | Presence::Dismissed) {
            return None;
        }
        let Some((place, seen)) = self.men.place_of(man).and_then(|place| Some((place, view.places.get(place)?))) else {
            return Some(Man { feet: Vec3::ZERO, yaw: 0.0, stands_still: false, is_calm: false, sits: false, health: 0.0 });
        };
        // a man of the players' side has no group's watch over him: that he is told calm says all for him
        let is_calm = seen.alive && bots.is_told_calm(place) && bots.is_at_ease(place, now) != Some(false);
        let sits = bots.sits(place);
        Some(Man { feet: seen.feet, yaw: seen.yaw, stands_still: seen.speed() <= STANDS_MPS, is_calm, sits, health: seen.health })
    }

    /// The cast who hold their part out for a player, each with the player's part.
    pub(in crate::v026g::game) fn waiting_for_players(&self) -> BTreeMap<Spot, PlayersPart> {
        self.meetings.waiting().map(|(man, player)| (Spot::Character(man.clone()), player)).collect()
    }

    /// What is seen of the player at this place who has pressed for a pair.
    fn player_of_a_pair(&self, place: usize, view: &MatchView) -> handover::Player {
        let Some(seen) = view.places.get(place).filter(|seen| seen.present && self.lies(place).is_none()) else {
            return handover::Player::Out;
        };
        if !seen.alive {
            return handover::Player::Dead;
        }
        handover::Player::Stands { feet: coordinates(seen.feet), health: seen.health, fires: seen.keys & key::FIRE != 0 }
    }

    /// Where everybody stands but these two, players too.
    fn others(&self, two: [usize; 2], view: &MatchView) -> Vec<Vec3> {
        let places = two.map(|man| self.men.place_of(man));
        let is_other = |place: usize| !places.contains(&Some(place));
        view.places.iter().filter(|seen| seen.present && seen.alive && is_other(seen.place)).map(|seen| seen.feet).collect()
    }
}

impl Game {
    /// The step of a pair: whoever of the cast is in it is asked to make its motion. `at`: the story's time.
    pub(in crate::v026g::game) fn meet(&mut self, mission: &Mission, pairing: &Pairing, parts: &BTreeMap<Name, usize>, at: Duration) {
        // the checker and the list of what is not met yet hold back a mission whose pair has no clips
        let act = pair_act(&mission.shared.motions, pairing.motion.as_ref(), pairing.thing.as_ref());
        let Some(act) = act else {
            return log::error!("Match {:#x}: its motions have no pair for {pairing:?}", self.id);
        };
        let until = at.saturating_add(pairing.within.duration());
        let man = |name| meant_man(&mission.cast, parts, name);
        self.with_people(|game, people| {
            let dropped = match &pairing.partners {
                Partners::Men(names) => people.meetings.ask(names.each_ref().map(man), names.clone(), act, until),
                Partners::Player { man: name, player } => people.meetings.ask_with_player(man(name), name.clone(), *player, act, until),
            };
            game.has_new_duties(people, &dropped);
        });
    }

    /// The player at this place has pressed to make a motion with this man: he turns to him. `at`: the story's time.
    pub(in crate::v026g::game) fn join_pair(&mut self, man: usize, player: usize, at: Duration) {
        let Some(people) = self.own.people_mut() else {
            return;
        };
        let has_joined = people.meetings.with_player(man).is_some_and(|pair| pair.joined(player, at));
        if let (true, Some(place), Some(walkers)) = (has_joined, people.men.place_of(man), self.walkers.as_mut()) {
            walkers.bots.faces(place, Faced::Man(player));
        }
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
            let mut told: Vec<Partners> = open.into_iter().filter_map(|two| game.go_on_with_pair(people, two, &map, &when)).collect();
            let with_players: Vec<usize> = people.meetings.men_with_players().collect();
            told.extend(with_players.into_iter().filter_map(|man| game.go_on_with_a_player(people, man, &when)));
            told
        });
        for partners in told.into_iter().flatten() {
            story.pair_is_over(&partners, when.story);
        }
    }

    /// Who the two are, if the story is to go on.
    fn go_on_with_pair(&mut self, people: &mut People, two: [usize; 2], map: &World, when: &When) -> Option<Partners> {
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
                Does::Breaks => self.break_off(people, &two, when.now),
                Does::Tells => told = Some(Partners::Men(names.clone())),
            }
        }
        told
    }

    /// Who the two are, if the story is to go on.
    fn go_on_with_a_player(&mut self, people: &mut People, man: usize, when: &When) -> Option<Partners> {
        let pair = people.meetings.with_player(man)?;
        let (partners, player_at) = (pair.partners(), pair.player_at());
        let walkers = self.walkers.as_mut()?;
        let view = walkers.bots.view(&when.bots);
        let seen_man = people.partner(man, &view, &walkers.bots, when.bots.clock);
        let seen = handover::Seen {
            at: when.story,
            now_ms: when.bots.clock,
            man: seen_man.map(|man| handover::Man { feet: coordinates(man.feet), faces: forward(man.yaw), is_calm: man.is_calm, health: man.health }),
            player: player_at.map(|place| people.player_of_a_pair(place, &view)),
        };
        let does = people.meetings.look_with_player(man, &seen);
        let mut told = None;
        for does in does {
            match does {
                handover::Does::Moves => self.has_new_duties(people, &[man]),
                handover::Does::Ends => {
                    if let (Some(place), Some(walkers)) = (people.men.place_of(man), self.walkers.as_mut()) {
                        walkers.bots.unfaces(place);
                    }
                    self.has_new_duties(people, &[man]);
                }
                handover::Does::Looks => {
                    if let (Some(place), Some(walkers)) = (people.men.place_of(man), self.walkers.as_mut()) {
                        walkers.bots.faces(place, Faced::NearestPlayer);
                    }
                }
                handover::Does::Begins(clip) => {
                    let began = people.men.place_of(man).and_then(|place| self.plays_a_motion(people, place, clip.row, clip.lasts, when.now));
                    if let (Some(began), Some(pair)) = (began, people.meetings.with_player(man)) {
                        pair.began(began);
                    }
                }
                handover::Does::Breaks => self.break_off(people, &[man], when.now),
                handover::Does::Tells => told = Some(partners.clone()),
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
        // the command ends the pose that each was told: who sat in one is told afterwards to sit on in it
        let sat_in = [first, second].map(|place| people.posed.get(&place).copied().filter(|_| act.seated));
        let after = self.command(people, pair, when.now);
        for (place, row) in [first, second].into_iter().zip(sat_in) {
            // who sits on from an earlier motion keeps the row that he was first told
            if let Some(row) = row {
                people.sat_through.entry(place).or_insert(row);
            }
        }
        people.meetings.began(two, after);
        for (place, partner, stand) in [(first, second, stands[0]), (second, first, stands[1])] {
            if let Some(stand) = stand {
                self.eases_onto(people, place, Some(partner), stand.at, yaw_of([stand.way.x, stand.way.z]), when.now);
            }
        }
        let until = after.saturating_add(u32::try_from(act.lasts.as_millis()).unwrap_or(u32::MAX));
        if let Some(walkers) = self.walkers.as_mut() {
            for place in [first, second] {
                walkers.bots.stands_fast(place, until);
                if act.seated {
                    // the pose is told this much before the motion ends, so that it takes over as that does
                    walkers.bots.plays_on_his_seat(place, when.bots.clock, until.saturating_sub(after.saturating_sub(when.bots.clock)));
                } else {
                    walkers.bots.plays_a_gesture(place, when.bots.clock, until);
                }
            }
        }
    }

    /// The pairs that the man at `place` is in are over: their motions end and each has his own duty again.
    pub(in crate::v026g::game) fn part_pairs_of(&mut self, people: &mut People, place: usize, now: Instant) {
        let is_him = |man: &usize| people.men.place_of(*man) == Some(place);
        let parted: Vec<[usize; 2]> = people.meetings.pairs().filter(|two| two.iter().any(is_him)).collect();
        // a pair with a player, who is no man of the cast
        let holding: Vec<usize> = people.meetings.men_with_players().filter(is_him).collect();
        for two in parted {
            people.meetings.end(two);
            self.break_off(people, &two, now);
            self.has_new_duties(people, &two);
        }
        for man in holding {
            people.meetings.end_with_player(man);
            if let Some(walkers) = self.walkers.as_mut() {
                walkers.bots.unfaces(place);
            }
            self.break_off(people, &[man], now);
            self.has_new_duties(people, &[man]);
        }
    }

    /// Whatever of the motion the living of these men still play ends, and each has his gun back.
    fn break_off(&mut self, people: &mut People, men: &[usize], now: Instant) {
        for &man in men {
            let is_alive = people.standing.bodies.presence(man) == Presence::Alive;
            if let Some(place) = people.men.place_of(man).filter(|_| is_alive) {
                self.command(people, Command::Motion { place: named(place), motion: None }, now);
                self.holds_fast(place, 0);
            }
        }
    }
}

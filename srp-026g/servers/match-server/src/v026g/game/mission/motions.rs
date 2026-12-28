//! What the story has a man of the mission do with his body as he stands: a gesture, a turn, an act.

use std::time::{Duration, Instant};

use ::mission::Name;
use ::mission::story::Gesturing;
use ::mission::{Spot, Whereabouts};
#[cfg(test)]
use mapdata::Vec3;
use mission_rule::{Command, MotionRow};

use super::commands::named;
use super::doors::Stand;
use super::thing::CarriedThing;
use super::{Game, People};
use crate::v026g::bots::Faced;
use crate::v026g::bots::kin::yaw_of;
use crate::v026g::missions::{act_row, gesture_row};
use crate::v026g::missions::unseen::on_map;

impl Game {
    /// For the tests: where the duty of the man at `place` has him stand.
    #[cfg(test)]
    pub(crate) fn duty_point_of(&self, place: usize) -> Option<Vec3> {
        let people = self.own.people()?;
        people.standing.stands_at[people.men.man_at(place)?]
    }

    /// For the tests: where the man at `place` is to stand for a motion of two or at a door, and the yaw that he looks along.
    #[cfg(test)]
    pub(crate) fn stand_of_place(&self, place: usize) -> Option<(Vec3, f32)> {
        let people = self.own.people()?;
        let man = people.men.man_at(place)?;
        let with_another = people.meetings.stand_of(man).map(|stand| (stand.at, yaw_of([stand.way.x, stand.way.z])));
        with_another.or_else(|| people.doors.stand_of(man).map(|stand| (on_map(stand.at), yaw_of(stand.ahead.map(|part| part as f32)))))
    }

    /// The view's pitch of the man at `place`, radians, up positive.
    #[cfg(test)]
    pub(crate) fn pitch_of_place(&mut self, place: usize, other: usize, now: Instant) -> Option<(f32, f32)> {
        let clock = self.bots_clock(self.clock(now)).clock;
        self.walkers.as_ref()?.bots.pitch_of(place, other, clock)
    }

    #[cfg(test)]
    pub(crate) fn stands_of_body(&mut self, place: usize, now: Instant) -> Option<(mapdata::Vec3, f32)> {
        let clock = self.bots_clock(self.clock(now)).clock;
        self.walkers.as_ref()?.bots.stands_of(place, clock)
    }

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

    /// The man at `place` walks to his place at a door and turns square to its leaf.
    pub(super) fn steps_to_a_door(&mut self, place: usize, to: &Stand) {
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.steps_to_door(place, on_map(to.at), yaw_of(to.ahead.map(|part| part as f32)));
        }
    }

    /// The man at `place`, who is at a leaf, takes it. Calm or in a fight, the games play the motion of his hands, and his
    /// bot stands, faces the leaf and holds his fire for so long; a match whose motions have no clip for it holds him so
    /// all the same.
    pub(super) fn works_at_a_door(&mut self, people: &mut People, place: usize, at: &Stand, motion: Option<(MotionRow, Duration)>, lasts: Duration, now: Instant) {
        if !people.has_body(place) {
            return;
        }
        let mut until = self.clock(now);
        if let Some((row, _)) = motion {
            until = self.command(people, Command::Job { place: named(place), motion: Some(row) }, now);
            self.eases_onto(people, place, None, on_map(at.at), yaw_of(at.ahead.map(|part| part as f32)), now);
        }
        if let Some(walkers) = self.walkers.as_mut() {
            let until = until.saturating_add(u32::try_from(lasts.as_millis()).unwrap_or(u32::MAX));
            walkers.bots.works_at_door(place, yaw_of(at.ahead.map(|part| part as f32)), until);
        }
    }

    /// The man at `place` is at a door no more. `plays`: its motion is under way and ends.
    pub(super) fn lets_a_door_go(&mut self, people: &mut People, place: usize, plays: bool, now: Instant) {
        if plays && people.has_body(place) {
            self.command(people, Command::Job { place: named(place), motion: None }, now);
        }
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.lets_door_go(place);
        }
    }

    /// Collects a player or calm bot gesture scheduled on a camera-cut tick so it batches with `Command::Hold`.
    pub(in crate::v026g::game) fn collect_cut_gesture(
        &mut self,
        mission: &::mission::Mission,
        parts: &std::collections::BTreeMap<Name, usize>,
        who: &Name,
        told: &Gesturing,
        batch: &mut super::teleports::CutBatch,
    ) {
        self.with_people(|game, people| {
            let row = gesture_row(&mission.shared.motions, told.gesture.as_str());
            if people.acting.place(who).is_some() {
                if let Some((place, command)) = game.actor_work_cmd(people, who, row.map(|(r, _)| r)) {
                    batch.fresh_player_jobs.insert(place);
                    batch.cut_motions.push(super::teleports::CutMotion { command, bot: None });
                }
                return;
            }
            let man = super::super::story::meant_man(&mission.cast, parts, who);
            if let (Some(place), Some((row, lasts))) = (people.men.place_of(man), row)
                && let Some((command, place, lasts)) = game.prepare_bot_motion(people, place, row, lasts)
            {
                batch.fresh_bot_motions.insert(place);
                batch.cut_motions.push(super::teleports::CutMotion { command, bot: Some((place, lasts)) });
            }
        });
    }

    /// Collects a player or calm bot act scheduled on a camera-cut tick so it batches with `Command::Hold`.
    pub(in crate::v026g::game) fn collect_cut_act(
        &mut self,
        mission: &::mission::Mission,
        parts: &std::collections::BTreeMap<Name, usize>,
        who: &Name,
        act: &Name,
        batch: &mut super::teleports::CutBatch,
    ) {
        self.with_people(|game, people| {
            let row = act_row(&mission.shared.motions, act.as_str());
            if people.acting.place(who).is_some() {
                if let Some((place, command)) = game.actor_work_cmd(people, who, row.map(|(r, _)| r)) {
                    batch.fresh_player_jobs.insert(place);
                    batch.cut_motions.push(super::teleports::CutMotion { command, bot: None });
                }
                return;
            }
            let man = super::super::story::meant_man(&mission.cast, parts, who);
            if let Some(told) = people.mission.shared.motions.acts.get(act) {
                let before = people.standing.postures[man].clone();
                people.standing.postures[man].acts(told.from.as_ref(), told.to.as_ref());
                if people.standing.postures[man] != before {
                    game.has_new_duties(people, &[man]);
                }
            }
            if let (Some(place), Some((row, lasts))) = (people.men.place_of(man), row)
                && let Some((command, place, lasts)) = game.prepare_bot_motion(people, place, row, lasts)
            {
                batch.fresh_bot_motions.insert(place);
                batch.cut_motions.push(super::teleports::CutMotion { command, bot: Some((place, lasts)) });
            }
        });
    }

    /// Collects a calm bot's `Deed::Pose` onto `batch` so `Stow` and `Motion` land together with the cut.
    pub(in crate::v026g::game) fn collect_cut_bot_pose(
        &mut self,
        mission: &::mission::Mission,
        parts: &std::collections::BTreeMap<Name, usize>,
        who: &Name,
        told: &::mission::shared::Bearing,
        batch: &mut super::teleports::CutBatch,
    ) {
        let man = super::super::story::meant_man(&mission.cast, parts, who);
        self.with_people(|game, people| {
            let pose_gun = people.mission.shared.motions.poses.get(&told.pose).and_then(|pose| pose.gun);
            people.standing.postures[man].takes(told, pose_gun);
            game.has_new_duties(people, &[man]);
            let Some(place) = people.men.place_of(man) else {
                return;
            };
            if !people.has_body(place) {
                return;
            }
            let posture = &people.standing.postures[man];
            let away = posture.has_gun_away();
            let of_pastime = people.pastime_bearing(man).and_then(|b| b.gun);
            let ready = posture.keeps_gun_ready(of_pastime);
            if let Some(walkers) = game.walkers.as_mut() {
                walkers.bots.keeps_gun_ready(place, ready);
                walkers.bots.sees_gun(place, !away);
            }
            if let Some(stowed) = people.stows.news(place, away) {
                batch.cut_motions.push(super::teleports::CutMotion {
                    command: Command::Stow { place: named(place), stowed },
                    bot: None,
                });
            }
            if game.walkers.as_ref().is_some_and(|w| w.bots.is_told_calm(place)) {
                let pose = people.pose_of(place);
                let pose = people.as_he_sits_on(place, pose);
                if pose != people.posed.get(&place).copied() {
                    batch.fresh_bot_motions.insert(place);
                    batch.cut_motions.push(super::teleports::CutMotion {
                        command: Command::Motion { place: named(place), motion: pose },
                        bot: None,
                    });
                    match pose {
                        Some(row) => {
                            people.posed.insert(place, row);
                        }
                        None => {
                            people.posed.remove(&place);
                        }
                    }
                }
            }
        });
    }

    /// Prepares a calm bot's motion command for batching with a camera cut instead of sending immediately.
    pub(super) fn prepare_bot_motion(&mut self, people: &People, place: usize, row: mission_rule::MotionRow, lasts: Duration) -> Option<(Command, usize, Duration)> {
        let is_calm = self.walkers.as_ref().is_some_and(|walkers| walkers.bots.is_told_calm(place));
        let has_body = people.has_body(place);
        if !is_calm || !has_body {
            log::warn!(
                "Match {:#x}: dropped cut motion {row:?} for player {place} (calm={is_calm}, has_body={has_body})",
                self.id
            );
            return None;
        }
        Some((Command::Motion { place: named(place), motion: Some(row) }, place, lasts))
    }

    /// Tells the games to play this motion of a man whom they have calm, and his bot that it lasts so long.
    /// Gives the time of the match's clock from which the games have it. None: he is not one whom they show a motion.
    pub(super) fn plays_a_motion(&mut self, people: &mut People, place: usize, row: mission_rule::MotionRow, lasts: Duration, now: Instant) -> Option<u32> {
        let is_calm = self.walkers.as_ref().is_some_and(|walkers| walkers.bots.is_told_calm(place));
        let has_body = people.has_body(place);
        if !is_calm || !has_body {
            log::warn!(
                "Match {:#x}: dropped motion {row:?} for player {place} (calm={is_calm}, has_body={has_body})",
                self.id
            );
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
    pub(super) fn faced(&self, at: &Whereabouts) -> Option<Faced> {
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

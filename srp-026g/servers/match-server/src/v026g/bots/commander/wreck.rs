//! A stage of the commander pass (`commander.rs`): whose turn it is at each thing that men of a mission's group are to wreck. A man
//! is here what his mates have him for, as for the outing (`commander/outing.rs`). He sets out for the thing only while no enemy whom
//! the group knows of watches it.

use std::collections::BTreeMap;
use std::time::Duration;

use mapdata::Vec3;
use mission::Name;

use super::super::alert::{Awareness, Job, Means, Time, Turn, Worker};
use super::super::breach::walk_m;
use super::super::plays::look_into::THERE_M;
use super::super::side_states::SideState;
use super::super::think::alert::Mate;
use super::super::know::one_floor;
use super::super::tactics::Tactics;
use super::super::tuning::Tuning;
use super::super::view::{MatchView, Place, PlaceView, still_eye};
use super::CommanderPass;

/// What the pass knows of the men and of the enemies as it gives the turns.
struct Gives<'a> {
    now: Time,
    view: &'a MatchView,
    tactics: &'a Tactics,
    tuning: &'a Tuning,
    /// The men of the group, as their mates have them.
    mates: Vec<Mate>,
    /// Where the enemies are whom the group knows of now.
    enemies: Vec<Vec3>,
}

impl Gives<'_> {
    /// Whether no enemy near the thing has a shot at whoever works there.
    fn is_open(&self, job: &Job) -> bool {
        let rules = &self.tuning.alert.wreck;
        let cover = Some(self.tuning.cover.rule());
        !self.enemies.iter().any(|&enemy| {
            enemy.distance_xz(job.at) <= rules.watched_within_m.get()
                && self.tactics.shot_reaches(cover, still_eye(enemy, false), still_eye(job.at, true))
        })
    }

    fn men_of<'m>(&'m self, job: &'m Job) -> impl Iterator<Item = &'m Mate> {
        self.mates.iter().filter(|mate| mate.job.as_ref().is_some_and(|his| his.target == job.target))
    }

    fn living(&self, man: Place) -> Option<&PlaceView> {
        self.view.place(man).filter(|him| him.alive)
    }

    /// How the man whose turn it is stands. None: he is dead, or the thing is his no more.
    fn worker(&self, man: Place, job: &Job) -> Option<Worker> {
        let him = self.living(man).filter(|_| self.men_of(job).any(|mate| mate.man == man))?;
        let is_at_it = him.feet.distance_xz(job.at) <= THERE_M && one_floor(him.feet.y, job.at.y);
        Some(Worker { health: him.health, is_at_it })
    }

    /// Who goes next, and his health: of those who do not fight and are well enough the one with the shortest way.
    fn next_man(&self, job: &Job) -> Option<(Place, f32)> {
        let free = self.men_of(job).filter(|mate| !matches!(mate.awareness, Awareness::Fighting { .. }));
        let ways = free.filter_map(|mate| {
            // With as little health as this a man does not set out for a bell either.
            let health = self.living(mate.man)?.health;
            let is_well = health >= self.tuning.alert.bell.badly_hurt.get();
            Some((walk_m(self.tactics, mate.stands, job.at).filter(|_| is_well)?, mate.man, health))
        });
        ways.min_by(|one, other| one.0.total_cmp(&other.0)).map(|(_, man, health)| (man, health))
    }

    /// The turn at the thing from now on, and whether it has just lost a part.
    fn turn(&self, before: Turn, job: &Job, takes: Duration) -> (Turn, bool) {
        let rest = Duration::from_secs_f32(self.tuning.alert.wreck.rest_s.get());
        let is_open = self.is_open(job);
        // He who is at it gives it up where an enemy has come to watch it.
        let him = before.man().filter(|_| is_open).and_then(|man| self.worker(man, job));
        let (turn, is_done) = before.step(self.now, takes, rest, him);
        let next = (turn.can_be_taken(self.now) && is_open).then(|| self.next_man(job)).flatten();
        (next.map_or(turn, |(man, health)| turn.taken_by(man, health, self.now)), is_done)
    }
}

impl CommanderPass<'_> {
    /// A side without an alarm has no job.
    pub(super) fn stage_wreck(&mut self) {
        let Self { slot, now, view, tactics, tuning, .. } = *self;
        let clock = Time::of_clock(now);
        if self.sides.state_mut(slot).features.alert.is_none() {
            return;
        }
        let enemies = self.enemies_sensed_within((tuning.alert.wreck.seen_s.get() * 1000.0) as u32);
        let SideState { features, .. } = self.sides.state_mut(slot);
        let Some(watch) = features.alert.as_mut() else {
            return;
        };
        let mates = self.bots.iter().filter_map(|bot| watch.mate(bot, clock)).collect();
        let gives = Gives { now: clock, view, tactics, tuning, mates, enemies };
        // Only work is done by turns: whoever is to fire at a thing does so on his own.
        let worked_at = gives.mates.iter().filter_map(|mate| mate.job.as_ref()).filter_map(|job| match job.means {
            Means::Work(takes) => Some((&job.target, (job, takes))),
            Means::Fire { .. } => None,
        });
        let jobs: BTreeMap<&Name, (&Job, Duration)> = worked_at.collect();
        watch.turns_only_at(|target| jobs.contains_key(target));
        let mut at_work: BTreeMap<Place, Vec3> = BTreeMap::new();
        for (target, (job, takes)) in jobs {
            let (turn, is_done) = gives.turn(watch.turn_at(target, clock), job, takes);
            if is_done {
                watch.has_wrecked(target.clone());
            }
            at_work.extend(turn.man().map(|man| (man, job.at)));
            watch.has_turn(target.clone(), turn);
        }
        for bot in self.bots.iter_mut() {
            bot.features.alert.goes_to_wreck(at_work.get(&bot.place).copied());
        }
    }

    /// Where the enemies were whom its bots have sensed themselves within so many milliseconds.
    fn enemies_sensed_within(&self, ms: u32) -> Vec<Vec3> {
        let sensed = self.bots.iter().flat_map(|bot| bot.told().iter().filter_map(|told| told.own));
        sensed.filter(|&(_, time)| self.now.saturating_sub(time) <= ms).map(|(at, _)| at).collect()
    }
}

//! A stage of the commander pass (`commander.rs`): whose turn it is at each thing that men of a mission's group are to wreck. A man
//! is here what his mates have him for, as for the outing (`commander/outing.rs`). He sets out for the thing only while no enemy whom
//! the group knows of watches it.

use std::collections::BTreeMap;
use std::time::Duration;

use mapdata::Vec3;
use mission::Name;

use super::super::alert::{Awareness, Job, Time, Worker};
use super::super::breach::walk_m;
use super::super::plays::look_into::THERE_M;
use super::super::side_states::SideState;
use super::super::think::alert::Mate;
use super::super::know::one_floor;
use super::super::view::still_eye;
use super::CommanderPass;

impl CommanderPass<'_> {
    /// A side without an alarm has no job.
    pub(super) fn stage_wreck(&mut self) {
        let Self { slot, now, view, tactics, tuning, .. } = *self;
        let clock = Time::of_clock(now);
        let rules = &tuning.alert.wreck;
        let watched = self.enemies_seen_within((rules.seen_s.get() * 1000.0) as u32);
        let rest = Duration::from_secs_f32(rules.rest_s.get());
        let SideState { features, .. } = self.sides.state_mut(slot);
        let Some(watch) = features.alert.as_mut() else {
            return;
        };
        let mates: Vec<Mate> = self.bots.iter().filter_map(|bot| watch.mate(bot, clock)).collect();
        let jobs: BTreeMap<Name, Job> = mates.iter().filter_map(|mate| mate.job.clone()).map(|job| (job.target.clone(), job)).collect();
        watch.turns_only_at(|target| jobs.contains_key(target));
        let mut at_work: BTreeMap<usize, Vec3> = BTreeMap::new();
        for (target, job) in &jobs {
            let cover = Some(tuning.cover.rule());
            let is_open = !watched.iter().any(|&enemy| {
                enemy.distance_xz(job.at) <= rules.watched_within_m.get()
                    && tactics.shot_reaches(cover, still_eye(enemy, false), still_eye(job.at, true))
            });
            let is_its = |mate: &&Mate| mate.job.as_ref().is_some_and(|his| his.target == *target);
            let living = |man| view.place(man).filter(|him| him.alive);
            let worker = |man| {
                let him = living(man).filter(|_| is_open && mates.iter().filter(is_its).any(|mate| mate.man == man))?;
                let is_at_it = him.feet.distance_xz(job.at) <= THERE_M && one_floor(him.feet.y, job.at.y);
                Some(Worker { health: him.health, is_at_it })
            };
            let turn = watch.turn_at(target, clock);
            let (mut turn, is_done) = turn.step(clock, job.takes, rest, turn.man().and_then(worker));
            if is_done {
                watch.has_wrecked(target.clone());
            }
            if is_open && turn.can_be_taken(clock) {
                let free = mates.iter().filter(is_its).filter(|mate| !matches!(mate.awareness, Awareness::Fighting { .. }));
                let ways = free.filter_map(|mate| {
                    let health = living(mate.man)?.health;
                    let is_well = health >= tuning.alert.bell.badly_hurt.get();
                    Some((walk_m(tactics, mate.stands, job.at).filter(|_| is_well)?, mate.man, health))
                });
                if let Some((_, man, health)) = ways.min_by(|one, other| one.0.total_cmp(&other.0)) {
                    turn = turn.taken_by(man, health, clock);
                }
            }
            if let Some(man) = turn.man() {
                at_work.insert(man, job.at);
            }
            watch.has_turn(target.clone(), turn);
        }
        for bot in self.bots.iter_mut() {
            bot.features.alert.goes_to_wreck(at_work.get(&bot.place).copied());
        }
    }

    /// Where the enemies were whom its bots have sensed themselves within so many milliseconds.
    fn enemies_seen_within(&self, ms: u32) -> Vec<Vec3> {
        let seen = self.bots.iter().flat_map(|bot| bot.told().filter_map(|told| told.own));
        seen.filter(|&(_, time)| self.now.saturating_sub(time) <= ms).map(|(at, _)| at).collect()
    }
}

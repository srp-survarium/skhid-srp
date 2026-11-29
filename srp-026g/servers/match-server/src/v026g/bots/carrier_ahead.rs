//! [carrier ahead] The carriers' static ways home (`Tactics::carrier_static_way`, `carrier_home.rs`) made ahead of the ask, in
//! slices, in the polls after the bots enter.
//!
//! A Collect think asks a battery's way home at its fetch (`collect::carry_forecast`); the first ask for a stand, home and side
//! searched the whole way in that think: 30-47 ms polls on the rev-75 bench (batt-m3-s11's 39.9 ms and 35.1 ms thinks, 99 % of
//! them in that search: the perf profile of 2026-11-29, `private/pvb-343-check/bot-traps-20261125/rev75-profiles-v1.md`). The
//! way's key holds what the search reads and nothing else: the stand's floor, the home's floor, the side, the zones that
//! never switch off (the search's floors are the side's spawn rule and those zones' marks, both fixed for the match). So
//! the same key searched earlier gives the same way: this queue searches each key a fetch can ask (each battery spawner's
//! stand, each team's container as `MatchView::container_of` finds it, each side its bots play) as a sliced search
//! ([`mapdata::grid::SlicedSearch`]: the same floors in the same order as one search, so the same answer), a pop budget a
//! poll ([`POPS_A_POLL`]: a count, not a clock, so runs repeat), and keeps the ways apart from the asked ones' list (never
//! put out by it). A think that asks before the queue got to its key searches as before.
//!
//! Not in the map's load (`plays::memo::MapLoad`): the bots enter once that ends, and the queue's searches (up to a second
//! or more of the thread on a big map) would hold their entry.

use std::collections::VecDeque;

use mapdata::grid::{Search, SlicedSearch};
use mapdata::Vec3;

use super::carrier_home::Key;
use super::tactics::Tactics;

/// Floors the queue's search may pop a poll: a count, not a clock, so runs repeat. A pop of the carrier's search is about
/// 0.25-0.3 us here (batt-m3-s11's 39.9 ms think: one search), so about 2-3 ms a poll.
pub const POPS_A_POLL: usize = 8_000;

/// What the queue did so far, for its line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    /// Keys listed at its start, searched by it, found a way of them, and kept already when it got to them (a think asked
    /// first).
    pub keys: usize,
    pub searched: usize,
    pub found: usize,
    pub kept_already: usize,
    /// Polls it ran in, floors popped, the most one poll took and all of them, ms (the wall clock).
    pub polls: u32,
    pub pops: u64,
    pub most_ms: f32,
    pub ms: f32,
    /// [CPU] All of them on the thread's CPU, ms (TEST ONLY: the bench reads it).
    #[cfg(test)]
    pub cpu_ms: f32,
    /// The match clock of its first and its last poll.
    pub from_ms: Option<u32>,
    pub to_ms: u32,
}

/// The queue: the keys left, the search under way, its counts.
pub struct CarrierAhead {
    left: VecDeque<Key>,
    running: Option<(Key, SlicedSearch)>,
    counts: Counts,
}

impl CarrierAhead {
    /// The keys a fetch can ask on `tactics`' map: for each battery spawner's stand (`Tactics::stand_to_take` of its item, as
    /// the fetch finds the stand of a battery lying there), each team's container (the first of `containers`, by id, with
    /// that team: `MatchView::container_of`) and each side in `sides` of that team (its bots' sides, `Bot::side`), in that
    /// order, each once.
    pub fn begin(tactics: &Tactics, containers: &[(u8, Vec3)], sides: &[(u8, Option<i32>)]) -> Self {
        let mut keys: Vec<Key> = Vec::new();
        for spawner in &tactics.world.map.battery_spawners {
            let Some(stand) = tactics.stand_to_take(spawner.item) else {
                continue;
            };
            for team in 0..2u8 {
                let Some(&(_, home)) = containers.iter().find(|(t, _)| *t == team) else {
                    continue;
                };
                for &(_, side) in sides.iter().filter(|(t, _)| *t == team) {
                    if let Some(key) = tactics.carrier_key(stand, home, side)
                        && !keys.contains(&key)
                    {
                        keys.push(key);
                    }
                }
            }
        }
        let counts = Counts { keys: keys.len(), ..Counts::default() };
        Self { left: keys.into(), running: None, counts }
    }

    /// Whether every key was searched (or found kept).
    pub fn done(&self) -> bool {
        self.left.is_empty() && self.running.is_none()
    }

    pub fn counts(&self) -> &Counts {
        &self.counts
    }

    /// A poll's part at the match clock `clock`: at most `pops` floors popped, the searches that end kept
    /// (`Tactics::keep_carrier_ahead`). Whether the queue is done.
    pub fn run(&mut self, tactics: &Tactics, pops: usize, clock: u32) -> bool {
        if self.done() {
            return true;
        }
        let started = std::time::Instant::now();
        #[cfg(test)]
        let cpu = super::cpu_time::thread();
        self.counts.polls += 1;
        self.counts.from_ms.get_or_insert(clock);
        self.counts.to_ms = clock;
        let mut iters = pops;
        loop {
            if self.running.is_none() {
                let Some(key) = self.left.pop_front() else {
                    break;
                };
                if tactics.carrier_way_kept(key) {
                    self.counts.kept_already += 1;
                    continue;
                }
                match tactics.carrier_search_begin(key) {
                    Ok(search) => self.running = Some((key, search)),
                    Err(answered) => {
                        self.end(tactics, key, answered);
                        continue;
                    }
                }
            }
            let Some((key, search)) = self.running.as_mut() else {
                continue;
            };
            let before = iters;
            let step = tactics.carrier_search_step(*key, search, &mut iters);
            self.counts.pops += (before - iters) as u64;
            match step {
                Some(found) => {
                    let key = *key;
                    self.running = None;
                    self.end(tactics, key, found);
                }
                None => break,
            }
        }
        let ms = started.elapsed().as_secs_f32() * 1000.0;
        self.counts.ms += ms;
        self.counts.most_ms = self.counts.most_ms.max(ms);
        #[cfg(test)]
        {
            let cpu_ns = super::cpu_time::thread().saturating_sub(cpu).as_nanos() as u64;
            self.counts.cpu_ms += cpu_ns as f32 / 1e6;
            super::carrier_home::cpu::add_ahead(cpu_ns);
        }
        self.done()
    }

    fn end(&mut self, tactics: &Tactics, key: Key, found: Search) {
        self.counts.searched += 1;
        self.counts.found += usize::from(matches!(found, Search::Found(_)));
        tactics.keep_carrier_ahead(key, found);
    }

    /// Its line: what it made, in how many polls and how long.
    pub fn line(&self) -> String {
        let c = &self.counts;
        #[cfg(test)]
        let cpu = format!(" ({:.1} ms of the thread's CPU)", c.cpu_ms);
        #[cfg(not(test))]
        let cpu = "";
        format!(
            "carriers' ways home made ahead: {} keys, {} searched ({} ways), {} kept already by a think; {} floors popped in {} polls, from {} to {} ms of the clock; the most in one poll {:.1} ms, {:.1} ms in all{cpu}{}",
            c.keys,
            c.searched,
            c.found,
            c.kept_already,
            c.pops,
            c.polls,
            c.from_ms.unwrap_or(c.to_ms),
            c.to_ms,
            c.most_ms,
            c.ms,
            if self.done() { "" } else { "; not done" }
        )
    }
}

#[cfg(test)]
mod tests {
    use mapdata::{BatterySpawner, MapData, Vec3};

    use super::*;
    use crate::v026g::bots::tactics::tests::{box_zone, field_with};

    /// [carrier ahead] Every way the queue makes ahead, its searches in slices of a few floors a poll, is the way a think's own
    /// search gives for the same stand, home and side, point for point, and no way where that has none (a home ringed by a
    /// zone on all match); an ask then reads it without a search, served by the way made ahead.
    #[test]
    fn the_carriers_ways_made_ahead_are_the_thinks_own_searches() {
        let batteries = [Vec3::new(10.0, 0.0, 10.0), Vec3::new(60.0, 0.0, 30.0), Vec3::new(30.0, 0.0, 20.0)];
        let containers = vec![(0u8, Vec3::new(6.0, 0.0, 20.0)), (1u8, Vec3::new(74.0, 0.0, 20.0))];
        let sides = [(0u8, Some(0)), (1u8, Some(1)), (1u8, None)];
        let world = |zoned: bool| {
            field_with(|map: &mut MapData| {
                map.battery_spawners
                    .extend(batteries.map(|at| BatterySpawner { position: at, item: at, layer: "default".into() }));
                if zoned {
                    map.zones.push(box_zone("ring", Vec3::new(74.0, 0.0, 20.0), Vec3::new(3.0, 3.0, 3.0), 0.5));
                }
            })
        };
        for zoned in [false, true] {
            let ahead_tactics = Tactics::new(world(zoned), 1.0);
            let think_tactics = Tactics::new(world(zoned), 1.0);
            let mut ahead = CarrierAhead::begin(&ahead_tactics, &containers, &sides);
            assert_eq!(ahead.counts().keys, 9, "3 batteries, 3 (team, side) pairs");
            let mut clock = 0;
            while !ahead.run(&ahead_tactics, 37, clock) {
                clock += 5;
            }
            let counts = *ahead.counts();
            assert_eq!((counts.searched, counts.kept_already), (9, 0));
            assert!(counts.polls > 20, "in slices: {counts:?}");
            let mut no_way = [0, 0];
            for battery in batteries {
                let stand = think_tactics.stand_to_take(battery).expect("a stand");
                for (team, side) in sides {
                    let home = containers.iter().find(|(t, _)| *t == team).unwrap().1;
                    let made = ahead_tactics.carrier_static_way(stand, home, side, false);
                    let searched = think_tactics.carrier_static_way(stand, home, side, true);
                    assert!(made.is_some(), "kept ahead: {battery:?} {side:?}");
                    assert_eq!(made, searched, "zoned {zoned}: {battery:?} {side:?}");
                    no_way[usize::from(zoned)] += usize::from(searched == Some(None));
                }
            }
            let no_way = no_way[usize::from(zoned)];
            if zoned {
                // Team 1's home ringed by the zone: none of its ways (its two sides, three batteries) gets in.
                assert!(no_way >= 6, "{no_way}");
            }
            let asked = ahead_tactics.carrier_way_counts();
            assert_eq!((asked.ahead, asked.kept, asked.missed, asked.searched), (9, 0, 0, 0));
            assert_eq!(counts.found, 9 - no_way);
        }
    }
}

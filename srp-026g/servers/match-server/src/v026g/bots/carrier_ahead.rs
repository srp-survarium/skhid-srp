//! [carrier ahead] The carriers' static ways home (`Tactics::carrier_static_way`, `carrier_home.rs`) a fetch is about to ask,
//! made ahead of the ask in slices, in the polls.
//!
//! A Collect think asks a battery's way home at its fetch (`collect::carry_forecast`); the first ask for a stand, home and side
//! searched the whole way in that think: 30-47 ms polls on the rev-75 bench (batt-m3-s11's 39.9 ms and 35.1 ms thinks, 99 % of
//! them in that search: the perf profile of 2026-11-29, `private/pvb-343-check/bot-traps-20261125/rev75-profiles-v1.md`). The
//! way's key holds what the search reads and nothing else (the stand's floor, the home's floor, the side, the zones that never
//! switch off), so the same key searched earlier gives the same way, and the map's ways are kept for its matches
//! (`TacticsBase::carrier_ways`).
//!
//! The keys a fetch asks are those of a battery lying somewhere: its stand (`Tactics::stand_to_take` of where it lies), the
//! fetching team's container (`MatchView::container_of`: the first by id with that team) and the fetcher's side. So when a
//! battery comes to lie at a new place (it spawns, a carrier drops it), this queue lists that stand's key for each team's home
//! and each side its bots play, and searches the keys not kept as sliced searches ([`mapdata::grid::SlicedSearch`]: the same
//! floors in the same order as one search, so the same answer), a pop budget a poll ([`POPS_A_POLL`]: a count, not a clock,
//! so runs repeat). Every key of the map ahead (each spawner, at the match's start) cost 7.0 ms a second of batt-m3-s11's thread
//! CPU for the 2-11 keys its thinks asked.
//!
//! A fetch that asks before the queue got to its key leaves it to the queue (`plays::memo::Memo::carrier_way_due`), which takes it next,
//! and asks again at its next think (`plays/collect.rs`): no fetch searches a whole way. A commander's pass can offer a battery
//! in the very poll it comes to lie: on level_06 (batteries, seed 8, 104.0 s) the fetch's own search was 27.6 ms of a 44.5 ms
//! poll, its bot 42.8 m off, and the queue had the same way 7 polls later.
//!
//! In Artifact Hunt the queue lists nothing by itself: it makes the ways home from the places in zones that are on all match, as they are
//! asked for (`plays::Ctx::bears_carry_home`).
//!
//! The batteries' places read here are the match's (the tracker's), not what a bot knows: they choose only what is worked out
//! ahead, never an answer.

use std::collections::VecDeque;

use mapdata::grid::{Search, SlicedSearch};
use mapdata::Vec3;

use super::carrier_home::Key;
use super::side::{Side, Team};
use super::tactics::Tactics;
use super::view::BatteryState;

/// Floors the queue's search may pop a poll: a count, not a clock, so runs repeat. A pop of the carrier's search is about
/// 0.4 us here (batt-m3-s11: 3.05 M pops in 1.27 s), so about 3 ms a poll.
pub(super) const POPS_A_POLL: usize = 8_000;

/// What the queue did so far, for its line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Counts {
    /// Batteries seen to lie at a new place, keys listed for them, searched by the queue, found a way of them, and kept
    /// already when it got to them (a think, or an earlier match on the map, made it).
    new_places: usize,
    keys: usize,
    searched: usize,
    found: usize,
    kept_already: usize,
    /// Keys the thinks left to it, put first.
    asked: usize,
    /// Polls it searched in, floors popped, the most one poll took and all of them, ms (the wall clock).
    polls: u32,
    pops: u64,
    most_ms: f32,
    ms: f32,
    /// [CPU] All of them on the thread's CPU, ms (TEST ONLY: the bench reads it).
    #[cfg(test)]
    cpu_ms: f32,
}

/// The queue: each team's home and its bots' sides, the batteries' places seen, the keys left, the search under way.
pub(super) struct CarrierAhead {
    homes: Vec<(Team, Vec3)>,
    /// The bots' sides, each with its side of the map.
    sides: Vec<(Side, Option<i32>)>,
    lying: Vec<Option<Vec3>>,
    left: VecDeque<Key>,
    running: Option<(Key, SlicedSearch)>,
    counts: Counts,
}

impl CarrierAhead {
    /// The queue for the containers `containers` (by id, (team, place): each team's home is the first with it, as
    /// `MatchView::container_of` finds it) and the (side, map side) pairs of the bots (`Bot::map_side`), nothing listed yet.
    pub(super) fn begin(containers: &[(Team, Vec3)], sides: &[(Side, Option<i32>)]) -> Self {
        let mut homes: Vec<(Team, Vec3)> = Vec::new();
        for &(team, at) in containers {
            if !homes.iter().any(|(t, _)| *t == team) {
                homes.push((team, at));
            }
        }
        Self { homes, sides: sides.to_vec(), lying: Vec::new(), left: VecDeque::new(), running: None, counts: Counts::default() }
    }

    /// The (side, map side) pair of a bot that came after the queue was begun, after those it has. Nothing to do for one it
    /// has; for another the batteries that lie now are looked at again, at the next [`Self::watch`].
    pub(super) fn add_side(&mut self, side: Side, map_side: Option<i32>) {
        if !self.sides.contains(&(side, map_side)) {
            self.sides.push((side, map_side));
            self.lying.clear();
        }
    }

    /// TEST ONLY: the sides it has.
    #[cfg(test)]
    pub(super) fn sides(&self) -> &[(Side, Option<i32>)] {
        &self.sides
    }

    /// Lists the keys of every battery of `batteries` that lies at a place it did not lie at the last call: its stand, for
    /// each team's home and each side of that team, each key once (not while listed, under way or kept).
    pub(super) fn watch(&mut self, tactics: &Tactics, batteries: &[BatteryState]) {
        if self.lying.len() < batteries.len() {
            self.lying.resize(batteries.len(), None);
        }
        for (i, state) in batteries.iter().enumerate() {
            let now = match state {
                BatteryState::Free(at) => Some(*at),
                BatteryState::Carried(_) | BatteryState::Home(_) => None,
            };
            if self.lying[i] == now {
                continue;
            }
            self.lying[i] = now;
            let Some(at) = now else {
                continue;
            };
            self.counts.new_places += 1;
            let Some(stand) = tactics.stand_to_take(at) else {
                continue;
            };
            for &(team, home) in &self.homes {
                for &(_, map_side) in self.sides.iter().filter(|(side, _)| *side == Side::Team(team)) {
                    let Some(key) = tactics.carrier_key(stand, home, map_side) else {
                        continue;
                    };
                    let under_way = self.running.as_ref().is_some_and(|(k, _)| *k == key);
                    if under_way || self.left.contains(&key) || tactics.carrier_way_kept(key) {
                        continue;
                    }
                    self.counts.keys += 1;
                    self.left.push_back(key);
                }
            }
        }
    }

    /// Whether nothing is listed or under way.
    fn idle(&self) -> bool {
        self.left.is_empty() && self.running.is_none()
    }

    #[cfg(test)]
    fn counts(&self) -> &Counts {
        &self.counts
    }

    /// The ways the thinks wait for, put first in the order asked. The search under way goes on: it ends in its own floors, whatever
    /// is asked.
    pub(super) fn put_first(&mut self, tactics: &Tactics, asked: Vec<Key>) {
        for key in asked.into_iter().rev() {
            if self.running.as_ref().is_some_and(|(k, _)| *k == key) || tactics.carrier_way_kept(key) {
                continue;
            }
            let listed = self.left.len();
            self.left.retain(|k| *k != key);
            self.counts.keys += usize::from(self.left.len() == listed);
            self.counts.asked += 1;
            self.left.push_front(key);
        }
    }

    /// A poll's part: at most `pops` floors popped, the searches that end kept (`Tactics::keep_carrier_ahead`).
    pub(super) fn run(&mut self, tactics: &Tactics, pops: usize) {
        if self.idle() {
            return;
        }
        let _falls_scope = super::search::FallsClosedScope::enter();
        let started = std::time::Instant::now();
        #[cfg(test)]
        let cpu = super::cpu_time::thread();
        self.counts.polls += 1;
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
    }

    fn end(&mut self, tactics: &Tactics, key: Key, found: Search) {
        self.counts.searched += 1;
        self.counts.found += usize::from(matches!(found, Search::Found(_)));
        tactics.keep_carrier_ahead(key, found);
    }

    /// Its line: what it listed and made, in how many polls and how long.
    #[cfg(test)]
    pub(super) fn line(&self) -> String {
        let c = &self.counts;
        #[cfg(test)]
        let cpu = format!(" ({:.1} ms of the thread's CPU)", c.cpu_ms);
        #[cfg(not(test))]
        let cpu = "";
        format!(
            "carriers' ways home made ahead: {} batteries at new places, {} keys listed, {} searched ({} ways), {} kept already, {} put first for a think; {} floors popped in {} polls, the most in one poll {:.1} ms, {:.1} ms in all{cpu}{}",
            c.new_places,
            c.keys,
            c.searched,
            c.found,
            c.kept_already,
            c.asked,
            c.pops,
            c.polls,
            c.most_ms,
            c.ms,
            if self.idle() { "" } else { "; some under way" }
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mapdata::{BatterySpawner, MapData, Vec3};
    use survarium::v026g::maps::Sides;

    use super::*;
    use crate::v026g::bots::tactics::tests::{box_zone, field_with};

    const BATTERIES: [Vec3; 3] = [Vec3::new(10.0, 0.0, 10.0), Vec3::new(60.0, 0.0, 30.0), Vec3::new(30.0, 0.0, 20.0)];
    const SIDES: [(Side, Option<i32>); 3] = [(Side::FIRST, Some(0)), (Side::SECOND, Some(1)), (Side::SECOND, None)];

    /// Each team's home is its first container; team 1's second is never one.
    fn containers() -> Vec<(Team, Vec3)> {
        vec![(Team::First, Vec3::new(6.0, 0.0, 20.0)), (Team::Second, Vec3::new(74.0, 0.0, 20.0)), (Team::Second, Vec3::new(70.0, 0.0, 5.0))]
    }

    fn world(zoned: bool) -> Arc<mapdata::World> {
        field_with(|map: &mut MapData| {
            map.battery_spawners.extend(BATTERIES.map(|at| BatterySpawner { position: at, item: at, layer: "default".into() }));
            if zoned {
                map.zones.push(box_zone("ring", Vec3::new(74.0, 0.0, 20.0), Vec3::new(3.0, 3.0, 3.0), 0.5));
            }
        })
    }

    /// The queue run to its end in polls of `pops` floors: the polls it took.
    fn run_out(ahead: &mut CarrierAhead, tactics: &Tactics, pops: usize) -> u32 {
        let mut polls = 0;
        while !ahead.idle() {
            ahead.run(tactics, pops);
            polls += 1;
        }
        polls
    }

    /// [carrier ahead] Every way the queue makes ahead for the batteries lying, its searches in slices of a few floors a poll,
    /// is the way a think's own search gives for the same stand, home and side, point for point, and no way where that has
    /// none (a home ringed by a zone on all match); an ask then reads it without a search, served by the way made ahead.
    #[test]
    fn the_carriers_ways_made_ahead_are_the_thinks_own_searches() {
        let lying: Vec<BatteryState> = BATTERIES.iter().map(|&at| BatteryState::Free(at)).collect();
        for zoned in [false, true] {
            let ahead_tactics = Tactics::new(world(zoned), 1.0);
            let think_tactics = Tactics::new(world(zoned), 1.0);
            let mut ahead = CarrierAhead::begin(&containers(), &SIDES);
            ahead.watch(&ahead_tactics, &lying);
            assert_eq!(ahead.counts().keys, 9, "3 batteries, 3 (team, side) pairs, each team's first container");
            let polls = run_out(&mut ahead, &ahead_tactics, 37);
            let counts = *ahead.counts();
            assert_eq!((counts.searched, counts.kept_already), (9, 0));
            assert!(polls > 20, "in slices: {polls} polls, {counts:?}");
            let mut no_way = 0;
            for battery in BATTERIES {
                let stand = think_tactics.stand_to_take(battery).expect("a stand");
                for (side, map_side) in SIDES {
                    let home = containers().iter().find(|&&(team, _)| Side::Team(team) == side).unwrap().1;
                    let made = ahead_tactics.carrier_static_way(stand, home, map_side, false);
                    let searched = think_tactics.carrier_static_way(stand, home, map_side, true);
                    assert!(made.is_some(), "kept ahead: {battery:?} {map_side:?}");
                    assert_eq!(made, searched, "zoned {zoned}: {battery:?} {map_side:?}");
                    no_way += usize::from(searched == Some(None));
                }
            }
            if zoned {
                // Team 1's home ringed by the zone: none of its ways (its two sides, three batteries) gets in.
                assert!(no_way >= 6, "{no_way}");
            }
            let asked = ahead_tactics.carrier_way_counts();
            assert_eq!((asked.ahead, asked.kept, asked.missed, asked.searched), (9, 0, 0, 0));
            assert_eq!(counts.found, 9 - no_way);
        }
    }

    /// [carrier ahead] A side that comes after the queue began gets the keys of the batteries already lying; one it has
    /// changes nothing.
    #[test]
    fn a_side_that_comes_later_gets_the_ways_of_the_batteries_lying() {
        let tactics = Tactics::new(world(false), 1.0);
        let mut ahead = CarrierAhead::begin(&containers(), &SIDES[..1]);
        let lying = [BatteryState::Free(BATTERIES[0])];
        ahead.watch(&tactics, &lying);
        assert_eq!(ahead.counts().keys, 1);
        for (side, keys) in [(SIDES[0], 1), (SIDES[1], 2)] {
            ahead.add_side(side.0, side.1);
            ahead.watch(&tactics, &lying);
            assert_eq!(ahead.counts().keys, keys, "{side:?}");
        }
        assert_eq!(ahead.sides(), &SIDES[..2]);
    }

    /// [carrier ahead] The queue lists a battery's keys when it comes to lie at a new place, and only then: the same places
    /// again list nothing, a battery carried lists nothing, the same battery dropped at another place lists that place's keys;
    /// keys kept already (by a think) are not listed.
    #[test]
    fn the_queue_lists_a_battery_where_it_comes_to_lie() {
        let tactics = Tactics::new(world(false), 1.0);
        let mut ahead = CarrierAhead::begin(&containers(), &SIDES);
        let home0 = containers()[0].1;
        let stand0 = tactics.stand_to_take(BATTERIES[0]).unwrap();
        // A think searched battery 0's way for team 0 first.
        assert!(tactics.carrier_static_way(stand0, home0, Some(0), true).is_some());
        let mut states = vec![BatteryState::Free(BATTERIES[0]), BatteryState::Home(0)];
        ahead.watch(&tactics, &states);
        assert_eq!(ahead.counts().keys, 2, "team 1's two sides; team 0's kept");
        ahead.watch(&tactics, &states);
        assert_eq!(ahead.counts().keys, 2, "the same places again");
        run_out(&mut ahead, &tactics, 5_000);
        states[0] = BatteryState::Carried(None);
        ahead.watch(&tactics, &states);
        assert_eq!(ahead.counts().keys, 2, "carried");
        states[0] = BatteryState::Free(BATTERIES[1]);
        ahead.watch(&tactics, &states);
        assert_eq!(ahead.counts().keys, 5, "dropped at battery 1's place: its three keys");
        assert_eq!(ahead.counts().new_places, 2);
    }

    /// [carrier ahead] The ways put first are searched next in their order, before the keys listed earlier, each once; the search
    /// under way goes on from where it is, not begun again when its own key is asked.
    #[test]
    fn a_way_a_think_waits_for_is_searched_next() {
        let tactics = Tactics::new(world(false), 1.0);
        let home = containers()[0].1;
        let keys = BATTERIES.map(|at| tactics.carrier_key(tactics.stand_to_take(at).unwrap(), home, Some(0)).unwrap());
        let mut ahead = CarrierAhead::begin(&containers(), &[(Side::FIRST, Some(0))]);
        ahead.watch(&tactics, &BATTERIES.map(BatteryState::Free));
        ahead.run(&tactics, 37);
        let left = |ahead: &CarrierAhead| ahead.left.iter().copied().collect::<Vec<_>>();
        let under_way = |ahead: &CarrierAhead| ahead.running.as_ref().map(|(key, _)| *key);
        assert_eq!((under_way(&ahead), left(&ahead)), (Some(keys[0]), vec![keys[1], keys[2]]));
        ahead.put_first(&tactics, vec![keys[0], keys[2]]);
        assert_eq!((under_way(&ahead), left(&ahead)), (Some(keys[0]), vec![keys[2], keys[1]]));
        while !tactics.carrier_way_kept(keys[2]) {
            assert!(!tactics.carrier_way_kept(keys[1]), "battery 2's goes first");
            ahead.run(&tactics, 37);
        }
        run_out(&mut ahead, &tactics, 37);
        ahead.put_first(&tactics, keys.to_vec());
        assert!(ahead.idle(), "kept ways are not searched again");
        let counts = *ahead.counts();
        assert_eq!((counts.keys, counts.searched, counts.kept_already, counts.asked), (3, 3, 0, 1));
    }

    /// [carrier ahead] The ways are the map's: a way one match searched, or made ahead, serves the next match on the same base
    /// without a search, counted by who made it.
    #[test]
    fn a_carriers_way_serves_the_next_match_on_the_map() {
        let base = Arc::new(crate::v026g::bots::tactics::TacticsBase::build(world(false), 1.0));
        let (first, second) = (Tactics::of(base.clone(), Sides::Teams), Tactics::of(base, Sides::Teams));
        // Battery 2 (in the field's middle) has a way to team 0's home.
        let stand = first.stand_to_take(BATTERIES[2]).unwrap();
        let home = containers()[0].1;
        let searched = first.carrier_static_way(stand, home, Some(0), true);
        assert!(searched.as_ref().is_some_and(Option::is_some));
        assert_eq!(second.carrier_static_way(stand, home, Some(0), false), searched);
        let asks = second.carrier_way_counts();
        assert_eq!((asks.kept, asks.ahead, asks.missed, asks.searched), (1, 0, 0, 0));
        assert_eq!(first.carrier_way_counts().searched, 1);
        let mut ahead = CarrierAhead::begin(&containers(), &[(Side::SECOND, Some(1))]);
        ahead.watch(&first, &[BatteryState::Free(BATTERIES[1])]);
        run_out(&mut ahead, &first, 5_000);
        let stand1 = first.stand_to_take(BATTERIES[1]).unwrap();
        assert!(second.carrier_static_way(stand1, containers()[1].1, Some(1), false).is_some());
        assert_eq!(second.carrier_way_counts().ahead, 1);
    }
}

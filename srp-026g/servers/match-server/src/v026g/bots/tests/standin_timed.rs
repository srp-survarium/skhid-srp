//! The stand-in's timed batteries (mode 3), as the game's rule makes them (`match_time_vi_spawn_rule`'s tick 0x3148A0,
//! `docs/notes/rules_and_score.md`): the stations in play and each battery's spawner drawn at the start from the match id
//! ([`mapdata::stations::draw`]), then one battery every `vi_spawn_time` give or take `vi_spawn_variation`, until all are
//! placed.
//!
//! The tick, in match ms on the 50 ms grid the games tick on:
//! - at the match's start the next battery is due one period on (`start + every`);
//! - at every instant `now` with `(give - start + now) % every == 0` (a period's mark, `give` before each multiple of the
//!   period) the due time is drawn again, `now` plus a number below `2 * give`, on the rule's generator after the draw;
//! - when `now` reaches the due time the next battery comes at its spawner and the due time moves on one period.
//!
//! So battery `k` (from 1) comes `k` periods after the start, give or take `give`; a human sees the match clock and a
//! message at each battery, not the due time.

use mapdata::math::Vec3;
use mapdata::stations::{Drawn, Generator};

/// How the stand-in places a match's timed batteries.
#[derive(Clone, Debug)]
pub(crate) enum TimedRule {
    /// The game's rule, from the stations' draw (map data of version 9 or later).
    Drawn(TimedSpawns),
    /// Map data before version 9 has no draw: the stand-in's rule before it learned the game's, so a Timed cell on that
    /// data runs as it did (and two arms of one bench compare).
    InTurn(InTurn),
}

impl TimedRule {
    /// The batteries placed so far: `placed` of them; at `now`, where the next comes, if it comes now.
    pub(crate) fn tick(&mut self, now: u32, placed: usize) -> Option<Vec3> {
        match self {
            Self::Drawn(rule) => rule.tick(now, placed),
            Self::InTurn(rule) => rule.tick(now, placed),
        }
    }

    /// What a player sees of the rule with `placed` batteries come ([`TimedSpawns::clock`]). The old rule starts at 0
    /// with no give and no end, so its next mark is its next battery.
    pub(crate) fn clock(&self, placed: usize) -> Option<crate::v026g::bots::view::BatteryClock> {
        match self {
            Self::Drawn(rule) => rule.clock(placed),
            Self::InTurn(rule) => Some(crate::v026g::bots::view::BatteryClock {
                start: 0,
                every_ms: rule.every,
                give_ms: 0,
                placed: placed as u32,
                total: u32::MAX,
            }),
        }
    }

    /// The stations in play, by station; `None` for the old rule, which has no draw (every station may be).
    pub(crate) fn in_play(&self) -> Option<&[bool]> {
        match self {
            Self::Drawn(rule) => Some(&rule.in_play),
            Self::InTurn(_) => None,
        }
    }
}

/// The stand-in's old rule: one battery every `every` ms from `every` on, by the stations in turn, 1.5 m off each, with
/// no end.
#[derive(Clone, Debug)]
pub(crate) struct InTurn {
    stations: Vec<Vec3>,
    next: u32,
    every: u32,
}

impl InTurn {
    pub(crate) fn new(stations: Vec<Vec3>, every: u32) -> Self {
        Self { stations, next: every, every }
    }

    fn tick(&mut self, now: u32, placed: usize) -> Option<Vec3> {
        if now < self.next || self.stations.is_empty() {
            return None;
        }
        self.next += self.every;
        Some(self.stations[placed % self.stations.len()] + Vec3::new(1.5, 0.3, 0.0))
    }
}

/// A match's timed batteries.
#[derive(Clone, Debug)]
pub(crate) struct TimedSpawns {
    /// By battery, where it comes: its spawner's battery place.
    places: Vec<Vec3>,
    /// By station, in play.
    pub(crate) in_play: Vec<bool>,
    generator: Generator,
    every_ms: u32,
    give_ms: u32,
    clock: Clock,
}

/// The rule's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clock {
    /// The match has not started.
    Waiting,
    /// Started at `start`; the next battery due at `due`.
    Running { start: u32, due: u32 },
}

impl TimedSpawns {
    /// From the match's draw on `map` ([`mapdata::stations::draw`]), with the mode's `every_ms` and `give_ms`.
    pub(crate) fn new(drawn: Drawn, battery_places: &[Vec3], every_ms: u32, give_ms: u32) -> Self {
        Self {
            places: drawn.spawners.iter().map(|&s| battery_places[s as usize]).collect(),
            in_play: drawn.in_play,
            generator: drawn.generator,
            every_ms: every_ms.max(1),
            give_ms,
            clock: Clock::Waiting,
        }
    }

    /// The batteries placed so far: `placed` of them; at `now` (the rule's tick), where the next comes, if it comes now.
    pub(crate) fn tick(&mut self, now: u32, placed: usize) -> Option<Vec3> {
        let (start, mut due) = match self.clock {
            Clock::Waiting => {
                self.clock = Clock::Running { start: now, due: now + self.every_ms };
                return None;
            }
            Clock::Running { start, due } => (start, due),
        };
        if placed >= self.places.len() {
            return None;
        }
        if (self.give_ms.wrapping_sub(start).wrapping_add(now)) % self.every_ms == 0 {
            due = now + self.generator.below(self.give_ms.saturating_mul(2));
        }
        let came = (now >= due).then(|| {
            due += self.every_ms;
            self.places[placed]
        });
        self.clock = Clock::Running { start, due };
        came
    }

    /// The match's start, once it started.
    pub(crate) fn start(&self) -> Option<u32> {
        match self.clock {
            Clock::Waiting => None,
            Clock::Running { start, .. } => Some(start),
        }
    }

    /// What a player sees of the rule with `placed` batteries come, once it started (`game/driven.rs` reads the same of
    /// the worlds).
    pub(crate) fn clock(&self, placed: usize) -> Option<crate::v026g::bots::view::BatteryClock> {
        self.start().map(|start| crate::v026g::bots::view::BatteryClock {
            start,
            every_ms: self.every_ms,
            give_ms: self.give_ms,
            placed: placed as u32,
            total: self.places.len() as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapdata::project::{Station, StationDraw};

    fn map() -> (Vec<Station>, Vec<Vec3>) {
        let stations = (0..4)
            .map(|i| Station {
                position: Vec3::new(i as f32 * 30.0, 0.0, 0.0),
                draw: Some(StationDraw { weight: [5, 5, 10, 10][i], spawners: (0..6).map(|k| (i * 6 + k) as u32).collect() }),
            })
            .collect();
        let places = (0..24).map(|s| Vec3::new((s / 6) as f32 * 30.0 + 1.0, 0.0, (s % 6) as f32)).collect();
        (stations, places)
    }

    /// Ten batteries, battery `k` within `give` of `k` periods after the start, each at a spawner of a station in play.
    #[test]
    fn a_battery_comes_each_period_give_or_take_at_a_station_in_play() {
        let (stations, places) = map();
        for match_id in [1u32, 0x8000_1234, 0xFFFF_FFFF] {
            let drawn = mapdata::stations::draw(&stations, match_id, 3, 10).unwrap();
            let mut rule = TimedSpawns::new(drawn, &places, 60_000, 10_000);
            let mut came = Vec::new();
            let mut now = 2_000;
            while now < 900_000 {
                if let Some(at) = rule.tick(now, came.len()) {
                    came.push((now, at));
                }
                now += 50;
            }
            assert_eq!(came.len(), 10, "{match_id:#x}");
            let start = rule.start().unwrap();
            for (k, &(at_ms, at)) in came.iter().enumerate() {
                let mark = start + 60_000 * (k as u32 + 1);
                assert!(at_ms + 10_000 >= mark && at_ms <= mark + 10_000, "battery {k} at {at_ms}, its mark {mark}");
                let station = (at.x / 30.0) as usize;
                assert!(rule.in_play[station], "battery {k} by a station not in play");
            }
        }
    }

    /// With no draw (map data before version 9): a battery every 20 s by the stations in turn, the next due known
    /// throughout, with no end.
    #[test]
    fn with_no_draw_a_battery_comes_every_period_by_the_stations_in_turn() {
        let (stations, _) = map();
        let mut rule = TimedRule::InTurn(InTurn::new(stations.iter().map(|s| s.position).collect(), 20_000));
        let mut came = Vec::new();
        let mut now = 0;
        while now <= 240_000 {
            assert_eq!(rule.clock(came.len()).and_then(|clock| clock.next_mark()), Some(20_000 * (came.len() as u32 + 1)));
            if let Some(at) = rule.tick(now, came.len()) {
                came.push((now, at));
            }
            now += 50;
        }
        assert_eq!(came.len(), 12);
        for (k, &(at_ms, at)) in came.iter().enumerate() {
            assert_eq!(at_ms, 20_000 * (k as u32 + 1));
            assert_eq!(at, stations[k % 4].position + Vec3::new(1.5, 0.3, 0.0));
        }
    }
}

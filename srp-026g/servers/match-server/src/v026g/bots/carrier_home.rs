//! [bot traps] A battery carrier's way home forecast from the take on: taken, taken to wait a zone out on the way, or left.
//!
//! A carrier walks without sprint and jumps no higher than its standing jump (`RouteFilter::without_sprint`,
//! [`mapdata::grid::STANDING_JUMP_M`]), at the body's forward walk (`Kinematics::walk`, the client's speeds), off the other
//! sides' spawn areas and the floors the zones shut as it gets to them. Measured (2026-11-25, Vostok's battery cell, seed 2,
//! at ce6f992df, `private/pvb-343-check/bot-traps-20261125`): bot 12 chose the battery at (-8.8, 6.0, -20.5) at 38.2 s with
//! its way home open; a zone that switches came on round it as it took it (it walked out of the zone's floors at 42.8 s),
//! every search for the way home failed from 41.8 s, it searched again for 22 s and let go, and a mate took the battery
//! again. Checks of the way as the zones stood at the choice (a whole search, the regions) passed it at 38.2 s: what shut
//! the way was the zones' schedule during the carry.
//!
//! So the forecast walks the carrier's way home as the schedule will have it ([`forecast`]): the way over the floors open
//! all match (`Tactics::carrier_static_way`, one search a stand and side, its path never pulled straight: a pull spends
//! walk ticks the poll's other routes share), stepped at the carrier's walk from the time it takes the battery. A floor a
//! switching zone shuts when the carrier gets there:
//! - **hold** when the schedule opens it (`Hazards::gate_end`, the zones' spans from the game data) within the carrier's
//!   gate wait (`home_gate_max_ms`) and the floor before it stays dry the while: the carrier waits there and goes on, as a
//!   player waits out a cloud;
//! - **refuse** when it does not, unless the drive's search finds a way round it then (`path::way_exists`, one search at a
//!   shut floor only, its route never made).
//!
//! Collect asks it at the fetch, before the walk in, and again at the take (`collect.rs`), and leaves a refused battery (set
//! aside like a battery no way leads to). The forecast is not in the candidates' test: there it runs 30 s and more ahead
//! (the walk there and the carry) and turned batteries a bot could take later into refusals now (Vostok's battery cells,
//! seeds 1 and 3: bots 13-89 m off, and a detour search for every battery at every commander pass). [OB1] Its static part
//! is: a battery whose static way the map keeps as none is no Collect candidate for that side (`Ctx::collect_block`, read
//! only, never searched), since it does not depend on the time and the fetch would leave the battery at once. Before, the
//! battery was set aside 20 s by each bot whose fetch left it, and on School's pit battery (58a6ff4d, 352-889 s) 59 Collect
//! plays of 11 bots of both teams ended at the fetch. A carrier whose way home a zone shut all the same holds still for
//! the schedule's opening (`collect::Strand::Gate`) instead of searching every 0.5 s. Not for a battery taken by a crossing
//! into a zone or an energy core's own walk in: their rules weigh the zones themselves.

use std::sync::Arc;

use mapdata::{NodeId, Vec3};

/// The step the way is walked in, m.
const STEP_M: f32 = 1.0;

/// Static ways kept at most, a map: the oldest goes first. [carrier ahead] Shared by the map's matches (64 a match before): a
/// way is a few KB of points (batt-m3's 100 ways: 328 KB), so at most about 1 MB a map.
const KEPT: usize = 256;

/// What a static way holds for: the take's stand floor, the home container's floor, the carrier's side, the zones that
/// never switch off ([`fixed_key`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    pub(super) stand: NodeId,
    pub(super) home: NodeId,
    pub(super) side: Option<i32>,
    pub(super) fixed: u64,
}

/// The set of zones that never switch off (`Hazards::fixed_zones`), as a key.
pub(super) fn fixed_key(fixed: &[bool]) -> u64 {
    super::nav_log::key(fixed)
}

/// A carrier's way home over the floors open all match: its points, the stand first (none: no such way).
pub(super) type Way = Option<Arc<Vec<Vec3>>>;

/// Who made a kept way: a think's own search, or [carrier ahead] the queue ahead of the ask (`carrier_ahead.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Think,
    Ahead,
}

/// [carrier ahead] The carriers' ways home of one map, by [`Key`], kept on its `TacticsBase` and so shared by every match on it
/// (the key holds all the search reads: the floors, the side, the zones that never switch off): the latest [`KEPT`], the
/// oldest out first, each with who made it.
#[derive(Clone, Debug, Default)]
pub(super) struct Ways(Vec<(Key, Way, Origin)>);

impl Ways {
    /// The way kept for `key` and who made it, if one was searched.
    pub(super) fn get(&self, key: Key) -> Option<(Way, Origin)> {
        self.0.iter().find(|(k, _, _)| *k == key).map(|(_, way, origin)| (way.clone(), *origin))
    }

    pub(super) fn has(&self, key: Key) -> bool {
        self.0.iter().any(|(k, _, _)| *k == key)
    }

    pub(super) fn put(&mut self, key: Key, way: Way, origin: Origin) {
        self.0.retain(|(k, _, _)| *k != key);
        if self.0.len() >= KEPT {
            self.0.remove(0);
        }
        self.0.push((key, way, origin));
    }

    /// The ways kept, and the bytes their points hold.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.0.iter().map(|(_, way, _)| way.as_ref().map_or(0, |w| w.len() * std::mem::size_of::<Vec3>())).sum()
    }

    /// [carrier ahead] The fields in which `key` differs from the kept key nearest it (the most fields the same), by name (the
    /// misses' trace).
    #[cfg(test)]
    pub(super) fn nearest_differs(&self, key: Key) -> Vec<&'static str> {
        let differ = |k: &Key| {
            let mut d = Vec::new();
            if k.stand != key.stand {
                d.push("stand");
            }
            if k.home != key.home {
                d.push("home");
            }
            if k.side != key.side {
                d.push("side");
            }
            if k.fixed != key.fixed {
                d.push("fixed");
            }
            d
        };
        self.0.iter().map(|(k, _, _)| differ(k)).min_by_key(Vec::len).unwrap_or_else(|| vec!["none kept"])
    }
}

/// [carrier ahead] What one match's asks for a way found (`Tactics`' own, for the bench's line): served by a way a think made,
/// by one made ahead, or none kept (searched then when the ask may search); the thinks' own searches; the first
/// [`MISSES_TRACED`] keys missed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Asks {
    pub(super) kept: u64,
    pub(super) ahead: u64,
    pub(super) missed: u64,
    pub(super) searched: u64,
    pub(super) missed_keys: Vec<Key>,
}

/// [carrier ahead] Missed keys kept for the line.
const MISSES_TRACED: usize = 8;

impl Asks {
    /// An ask's find.
    pub(super) fn count(&mut self, key: Key, found: Option<Origin>) {
        match found {
            Some(Origin::Think) => self.kept += 1,
            Some(Origin::Ahead) => self.ahead += 1,
            None => {
                self.missed += 1;
                if self.missed_keys.len() < MISSES_TRACED {
                    self.missed_keys.push(key);
                }
            }
        }
    }
}

/// [carrier ahead] [CPU] The carriers' static-way searches' thread CPU on this thread so far, ns: the thinks' searches and the
/// queue's slices (TEST ONLY: the bench's named costs, `bench_cpu::named_ns`, and its line).
#[cfg(test)]
pub(super) mod cpu {
    use std::cell::Cell;

    thread_local! {
        static THINKS_NS: Cell<u64> = const { Cell::new(0) };
        static AHEAD_NS: Cell<u64> = const { Cell::new(0) };
    }

    pub(crate) fn add_think(ns: u64) {
        THINKS_NS.with(|c| c.set(c.get() + ns));
    }

    pub(crate) fn add_ahead(ns: u64) {
        AHEAD_NS.with(|c| c.set(c.get() + ns));
    }

    /// (the thinks' searches, the queue's slices), ns.
    pub(crate) fn ns() -> (u64, u64) {
        (THINKS_NS.with(Cell::get), AHEAD_NS.with(Cell::get))
    }
}

/// How long a search for a way round a shut floor is kept, ms: the cool-down a failed search's goal gets (`unreachable.rs`,
/// measured on the battery cells: 5 s spared 287 of 290 repeated exhaustive failures).
const ROUND_KEEP_MS: u32 = 5_000;

/// What a search for a way round holds for: its start floor, the home floor, the side, the zone board
/// (`Hazards::version`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RoundKey {
    pub(super) from: NodeId,
    pub(super) home: NodeId,
    pub(super) side: Option<i32>,
    pub(super) hazards: u64,
}

/// The searches for a way round, each with the time it was asked for, kept [`ROUND_KEEP_MS`]. One question is kept for several times: bots
/// nearer to a stand and farther from it come to the shut floor at different ones, and each is a search over the whole map.
#[derive(Clone, Debug, Default)]
pub(super) struct Rounds(Vec<(RoundKey, bool, u32)>);

impl Rounds {
    /// The answer for `key` asked for the time nearest to `t`, within [`ROUND_KEEP_MS`] of it, if any.
    pub(super) fn get(&self, key: RoundKey, t: u32) -> Option<bool> {
        let of_key = || self.0.iter().filter(move |(k, ..)| *k == key);
        let kept = of_key().filter(|(_, _, at)| t.abs_diff(*at) < ROUND_KEEP_MS).min_by_key(|(_, _, at)| t.abs_diff(*at));
        super::counters::here(|c| {
            let [asked, answered, not_by_the_last] = &c.ways_round;
            asked.add(1);
            answered.add(kept.is_some().into());
            not_by_the_last.add((kept.is_some() && kept != of_key().next_back()).into());
        });
        kept.map(|&(_, round, _)| round)
    }

    pub(super) fn put(&mut self, key: RoundKey, round: bool, t: u32) {
        // Another zone board does not come back.
        self.0.retain(|(k, _, _)| k.hazards == key.hazards);
        if self.0.len() >= KEPT {
            self.0.remove(0);
        }
        self.0.push((key, round, t));
    }
}

/// The forecast of a carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Forecast {
    /// Every floor of the way is open as the carrier passes it: home at `home_at`. Also when a zone shuts it and the drive's
    /// search finds a way round (`detour`): the forecast ends there (`home_at`: that time).
    Open { home_at: u32, detour: bool },
    /// A switching zone shuts the way at `at` when the carrier gets there (`reached`); the schedule opens it at `opens`: the
    /// carrier waits on the dry floor before it, and is home at `home_at`.
    Hold { at: Vec3, reached: u32, opens: u32, home_at: u32 },
    /// No way home in the carry's window: none over the floors open all match (`at` none), or a floor at `at` a zone shuts
    /// when the carrier gets there (`reached`) that the schedule does not open within the wait (`opens`: when it does, if
    /// it says), with no way round it then ([`RefuseWhy::Way`]). Or [`RefuseWhy::Pools`]: the way's walk out of the zones
    /// round its stand (`at`) costs this bot more than its pools bear.
    Refuse { at: Option<Vec3>, reached: u32, opens: Option<u32>, why: RefuseWhy },
}

/// Why a carry is refused ([`Forecast::Refuse`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefuseWhy {
    /// No way home in the carry's window, for any carrier of the side: the floors and the zones' schedule.
    Way,
    /// [pit carry] The walk out of the zones that never switch off round its stand costs this bot's pools more than they
    /// bear, by the crossings' rule (`plays::collect::carry_forecast`): this bot's own refusal. A bot with more health or
    /// other armour takes it.
    Pools,
}

impl Forecast {
    pub(super) fn refused(&self) -> bool {
        matches!(self, Self::Refuse { .. })
    }

    /// Refused for this bot alone ([`RefuseWhy::Pools`]), not for its side's carriers.
    pub(super) fn personal(&self) -> bool {
        matches!(self, Self::Refuse { why: RefuseWhy::Pools, .. })
    }

    /// The log's words, times from `now`.
    pub(super) fn words(&self, now: u32) -> String {
        let s = |t: u32| f64::from(t.saturating_sub(now)) / 1_000.0;
        match *self {
            Self::Open { home_at, detour: false } => format!("open all the way, home in {:.1} s", s(home_at)),
            Self::Open { home_at, detour: true } => {
                format!("a zone shuts the way in {:.1} s, a search finds a way round it", s(home_at))
            }
            Self::Hold { at, reached, opens, home_at } => format!(
                "a zone shuts the way at {} in {:.1} s, the schedule opens it in {:.1} s: hold {:.1} s on the dry floor before it, home in {:.1} s",
                super::nav_log::at(at),
                s(reached),
                s(opens),
                f64::from(opens - reached) / 1_000.0,
                s(home_at)
            ),
            Self::Refuse { why: RefuseWhy::Pools, .. } => {
                "its walk out of the zones on all match round its stand costs more than its pools bear".to_owned()
            }
            Self::Refuse { at: None, .. } => "no way home over the floors open all match".to_owned(),
            Self::Refuse { at: Some(at), reached, opens, why: RefuseWhy::Way } => format!(
                "a zone shuts the way at {} in {:.1} s, {}, and a search finds no way round it",
                super::nav_log::at(at),
                s(reached),
                opens.map_or("the schedule does not open it".to_owned(), |o| format!("the schedule opens it only in {:.1} s", s(o)))
            ),
        }
    }
}

/// What the forecast asks of the floors and the schedule.
pub(super) trait Floors {
    /// The floor at `p`.
    fn node(&self, p: Vec3) -> Option<NodeId>;
    /// Whether a body may be on `node` at `t` (`Hazards::allowed`).
    fn open(&self, node: NodeId, t: u32) -> bool;
    /// The soonest time from `t` a body may be on `node` by the schedule (`Hazards::gate_end`).
    fn opens(&self, node: NodeId, t: u32) -> Option<u32>;
    /// Whether `node` stays open from `t` for `ms` (`Hazards::allowed_for`).
    fn dry_for(&self, node: NodeId, t: u32, ms: u32) -> bool;
    /// Whether the drive's search finds a way from `from` home at `t` (`path::way_exists`).
    fn way_round(&self, from: Vec3, t: u32) -> bool;
}

/// The carry along `way` (its points, the stand first, home last) from `taken` at `speed` m/s: each floor in [`STEP_M`] steps
/// as the carrier gets there, holds of at most `max_hold_ms` in all.
pub(super) fn forecast(way: &[Vec3], taken: u32, speed: f32, max_hold_ms: u32, floors: &impl Floors) -> Forecast {
    let speed = speed.max(0.1);
    let mut t = f64::from(taken);
    let mut held = 0u32;
    let mut hold: Option<(Vec3, u32, u32)> = None;
    let mut prev: Option<(Vec3, NodeId)> = None;
    for leg in way.windows(2) {
        let (a, b) = (leg[0], leg[1]);
        let len = (b - a).length();
        let steps = ((len / STEP_M).ceil() as u32).max(1);
        for i in 1..=steps {
            let p = a + (b - a) * (i as f32 / steps as f32);
            t += f64::from(len / steps as f32 / speed) * 1000.0;
            let Some(node) = floors.node(p) else {
                continue;
            };
            let now = t as u32;
            if floors.open(node, now) {
                prev = Some((p, node));
                continue;
            }
            // Shut when the carrier gets there: a way round it, a wait for the schedule, or no way home.
            let before = prev.map_or(a, |(q, _)| q);
            if floors.way_round(before, now) {
                return Forecast::Open { home_at: now, detour: true };
            }
            let opens = floors.opens(node, now);
            let waits = opens.filter(|&o| {
                held + (o - now) <= max_hold_ms && prev.is_none_or(|(_, before)| floors.dry_for(before, now, o - now))
            });
            let Some(o) = waits else {
                return Forecast::Refuse { at: Some(p), reached: now, opens, why: RefuseWhy::Way };
            };
            held += o - now;
            hold.get_or_insert((p, now, o));
            t = f64::from(o);
            prev = Some((p, node));
        }
    }
    let home_at = t as u32;
    match hold {
        Some((at, reached, opens)) => Forecast::Hold { at, reached, opens, home_at },
        None => Forecast::Open { home_at, detour: false },
    }
}

/// The event line of a fetch's forecast for the battery at `at` taken from `stand` (`what`: taken or left).
pub(super) fn line(what: &str, at: Vec3, stand: Vec3, forecast: &Forecast, now: u32) -> String {
    format!(
        "carrier home: battery at {} {what} (stand {}): {} at {:.1} s",
        super::nav_log::at(at),
        super::nav_log::at(stand),
        forecast.words(now),
        f64::from(now) / 1_000.0
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight way along x, one floor a metre (floor n at x = n); a zone on floors `zone` from `on` to `off` (`u32::MAX`:
    /// on for good); the regions see a way round when `round`.
    struct Line {
        zone: std::ops::Range<u32>,
        on: u32,
        off: u32,
        round: bool,
    }

    impl Floors for Line {
        fn node(&self, p: Vec3) -> Option<NodeId> {
            Some(p.x.round() as NodeId)
        }
        fn open(&self, node: NodeId, t: u32) -> bool {
            !(self.zone.contains(&node) && (self.on..self.off).contains(&t))
        }
        fn opens(&self, node: NodeId, t: u32) -> Option<u32> {
            if self.open(node, t) {
                Some(t)
            } else {
                (self.off != u32::MAX).then_some(self.off)
            }
        }
        fn dry_for(&self, node: NodeId, t: u32, ms: u32) -> bool {
            (t..t + ms).step_by(100).all(|t| self.open(node, t))
        }
        fn way_round(&self, _: Vec3, _: u32) -> bool {
            self.round
        }
    }

    /// 20 m along x at 2 m/s from 1 s: home at 11 s with no zone. A zone on floors 10..12 met at 6 s: not yet on (from 7 s),
    /// open; on from 5 s to 9 s, a hold to 9 s, home at 14 s; opening past the 5 s wait, or never, with no way round:
    /// refused; with a way round: open by it.
    #[test]
    fn a_carry_is_open_held_or_refused_by_the_schedule_as_the_carrier_gets_there() {
        let way = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(20.0, 0.0, 0.0)];
        let at = |zone, on, off, round| forecast(&way, 1_000, 2.0, 5_000, &Line { zone, on, off, round });
        assert_eq!(at(0..0, 0, 0, false), Forecast::Open { home_at: 11_000, detour: false });
        assert_eq!(at(10..12, 7_000, 9_000, false), Forecast::Open { home_at: 11_000, detour: false });
        let held = at(10..12, 5_000, 9_000, false);
        let Forecast::Hold { at: p, reached, opens, home_at } = held else { panic!("{held:?}") };
        assert_eq!((p.x as u32, reached, opens, home_at), (10, 6_000, 9_000, 14_000));
        assert_eq!(
            at(10..12, 5_000, 12_000, false),
            Forecast::Refuse { at: Some(Vec3::new(10.0, 0.0, 0.0)), reached: 6_000, opens: Some(12_000), why: RefuseWhy::Way }
        );
        assert!(at(10..12, 5_000, u32::MAX, false).refused());
        assert_eq!(at(10..12, 5_000, u32::MAX, true), Forecast::Open { home_at: 6_000, detour: true });
    }

    /// A search for a way round is kept for its key, within [`ROUND_KEEP_MS`] of the time asked, beside one for another time.
    #[test]
    fn a_way_round_is_kept_for_a_while() {
        let key = RoundKey { from: 1, home: 2, side: Some(0), hazards: 3 };
        let mut kept = Rounds::default();
        kept.put(key, true, 10_000);
        assert_eq!(kept.get(key, 10_000 + ROUND_KEEP_MS - 1), Some(true));
        assert_eq!(kept.get(key, 10_000 - ROUND_KEEP_MS + 1), Some(true));
        assert_eq!(kept.get(key, 10_000 + ROUND_KEEP_MS), None);
        assert_eq!(kept.get(RoundKey { hazards: 4, ..key }, 10_000), None);
        kept.put(key, false, 10_000 + 2 * ROUND_KEEP_MS);
        assert_eq!([10_000, 10_000 + 2 * ROUND_KEEP_MS].map(|t| kept.get(key, t)), [Some(true), Some(false)]);
        // Between two that both hold the nearer one answers.
        kept.put(key, false, 10_000 + ROUND_KEEP_MS);
        assert_eq!([2, 3].map(|fifths| kept.get(key, 10_000 + fifths * ROUND_KEEP_MS / 5)), [Some(true), Some(false)]);
        kept.put(RoundKey { hazards: 4, ..key }, true, 10_000);
        assert_eq!(kept.get(key, 10_000), None, "the zones have changed");
    }

    /// The match's report tells how many asks the kept answers served, and how many of them needed more than the question's last one.
    #[test]
    fn the_asks_that_only_an_earlier_way_round_served_are_told_apart() {
        use crate::v026g::bots::counters::{Count, MatchCounts, here};
        let counts = MatchCounts::new();
        let _counting = counts.enter();
        let key = RoundKey { from: 1, home: 2, side: Some(0), hazards: 3 };
        let mut kept = Rounds::default();
        kept.put(key, true, 10_000);
        kept.put(key, false, 10_000 + 2 * ROUND_KEEP_MS);
        for (t, asked, answered, not_by_the_last) in [(10_000 + 2 * ROUND_KEEP_MS, 1, 1, 0), (10_000 + ROUND_KEEP_MS, 2, 1, 0), (10_000, 3, 2, 1)] {
            kept.get(key, t);
            assert_eq!(here(|c| c.ways_round.each_ref().map(Count::get)), [asked, answered, not_by_the_last], "asked for {t}");
        }
    }

    /// A way is kept for its key alone; a new one replaces it; at most [`KEPT`].
    #[test]
    fn a_way_is_kept_for_its_key() {
        let key = Key { stand: 1, home: 2, side: Some(0), fixed: fixed_key(&[true, false]) };
        let mut kept = Ways::default();
        assert_eq!(kept.get(key), None);
        kept.put(key, None, Origin::Think);
        assert_eq!(kept.get(key), Some((None, Origin::Think)));
        assert_eq!(kept.get(Key { side: Some(1), ..key }), None);
        assert_eq!(kept.get(Key { fixed: fixed_key(&[true, true]), ..key }), None);
        kept.put(key, Some(Arc::new(vec![Vec3::new(1.0, 0.0, 0.0)])), Origin::Ahead);
        assert!(kept.get(key).is_some_and(|(w, origin)| w.is_some() && origin == Origin::Ahead));
        for stand in 10..10 + KEPT as NodeId {
            kept.put(Key { stand, ..key }, None, Origin::Think);
        }
        assert_eq!(kept.get(key), None);
        assert!(!kept.has(key));
        assert_eq!(kept.len(), KEPT);
        // [carrier ahead] A match's asks: by who made the way, the misses traced.
        let mut asks = Asks::default();
        asks.count(key, Some(Origin::Think));
        asks.count(key, Some(Origin::Ahead));
        asks.count(key, None);
        assert_eq!((asks.kept, asks.ahead, asks.missed, asks.missed_keys.clone()), (1, 1, 1, vec![key]));
    }
}

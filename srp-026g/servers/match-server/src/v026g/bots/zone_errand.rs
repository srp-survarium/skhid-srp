//! [zone errand] One question about the floors of a zone that switches: open when a body gets there, and long enough for what it does
//! there and its way out; and if not yet, from when.
//!
//! The route search asks a zone's floor at the time the body gets to it ([`Hazards::allowed_arriving`]). The plays' goal test asked
//! it now, and an errand's way in, its use and its way out were asked apart, each a "no" that ended the play. On zones that stay on
//! or off for 40-60 s that costs little. Vostok's transformer Electra is shut 7 s of every 21: a walk to a battery in it met a "no way"
//! nearly every time, and the battery was set aside for the whole team (the bench of 2026-12-21: 6 of 11 such batteries ever taken,
//! 10 of 11 by bots that did not know the zone).
//!
//! So every one of them asks here, by the search's own rule ([`Hazards::allowed`] at the time the body is on the floor), and gets
//! the soonest start at which all of the errand's floors are open ([`Hazards::soonest_start`], by the zones' own openings,
//! [`Hazards::gate_end`]).
//!
//! Only where the clock is known ([`Hazards::clock_known`]): zones a core switches by time and its own draws. A core whose energy
//! the players raise (level_02's fruit cloud) tells what it does if nobody goes in, not when it opens: its floors, a live field's
//! and those on all match keep the rules they had.

use mapdata::{NodeId, Vec3};

use super::hazards::Hazards;
use super::tactics::Tactics;

/// A floor of an errand, and how long after the errand's start the body is on it, ms. The body is on one floor or the next all the
/// while: stops lie no farther apart in time than [`Hazards::pass_ms`], for which each has to stay open.
pub(super) type Stop = (NodeId, u32);

impl Hazards {
    /// Whether zones that switch mark `node`, no others, and the clock of each is known
    /// ([`Anomalies::clock_known`](super::anomalies::Anomalies::clock_known)).
    pub(super) fn clock_known(&self, node: NodeId) -> bool {
        let Some(anomalies) = self.anomalies() else {
            return false;
        };
        let mut zones = self.zones_at(node).peekable();
        self.live.set_of(node) == 0
            && zones.peek().is_some()
            && zones.all(|zone| zone.switches() && anomalies.clock_known(zone.zone))
    }

    /// The soonest start from `from`, at most `wait_ms` after it, of an errand over `stops`: each floor open as the body gets to it.
    /// None: no such start, or a floor shut then whose clock is not known.
    pub(super) fn soonest_start(&self, stops: &[Stop], from: u32, wait_ms: u32) -> Option<u32> {
        let mut start = from;
        loop {
            let tried = start;
            for &(node, after) in stops {
                let there = start.saturating_add(after);
                if self.allowed(node, there) {
                    continue;
                }
                if !self.clock_known(node) {
                    return None;
                }
                start += self.gate_end(node, there)? - there;
                if start - from > wait_ms {
                    return None;
                }
            }
            if start == tried {
                return Some(start);
            }
        }
    }
}

impl Tactics {
    /// Whether a body of map side `side` standing at `from` may walk on `node` (as [`Self::allowed`]) when it gets there: the route
    /// search's test, where the zones' clock is known; else as they are at `time`.
    pub(super) fn allowed_on_arrival(&self, node: NodeId, from: Vec3, time: u32, side: Option<i32>, objective: bool) -> bool {
        if !self.hazards.clock_known(node) {
            return self.allowed(node, time, side, objective);
        }
        let d = self.world.grid.position(node).distance_xz(from);
        self.hazards.allowed_arriving(node, time, d) && self.spawn_ok(node, side, objective)
    }

    /// Whether the floor of a goal at `at` is shut for the moment only, for a body at `from`: now or when it gets there, by zones
    /// whose clock is known and opens it. A search that fails for it proves nothing about the ways to the goal.
    pub(super) fn shut_for_now(&self, at: Vec3, from: Vec3, time: u32) -> bool {
        let grid = &self.world.grid;
        let Some(node) = super::path::goal_floor(grid, at) else {
            return false;
        };
        let there = super::hazards::arrival(time, grid.position(node).distance_xz(from));
        self.hazards.clock_known(node)
            && [time, there].into_iter().any(|t| !self.hazards.allowed(node, t) && self.hazards.gate_end(node, t).is_some())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mapdata::{MapData, RayTree, WalkGrid, World};

    use super::*;
    use crate::v026g::bots::anomalies::Anomalies;
    use crate::v026g::bots::anomalies::tests::{cloud, core_world, cylinder, electra_map, electric_map, zone};

    /// `map` on a flat floor of 40 by 40 m, its cores attached and run to `now`.
    fn tactics(map: MapData, now: u32) -> Tactics {
        let ground = crate::v026g::bots::body::tests::floor(0.0, 0.0, 40.0, 40.0, 0.0);
        let grid = WalkGrid::build(&ground, [0.0, 0.0, 40.0, 40.0], 0.25, mapdata::Body::default());
        let world = Arc::new(World::assemble(map, grid.into(), RayTree::build(&[]).into()));
        let mut tactics = Tactics::new(world.clone(), 0.5);
        tactics.hazards.attach(Anomalies::new(&world.map, 0x8000_0042));
        tactics.hazards.advance(now);
        tactics
    }

    fn floor(tactics: &Tactics, x: f32, z: f32) -> NodeId {
        tactics.world.grid.locate(Vec3::new(x, 0.0, z), 0.3).unwrap()
    }

    /// The Electra's first pulse is on from 20 150 to 21 250 ms, so its floors are shut from 15 150 to 22 250 (4 s of passing before,
    /// 1 s of margin each side): shut now and open by the time a body from afar gets there, open now and shut by then.
    #[test]
    fn a_floor_is_asked_at_the_time_the_body_gets_there() {
        let at = Vec3::new(20.0, 0.0, 20.0);
        let (near, far) = (Vec3::new(20.0, 0.0, 15.0), Vec3::new(1.0, 0.0, 1.0));
        let shut = tactics(electra_map(), 18_000);
        let inside = floor(&shut, at.x, at.z);
        assert!(shut.hazards.clock_known(inside) && !shut.allowed(inside, 18_000, None, false));
        // 26.9 m off: there at 23 070.
        assert!(shut.allowed_on_arrival(inside, far, 18_000, None, false));
        assert!(!shut.allowed_on_arrival(inside, near, 18_000, None, false));
        assert!(shut.shut_for_now(at, near, 18_000) && shut.shut_for_now(at, far, 18_000), "for now, from anywhere");
        let open = tactics(electra_map(), 12_000);
        assert!(open.allowed(inside, 12_000, None, false));
        assert!(!open.allowed_on_arrival(inside, far, 12_000, None, false), "there at 17 070");
        assert!(open.allowed_on_arrival(inside, near, 12_000, None, false));
        assert!(!open.shut_for_now(at, near, 12_000) && open.shut_for_now(at, far, 12_000));
        // A floor no zone marks is no matter of a clock.
        let dry = floor(&open, 30.0, 30.0);
        assert!(!open.hazards.clock_known(dry) && !open.shut_for_now(Vec3::new(30.0, 0.0, 30.0), near, 18_000));
    }

    /// In, 1 s at the stand and out in 6 s: begun at 25 s it fits; at 31 s the second pulse (on at 41 350) would shut the floor before
    /// the way out, so the start is the first at which all fits, after that pulse; past the wait there is none.
    #[test]
    fn an_errand_that_would_be_shut_in_starts_after_the_pulse() {
        let tactics = tactics(electra_map(), 24_000);
        let inside = floor(&tactics, 20.0, 20.0);
        let dry = floor(&tactics, 30.0, 30.0);
        let stops = [(dry, 0), (inside, 1_000), (inside, 3_500), (inside, 6_000), (dry, 7_000)];
        let start = |from, wait| tactics.hazards.soonest_start(&stops, from, wait);
        assert_eq!(start(25_000, 20_000), Some(25_000));
        assert_eq!(start(30_350, 20_000), Some(30_350), "out just as it shuts");
        assert_eq!(start(30_400, 20_000), Some(42_450), "in just as it opens");
        assert_eq!(start(31_000, 11_450), Some(42_450));
        assert_eq!(start(31_000, 11_400), None, "over the wait");
        // One longer than the zone ever stays open for has no start.
        let long: Vec<Stop> = (0..=15).map(|s| (inside, s * 1_000)).collect();
        assert_eq!(tactics.hazards.soonest_start(&long, 25_000, 60_000), None);
    }

    /// The corridors' pairs: a zone on for 40-60 s is waited for in the last seconds before it goes off, not before.
    #[test]
    fn a_long_phase_is_waited_for_in_its_last_seconds_only() {
        let mut tactics = tactics(electric_map(), 1_000);
        let (a, b) = (floor(&tactics, 10.0, 20.0), floor(&tactics, 30.0, 20.0));
        let on = if tactics.hazards.allowed(a, 1_000) { b } else { a };
        assert!(tactics.hazards.clock_known(a) && tactics.hazards.clock_known(b));
        let opens = tactics.hazards.gate_end(on, 1_000).unwrap();
        assert!((41_000..=61_050).contains(&opens), "{opens}");
        let errand = [(on, 0), (on, 5_000)];
        for (left, start) in [(35_000, None), (20_001, None), (20_000, Some(opens)), (3_000, Some(opens))] {
            let now = opens - left;
            tactics.hazards.advance(now);
            assert_eq!(tactics.hazards.soonest_start(&errand, now, 20_000), start, "{left} ms before");
        }
    }

    /// A core whose energy the players raise (level_02's fruit cloud) tells when it would open if nobody went in: no clock. Its
    /// floors are asked as they are now, nothing is waited for, and a failed search is the proof it was. So are a zone's on all match.
    #[test]
    fn floors_of_no_known_clock_keep_their_rules() {
        let on_all_match = zone("toxic", cylinder(33.0, 33.0, 3.0), 0.1);
        let map = MapData {
            zones: vec![zone("low", cylinder(5.0, 5.0, 0.5), 0.07), zone("lvl1", cylinder(5.0, 5.0, 0.5), 0.07), zone("lvl3", cylinder(20.0, 20.0, 3.0), 0.9), on_all_match],
            anomalies: vec![cloud()],
            ..MapData::default()
        };
        let mut tactics = tactics(map, 10_000);
        let (at, far) = (Vec3::new(20.0, 0.0, 20.0), Vec3::new(1.0, 0.0, 1.0));
        let inside = floor(&tactics, at.x, at.z);
        // Its energy 1 100, falling 25 a second: on now, and off in 4 s by the forecast.
        let world = core_world(tactics.hazards.anomalies().unwrap(), 0, Some(0), 1_100.0, 0);
        assert_eq!(tactics.hazards.sync_from_world(&world, 10_000).synced.len(), 1);
        tactics.hazards.advance(10_050);
        assert!(!tactics.allowed(inside, 10_050, None, false));
        assert!(tactics.hazards.gate_end(inside, 10_050).is_some_and(|at| at < 16_000), "the forecast opens it");
        assert!(tactics.hazards.allowed_arriving(inside, 10_050, 26.9), "and the route search goes by it");
        assert!(!tactics.hazards.clock_known(inside));
        assert_eq!(tactics.hazards.soonest_start(&[(inside, 0)], 10_050, 20_000), None);
        assert!(!tactics.shut_for_now(at, far, 10_050));
        for now in (10_050..30_000).step_by(500) {
            for from in [far, Vec3::new(20.0, 0.0, 15.0)] {
                assert_eq!(tactics.allowed_on_arrival(inside, from, now, None, false), tactics.allowed(inside, now, None, false));
            }
        }
        let toxic = floor(&tactics, 33.0, 33.0);
        assert!(!tactics.hazards.clock_known(toxic) && !tactics.shut_for_now(Vec3::new(33.0, 0.0, 33.0), far, 10_050));
    }
}

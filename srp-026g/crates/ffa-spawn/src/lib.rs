//! A free-for-all's respawn point: which point of the map's team-2 group
//! each due player of a respawn tick takes (exe patch 142's rule,
//! `docs/notes/ffa.md` "Choice"). The patch
//! (`client-patches/rust/patches/src/free_for_all.rs`) calls [`plan`] with
//! the game's own clear test. The match server's bench is to call it too,
//! with the tests' model of that test (`clear_of`, feature `model`), so bots
//! and players spawn by one rule.
//!
//! `no_std`, no allocation, no pointer into the game. The history a choice
//! reads and updates is the world's (srp-validate's `SpawnHistory`, the world
//! format's one definition), so every game and a late joiner choose alike.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(test)]
extern crate std;

use core::cmp::Ordering;

use srp_validate::world::{SpawnHistory, SpawnPoint};

/// A player of the due vector: his place and side. [`plan`] only hands the
/// side to its clear test: the patch's is the game's side, a test's its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due<S> {
    pub place: u8,
    pub side: S,
}

/// A point of the team-2 group: where it is and how far the other teams'
/// players must be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub position: [f32; 3],
    pub enemy_radius: f32,
}

/// The tick's vectors hold 20 players (a match's places).
pub const MAX_DUE: usize = srp_validate::MAX_PLAYERS;
/// The points a selection considers: a map's whole team-2 group (Free for
/// All's have 44 to 74 since 2026-11-14; the survarium crate's map test
/// holds every one to this). Room for two of a selection's arrays on the
/// stack, 2.5 KiB. Each is a [`SpawnPoint`], one byte in the history.
pub const MAX_POINTS: usize = 128;
const _: () = assert!(SpawnPoint::new(MAX_POINTS - 1).is_some());
/// A crowded map still offers several of its best-separated points.
const FALLBACK_POINTS: usize = 5;

/// The squared distance, summed x, y, z in this order. Single precision
/// subtractions, products and sums only: each is rounded the same on every
/// processor, so every game ranks the points alike.
fn distance_squared(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// The squared distance from `from` to the nearest of `others`; infinite
/// with none.
fn nearest(from: [f32; 3], others: impl Iterator<Item = [f32; 3]>) -> f32 {
    others.fold(f32::INFINITY, |least, other| {
        let distance = distance_squared(from, other);
        if distance < least { distance } else { least }
    })
}

/// Choose among all clear points using only synchronized match inputs. Mix the
/// milliseconds before reducing to the pool size: a simple tick modulo count
/// locks regular respawns to a subset (e.g. 5 s = 100 ticks with 20 points).
/// Explicit wrapping u32 arithmetic gives clients and replays identical choices.
fn turn(time: u32, place: u8, count: usize) -> usize {
    // Hash constants in halves, as in memory_profile: the layer check
    // reserves address-sized literals for generated engine bindings.
    const PLACE_MIX: u32 = 0x9e37 << 16 | 0x79b9;
    const MIX_A: u32 = 0x7feb << 16 | 0x352d;
    const MIX_B: u32 = 0x846c << 16 | 0xa68b;
    let mut mixed = time.wrapping_add(u32::from(place).wrapping_mul(PLACE_MIX));
    mixed = (mixed ^ (mixed >> 16)).wrapping_mul(MIX_A);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(MIX_B);
    ((mixed ^ (mixed >> 16)) as usize) % count
}

/// A match of this many players or more chooses among all its clear points;
/// one of fewer among the clear points nearest to someone living, a share of
/// them as its players are of this (the owner, 2026-11-15: "when there are
/// not many people for spawns to be closer").
const FULL_MATCH: usize = 10;
/// A match of few players still chooses among this many nearest points.
const NEAR_POINTS: usize = 3;
/// A match of few takes the nearest points at least this far from everyone
/// living (squared, 30 m; the owner, 2026-11-23: "change it to 30m"); nearer
/// ones, the farthest of them first, only when too few are that far.
const NEAR_DISTANCE_SQUARED: f32 = 30.0 * 30.0;

/// A clear point's place in a match of few's order, by its squared distance
/// to the nearest living: those at [`NEAR_DISTANCE_SQUARED`] or more first,
/// each group the nearest to 30 m first.
fn near_order(distance: f32) -> (bool, f32) {
    (distance < NEAR_DISTANCE_SQUARED, (distance - NEAR_DISTANCE_SQUARED).abs())
}

/// How many of `eligible` clear points, nearest to the living first, a match
/// of `players` chooses among: ceil(eligible x players / [`FULL_MATCH`]), at
/// least [`NEAR_POINTS`], at most all.
fn near_count(eligible: usize, players: usize) -> usize {
    (eligible * players).div_ceil(FULL_MATCH).max(NEAR_POINTS).min(eligible)
}

/// For each due player in order, the point he respawns at; returns how many
/// of `chosen` are set (every due player, unless the map has no point).
///
/// A point passes when it is not chosen yet, no point chosen before at this
/// tick is inside its enemy radius, and `clear` (the game's test against the
/// living) holds for the player's side. He takes one of the [`near_count`]
/// that pass in [`near_order`] of their distance to the nearest of `living`
/// (equal ones by the point's index) for the match's `players` (the places in
/// it), by [`turn`]: in a match of few, a point just past 30 m from someone.
/// When that is all of them (a full match), or with nobody living (the
/// match's start), one of all that pass, in map order, as before. With none
/// passing, he chooses among the five best-separated points (the squared
/// distance to the nearest of `living` and of the points chosen before at
/// this tick); equal fallback ranks go by the point's index. Neither offers
/// one of the two points he last spawned at (`spawns`, which each choice
/// updates): the pool leaves them out, the fallback is the five less them
/// (three at least, on a map of five points or more). Only on a map where
/// every point is one of them (two points or fewer) are they offered.
/// `points` is bounded by `MAX_POINTS` at the boundary.
#[allow(clippy::too_many_arguments)]
pub fn plan<S: Copy>(
    due: &[Due<S>],
    points: &[Point],
    living: &[[f32; 3]],
    players: usize,
    time: u32,
    clear: impl Fn(usize, S) -> bool,
    spawns: &mut SpawnHistory,
    chosen: &mut [usize; MAX_DUE],
) -> usize {
    if points.is_empty() {
        return 0;
    }
    let mut count = 0;
    for player in due.iter().take(MAX_DUE) {
        let place = srp_validate::Place::new(player.place);
        let last = place.map(|place| spawns.of(place)).unwrap_or_default();
        // A map of no other point offers his last ones again.
        let offered = (0..points.len()).any(|j| !last.has(j));
        let recent = |j: usize| offered && last.has(j);
        let given = &chosen[..count];
        let rank = |j: usize| {
            nearest(points[j].position, living.iter().copied().chain(given.iter().map(|&k| points[k].position)))
        };
        let passes = |j: usize| {
            let radius = points[j].enemy_radius * points[j].enemy_radius;
            given.iter().all(|&k| k != j && distance_squared(points[k].position, points[j].position) >= radius)
                && clear(j, player.side)
        };
        let mut fallback = [(0usize, 0.0f32); FALLBACK_POINTS];
        let mut fallback_count = 0;
        // Each point that passes and its squared distance to the nearest living.
        let mut safe = [(0usize, 0.0f32); MAX_POINTS];
        let mut held = 0;
        for (j, point) in points.iter().enumerate() {
            let ranked = (j, rank(j));
            let insert = fallback[..fallback_count].iter()
                .position(|&(_, distance)| ranked.1.total_cmp(&distance) == Ordering::Greater)
                .unwrap_or(fallback_count);
            if insert < FALLBACK_POINTS {
                fallback_count = (fallback_count + 1).min(FALLBACK_POINTS);
                for k in (insert + 1..fallback_count).rev() {
                    fallback[k] = fallback[k - 1];
                }
                fallback[insert] = ranked;
            }
            if recent(j) || !passes(j) {
                continue;
            }
            safe[held] = (j, nearest(point.position, living.iter().copied()));
            held += 1;
        }
        let j = if held == 0 {
            // The five best-separated, less his last two.
            let mut offer = [0usize; FALLBACK_POINTS];
            let mut offers = 0;
            for &(j, _) in fallback[..fallback_count].iter().filter(|&&(j, _)| !recent(j)) {
                offer[offers] = j;
                offers += 1;
            }
            offer[turn(time, player.place, offers)]
        } else {
            let near = if living.is_empty() { held } else { near_count(held, players) };
            let safe = &mut safe[..held];
            if near < held {
                safe.sort_unstable_by(|a, b| {
                    let (a_near, b_near) = (near_order(a.1), near_order(b.1));
                    a_near.0.cmp(&b_near.0).then(a_near.1.total_cmp(&b_near.1)).then(a.0.cmp(&b.0))
                });
            }
            safe[turn(time, player.place, near)].0
        };
        if let (Some(place), Some(point)) = (place, SpawnPoint::new(j)) {
            spawns.spawned(place, point);
        }
        chosen[count] = j;
        count += 1;
    }
    count
}

/// The game's test for a player of his own side: no living player inside
/// the point's enemy radius. A model, the tests': the game's own test is
/// native code, which the patch passes to [`plan`]. Built for this crate's
/// tests and with the feature `model` (a bench's dev-dependency), never in
/// the exe.
#[cfg(any(test, feature = "model"))]
pub fn clear_of<'a, S>(points: &'a [Point], living: &'a [[f32; 3]]) -> impl Fn(usize, S) -> bool + 'a {
    move |j, _| {
        let radius = points[j].enemy_radius * points[j].enemy_radius;
        living.iter().all(|&player| distance_squared(points[j].position, player) >= radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// The game's side as the patch hands it to the clear test: a player of
    /// a free-for-all is a side of his own, 4 + his place.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Side {
        Own(u32),
    }

    type Due = super::Due<Side>;

    fn at(x: f32) -> Point {
        Point { position: [x, 0.0, 0.0], enemy_radius: 30.0 }
    }

    fn solo(place: u8) -> Due {
        Due { place, side: Side::Own(4 + u32::from(place)) }
    }

    /// A tick's plan for players who have not spawned yet.
    fn planned(
        due: &[Due],
        points: &[Point],
        living: &[[f32; 3]],
        time: u32,
        clear: impl Fn(usize, Side) -> bool,
    ) -> Vec<usize> {
        let mut spawns = SpawnHistory::EMPTY;
        planned_after(&mut spawns, due, points, living, time, clear)
    }

    /// A tick's plan of a full match with the places' last spawns `spawns`,
    /// which it updates.
    fn planned_after(
        spawns: &mut SpawnHistory,
        due: &[Due],
        points: &[Point],
        living: &[[f32; 3]],
        time: u32,
        clear: impl Fn(usize, Side) -> bool,
    ) -> Vec<usize> {
        planned_of(srp_validate::MAX_PLAYERS, spawns, due, points, living, time, clear)
    }

    /// A tick's plan of a match of `players`.
    fn planned_of(
        players: usize,
        spawns: &mut SpawnHistory,
        due: &[Due],
        points: &[Point],
        living: &[[f32; 3]],
        time: u32,
        clear: impl Fn(usize, Side) -> bool,
    ) -> Vec<usize> {
        let mut chosen = [0; MAX_DUE];
        let count = plan(due, points, living, players, time, clear, spawns, &mut chosen);
        chosen[..count].to_vec()
    }

    fn place(n: u8) -> srp_validate::Place {
        srp_validate::Place::new(n).unwrap()
    }

    fn spawn_point(j: usize) -> SpawnPoint {
        SpawnPoint::new(j).unwrap()
    }

    #[test]
    fn every_safe_point_can_be_chosen_including_the_nearest_safe_one() {
        let points = [at(10.0), at(40.0), at(100.0), at(70.0), at(200.0)];
        let living = [[0.0; 3]];
        let mut seen = [false; 5];
        for time in (0..50_000).step_by(50) {
            let chosen = planned(&[solo(0)], &points, &living, time, clear_of(&points, &living));
            seen[chosen[0]] = true;
        }
        // 40 m is safe even though the former top-three ranking always excluded it.
        assert_eq!(seen, [false, true, true, true, true]);
    }

    #[test]
    fn regular_respawns_visit_the_whole_safe_pool_without_favouring_corners() {
        // Four corners are farther from the living player than the safe middle.
        let points = [Point { position: [0.0, 0.0, 40.0], enemy_radius: 30.0 },
            Point { position: [-100.0, 0.0, -100.0], enemy_radius: 30.0 },
            Point { position: [100.0, 0.0, -100.0], enemy_radius: 30.0 },
            Point { position: [-100.0, 0.0, 100.0], enemy_radius: 30.0 },
            Point { position: [100.0, 0.0, 100.0], enemy_radius: 30.0 }];
        let living = [[0.0; 3]];
        for interval in [5_000, 10_000, 15_000] {
            let mut visits = [0; 5];
            for event in 0..2_000 {
                let chosen = planned(&[solo(0)], &points, &living, event * interval, clear_of(&points, &living));
                visits[chosen[0]] += 1;
            }
            assert!(visits.iter().all(|&n| (300..=500).contains(&n)), "{interval}: {visits:?}");
        }
        // Empty initial worlds used to consider only the first three equal-ranked points.
        let points: Vec<_> = (0..MAX_POINTS).map(|i| at(i as f32 * 40.0)).collect();
        let mut seen = [false; MAX_POINTS];
        for time in (0..500_000).step_by(5_000) {
            for place in 0..20 {
                seen[planned(&[solo(place)], &points, &[], time, |_, _| true)[0]] = true;
            }
        }
        assert!(seen.into_iter().all(|visited| visited));
    }

    #[test]
    fn one_or_two_clear_points_are_the_whole_choice() {
        let points = [at(10.0), at(40.0), at(100.0)];
        let living = [[0.0; 3]];
        let mut seen = [false; 3];
        for time in (0..5_000).step_by(50) {
            seen[planned(&[solo(0)], &points, &living, time, clear_of(&points, &living))[0]] = true;
            assert_eq!(planned(&[solo(0)], &points[..2], &living, time, clear_of(&points[..2], &living)), [1]);
        }
        assert_eq!(seen, [false, true, true]);
    }

    #[test]
    fn crowded_fallback_uses_all_five_best_separated_points() {
        let points: Vec<_> = [1.0, 19.0, 3.0, 17.0, 5.0, 15.0, 7.0, 13.0, 9.0, 11.0]
            .into_iter().map(at).collect();
        let living = [[0.0; 3]];
        for interval in [5_000, 10_000, 15_000] {
            let mut visits = [0; 10];
            for event in 0..2_000 {
                let chosen = planned(&[solo(0)], &points, &living, event * interval, clear_of(&points, &living));
                visits[chosen[0]] += 1;
            }
            for (i, &n) in visits.iter().enumerate() {
                if i % 2 == 0 {
                    assert_eq!(n, 0, "nearby point {i} entered fallback");
                } else {
                    assert!((300..=500).contains(&n), "{interval}: {visits:?}");
                }
            }
        }
        // Small maps use every available candidate, and empty maps remain empty.
        let points = [at(5.0), at(25.0), at(15.0)];
        let mut seen = [false; 3];
        for time in (0..5_000).step_by(50) {
            seen[planned(&[solo(3)], &points, &living, time, |_, _| false)[0]] = true;
        }
        assert_eq!(seen, [true; 3]);
        assert_eq!(planned(&[solo(0)], &points[..1], &living, 0, |_, _| false), [0]);
        assert_eq!(planned(&[solo(0)], &[], &living, 0, |_, _| true), []);
    }

    #[test]
    fn points_given_at_the_tick_count_as_players() {
        let points = [at(0.0), at(10.0), at(40.0), at(100.0), at(170.0)];
        for time in (0..5_000).step_by(50) {
            let chosen = planned(&[solo(0), solo(1), solo(2)], &points, &[], time, |_, _| true);
            assert_eq!(chosen.len(), 3);
            for (i, &j) in chosen.iter().enumerate() {
                for &k in &chosen[..i] {
                    assert!(distance_squared(points[j].position, points[k].position) >= 900.0);
                }
            }
        }
    }

    #[test]
    fn every_due_player_gets_a_point() {
        // More players than points that can pass: the rest choose among the fallback group, none waits.
        let points = [at(0.0), at(10.0)];
        let chosen = planned(&[solo(0), solo(1), solo(2), solo(3)], &points, &[], 0, |_, _| true);
        assert_eq!(chosen.len(), 4);
        assert_eq!(chosen[0], 0);
        // 20 due players, and the game's test true for none.
        let due: Vec<Due> = (0..20).map(solo).collect();
        let points: Vec<Point> = (0..24).map(|i| at(i as f32 * 35.0)).collect();
        assert_eq!(planned(&due, &points, &[], 1000, |_, _| false).len(), 20);
        assert_eq!(planned(&due, &points, &[], 1000, |_, _| true).len(), 20);
    }

    #[test]
    fn the_same_world_gives_the_same_plan() {
        let points: Vec<Point> = (0..30)
            .map(|i| Point { position: [(i * 37 % 200) as f32, (i % 3) as f32, (i * 91 % 170) as f32], enemy_radius: 30.0 })
            .collect();
        let living = [[20.0, 0.0, 30.0], [150.0, 1.0, 90.0], [90.0, 2.0, 160.0]];
        let due = [solo(4), solo(9), solo(17)];
        let first = planned(&due, &points, &living, 61_250, clear_of(&points, &living));
        assert_eq!(first, planned(&due, &points, &living, 61_250, clear_of(&points, &living)));
        assert_eq!(first.len(), 3);
        // Each is clear of the living, and of the points given before it.
        for (i, &j) in first.iter().enumerate() {
            assert!(clear_of(&points, &living)(j, Side::Own(0)));
            for &k in &first[..i] {
                assert!(distance_squared(points[j].position, points[k].position) >= 900.0);
            }
        }
    }

    #[test]
    fn fallback_ranks_are_squared_distances_and_ties_go_by_index() {
        assert_eq!(distance_squared([1.0, 2.0, 3.0], [4.0, 6.0, 15.0]), 169.0);
        assert_eq!(nearest([0.0; 3], [[3.0, 0.0, 0.0], [0.0, 2.0, 0.0]].into_iter()), 4.0);
        assert_eq!(nearest([0.0; 3], core::iter::empty()), f32::INFINITY);
        let points = [at(-50.0), at(50.0), at(50.0), at(-50.0), at(50.0), at(-50.0)];
        let living = [[0.0; 3]];
        let mut seen = [false; 6];
        for time in (0..5_000).step_by(50).chain([u32::MAX]) {
            let chosen = planned(&[solo(0)], &points, &living, time, |_, _| false);
            assert_eq!(chosen, [turn(time, 0, FALLBACK_POINTS)]);
            seen[chosen[0]] = true;
        }
        assert_eq!(seen, [true, true, true, true, true, false]);
    }

    #[test]
    fn the_turn_is_bounded_at_clock_wrap() {
        for count in 1..=MAX_POINTS {
            for time in [0, 49, 50, 12_345, u32::MAX - 50, u32::MAX] {
                for place in 0..20 {
                    assert!(turn(time, place, count) < count);
                }
            }
        }
        assert_eq!(turn(u32::MAX, 19, 1), 0);
    }

    // ffa.md "Choice", "Never the last two": its bullets, in order.

    #[test]
    fn a_respawn_is_never_at_one_of_the_players_last_two_points() {
        // When: every spawn of the match, the first included. Four clear points.
        let points = [at(0.0), at(100.0), at(200.0), at(300.0)];
        let mut spawns = SpawnHistory::EMPTY;
        let mut seen = [0; 4];
        let mut history: Vec<usize> = Vec::new();
        for event in 0..2_000 {
            let chosen = planned_after(&mut spawns, &[solo(3)], &points, &[], event * 5_000, |_, _| true);
            let j = chosen[0];
            assert!(!history.iter().rev().take(2).any(|&k| k == j), "{event}: {j} after {history:?}");
            history.push(j);
            seen[j] += 1;
        }
        // Each of the two others the same share.
        assert!(seen.iter().all(|&n| (400..=600).contains(&n)), "{seen:?}");
        // Three points, all clear: the one he has not had in his last two, always.
        let mut spawns = SpawnHistory::EMPTY;
        let three = &points[..3];
        let mut history: Vec<usize> = Vec::new();
        for event in 0..60 {
            history.extend(planned_after(&mut spawns, &[solo(3)], three, &[], event * 5_000, |_, _| true));
        }
        for window in history.windows(3) {
            assert_eq!(window[0] + window[1] + window[2], 3, "{history:?}");
        }
    }

    #[test]
    fn the_last_two_are_left_out_of_the_crowded_fallback_too() {
        // Fallback: no clear point; the five best-separated are the odd
        // ones (as `crowded_fallback_uses_all_five_best_separated_points`).
        let points: Vec<_> = [1.0, 19.0, 3.0, 17.0, 5.0, 15.0, 7.0, 13.0, 9.0, 11.0]
            .into_iter().map(at).collect();
        let living = [[0.0; 3]];
        let mut spawns = SpawnHistory::EMPTY;
        let mut history: Vec<usize> = Vec::new();
        for event in 0..500 {
            let j = planned_after(&mut spawns, &[solo(0)], &points, &living, event * 5_000, clear_of(&points, &living))[0];
            assert!(!history.iter().rev().take(2).any(|&k| k == j), "{event}: {j} after {history:?}");
            history.push(j);
        }
        // Leaving out two does not bring the nearer even points in: the
        // fallback is the five best less his last two, the three others.
        let mut visits = [0; 10];
        for &j in &history {
            visits[j] += 1;
        }
        assert!(visits.iter().enumerate().all(|(i, &n)| if i % 2 == 0 { n == 0 } else { (70..=130).contains(&n) }),
            "{visits:?}");
        let mut spawns = SpawnHistory::EMPTY;
        spawns.spawned(place(0), spawn_point(3));
        spawns.spawned(place(0), spawn_point(1));
        let mut seen = [false; 10];
        for time in (0..5_000).step_by(50) {
            seen[planned_after(&mut { spawns }, &[solo(0)], &points, &living, time, |_, _| false)[0]] = true;
        }
        assert_eq!((0..10).filter(|&j| seen[j]).collect::<Vec<_>>(), [5, 7, 9]);
    }

    #[test]
    fn a_map_with_no_other_point_gives_one_of_the_last_two_again() {
        // Fallback (too few points): one or two points, every spawn there.
        for count in 1..=2 {
            let points: Vec<_> = (0..count).map(|i| at(i as f32 * 100.0)).collect();
            let mut spawns = SpawnHistory::EMPTY;
            for event in 0..20 {
                let chosen = planned_after(&mut spawns, &[solo(2)], &points, &[], event * 5_000, |_, _| true);
                assert_eq!(chosen.len(), 1);
                assert!(chosen[0] < count);
            }
        }
        // Two points: once both are his last two, either may come again.
        let points = [at(0.0), at(100.0)];
        let mut seen = [false; 2];
        for time in (0..5_000).step_by(50) {
            let mut spawns = SpawnHistory::EMPTY;
            spawns.spawned(place(2), spawn_point(0));
            spawns.spawned(place(2), spawn_point(1));
            seen[planned_after(&mut spawns, &[solo(2)], &points, &[], time, |_, _| true)[0]] = true;
        }
        assert_eq!(seen, [true, true]);
        // Three points, one of them not his last: that one, even when it
        // is not clear and both of his last are.
        let points = [at(0.0), at(100.0), at(200.0)];
        let mut spawns = SpawnHistory::EMPTY;
        spawns.spawned(place(2), spawn_point(0));
        spawns.spawned(place(2), spawn_point(1));
        for time in (0..5_000).step_by(50) {
            assert_eq!(planned_after(&mut { spawns }, &[solo(2)], &points, &[], time, |j, _| j != 2), [2]);
        }
    }

    #[test]
    fn each_place_has_its_own_last_two_and_an_entry_starts_them_again() {
        // Who: each player his own; players at one tick each by his own.
        let points: Vec<_> = (0..8).map(|i| at(i as f32 * 100.0)).collect();
        let mut spawns = SpawnHistory::EMPTY;
        spawns.spawned(place(0), spawn_point(1));
        spawns.spawned(place(0), spawn_point(0));
        spawns.spawned(place(1), spawn_point(3));
        spawns.spawned(place(1), spawn_point(2));
        for time in (0..5_000).step_by(50) {
            let mut after = spawns;
            let chosen = planned_after(&mut after, &[solo(0), solo(1)], &points, &[], time, |_, _| true);
            assert!(![0, 1].contains(&chosen[0]) && ![2, 3].contains(&chosen[1]), "{time}: {chosen:?}");
            assert_eq!(after.of(place(0)), srp_validate::world::LastSpawns::Two(spawn_point(chosen[0]), spawn_point(0)));
            assert_eq!(after.of(place(1)), srp_validate::world::LastSpawns::Two(spawn_point(chosen[1]), spawn_point(2)));
            // Another place's history is untouched.
            assert_eq!(after.of(place(5)), spawns.of(place(5)));
        }
        // History starts empty: a player new in place 0 may take any point.
        spawns.entered(place(0));
        let mut seen = [false; 8];
        for time in (0..5_000).step_by(50) {
            seen[planned_after(&mut { spawns }, &[solo(0)], &points, &[], time, |_, _| true)[0]] = true;
        }
        assert_eq!(seen, [true; 8]);
    }

    #[test]
    fn a_world_loaded_with_its_history_plans_as_the_game_that_saved_it() {
        // Late joiners and replays: the history's bytes, as the world
        // carries them, give the same choices as the game that wrote them.
        let points: Vec<Point> = (0..30)
            .map(|i| Point { position: [(i * 37 % 200) as f32, (i % 3) as f32, (i * 91 % 170) as f32], enemy_radius: 30.0 })
            .collect();
        let living = [[20.0, 0.0, 30.0], [150.0, 1.0, 90.0]];
        let due = [solo(4), solo(9), solo(17)];
        let mut playing = SpawnHistory::EMPTY;
        for event in 0..50 {
            let time = 1_000 + event * 5_150;
            let mut joined = SpawnHistory::read(&playing.bytes()).unwrap();
            let theirs = planned_after(&mut joined, &due, &points, &living, time, clear_of(&points, &living));
            let ours = planned_after(&mut playing, &due, &points, &living, time, clear_of(&points, &living));
            assert_eq!(theirs, ours);
            assert_eq!(joined, playing);
        }
        // A game that kept no history would choose otherwise.
        let fresh = planned(&due, &points, &living, 1_000 + 50 * 5_150, clear_of(&points, &living));
        let mut kept = playing;
        let mut differs = fresh != planned_after(&mut kept, &due, &points, &living, 1_000 + 50 * 5_150, clear_of(&points, &living));
        for event in 51..80 {
            let time = 1_000 + event * 5_150;
            differs |= planned(&due, &points, &living, time, clear_of(&points, &living))
                != planned_after(&mut kept, &due, &points, &living, time, clear_of(&points, &living));
        }
        assert!(differs);
    }

    #[test]
    fn a_point_past_the_64th_can_be_chosen() {
        // Vostok's 74 team-2 points: the owner's last picks and its roof
        // spawn are the group's 64th to 73rd, which a cap of 64 never offered.
        let points: Vec<_> = (0..74).map(|i| at(i as f32 * 40.0)).collect();
        for time in (0..5_000).step_by(50) {
            assert_eq!(planned(&[solo(0)], &points, &[], time, |j, _| j == 73), [73]);
            assert_eq!(planned(&[solo(0)], &points, &[], time, |j, _| j == 64), [64]);
        }
        let mut seen = [false; 74];
        for time in (0..200_000).step_by(50) {
            seen[planned(&[solo(0)], &points, &[], time, |_, _| true)[0]] = true;
        }
        assert!(seen.into_iter().all(|visited| visited));
        // The whole group of MAX_POINTS, every place.
        let points: Vec<_> = (0..MAX_POINTS).map(|i| at(i as f32 * 40.0)).collect();
        assert_eq!(planned(&[solo(5)], &points, &[], 0, |j, _| j == MAX_POINTS - 1), [MAX_POINTS - 1]);
    }

    #[test]
    fn the_clear_test_gets_the_players_own_side() {
        let points = [at(0.0)];
        assert_eq!(planned(&[solo(3)], &points, &[], 0, |_, side| side == Side::Own(7)), [0]);
    }

    // ffa.md "Choice": closer when few.

    #[test]
    fn the_nearest_share_grows_with_the_players() {
        assert_eq!([2, 4, 8, 9, 10, 16, 20].map(|players| near_count(50, players)), [10, 20, 40, 45, 50, 50, 50]);
        assert_eq!([1, 2, 4, 5].map(|players| near_count(10, players)), [3, 3, 4, 5]);
        assert_eq!([near_count(2, 2), near_count(1, 20)], [2, 1]);
    }

    /// The points a place is given at many ticks, each his first spawn.
    fn seen_of(players: usize, points: &[Point], living: &[[f32; 3]]) -> Vec<usize> {
        let mut seen = std::collections::BTreeSet::new();
        for time in (0..50_000).step_by(50) {
            let mut spawns = SpawnHistory::EMPTY;
            seen.extend(planned_of(players, &mut spawns, &[solo(0)], points, living, time, clear_of(points, living)));
        }
        seen.into_iter().collect()
    }

    #[test]
    fn a_match_of_few_spawns_near_the_living() {
        // A living player at 0: nine clear points, the nearest 30, 35, 45, 60.
        let points: Vec<_> = [200.0, 30.0, 10.0, 300.0, 45.0, 100.0, 35.0, 150.0, 60.0, 400.0]
            .into_iter().map(at).collect();
        let living = [[0.0; 3]];
        // Two players the three nearest, six the six nearest, ten or more all.
        assert_eq!(seen_of(2, &points, &living), [1, 4, 6]);
        assert_eq!(seen_of(6, &points, &living), [1, 4, 5, 6, 7, 8]);
        assert_eq!(seen_of(10, &points, &living), [0, 1, 3, 4, 5, 6, 7, 8, 9]);
        // Ten or more: the very point of before (the pool in map order).
        let pool = [0, 1, 3, 4, 5, 6, 7, 8, 9];
        for time in (0..5_000).step_by(50) {
            for players in [10, 12, 20] {
                assert_eq!(planned_of(players, &mut { SpawnHistory::EMPTY }, &[solo(4)], &points, &living, time,
                    clear_of(&points, &living)), [pool[turn(time, 4, pool.len())]]);
            }
        }
        // Near any of the living: one at 0, one at 1000; equal distances by the index.
        let points: Vec<_> = [500.0, 965.0, 700.0, 35.0, 940.0, 300.0, 50.0, 850.0].into_iter().map(at).collect();
        assert_eq!(seen_of(2, &points, &[[0.0; 3], [1000.0, 0.0, 0.0]]), [1, 3, 6]);
        let points: Vec<_> = [-50.0, 50.0, 100.0, -50.0, 50.0].into_iter().map(at).collect();
        assert_eq!(seen_of(2, &points, &living), [0, 1, 3]);
    }

    #[test]
    fn a_match_of_few_spawns_30_m_away_first() {
        // A 20 m radius: 22, 25, 28 and 40 m from the living all clear.
        let points: Vec<_> = [22.0, 25.0, 28.0, 40.0, 31.0]
            .into_iter().map(|x| Point { position: [x, 0.0, 0.0], enemy_radius: 20.0 }).collect();
        let living = [[0.0; 3]];
        // Two players, three points: 31 and 40 m, then 28 m (the farthest under 30).
        assert_eq!(seen_of(2, &points, &living), [2, 3, 4]);
        // Eight, four points: then 25 m.
        assert_eq!(seen_of(8, &points, &living), [1, 2, 3, 4]);
        assert_eq!([900.0, 961.0, 784.0, 484.0].map(near_order), [(false, 0.0), (false, 61.0), (true, 116.0), (true, 416.0)]);
    }

    #[test]
    fn with_nobody_living_a_match_of_few_has_the_whole_pool() {
        let points: Vec<_> = (0..12).map(|i| at(i as f32 * 40.0)).collect();
        assert_eq!(seen_of(2, &points, &[]), (0..12).collect::<Vec<_>>());
    }

    #[test]
    fn a_match_of_few_keeps_the_last_two_and_the_ticks_separation() {
        // 25 m apart from a living player at 0: the first (25 m) not clear.
        let points: Vec<_> = (1..=10).map(|i| at(i as f32 * 25.0)).collect();
        let living = [[0.0; 3]];
        let mut spawns = SpawnHistory::EMPTY;
        let mut history: Vec<usize> = Vec::new();
        for event in 0..300 {
            let j = planned_of(2, &mut spawns, &[solo(1)], &points, &living, event * 5_000, clear_of(&points, &living))[0];
            assert!(!history.iter().rev().take(2).any(|&k| k == j), "{event}: {j} after {history:?}");
            // The three nearest clear points less his last two: of the five nearest.
            assert!((1..=5).contains(&j), "{event}: {j}");
            history.push(j);
        }
        for time in (0..5_000).step_by(50) {
            let chosen = planned_of(2, &mut { SpawnHistory::EMPTY }, &[solo(0), solo(1)], &points, &living, time,
                clear_of(&points, &living));
            assert!(distance_squared(points[chosen[0]].position, points[chosen[1]].position) >= 900.0, "{chosen:?}");
        }
    }
}

//! [enemy pair reset] The game's world puts two enemies' bodies back when its tick brings them together
//! (`collision_world.md` §3, PROVEN): after every body's step, `bullet_physics_world::tick` 0x75550 (0x75730..0x7586C) takes each
//! pair of unlike team (+2C781h) whose segments, the feet ± 0.12 m along up (a capsule (0.38, 0.26) made at 0x75670, the test
//! 0x75340), come under 0.76 m apart (0x3E300) and were not that close at the tick's start, and puts both back to their transforms
//! from before the tick (`set_transform` 0x7F6D0), their fall and slide velocity 0 and `m_colliding_with_player` set (0x75811,
//! 0x75848); teammates pass through, and a pair already that close at the tick's start is left alone.
//!
//! The reckoning ([`super::BodyTrack`]) plays each body's ticks against the enemies' feet the view has at those ticks, so a body
//! pressed against an enemy stays at the two radii as the game's does, instead of walking through it until the next world puts
//! it back (2.2-2.6 m apart in the view where the world had 0.82 m: the gate bench of 2026-12-16).

use mapdata::Vec3;
use survarium::v026g::match_msgs::TICK_MS;

/// The two capsules' radii: under this the world puts the pair back (0x3E300, PROVEN).
pub(crate) const PAIR_APART_M: f32 = 0.76;

/// Half the segment the test measures along up, about the feet (the capsule (0.38, 0.26) made at 0x75670).
const SEGMENT_HALF_M: f32 = 0.12;

/// An enemy's feet at a tick's start and its end, as the view has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Enemy {
    pub(crate) before: Vec3,
    pub(crate) now: Vec3,
}

/// The distance between two bodies' segments, the feet ± [`SEGMENT_HALF_M`] along up, metres.
fn segments_apart(a: Vec3, b: Vec3) -> f32 {
    let flat = a.distance_xz(b);
    let up = ((a.y - b.y).abs() - 2.0 * SEGMENT_HALF_M).max(0.0);
    flat.hypot(up)
}

/// Whether the world puts a body back that stepped from `before` to `now` against `enemies`: some enemy's segment is under
/// [`PAIR_APART_M`] from it after the tick and was not at the tick's start.
pub(crate) fn put_back(before: Vec3, now: Vec3, enemies: &[Enemy]) -> bool {
    counts::checked(enemies.len());
    let back = enemies
        .iter()
        .any(|enemy| segments_apart(now, enemy.now) < PAIR_APART_M && segments_apart(before, enemy.before) >= PAIR_APART_M);
    if back {
        counts::put_back();
    }
    back
}

/// The enemies' feet by tick over a span the reckoning plays again from a world ([`super::BodyTrack::fixed_among`]): each
/// enemy's reckoned feet at the ticks the view has, oldest first; at a tick the view has none for, the last before it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EnemyFeet {
    tracks: Vec<Track>,
    /// The last answer of [`Self::at`], its buffer kept for the next.
    enemies: Vec<Enemy>,
}

/// One enemy's `(time, feet)` oldest first, and how many of them are at or before the last time asked: a replay asks its ticks
/// in order, so each answer walks on from the last instead of searching the track.
#[derive(Clone, Debug, Default, PartialEq)]
struct Track {
    feet: Vec<(u32, Vec3)>,
    known: usize,
    asked: u32,
}

impl EnemyFeet {
    /// The enemies' tracks, each its `(time, feet)` oldest first.
    pub(crate) fn of(tracks: Vec<Vec<(u32, Vec3)>>) -> Self {
        Self { tracks: tracks.into_iter().map(|feet| Track { feet, known: 0, asked: 0 }).collect(), enemies: Vec::new() }
    }

    /// Each enemy's feet at the start and the end of the tick ending at `time`.
    pub(crate) fn at(&mut self, time: u32) -> &[Enemy] {
        self.enemies.clear();
        let start = time.saturating_sub(TICK_MS);
        for track in &mut self.tracks {
            if time < track.asked {
                track.known = 0;
            }
            track.asked = time;
            while track.feet.get(track.known).is_some_and(|&(t, _)| t <= time) {
                track.known += 1;
            }
            let Some(&(_, now)) = track.known.checked_sub(1).map(|k| &track.feet[k]) else {
                continue;
            };
            let mut k = track.known;
            while k > 0 && track.feet[k - 1].0 > start {
                k -= 1;
            }
            let before = k.checked_sub(1).map_or(now, |k| track.feet[k].1);
            self.enemies.push(Enemy { before, now });
        }
        &self.enemies
    }
}

/// [enemy pair reset] The pairs the reckoning checked and the bodies it put back, for the bench's lines.
pub(crate) mod counts {
    use super::super::super::counters::here;

    pub(super) fn checked(pairs: usize) {
        here(|c| c.pair_resets[0].add(pairs as u64));
    }

    pub(super) fn put_back() {
        here(|c| c.pair_resets[1].add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Vec3 {
        Vec3::new(x, y, 0.0)
    }

    #[test]
    fn a_body_is_put_back_only_when_its_step_brings_it_under_the_two_radii() {
        let enemy = Enemy { before: at(1.0, 0.0), now: at(1.0, 0.0) };
        // Closing from 0.8 to 0.7: put back.
        assert!(put_back(at(0.2, 0.0), at(0.3, 0.0), &[enemy]));
        // Staying at 0.8: no.
        assert!(!put_back(at(0.2, 0.0), at(0.2, 0.0), &[enemy]));
        // Already under the two radii at the tick's start: left alone.
        assert!(!put_back(at(0.3, 0.0), at(0.35, 0.0), &[enemy]));
        // A storey apart: the segments' gap counts (1.0 m up less the 0.24 m of the segments).
        assert!(!put_back(at(0.2, 1.0), at(0.5, 1.0), &[enemy]));
        // No enemy, no reset.
        assert!(!put_back(at(0.2, 0.0), at(0.5, 0.0), &[]));
    }

    #[test]
    fn the_enemies_feet_by_tick_take_the_last_known_before_a_missing_tick() {
        let mut feet = EnemyFeet::of(vec![vec![(1_000, at(1.0, 0.0)), (1_050, at(1.1, 0.0))], vec![(950, at(2.0, 0.0))]]);
        let far = |x| Enemy { before: at(x, 0.0), now: at(x, 0.0) };
        assert_eq!(feet.at(1_000), [Enemy { before: at(1.0, 0.0), now: at(1.0, 0.0) }, far(2.0)]);
        assert_eq!(feet.at(1_050), [Enemy { before: at(1.0, 0.0), now: at(1.1, 0.0) }, far(2.0)]);
        assert_eq!(feet.at(1_200), [far(1.1), far(2.0)]);
        // An earlier time than the last asked starts the walk again.
        assert_eq!(feet.at(960), [far(2.0)]);
        assert!(feet.at(900).is_empty());
    }
}

//! When a man of a mission fires the artifact that he carries (`artefact-when=`): in a fight, once he has been under fire for a
//! moment, and again only when it can be ready. The rule alone: whoever plays the man says what he knows and presses its key.

use crate::words::ArtefactWhen;

/// He reacts this long after the fire on him began, ms.
pub const REACTS_MS: u32 = 400;
/// A hit is fire on him for this long, ms.
pub const FRESH_MS: u32 = 2_000;
/// Between two presses, ms: the longest the artifact is on (3 s) and its cooldown, which starts then (60 s), and a margin.
pub const WAITS_MS: u32 = 65_000;
/// `artefact-when="hurt"`: he has this much of his health left at the most (of the pool that is nearest to killing him).
pub const HURT_AT: f32 = 0.75;

/// What the man knows at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub now_ms: u32,
    /// He fights a foe whom he knows of.
    pub fighting: bool,
    /// `[0, 1]`.
    pub health: f32,
    /// When a shot last hit him in this life.
    pub last_hit_ms: Option<u32>,
}

/// What one life of the man keeps of it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wielder {
    under_fire_since_ms: Option<u32>,
    fired_ms: Option<u32>,
}

impl Wielder {
    /// Whether he presses the artifact's key now. It says yes once for each use.
    pub fn fires(&mut self, when: ArtefactWhen, moment: &Moment) -> bool {
        let now = moment.now_ms;
        let hit = moment.last_hit_ms.filter(|&at| now.saturating_sub(at) < FRESH_MS);
        self.under_fire_since_ms = hit.map(|at| self.under_fire_since_ms.unwrap_or(at));
        let reacted = self.under_fire_since_ms.is_some_and(|since| now.saturating_sub(since) >= REACTS_MS);
        let ready = self.fired_ms.is_none_or(|fired| now.saturating_sub(fired) >= WAITS_MS);
        let wants = match when {
            ArtefactWhen::Hit => true,
            ArtefactWhen::Hurt => moment.health <= HURT_AT,
        };
        let fires = moment.fighting && reacted && ready && wants && moment.health > 0.0;
        if fires {
            self.fired_ms = Some(now);
        }
        fires
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The moments at which he presses, ticking every `tick_ms` through `for_ms`; `at` says what he knows at a time.
    fn presses(tick_ms: u32, for_ms: u32, when: ArtefactWhen, at: impl Fn(u32) -> (bool, f32, Option<u32>)) -> Vec<u32> {
        let mut wielder = Wielder::default();
        (0..for_ms / tick_ms)
            .map(|tick| tick * tick_ms)
            .filter(|&now_ms| {
                let (fighting, health, last_hit_ms) = at(now_ms);
                wielder.fires(when, &Moment { now_ms, fighting, health, last_hit_ms })
            })
            .collect()
    }

    /// Hit every 100 ms from 1 s on.
    fn under_fire(now: u32) -> Option<u32> {
        (now >= 1_000).then(|| now - now % 100)
    }

    #[test]
    fn he_fires_it_a_moment_after_fire_opens_on_him_and_again_only_once_it_can_be_ready() {
        for tick in [25, 20] {
            let fired = presses(tick, 80_000, ArtefactWhen::Hit, |now| (true, 1.0, under_fire(now)));
            assert_eq!(fired, [1_000 + REACTS_MS, 1_000 + REACTS_MS + WAITS_MS], "{tick} ms");
        }
    }

    #[test]
    fn he_does_not_fire_it_calm_or_before_he_is_hit_or_long_after_a_hit() {
        for tick in [25, 20] {
            for when in [ArtefactWhen::Hit, ArtefactWhen::Hurt] {
                assert!(presses(tick, 10_000, when, |now| (false, 0.5, under_fire(now))).is_empty(), "calm");
                assert!(presses(tick, 10_000, when, |_| (true, 0.5, None)).is_empty(), "not hit");
                assert!(presses(tick, 10_000, when, |now| (now >= 6_000, 0.5, (now >= 1_000).then_some(1_000))).is_empty(), "late");
                assert!(presses(tick, 10_000, when, |now| (true, 0.0, under_fire(now))).is_empty(), "dead");
            }
        }
    }

    #[test]
    fn one_who_waits_until_he_is_hurt_fires_it_once_a_quarter_of_his_health_is_gone() {
        for tick in [25, 20] {
            let health = |now| if now < 4_000 { 0.8 } else { 0.7 };
            let fired = presses(tick, 10_000, ArtefactWhen::Hurt, |now| (true, health(now), under_fire(now)));
            assert_eq!(fired, [4_000], "{tick} ms");
        }
    }
}

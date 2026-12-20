//! Patch 180: Dense Smoke (402) and Toxic Smoke (441), the thrower's smoke cloud
//! (docs/notes/technical-skills.md, "Dense Smoke and Toxic Smoke"). The cloud's numbers are the
//! `technical-skills` crate's (`smoke`), which the match server's bots share.
#![forbid(unsafe_code)]

use technical_skills::{Clock, Skills, smoke};

pub(crate) use crate::vostok::technical_smoke::{Holds, Restores};
use crate::vostok::{
    Context, Flow, NoExit, TechnicalSmokeOnAnomalyZonesExit, TechnicalSmokeOnCookQueryExit, technical_smoke,
};

/// Dense Smoke's hold of one playing instance, in the particle world's seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    /// From the play until the cloud is full and still; then paused for `extra`.
    Waiting { left: f32, extra: f32 },
    /// Paused, `left` more.
    Holding { left: f32 },
}

impl Phase {
    /// A hold started at a play: [`smoke::HOLD_FROM_MS`], then the thrower's extra time; none
    /// without Dense Smoke.
    pub(crate) fn start(skills: Skills) -> Option<Phase> {
        let extra = skills.smoke_extra_ms();
        (extra > 0).then(|| Phase::Waiting { left: smoke::HOLD_FROM_MS as f32 / 1000.0, extra: extra as f32 / 1000.0 })
    }

    /// One tick of `dt` seconds: the phase after it (none: the hold is over) and whether the
    /// instance is paused for it.
    pub(crate) fn step(self, dt: f32) -> (Option<Phase>, bool) {
        match self {
            Phase::Waiting { left, extra } if left > dt => (Some(Phase::Waiting { left: left - dt, extra }), false),
            Phase::Waiting { extra, .. } => (Some(Phase::Holding { left: extra }), true),
            Phase::Holding { left } if left > dt => (Some(Phase::Holding { left: left - dt }), true),
            Phase::Holding { .. } => (None, false),
        }
    }
}

/// Only the two still-puff bursts of smoke_grenade and its green copy.
/// The two single-particle emitters are brief blast effects.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Puffs {
    Centre,
    Outer,
    Other,
}

impl Puffs {
    pub(crate) fn burst(count: u32, variance: u32, start: f32) -> Self {
        match (count, variance, start) {
            (5, 0, 0.0) => Self::Centre,
            (50, 0, 0.2) => Self::Outer,
            _ => Self::Other,
        }
    }

    /// The initial cursor for the native half-open burst test.
    /// Completed and transient bursts start past their trigger.
    pub(crate) fn cursor(self, age: f32) -> f32 {
        match self {
            Self::Centre if age < 25.0 => 0.0,
            Self::Outer => age.min(0.2),
            _ => age.max(0.001),
        }
    }

    pub(crate) fn particles(self, age: f32) -> (usize, f32) {
        match self {
            Self::Centre if age < 25.0 => (5, age),
            Self::Outer => (50, (age - 0.2).max(0.0)),
            _ => (0, 0.0),
        }
    }
}

/// A world load starts the renderer at the cloud's visual age. Time
/// already spent frozen is subtracted once. The rest of the pause is
/// installed after the first real particle update has created the puffs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Restore {
    pub(crate) age: f32,
    hold: Option<Phase>,
}

impl Restore {
    pub(crate) fn at(blast: Clock, now: Clock, skills: Skills) -> Option<Self> {
        let age = now.0.wrapping_sub(blast.0);
        let extra = skills.smoke_extra_ms();
        let held = age.saturating_sub(smoke::HOLD_FROM_MS).min(extra);
        let visual = age - held;
        // The last 50 puffs start at 0.2 s and live for 29 s.
        if visual >= 200 + smoke::PARTICLE_LIFE_MS {
            return None;
        }
        let seconds = |ms: u32| ms as f32 * 0.001;
        let hold = match extra - held {
            0 => None,
            remaining if age < smoke::HOLD_FROM_MS => Some(Phase::Waiting {
                left: seconds(smoke::HOLD_FROM_MS - age),
                extra: seconds(remaining),
            }),
            remaining => Some(Phase::Holding { left: seconds(remaining) }),
        };
        Some(Self { age: seconds(visual), hold })
    }

    pub(crate) fn after_spawn(self, dt: f32) -> Option<Phase> {
        match self.hold {
            Some(p @ Phase::Waiting { .. }) => p.step(dt).0,
            hold => hold,
        }
    }
}

/// The client grenade's allocation, with the tail the two skills keep on it.
pub fn on_grenade_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::grenade_size(ctx);
    Flow::Skip
}

/// A new grenade: no cloud, no green instance.
pub fn on_grenade_construct(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::grenade_construct(ctx);
    Flow::Continue
}

/// A grenade's end: its holds ended, its green instance released.
pub fn on_grenade_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::grenade_destroy(ctx);
    Flow::Continue
}

/// The cook's query: a smoke grenade also asks the green copy of its particle.
pub fn on_cook_query(ctx: &mut Context<'_>) -> Flow<TechnicalSmokeOnCookQueryExit> {
    match technical_smoke::cook_query(ctx) {
        true => Flow::Exit(TechnicalSmokeOnCookQueryExit::Done),
        false => Flow::Continue,
    }
}

/// The cook's results: the green instance kept.
pub fn on_cook_ready(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::cook_ready(ctx);
    Flow::Continue
}

/// Toxic Smoke: a blast keeps or clears the grenade's toxic cloud (the simulation).
pub fn on_explode(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::explode(ctx);
    Flow::Continue
}

/// Toxic Smoke's hits, each player's tick.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::toxic_tick(ctx);
    Flow::Continue
}

/// Forest Protection: a toxic cloud counts as a damage zone for a hit with an owner.
pub fn on_anomaly_zones(ctx: &mut Context<'_>) -> Flow<TechnicalSmokeOnAnomalyZonesExit> {
    match technical_smoke::anomaly_zones(ctx) {
        true => Flow::Exit(TechnicalSmokeOnAnomalyZonesExit::Inside),
        false => Flow::Continue,
    }
}

/// The cloud saved with its grenade: the state's bit, the bytes, and their load.
pub fn on_save_state(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::save_state(ctx);
    Flow::Continue
}
pub fn on_save_cloud(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::save_cloud(ctx);
    Flow::Continue
}
pub fn on_load_cloud(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::load_cloud(ctx);
    Flow::Continue
}

/// The blast's particle: green for Toxic Smoke, held for Dense Smoke.
pub fn on_play(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match technical_smoke::play(ctx) {
        true => Flow::Skip,
        false => Flow::Continue,
    }
}

/// Dense Smoke's hold, each tick of a particle instance (the particle world's thread).
pub fn on_particle_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::particle_tick(ctx);
    Flow::Continue
}

pub fn on_join(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::join(ctx);
    Flow::Continue
}

pub fn on_budget(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::budget(ctx);
    Flow::Continue
}

pub fn on_spawned(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::spawned(ctx);
    Flow::Continue
}

pub fn on_advanced(ctx: &mut Context<'_>) -> Flow<NoExit> {
    technical_smoke::advanced(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_dense_time_excludes_the_hold_already_spent() {
        let dense = Skills::parse(4.0).unwrap();
        let load = |ms| Restore::at(Clock(0), Clock(ms), dense).unwrap();
        assert_eq!(load(0).hold, Phase::start(dense));
        assert_eq!(load(1000).age, 1.0);
        assert!(matches!(load(1000).after_spawn(0.5), Some(Phase::Waiting { left: 0.5, .. })));
        assert_eq!(load(2000).age, 2.0);
        assert_eq!(load(3900).after_spawn(0.05), Some(Phase::Holding { left: 1.0 }));
        assert_eq!(load(4900), Restore { age: 2.0, hold: None });
        assert!((load(6000).age - 3.1).abs() < 0.00001);
        assert!(load(32099).age < 29.2);
        assert!(Restore::at(Clock(0), Clock(32100), dense).is_none());
    }

    #[test]
    fn wait_for_the_outer_burst_and_leave_the_flash_behind() {
        let plain = Skills::default();
        assert!(Restore::at(Clock(600), Clock(599), plain).is_none());
        assert_eq!(Restore::at(Clock(u32::MAX - 499), Clock(500), plain).unwrap().age, 1.0);
        assert_eq!(Puffs::Outer.cursor(0.1), 0.1);
        assert_eq!(Puffs::Outer.cursor(27.5), 0.2);
        assert_eq!(Puffs::Outer.particles(27.5), (50, 27.3));
        assert_eq!(Puffs::Centre.particles(25.0).0, 0);
        assert!(Puffs::Other.cursor(0.0) > 0.0);
        assert!(Restore::at(Clock(0), Clock(29200), plain).is_none());
    }
}

//! Post-wipe respawn wave muster (`Muster`): briefly holds 1–2 early respawners inside spawn
//! (capped at 5 s) after 3+ recent teammate deaths so fresh waves emerge as a 3+ squad instead of
//! trickling solo into an active enemy push. Runs once per 500 ms commander tick in O(B + L + E)
//! with zero raycasts and zero A*.

use mapdata::Vec3;

use super::know::Loss;
use super::view::Place;

/// Max duration a wave muster holds in spawn before releasing synchronously, ms.
pub const HOLD_CAP_MS: u32 = 5_000;
/// Cooldown after a muster release before another muster may start, ms.
pub const COOLDOWN_MS: u32 = 12_000;
/// Lookback window for recent teammate deaths that trigger wave muster, ms.
pub const RECENT_DEATH_WINDOW_MS: u32 = 12_000;
/// Minimum recent teammate deaths within [`RECENT_DEATH_WINDOW_MS`] to trigger muster.
pub const RECENT_DEATHS_MIN: usize = 3;
/// Maximum time since spawn for a teammate in spawn to count as a fresh wave spawner, ms.
pub const FRESH_SPAWN_MS: u32 = 6_000;
/// Radius from any held/fresh spawner within which a known enemy immediately releases muster, m.
pub const ENEMY_CLEAR_M: f32 = 35.0;
/// Minimum remaining match clock (seconds) required to enter or keep a spawn muster.
pub const MIN_TIME_LEFT_S: f32 = 45.0;
/// Group size at which all mustered spawners release together on the same tick.
pub const WAVE_TARGET: usize = 3;

/// Post-wipe respawn wave muster state on `TeamKnowledge`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Muster {
    #[default]
    Idle,
    Holding {
        since: u32,
        until: u32,
        held: Vec<(Place, Vec3)>,
    },
    Cooldown {
        until: u32,
    },
}

/// Snapshot of a living teammate inspected on a commander tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreshSpawner {
    pub place: Place,
    pub feet: Vec3,
    pub spawn_age_ms: u32,
    pub in_spawn: bool,
    pub carrying: bool,
    pub in_fight: bool,
    pub exit: Vec3,
}

/// Inputs read once per commander tick in `O(B + L + E)`.
pub struct Inputs<'a> {
    pub now: u32,
    pub can_respawn: bool,
    pub time_left_s: f32,
    pub stolen_carrier: bool,
    pub spawn_breach_active: bool,
    pub team_bots: usize,
    pub dead_mates: usize,
    pub spawners: &'a [FreshSpawner],
    pub losses: &'a [Loss],
    pub enemies: &'a [Vec3],
}

fn eligible_fresh(s: &FreshSpawner) -> bool {
    s.in_spawn && s.spawn_age_ms <= FRESH_SPAWN_MS && !s.carrying && !s.in_fight
}

fn enemy_within_35m(enemies: &[Vec3], points: impl Iterator<Item = Vec3> + Clone) -> bool {
    points.clone().any(|pt| enemies.iter().any(|&e| e.distance_xz(pt) <= ENEMY_CLEAR_M))
}

impl Muster {
    /// Whether `place` is currently held in spawn by an active wave muster.
    pub fn holds(&self, place: Place) -> bool {
        matches!(self, Self::Holding { held, .. } if held.iter().any(|&(p, _)| p == place))
    }

    /// Nearest spawn exit to watch while `place` is held by wave muster.
    pub fn hold_look(&self, place: Place) -> Option<Vec3> {
        match self {
            Self::Holding { held, .. } => held.iter().find(|&&(p, _)| p == place).map(|&(_, exit)| exit),
            Self::Idle | Self::Cooldown { .. } => None,
        }
    }

    /// Number of teammates currently held in spawn muster.
    pub fn held_count(&self) -> usize {
        match self {
            Self::Holding { held, .. } => held.len(),
            Self::Idle | Self::Cooldown { .. } => 0,
        }
    }

    /// Advance the wave muster state machine by one commander tick (`O(B + L + E)`).
    pub fn step(self, p: &Inputs<'_>) -> Self {
        let now = p.now;
        let can_hold = p.can_respawn
            && p.time_left_s >= MIN_TIME_LEFT_S
            && !p.stolen_carrier
            && !p.spawn_breach_active
            && p.dead_mates > 0;

        let wave_target = if p.team_bots == 0 {
            WAVE_TARGET
        } else {
            (p.team_bots / 2).clamp(2, WAVE_TARGET)
        };
        let recent_deaths_min = if p.team_bots == 0 {
            RECENT_DEATHS_MIN
        } else {
            (p.team_bots / 2).clamp(2, RECENT_DEATHS_MIN)
        };

        match self {
            Self::Cooldown { until } => {
                if now >= until {
                    Self::Idle
                } else {
                    Self::Cooldown { until }
                }
            }
            Self::Idle => {
                if !can_hold {
                    return Self::Idle;
                }
                let recent_deaths = p
                    .losses
                    .iter()
                    .filter(|l| l.time <= now && now.saturating_sub(l.time) <= RECENT_DEATH_WINDOW_MS)
                    .count();
                if recent_deaths < recent_deaths_min {
                    return Self::Idle;
                }
                let mut fresh: Vec<(Place, Vec3)> = Vec::new();
                for s in p.spawners.iter().filter(|s| eligible_fresh(s)) {
                    fresh.push((s.place, s.exit));
                }
                if !(1..wave_target).contains(&fresh.len()) {
                    return Self::Idle;
                }
                let fresh_feet = p.spawners.iter().filter(|s| eligible_fresh(s)).map(|s| s.feet);
                if enemy_within_35m(p.enemies, fresh_feet) {
                    return Self::Idle;
                }
                Self::Holding {
                    since: now,
                    until: now.saturating_add(HOLD_CAP_MS),
                    held: fresh,
                }
            }
            Self::Holding { since, until, mut held } => {
                let held_fighting = held
                    .iter()
                    .any(|&(place, _)| p.spawners.iter().any(|s| s.place == place && s.in_fight));
                held.retain(|&(place, _)| {
                    p.spawners
                        .iter()
                        .any(|s| s.place == place && !s.carrying && !s.in_fight)
                });
                for s in p.spawners.iter().filter(|s| eligible_fresh(s)) {
                    if !held.iter().any(|&(place, _)| place == s.place) {
                        held.push((s.place, s.exit));
                    }
                }
                let held_feet = p
                    .spawners
                    .iter()
                    .filter(|s| held.iter().any(|&(place, _)| place == s.place))
                    .map(|s| s.feet);
                let break_out = !can_hold
                    || held_fighting
                    || held.is_empty()
                    || held.len() >= wave_target
                    || now >= until
                    || enemy_within_35m(p.enemies, held_feet);
                if break_out {
                    Self::Cooldown {
                        until: now.saturating_add(COOLDOWN_MS),
                    }
                } else {
                    Self::Holding { since, until, held }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawner(place: Place, spawn_age_ms: u32) -> FreshSpawner {
        FreshSpawner {
            place,
            feet: Vec3::new(5.0, 0.0, 10.0),
            spawn_age_ms,
            in_spawn: true,
            carrying: false,
            in_fight: false,
            exit: Vec3::new(30.0, 0.0, 15.0),
        }
    }

    fn losses(times: &[u32]) -> Vec<Loss> {
        times
            .iter()
            .map(|&time| Loss {
                at: Vec3::new(50.0, 0.0, 20.0),
                time,
                spawner: None,
            })
            .collect()
    }

    fn base<'a>(now: u32, spawners: &'a [FreshSpawner], losses: &'a [Loss], enemies: &'a [Vec3]) -> Inputs<'a> {
        Inputs {
            now,
            can_respawn: true,
            time_left_s: 300.0,
            stolen_carrier: false,
            spawn_breach_active: false,
            team_bots: 8,
            dead_mates: 2,
            spawners,
            losses,
            enemies,
        }
    }

    #[test]
    fn triggers_after_wipe_holds_early_respawners_and_releases_all_on_third() {
        let loss_vec = losses(&[15_000, 18_000, 20_000]);
        let one = [spawner(0, 500)];
        let m = Muster::Idle.step(&base(22_000, &one, &loss_vec, &[]));
        assert!(matches!(m, Muster::Holding { since: 22_000, until: 27_000, ref held } if held.len() == 1));
        assert!(m.holds(0));
        assert_eq!(m.hold_look(0), Some(Vec3::new(30.0, 0.0, 15.0)));

        // Second arrives -> stays held.
        let two = [spawner(0, 1_500), spawner(1, 200)];
        let m = m.step(&base(23_000, &two, &loss_vec, &[]));
        assert_eq!(m.held_count(), 2);

        // Third arrives -> all released synchronously on same commander tick into Cooldown!
        let three = [spawner(0, 2_500), spawner(1, 1_200), spawner(2, 100)];
        let m = m.step(&base(24_000, &three, &loss_vec, &[]));
        assert_eq!(m, Muster::Cooldown { until: 36_000 });
        assert!(!m.holds(0) && !m.holds(1) && !m.holds(2));

        // Cooldown expires cleanly back to Idle.
        let m = m.step(&base(36_000, &one, &loss_vec, &[]));
        assert_eq!(m, Muster::Idle);
    }

    #[test]
    fn releases_on_cap_all_alive_low_clock_theft_fight_or_nearby_enemy() {
        let loss_vec = losses(&[10_000, 11_000, 12_000]);
        let one = [spawner(0, 500)];
        let held = Muster::Idle.step(&base(14_000, &one, &loss_vec, &[]));
        assert!(matches!(held, Muster::Holding { until: 19_000, .. }));

        // 5 s cap releases all held.
        assert_eq!(
            held.clone().step(&base(19_000, &one, &loss_vec, &[])),
            Muster::Cooldown { until: 31_000 }
        );
        // dead_mates == 0 releases all held.
        assert_eq!(
            held.clone().step(&Inputs { dead_mates: 0, ..base(15_000, &one, &loss_vec, &[]) }),
            Muster::Cooldown { until: 27_000 }
        );
        // < 45 s clock releases.
        assert_eq!(
            held.clone().step(&Inputs { time_left_s: 44.5, ..base(15_000, &one, &loss_vec, &[]) }),
            Muster::Cooldown { until: 27_000 }
        );
        // Stolen carrier releases.
        assert_eq!(
            held.clone().step(&Inputs { stolen_carrier: true, ..base(15_000, &one, &loss_vec, &[]) }),
            Muster::Cooldown { until: 27_000 }
        );
        // Fight releases.
        let fighting = [FreshSpawner { in_fight: true, ..spawner(0, 500) }];
        assert_eq!(
            held.clone().step(&base(15_000, &fighting, &loss_vec, &[])),
            Muster::Cooldown { until: 27_000 }
        );
        // Enemy within 35 m releases.
        let enemy = [Vec3::new(35.0, 0.0, 10.0)];
        assert_eq!(
            held.step(&base(15_000, &one, &loss_vec, &enemy)),
            Muster::Cooldown { until: 27_000 }
        );
    }

    #[test]
    fn skips_trigger_without_three_deaths_or_when_spawn_breach_active() {
        let two_losses = losses(&[10_000, 12_000]);
        let one = [spawner(0, 500)];
        assert_eq!(Muster::Idle.step(&base(14_000, &one, &two_losses, &[])), Muster::Idle);

        let three_losses = losses(&[10_000, 11_000, 12_000]);
        assert_eq!(
            Muster::Idle.step(&Inputs { spawn_breach_active: true, ..base(14_000, &one, &three_losses, &[]) }),
            Muster::Idle
        );
        assert_eq!(
            Muster::Idle.step(&Inputs { can_respawn: false, ..base(14_000, &one, &three_losses, &[]) }),
            Muster::Idle
        );
    }

    #[test]
    fn scales_wave_and_wipe_threshold_for_small_4v4_teams() {
        let two_losses = losses(&[10_000, 12_000]);
        let one = [spawner(0, 500)];
        let p4 = Inputs { team_bots: 4, dead_mates: 1, ..base(14_000, &one, &two_losses, &[]) };
        let held = Muster::Idle.step(&p4);
        assert_eq!(held.held_count(), 1, "4-bot team triggers muster on 2 recent deaths");

        // Second fresh spawner reaches the 2-bot wave target and releases immediately.
        let two = [spawner(0, 1_500), spawner(1, 200)];
        let released = held.step(&Inputs { team_bots: 4, dead_mates: 1, ..base(15_000, &two, &two_losses, &[]) });
        assert_eq!(released, Muster::Cooldown { until: 27_000 });
    }
}

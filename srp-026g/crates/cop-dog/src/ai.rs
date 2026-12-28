//! Call of Pripyat blind-dog melee/pack AI state machine (`no_std`, pure Rust).
//!
//! Emits exact Survarium 0.26g relayed input masks (`0xEB` / `player_bots.md` §2):
//! - never sets forbidden bits 24, 25, 26 (`player_bots.md` §3),
//! - clamps per-tick yaw turn below `pi` (`PlayerInput::rotation_is_sane`),
//! - drives sprint-chase, anti-aim flanking, lunge-bite, and wounded retreat.

use core::f32::consts::PI;

/// 0.26g input action mask bits (`docs/notes/player_bots.md` §2).
pub const ACT_FORWARD: u32 = 1 << 0;
pub const ACT_BACK: u32 = 1 << 1;
pub const ACT_STRAFE_LEFT: u32 = 1 << 2;
pub const ACT_STRAFE_RIGHT: u32 = 1 << 3;
pub const ACT_JUMP: u32 = 1 << 4;
pub const ACT_SPRINT: u32 = 1 << 9;
pub const ACT_MELEE: u32 = 1 << 27;

/// Maximum per-tick yaw turn (radians), strictly below `pi` (`player_bots.md` §3).
const MAX_YAW_STEP: f32 = 0.26;
/// Yaw error above which the dog slows from sprint to trot so turns curve naturally.
const TURN_SLOW_YAW: f32 = 0.65;
const BITE_RANGE_M: f32 = 1.85;
const SPRINT_OFF_RANGE_M: f32 = 2.4;
const STOP_ADVANCE_M: f32 = 1.05;
const LUNGE_RANGE_M: f32 = 3.2;
const FLANK_MAX_RANGE_M: f32 = 14.0;
const RETREAT_HP_FRAC: f32 = 0.35;
const RETREAT_DURATION_MS: u32 = 2500;
const FLANK_DURATION_MS: u32 = 1200;
const BITE_COOLDOWN_MS: u32 = 1100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const fn flip(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Explicit blind-dog AI state — no overlapping booleans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DogAiState {
    Idle,
    Chase,
    Flank { side: Side, until_ms: u32 },
    Retreat { until_ms: u32 },
}

/// One tick's perception snapshot for a blind-dog bot.
#[derive(Clone, Copy, Debug)]
pub struct DogObservation {
    pub now_ms: u32,
    /// Dog's current yaw (radians, 0.26g convention: forward = `(-sin yaw, cos yaw)`).
    pub yaw: f32,
    /// Dog's current health fraction in `0.0..=1.0`.
    pub hp_frac: f32,
    /// Nearest visible or tracked enemy relative to the dog in XZ `(dx, dz)`.
    pub target_rel_xz: Option<[f32; 2]>,
    /// True when the enemy's aim cone is pointing near this dog.
    pub target_aiming_at_me: bool,
}

/// One tick's 0.26g input command emitted for a blind-dog bot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DogCommand {
    pub yaw_delta: f32,
    pub pitch_delta: f32,
    pub actions_mask: u32,
}

/// Per-dog AI controller.
#[derive(Clone, Copy, Debug)]
pub struct DogBrain {
    state: DogAiState,
    flank_side: Side,
    retreated_once: bool,
    last_bite_ms: Option<u32>,
}

impl DogBrain {
    pub const fn new(initial_side: Side) -> Self {
        Self {
            state: DogAiState::Idle,
            flank_side: initial_side,
            retreated_once: false,
            last_bite_ms: None,
        }
    }

    pub const fn state(&self) -> DogAiState {
        self.state
    }

    /// Pure state transition + 0.26g input generation for one 50 ms tick when line-of-sight is clear.
    pub fn step(&mut self, obs: DogObservation) -> DogCommand {
        let dist = obs.target_rel_xz.map(|[dx, dz]| sqrt_f32(dx * dx + dz * dz));
        self.step_with_nav(obs, obs.target_rel_xz, dist, true)
    }

    /// Hybrid navigation + melee/pack AI step for real maps with doorways and cover.
    ///
    /// - When `has_los && target_dist_m <= FLANK_MAX_RANGE_M`, uses the full CoP `Chase` / `Flank` / `Retreat`
    ///   state machine and emits bite/lunge inputs.
    /// - When sight is blocked (around walls/doorframes) or the target is beyond flank range, steers smoothly
    ///   along `steer_rel_xz` (from the server's `mapdata` route) at full sprint without biting walls.
    pub fn step_with_nav(
        &mut self,
        obs: DogObservation,
        steer_rel_xz: Option<[f32; 2]>,
        target_dist_m: Option<f32>,
        has_los: bool,
    ) -> DogCommand {
        let Some([dx, dz]) = obs.target_rel_xz else {
            self.state = DogAiState::Idle;
            return DogCommand {
                yaw_delta: 0.0,
                pitch_delta: 0.0,
                actions_mask: 0,
            };
        };

        let dist = target_dist_m.unwrap_or_else(|| sqrt_f32(dx * dx + dz * dz));
        let desired_yaw = atan2_f32(-dx, dz);

        // Trigger one wounded retreat per life (classic CoP blind-dog behavior).
        if !self.retreated_once && obs.hp_frac < RETREAT_HP_FRAC && obs.hp_frac > 0.0 {
            self.retreated_once = true;
            self.state = DogAiState::Retreat {
                until_ms: obs.now_ms.wrapping_add(RETREAT_DURATION_MS),
            };
        }

        // Advance timed states.
        match self.state {
            DogAiState::Retreat { until_ms } => {
                if !is_before(obs.now_ms, until_ms) {
                    self.state = DogAiState::Chase;
                }
            }
            DogAiState::Flank { until_ms, .. } => {
                if !has_los || !is_before(obs.now_ms, until_ms) || dist <= LUNGE_RANGE_M {
                    self.state = DogAiState::Chase;
                }
            }
            DogAiState::Idle | DogAiState::Chase => {
                if has_los && obs.target_aiming_at_me && dist > LUNGE_RANGE_M && dist < FLANK_MAX_RANGE_M {
                    self.flank_side = self.flank_side.flip();
                    self.state = DogAiState::Flank {
                        side: self.flank_side,
                        until_ms: obs.now_ms.wrapping_add(FLANK_DURATION_MS),
                    };
                } else {
                    self.state = DogAiState::Chase;
                }
            }
        }

        // When pursuing around corners / through doorways, steer along the nav waypoint and hold bites unless already in range.
        let in_bite = has_los && dist <= BITE_RANGE_M;
        if matches!(self.state, DogAiState::Chase) && ((steer_rel_xz.is_some() && !in_bite) || !has_los || dist > FLANK_MAX_RANGE_M) {
            let [sx, sz] = steer_rel_xz.unwrap_or([dx, dz]);
            let steer_yaw = atan2_f32(-sx, sz);
            let err = wrap_pi(steer_yaw - obs.yaw);
            let mask = if err.abs() > TURN_SLOW_YAW {
                ACT_FORWARD
            } else {
                ACT_FORWARD | ACT_SPRINT
            };
            return DogCommand {
                yaw_delta: clamp_yaw(err),
                pitch_delta: 0.0,
                actions_mask: mask,
            };
        }

        match self.state {
            DogAiState::Idle => DogCommand {
                yaw_delta: 0.0,
                pitch_delta: 0.0,
                actions_mask: 0,
            },
            DogAiState::Retreat { .. } => {
                // Turn away from the attacker and sprint off forward-only.
                let flee_yaw = wrap_pi(desired_yaw + PI);
                let err = wrap_pi(flee_yaw - obs.yaw);
                DogCommand {
                    yaw_delta: clamp_yaw(err),
                    pitch_delta: 0.0,
                    actions_mask: if err.abs() > TURN_SLOW_YAW { ACT_FORWARD } else { ACT_FORWARD | ACT_SPRINT },
                }
            }
            DogAiState::Flank { side, .. } => {
                // Curve forward ~25 degrees off the rifle line without crab-strafing.
                let offset = match side {
                    Side::Left => 0.45,
                    Side::Right => -0.45,
                };
                let err = wrap_pi(desired_yaw + offset - obs.yaw);
                DogCommand {
                    yaw_delta: clamp_yaw(err),
                    pitch_delta: 0.0,
                    actions_mask: if err.abs() > TURN_SLOW_YAW { ACT_FORWARD } else { ACT_FORWARD | ACT_SPRINT },
                }
            }
            DogAiState::Chase => {
                let err = wrap_pi(desired_yaw - obs.yaw);
                let mut mask = if dist <= STOP_ADVANCE_M {
                    0
                } else if dist <= SPRINT_OFF_RANGE_M || err.abs() > TURN_SLOW_YAW {
                    ACT_FORWARD
                } else {
                    ACT_FORWARD | ACT_SPRINT
                };
                let can_bite = self
                    .last_bite_ms
                    .is_none_or(|t| obs.now_ms.wrapping_sub(t) >= BITE_COOLDOWN_MS);

                if has_los && dist <= BITE_RANGE_M && can_bite {
                    mask |= ACT_MELEE;
                    self.last_bite_ms = Some(obs.now_ms);
                }

                DogCommand {
                    yaw_delta: clamp_yaw(err),
                    pitch_delta: 0.0,
                    actions_mask: mask,
                }
            }
        }
    }
}

fn is_before(now: u32, until: u32) -> bool {
    (until.wrapping_sub(now) as i32) > 0
}

fn clamp_yaw(delta: f32) -> f32 {
    delta.clamp(-MAX_YAW_STEP, MAX_YAW_STEP)
}

fn wrap_pi(mut a: f32) -> f32 {
    let two_pi = 2.0 * PI;
    while a > PI {
        a -= two_pi;
    }
    while a < -PI {
        a += two_pi;
    }
    a
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    for _ in 0..4 {
        g = 0.5 * (g + x / g);
    }
    g
}

fn atan_approx(z: f32) -> f32 {
    // Polynomial approximation valid on [-1, 1], max error < 0.005 rad.
    let z2 = z * z;
    z * (0.999_866 - z2 * (0.330_299_5 - z2 * (0.180_141 - z2 * 0.085_133)))
}

fn atan2_f32(y: f32, x: f32) -> f32 {
    if x == 0.0 {
        if y > 0.0 {
            return PI * 0.5;
        } else if y < 0.0 {
            return -PI * 0.5;
        }
        return 0.0;
    }
    let ax = if x < 0.0 { -x } else { x };
    let ay = if y < 0.0 { -y } else { y };
    let a = if ax >= ay {
        atan_approx(ay / ax)
    } else {
        PI * 0.5 - atan_approx(ax / ay)
    };
    if x < 0.0 {
        if y < 0.0 { -(PI - a) } else { PI - a }
    } else if y < 0.0 {
        -a
    } else {
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chases_and_bites_in_melee_range() {
        let mut brain = DogBrain::new(Side::Left);
        let cmd = brain.step(DogObservation {
            now_ms: 1000,
            yaw: 0.0,
            hp_frac: 1.0,
            target_rel_xz: Some([0.0, 1.5]),
            target_aiming_at_me: false,
        });
        assert_eq!(brain.state(), DogAiState::Chase);
        assert_ne!(cmd.actions_mask & ACT_MELEE, 0);
        assert_ne!(cmd.actions_mask & ACT_FORWARD, 0);
        assert!(cmd.yaw_delta.abs() < 0.05);
    }

    #[test]
    fn flanks_when_aimed_at_mid_range() {
        let mut brain = DogBrain::new(Side::Left);
        let cmd = brain.step(DogObservation {
            now_ms: 2000,
            yaw: 0.0,
            hp_frac: 1.0,
            target_rel_xz: Some([0.0, 8.0]),
            target_aiming_at_me: true,
        });
        assert!(matches!(brain.state(), DogAiState::Flank { .. }));
        assert_eq!(cmd.actions_mask & (ACT_STRAFE_LEFT | ACT_STRAFE_RIGHT | ACT_BACK), 0, "no crab-strafing or moonwalking");
        assert_ne!(cmd.actions_mask & ACT_FORWARD, 0);
    }

    #[test]
    fn retreats_once_when_wounded_then_reengages() {
        let mut brain = DogBrain::new(Side::Right);
        let cmd = brain.step(DogObservation {
            now_ms: 5000,
            yaw: 0.0,
            hp_frac: 0.25,
            target_rel_xz: Some([0.0, 5.0]),
            target_aiming_at_me: false,
        });
        assert!(matches!(brain.state(), DogAiState::Retreat { .. }));
        assert_ne!(cmd.actions_mask & ACT_FORWARD, 0);
        assert_eq!(cmd.actions_mask & ACT_MELEE, 0);

        // After retreat expires, dog re-engages
        let cmd2 = brain.step(DogObservation {
            now_ms: 8000,
            yaw: 0.0,
            hp_frac: 0.25,
            target_rel_xz: Some([0.0, 1.5]),
            target_aiming_at_me: false,
        });
        assert_eq!(brain.state(), DogAiState::Chase);
        assert_ne!(cmd2.actions_mask & ACT_MELEE, 0);
    }

    #[test]
    fn never_emits_forbidden_input_bits() {
        let forbidden = (1 << 24) | (1 << 25) | (1 << 26);
        let mut brain = DogBrain::new(Side::Left);
        for t in (0..10_000).step_by(50) {
            let cmd = brain.step(DogObservation {
                now_ms: t,
                yaw: 0.5,
                hp_frac: if t > 4000 { 0.2 } else { 1.0 },
                target_rel_xz: Some([3.0, -4.0]),
                target_aiming_at_me: (t / 500) % 2 == 0,
            });
            assert_eq!(cmd.actions_mask & forbidden, 0);
            assert!(cmd.yaw_delta.abs() < PI);
        }
    }

    #[test]
    fn nav_steering_follows_waypoint_and_holds_bite_without_los() {
        let mut brain = DogBrain::new(Side::Left);
        let cmd = brain.step_with_nav(
            DogObservation {
                now_ms: 1000,
                yaw: 0.0,
                hp_frac: 1.0,
                target_rel_xz: Some([0.0, 1.4]),
                target_aiming_at_me: true,
            },
            Some([3.0, 0.0]),
            Some(1.4),
            false,
        );
        assert_eq!(brain.state(), DogAiState::Chase);
        assert_eq!(cmd.actions_mask, ACT_FORWARD);
        assert!(cmd.yaw_delta < -0.2, "should turn right toward waypoint: {}", cmd.yaw_delta);
    }

    #[test]
    fn nav_steering_follows_waypoint_even_with_los_inside_direct_range() {
        let mut brain = DogBrain::new(Side::Left);
        let cmd = brain.step_with_nav(
            DogObservation {
                now_ms: 1000,
                yaw: 0.0,
                hp_frac: 1.0,
                target_rel_xz: Some([0.0, 3.0]),
                target_aiming_at_me: false,
            },
            Some([2.0, 0.0]),
            Some(3.0),
            true,
        );
        assert_eq!(brain.state(), DogAiState::Chase);
        assert_eq!(cmd.actions_mask, ACT_FORWARD);
        assert!(cmd.yaw_delta < -0.2, "should steer through doorway waypoint: {}", cmd.yaw_delta);
    }
}

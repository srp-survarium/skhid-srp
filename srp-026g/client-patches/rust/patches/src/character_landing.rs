//! A sprint jump in 0.69 chooses its landing from movement at touchdown
//! (get_jump_animation_index 0x200406390 calls get_user_current_jump_type
//! without the takeoff-speed test). One choice drives both views and restore.
#![forbid(unsafe_code)]

use srp_validate::world::SprintLanding;
use crate::vostok::{Context, Flow, NoExit, landing};

pub enum LandingInput {
    Still,
    Moving,
    RequestSprint,
}

impl LandingInput {
    pub fn from_actions(actions: u32) -> Self {
        // Opposing keys cancel on each axis (both games' movement direction).
        let forward = actions & 3;
        let side = actions & 12;
        if matches!(forward, 0 | 3) && matches!(side, 0 | 12) {
            Self::Still
        } else if actions & 0x201 == 0x201 && actions & 0x122 == 0 {
            Self::RequestSprint
        } else {
            Self::Moving
        }
    }

    pub fn movement(self, can_sprint: impl FnOnce() -> bool) -> SprintLanding {
        match self {
            Self::Still => SprintLanding::Stop,
            Self::RequestSprint if can_sprint() => SprintLanding::Sprint,
            Self::RequestSprint | Self::Moving => SprintLanding::Run,
        }
    }
}

/// The original index names one of two feet in a direction's eight pairs.
/// Takeoff keeps both feet. All three landing looks share the same donor clip.
pub fn index(native: u32, motion: SprintLanding, look: bool, generic_available: impl FnOnce() -> bool) -> u32 {
    if !(36..60).contains(&native) || (motion == SprintLanding::Native && !generic_available()) {
        return native;
    }
    let base = 36 + (native - 36) / 8 * 8;
    if look {
        return base + 1;
    }
    base + match motion {
        SprintLanding::Stop => 2,
        SprintLanding::Run => 6,
        SprintLanding::Sprint => 7,
        SprintLanding::Native => 3,
    }
}

pub fn on_begin(ctx: &mut Context<'_>) -> Flow<NoExit> {
    landing::begin(ctx);
    Flow::Continue
}

pub fn on_main(ctx: &mut Context<'_>) -> Flow<NoExit> {
    landing::main_clip(ctx);
    Flow::Continue
}

pub fn on_look(ctx: &mut Context<'_>) -> Flow<NoExit> {
    landing::look_clip(ctx);
    Flow::Continue
}

pub fn on_restore(ctx: &mut Context<'_>) -> Flow<NoExit> {
    landing::restored_clip(ctx);
    Flow::Continue
}

/// Retail's landing substate exposes separate transition predicates at
/// 0x20041af90 and 0x20041afb0. Only its forward run landing has index 62.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JumpExit {
    Stock,
    Regular,
    Run { forward: bool },
    Sprint,
}

impl JumpExit {
    pub fn after(movement: SprintLanding, forward: bool, ported: impl FnOnce() -> bool) -> Self {
        match movement {
            SprintLanding::Native if !ported() => Self::Stock,
            SprintLanding::Native | SprintLanding::Stop => Self::Regular,
            SprintLanding::Run => Self::Run { forward },
            SprintLanding::Sprint => Self::Sprint,
        }
    }
}

pub fn on_graph(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::landing_graph::install(ctx);
    Flow::Continue
}

pub fn on_edges(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::landing_graph::route(ctx);
    Flow::Continue
}

pub fn on_sprint_ready(ctx: &mut Context<'_>) -> Flow<crate::vostok::CharacterLandingOnSprintReadyExit> {
    if crate::vostok::landing_graph::sprint_ready(ctx) {
        Flow::Exit(crate::vostok::CharacterLandingOnSprintReadyExit::Ready)
    } else {
        Flow::Continue
    }
}

pub fn on_run_blend(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::landing_graph::run_blend(ctx);
    Flow::Continue
}

pub fn on_sprint_blend(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::landing_graph::sprint_blend(ctx);
    Flow::Continue
}

pub fn on_recover_begin(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::landing::subscribe_recovery(ctx);
    Flow::Continue
}

pub fn on_recover_restore(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::landing::restore_recovery(ctx);
    Flow::Continue
}

pub fn on_recover_match(ctx: &mut Context<'_>) -> Flow<crate::vostok::CharacterLandingOnRecoverMatchExit> {
    if crate::vostok::landing::is_recovery_end(ctx) {
        Flow::Exit(crate::vostok::CharacterLandingOnRecoverMatchExit::Matched)
    } else {
        Flow::Continue
    }
}

pub fn on_recover_unsubscribe(ctx: &mut Context<'_>) -> Flow<NoExit> {
    landing::unsubscribe_recovery(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_at_touchdown() {
        for (actions, expected) in [
            (0, SprintLanding::Stop), (3, SprintLanding::Stop), (12, SprintLanding::Stop),
            (7, SprintLanding::Run), (1, SprintLanding::Run), (0x202, SprintLanding::Run),
            (0x221, SprintLanding::Run), (0x301, SprintLanding::Run),
        ] {
            assert_eq!(LandingInput::from_actions(actions).movement(|| panic!("no sprint gate")), expected);
        }
        for actions in [0x201, 0x205, 0x209] {
            assert_eq!(LandingInput::from_actions(actions).movement(|| true), SprintLanding::Sprint);
            assert_eq!(LandingInput::from_actions(actions).movement(|| false), SprintLanding::Run);
        }
    }

    #[test]
    fn both_feet_restore_the_same_landing_pair() {
        for direction in [36, 44, 52] {
            for foot in [0, 4] {
                let base = direction + foot + 2;
                for (motion, offset) in [(SprintLanding::Stop, 2), (SprintLanding::Run, 6), (SprintLanding::Sprint, 7)] {
                    assert_eq!(index(base, motion, false, || false), direction + offset);
                    assert_eq!(index(base + 1, motion, true, || false), direction + 1);
                }
                assert_eq!(index(base, SprintLanding::Native, false, || false), base);
                assert_eq!(index(base + 1, SprintLanding::Native, true, || false), base + 1);
                assert_eq!(index(base, SprintLanding::Native, false, || true), direction + 3);
                assert_eq!(index(base + 1, SprintLanding::Native, true, || true), direction + 1);
            }
        }
    }
}

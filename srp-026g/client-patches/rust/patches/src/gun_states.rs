//! Patch 485: what a gun does is Rust (docs/PLAN-RUST-ENGINE.md, part 2e): it is shown, loaded, shot, chambered and put away,
//! strikes, and throws a grenade. Here its user's clips tell it when.

#![forbid(unsafe_code)]

use crate::vostok::gun_states::HearingState;
use crate::vostok::reload::AnimationEvent;

/// Which the game's do not read.
const HEARD: u32 = 0;

pub fn on_clip_over(state: &HearingState<'_>, event: &AnimationEvent<'_>) -> u32 {
    state.clip_is_over(event);
    HEARD
}

pub fn on_shot(state: &HearingState<'_>, event: &AnimationEvent<'_>) -> u32 {
    state.shoots(event);
    HEARD
}

pub fn on_struck(state: &HearingState<'_>, event: &AnimationEvent<'_>) -> u32 {
    state.has_struck(event);
    HEARD
}

pub fn on_seated(state: &HearingState<'_>, event: &AnimationEvent<'_>) -> u32 {
    state.magazine_is_seated(event);
    HEARD
}

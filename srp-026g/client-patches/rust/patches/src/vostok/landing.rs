//! Sprint landing's cooked clip bank and the saved choice on its embedded state.
use srp_validate::world::SprintLanding;
use crate::{character_landing::{LandingInput, index}, raw};
use super::{Context, Reg, ui::c_string};

/// The tagged clip exists only in the ported selectors. A different weapon
/// family can keep its native jump table and use the same executable.
pub(super) unsafe fn uses_ported_clips(selector: raw::WeaponUserAnimationsSelector) -> Option<bool> {
    // SAFETY: the active selector retains its cooked container throughout entry.
    let clips = unsafe { selector.clips()? };
    // SAFETY: native jump tables contain 60 slots, initialized when the cook finishes.
    let clip = unsafe { clips.forward_landing()? };
    // SAFETY: this bank owns the resource reference.
    unsafe { has_prefix(clip, b"animations/single/character_069/landing_v1/") }
}

unsafe fn has_prefix(clip: raw::ManagedResource, prefix: &[u8]) -> Option<bool> {
    // SAFETY: the caller keeps the clip alive while inspecting its registered name.
    let entry = unsafe { clip.name_entry()? };
    // SAFETY: the entry owns its NUL-terminated name.
    let name = unsafe { c_string(entry.name(), 256)? }.to_bytes();
    Some(name.strip_prefix(b"resources/").unwrap_or(name).starts_with(prefix))
}

unsafe fn generic_available(state: raw::JumpLogicStateLanding) -> Option<bool> {
    // SAFETY: the live landing belongs to the bound jump.
    let outer = unsafe { state.owner()? };
    // SAFETY: the outer state retains its selector.
    let selector = unsafe { outer.selector()? };
    // SAFETY: the bound selector owns the cooked bank.
    let bank = unsafe { selector.clips()? };
    // SAFETY: every bank has all 60 registered jump pairs.
    let clip = unsafe { bank.forward_generic_landing()? };
    // SAFETY: the bank retains the resource until the lookup completes.
    unsafe { has_prefix(clip, b"animations/single/character_069/landing_generic/") }
}

unsafe fn entry_movement(state: raw::JumpLogicStateLanding) -> Option<SprintLanding> {
    // SAFETY: caller has the initialized embedded landing of a bound player.
    let outer = unsafe { state.owner()? };
    // SAFETY: outer is that player's active jump; it owns its selector reference.
    let selector = unsafe { outer.selector()? };
    // SAFETY: the active jump retains the bound selector.
    if !unsafe { uses_ported_clips(selector)? } { return None; }
    // SAFETY: outer is bound to the player that is touching down.
    let player = unsafe { outer.player()? };
    // SAFETY: the native simulation owns the current input throughout the transition.
    let input = LandingInput::from_actions(unsafe { *player.actions() });
    Some(input.movement(|| {
        // SAFETY: same player and gameplay thread as the corresponding takeoff gate.
        unsafe { raw::engine_player_can_sprint(Some(player)) != 0 }
    }))
}

pub fn begin(ctx: &mut Context<'_>) {
    // SAFETY: landing.begin is jump_logic_state_landing::initialize; EDI is this.
    if let Some(state) = unsafe { raw::site::landing_begin::landing(ctx) } {
        // SAFETY: this substate is entering its owner's active jump.
        let motion = unsafe { entry_movement(state) }.unwrap_or(SprintLanding::Native);
        // SAFETY: the simulation owns the substate throughout this hook. Native
        // serialization copies this byte and deserialize restores it before the pair.
        unsafe { *state.movement() = motion as u8 };
    }
}

unsafe fn select(ctx: &mut Context<'_>, state: raw::JumpLogicStateLanding, look: bool) {
    // SAFETY: caller has the initialized or restored substate at this retrieval.
    let motion = unsafe { *state.movement() };
    if let Some(motion) = SprintLanding::from_byte(motion) {
        let selected = index(ctx.reg(Reg::Eax), motion, look, || {
            // SAFETY: the caller keeps the landing and its clip bank bound.
            unsafe { generic_available(state) }.unwrap_or(false)
        });
        ctx.set_reg(Reg::Eax, selected);
    }
}

pub fn main_clip(ctx: &mut Context<'_>) {
    // SAFETY: landing.main is the main expression with EBX the live substate.
    if let Some(state) = unsafe { raw::site::landing_main::landing(ctx) } {
        // SAFETY: the resource index in EAX was just computed for this substate.
        unsafe { select(ctx, state, false) };
    }
}

pub fn look_clip(ctx: &mut Context<'_>) {
    // SAFETY: landing.look is the look expression with EBX the live substate.
    if let Some(state) = unsafe { raw::site::landing_look::landing(ctx) } {
        // SAFETY: EAX is the look index computed for that live substate.
        unsafe { select(ctx, state, true) };
    }
}

pub fn restored_clip(ctx: &mut Context<'_>) {
    // SAFETY: landing.restore is inside deserialize after the three state bytes.
    if let Some(state) = unsafe { raw::site::landing_restore::landing(ctx) } {
        // SAFETY: EAX is the index used to rebuild this substate's callback pair.
        unsafe { select(ctx, state, false) };
    }
}

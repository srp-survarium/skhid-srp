//! Patch 272: an aim held since a round-by-round reload began does not end it
//! (client_patch.md section 3.125).
//!
//! A pump or bolt gun reloads round by round (weapon_core_shotgun_reload_state,
//! state 306). Its one_round -> finish transition (0x339DE0) ends the reload
//! once the gun holds a round when the user's input has fire (0x339EA0) or aim
//! (0x339EE0): a press of either stops the reload to shoot or aim. The aim bit
//! is a level, the same for the hold key (wpn_aim) and the toggle (wpn_aim_toggle,
//! kept in the handler's held actions): a player who aims when the magazine
//! runs dry, or presses reload while aiming, still has it, so the reload stops
//! after its first round (or before any, with rounds left).
//!
//! The local game takes the aim bit out of its own input while its player's
//! gun is in such a reload and the aim has been on since the reload's first
//! input: the reload fills the magazine. Once the aim goes off in that reload
//! the input is the player's again, so a new press ends the reload as before;
//! when the reload ends, a held aim aims again. Nothing else: no new bit, no
//! simulation change (every game computes from the input it is sent); bots,
//! replays and spectators play the input they get.

#![forbid(unsafe_code)]

use crate::vostok::{ActionMask, Context, Flow, GameCell, InputHandler, NoExit, Thread};

/// What an input's build sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The local player's gun is not in a round-by-round reload (or there is
    /// no local player).
    NoReload,
    /// It is, and the input built so far aims or not.
    Reload(Aim),
}

/// The aim bit of the input being built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    On,
    Off,
}

/// The reload as the builds have seen it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// No round-by-round reload at the last build.
    NoReload,
    /// A reload whose every input so far aimed: the aim was on before it.
    AimHeldFromStart,
    /// A reload with an input that did not aim: an aim now is a new press.
    AimFree,
}

/// The aim bit of the input sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AimBit {
    /// As the builder made it.
    Kept,
    Dropped,
}

/// The next state and the input's aim bit.
pub fn step(state: State, seen: Seen) -> (State, AimBit) {
    match (state, seen) {
        (_, Seen::NoReload) => (State::NoReload, AimBit::Kept),
        (State::NoReload | State::AimHeldFromStart, Seen::Reload(Aim::On)) => (State::AimHeldFromStart, AimBit::Dropped),
        (State::NoReload | State::AimHeldFromStart, Seen::Reload(Aim::Off)) => (State::AimFree, AimBit::Kept),
        (State::AimFree, Seen::Reload(_)) => (State::AimFree, AimBit::Kept),
    }
}

static STATE: GameCell<State> = GameCell::new(State::NoReload);

fn drive(thread: &Thread, seen: Seen) -> AimBit {
    let (next, bit) = step(STATE.get(thread), seen);
    STATE.set(thread, next);
    bit
}

fn seen(handler: &InputHandler<'_>) -> Seen {
    let reloading = handler.local_player().is_some_and(|player| player.alive() && player.reloading_round_by_round());
    if !reloading {
        return Seen::NoReload;
    }
    let aimed = handler.actions().intersection(ActionMask::AIM) != ActionMask::NONE;
    Seen::Reload(if aimed { Aim::On } else { Aim::Off })
}

/// The input builder's end (process_first_person_mode's epilogue, its early exit too).
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return Flow::Continue };
    let seen = seen(&handler);
    if drive(ctx.thread(), seen) == AimBit::Dropped {
        let actions = handler.actions().without(ActionMask::AIM);
        handler.set_actions(actions);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIM: Seen = Seen::Reload(Aim::On);
    const NO_AIM: Seen = Seen::Reload(Aim::Off);

    /// What a run of builds sends, one per build.
    fn run(builds: &[Seen]) -> Vec<AimBit> {
        let mut state = State::NoReload;
        builds.iter().map(|&seen| {
            let (next, bit) = step(state, seen);
            state = next;
            bit
        }).collect()
    }

    use AimBit::{Dropped as DROPPED, Kept as KEPT};

    #[test]
    fn an_aim_held_into_the_reload_is_dropped_until_the_reload_ends() {
        assert_eq!(run(&[Seen::NoReload, AIM, AIM, AIM, Seen::NoReload]), [KEPT, DROPPED, DROPPED, DROPPED, KEPT],
                   "aimed when it ran dry: the reload fills, then he aims again");
    }

    #[test]
    fn let_go_then_pressed_ends_the_reload_as_before() {
        assert_eq!(run(&[AIM, AIM, NO_AIM, AIM, AIM]), [DROPPED, DROPPED, KEPT, KEPT, KEPT]);
    }

    #[test]
    fn a_press_in_a_reload_that_began_unaimed_is_kept() {
        assert_eq!(run(&[NO_AIM, NO_AIM, AIM, NO_AIM, AIM]), [KEPT; 5]);
    }

    #[test]
    fn every_reload_starts_anew() {
        assert_eq!(run(&[NO_AIM, AIM, Seen::NoReload, AIM, AIM]), [KEPT, KEPT, KEPT, DROPPED, DROPPED],
                   "the next reload, aimed into, is filled too");
    }
}

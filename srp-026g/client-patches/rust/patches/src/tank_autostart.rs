//! Patch 252: the worn oxygen tank's own key, and the tank switched on at a
//! spawn (the rules: docs/notes/tank-autostart.md; client_patch.md section 3.119).
//!
//! The tank has no quick key (patch 254). Its key ("Use oxygen tank", patch
//! 149's action 57h) and the respawn start press it with one relayed command:
//! bit 29 with the quick bits clear, which every game's carry filter gives the
//! back slot's tank as its press (artefact_carry). At a spawn, with the setting
//! on, the local input builder holds it until the tank comes on.
//!
//! A life is the player's spawn time (m_inserted_time_in_ms), which every
//! re-simulation and every loaded world gives again: a rollback or a world
//! load is the same life, never a second press.

#![forbid(unsafe_code)]

use crate::vostok::inventory::Readiness;
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{ActionMask, Context, Flow, GameCell, InputHandler, NoExit, Thread};

/// One life of the local player: its spawn time (player+328h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life(pub u32);

/// What an input's build sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// No local player alive: dead, none (a spectator), or a replay.
    NoLife,
    /// The local player alive in `life`, his worn tank's readiness (none worn), the setting.
    Alive { life: Life, tank: Option<Readiness>, wanted: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// An input built (the builder's end).
    Built(Seen),
    /// The match scene left (game_world::on_deactivate): the next match's lives are new.
    MatchLeft,
}

/// What the patch did in the life it saw last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// No life seen in this match.
    Waiting,
    /// The tank's press held in this life until the tank shows on.
    Pressing(Life),
    /// This life is done: its tank on, or nothing to start.
    Done(Life),
}

/// The next state and whether this input holds the tank's press.
pub fn step(state: State, event: Event) -> (State, bool) {
    let Event::Built(seen) = event else { return (State::Waiting, false) };
    match (state, seen) {
        (State::Pressing(life), Seen::NoLife) => (State::Done(life), false),
        (State::Waiting | State::Done(_), Seen::NoLife) => (state, false),
        (State::Done(done), Seen::Alive { life, .. }) if done == life => (state, false),
        (State::Pressing(pressing), Seen::Alive { life, tank, .. }) if pressing == life => match tank {
            Some(Readiness::Ready) => (State::Pressing(life), true),
            _ => (State::Done(life), false),
        },
        // a new life
        (_, Seen::Alive { life, tank, wanted }) => match tank {
            Some(Readiness::Ready) if wanted => (State::Pressing(life), true),
            _ => (State::Done(life), false),
        },
    }
}

static STATE: GameCell<State> = GameCell::new(State::Waiting);

fn drive(thread: &Thread, event: Event) -> bool {
    let (next, press) = step(STATE.get(thread), event);
    STATE.set(thread, next);
    press
}

fn seen(world: &GameWorld<'_>, thread: &Thread) -> Seen {
    if world.playback() != Playback::Match {
        return Seen::NoLife;
    }
    let Some(player) = world.network_client().and_then(|client| client.local_player()) else { return Seen::NoLife };
    if !player.alive() {
        return Seen::NoLife;
    }
    let tank = player.inventory().as_ref().and_then(|inventory| inventory.tank_readiness());
    Seen::Alive { life: Life(player.spawned()), tank, wanted: crate::hud_options::TANK_AUTOSTART.on(thread) }
}

/// The input builder's end (process_first_person_mode's epilogue, its early exit too).
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return Flow::Continue };
    let Some(world) = handler.game_world() else { return Flow::Continue };
    let seen = seen(&world, ctx.thread());
    let automatic = drive(ctx.thread(), Event::Built(seen));
    let worn = matches!(seen, Seen::Alive { tank: Some(_), .. });
    let pressed = automatic || worn && handler.action_present(crate::item_hotkeys::ItemKey::OxygenTank.action());
    // A carry, pickup or other command this input already carries in bit 29 goes first.
    if pressed && handler.actions().bits() & (weapon_pickup::CHORD | weapon_pickup::QUICK) == 0 {
        handler.add_actions(ActionMask::from_bits(weapon_pickup::CHORD));
    }
    Flow::Continue
}

/// game_world::on_deactivate: the match left.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    drive(ctx.thread(), Event::MatchLeft);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alive(life: u32, tank: Option<Readiness>, wanted: bool) -> Event {
        Event::Built(Seen::Alive { life: Life(life), tank, wanted })
    }

    /// Whether each of a run of events holds the press.
    fn run(events: &[Event]) -> Vec<bool> {
        let mut state = State::Waiting;
        events.iter().map(|&event| {
            let (next, press) = step(state, event);
            state = next;
            press
        }).collect()
    }

    const READY: Option<Readiness> = Some(Readiness::Ready);
    const BUSY: Option<Readiness> = Some(Readiness::Busy);
    const DEAD: Event = Event::Built(Seen::NoLife);

    #[test]
    fn a_life_presses_until_the_tank_is_on() {
        assert_eq!(run(&[alive(9000, READY, true), alive(9000, READY, true), alive(9000, BUSY, true),
                         alive(9000, READY, true)]),
                   [true, true, false, false], "held while off, then never again in that life");
    }

    #[test]
    fn every_life_once() {
        assert_eq!(run(&[alive(100, READY, true), alive(100, BUSY, true), DEAD, alive(8200, READY, true),
                         alive(8200, BUSY, true)]),
                   [true, false, false, true, false]);
    }

    #[test]
    fn the_same_life_again_is_not_new() {
        // a rollback that undid a death, or a loaded world: the same spawn time
        assert_eq!(run(&[alive(100, READY, true), alive(100, BUSY, true), DEAD, alive(100, READY, true)]),
                   [true, false, false, false]);
        // dead while pressing: done, also when the life comes back
        assert_eq!(run(&[alive(100, READY, true), DEAD, alive(100, READY, true)]), [true, false, false]);
    }

    #[test]
    fn nothing_to_start_is_nothing() {
        assert_eq!(run(&[alive(100, BUSY, true)]), [false], "already on, or empty");
        assert_eq!(run(&[alive(100, None, true)]), [false], "no tank");
        assert_eq!(run(&[alive(100, READY, false), alive(100, READY, true)]), [false, false],
                   "unticked at the life's first input: not that life");
        assert_eq!(run(&[DEAD, DEAD]), [false, false]);
    }

    #[test]
    fn a_new_match_forgets() {
        assert_eq!(run(&[alive(100, READY, true), alive(100, BUSY, true), Event::MatchLeft, alive(100, READY, true)]),
                   [true, false, false, true]);
    }
}

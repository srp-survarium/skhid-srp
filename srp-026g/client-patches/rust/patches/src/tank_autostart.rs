//! Patch 252: the oxygen tank switched on at a spawn (the rules:
//! docs/notes/tank-autostart.md; client_patch.md section 3.119).
//!
//! With Settings, Gameplay, "Start oxygen tank on respawn" ticked (`srp_tank_autostart`,
//! patch 83's settings), the local player's own game presses the quick-use key
//! of the oxygen tank's quick slot for him at the first input it builds in each
//! of his lives (process_first_person_mode's end, before the item keys and
//! patch 78's chord), and holds it until his game shows the tank on: one press,
//! the key a player has (bit 14 + n of the input). Nothing else: no new bit, no
//! simulation change; others, bots and replays play the relayed input.
//!
//! A life is the player's spawn time (m_inserted_time_in_ms), which every
//! re-simulation and every loaded world gives again: a rollback or a world
//! load is the same life, never a second press.

#![forbid(unsafe_code)]

use artefact_carry::carry::QuickSlot;

use crate::vostok::inventory::{Inventory, ItemClass, Readiness};
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{ActionMask, Context, Flow, GameCell, InputHandler, NoExit, Thread};

/// One life of the local player: its spawn time (player+328h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life(pub u32);

/// The oxygen tank of the six quick slots, as a press of its key would find it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tank {
    pub slot: QuickSlot,
    /// Ready: off with air left (a press switches it on); Busy: on or empty.
    pub readiness: Readiness,
}

/// What an input's build sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// No local player alive: dead, none (a spectator), or a replay.
    NoLife,
    /// The local player alive in `life`, his tank (none in the six quick slots), the setting.
    Alive { life: Life, tank: Option<Tank>, wanted: bool },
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
    /// The tank's key held in this life until the tank shows on.
    Pressing(Life),
    /// This life is done: its tank on, or nothing to start.
    Done(Life),
}

/// The next state and the quick slot whose key this input holds.
pub fn step(state: State, event: Event) -> (State, Option<QuickSlot>) {
    let Event::Built(seen) = event else { return (State::Waiting, None) };
    match (state, seen) {
        (State::Pressing(life), Seen::NoLife) => (State::Done(life), None),
        (State::Waiting | State::Done(_), Seen::NoLife) => (state, None),
        (State::Done(done), Seen::Alive { life, .. }) if done == life => (state, None),
        (State::Pressing(pressing), Seen::Alive { life, tank, .. }) if pressing == life => match tank {
            Some(Tank { slot, readiness: Readiness::Ready }) => (State::Pressing(life), Some(slot)),
            _ => (State::Done(life), None),
        },
        // a new life
        (_, Seen::Alive { life, tank, wanted }) => match tank {
            Some(Tank { slot, readiness: Readiness::Ready }) if wanted => (State::Pressing(life), Some(slot)),
            _ => (State::Done(life), None),
        },
    }
}

static STATE: GameCell<State> = GameCell::new(State::Waiting);

fn drive(thread: &Thread, event: Event) -> Option<QuickSlot> {
    let (next, press) = step(STATE.get(thread), event);
    STATE.set(thread, next);
    press
}

/// The first of the six quick slots holding an oxygen pack (the hud's order).
fn tank(inventory: &Inventory<'_>) -> Option<Tank> {
    (0..6).filter_map(QuickSlot::parse).find_map(|slot| match inventory.quick_item(slot)?.class {
        ItemClass::OxygenTank(readiness) => Some(Tank { slot, readiness }),
        _ => None,
    })
}

fn seen(world: &GameWorld<'_>, thread: &Thread) -> Seen {
    if world.playback() != Playback::Match {
        return Seen::NoLife;
    }
    let Some(player) = world.network_client().and_then(|client| client.local_player()) else { return Seen::NoLife };
    if !player.alive() {
        return Seen::NoLife;
    }
    let tank = player.inventory().as_ref().and_then(tank);
    Seen::Alive { life: Life(player.spawned()), tank, wanted: crate::hud_options::TANK_AUTOSTART.on(thread) }
}

/// The input builder's end (process_first_person_mode's epilogue, its early exit too).
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return Flow::Continue };
    let Some(world) = handler.game_world() else { return Flow::Continue };
    let seen = seen(&world, ctx.thread());
    if let Some(slot) = drive(ctx.thread(), Event::Built(seen)) {
        handler.add_actions(ActionMask::quick_use(slot));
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

    const BACK: QuickSlot = match QuickSlot::parse(4) {
        Some(slot) => slot,
        None => panic!(),
    };

    fn alive(life: u32, readiness: Option<Readiness>, wanted: bool) -> Event {
        Event::Built(Seen::Alive { life: Life(life), tank: readiness.map(|readiness| Tank { slot: BACK, readiness }), wanted })
    }

    /// The keys a run of events holds, one per event.
    fn run(events: &[Event]) -> Vec<Option<QuickSlot>> {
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
                   [Some(BACK), Some(BACK), None, None], "held while off, then never again in that life");
    }

    #[test]
    fn every_life_once() {
        assert_eq!(run(&[alive(100, READY, true), alive(100, BUSY, true), DEAD, alive(8200, READY, true),
                         alive(8200, BUSY, true)]),
                   [Some(BACK), None, None, Some(BACK), None]);
    }

    #[test]
    fn the_same_life_again_is_not_new() {
        // a rollback that undid a death, or a loaded world: the same spawn time
        assert_eq!(run(&[alive(100, READY, true), alive(100, BUSY, true), DEAD, alive(100, READY, true)]),
                   [Some(BACK), None, None, None]);
        // dead while pressing: done, also when the life comes back
        assert_eq!(run(&[alive(100, READY, true), DEAD, alive(100, READY, true)]), [Some(BACK), None, None]);
    }

    #[test]
    fn nothing_to_start_is_nothing() {
        assert_eq!(run(&[alive(100, BUSY, true)]), [None], "already on, or empty");
        assert_eq!(run(&[alive(100, None, true)]), [None], "no tank");
        assert_eq!(run(&[alive(100, READY, false), alive(100, READY, true)]), [None, None],
                   "unticked at the life's first input: not that life");
        assert_eq!(run(&[DEAD, DEAD]), [None, None]);
    }

    #[test]
    fn a_new_match_forgets() {
        assert_eq!(run(&[alive(100, READY, true), alive(100, BUSY, true), Event::MatchLeft, alive(100, READY, true)]),
                   [Some(BACK), None, None, Some(BACK)]);
    }
}

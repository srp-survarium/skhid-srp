//! Patch 252: the oxygen tank switched on at a spawn (the rules:
//! docs/notes/tank-autostart.md; client_patch.md section 3.119).
//!
//! At spawn the local input builder holds a press until the tank comes on.
//! It uses the numbered quick key when present. A full belt uses the dedicated
//! back-slot command, shared with the manual oxygen button.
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

/// A numbered quick key when available, otherwise the direct back-slot command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TankKey {
    Quick(QuickSlot),
    Back,
}

/// The oxygen tank of the six quick slots, as a press of its key would find it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tank {
    pub slot: TankKey,
    /// Ready: off with air left (a press switches it on); Busy: on or empty.
    pub readiness: Readiness,
}

/// What an input's build sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// No local player alive: dead, none (a spectator), or a replay.
    NoLife,
    /// The local player alive in `life`, his worn tank, the setting.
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
pub fn step(state: State, event: Event) -> (State, Option<TankKey>) {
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

fn drive(thread: &Thread, event: Event) -> Option<TankKey> {
    let (next, press) = step(STATE.get(thread), event);
    STATE.set(thread, next);
    press
}

/// The worn tank and the input that reaches it in this kit.
fn tank(inventory: &Inventory<'_>) -> Option<Tank> {
    let readiness = inventory.tank_readiness()?;
    let slot = (0..6).filter_map(QuickSlot::parse).find(|&slot| {
        inventory.quick_item(slot).is_some_and(|item| matches!(item.class, ItemClass::OxygenTank(_)))
    }).map_or(TankKey::Back, TankKey::Quick);
    Some(Tank { slot, readiness })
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
    let automatic = drive(ctx.thread(), Event::Built(seen));
    let press = automatic.or_else(|| match seen {
        Seen::Alive { tank: Some(Tank { slot: TankKey::Back, .. }), .. }
            if handler.action_present(crate::item_hotkeys::ItemKey::OxygenTank.action()) => Some(TankKey::Back),
        _ => None,
    });
    let actions = handler.actions().bits();
    match press {
        Some(TankKey::Quick(slot)) if actions & weapon_pickup::CHORD == 0 => handler.add_actions(ActionMask::quick_use(slot)),
        Some(TankKey::Back) if actions & (weapon_pickup::CHORD | weapon_pickup::QUICK) == 0 => {
            handler.add_actions(ActionMask::from_bits(weapon_pickup::CHORD));
        }
        _ => {}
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

    const BACK: TankKey = match QuickSlot::parse(4) {
        Some(slot) => TankKey::Quick(slot),
        None => panic!(),
    };

    fn alive(life: u32, readiness: Option<Readiness>, wanted: bool) -> Event {
        Event::Built(Seen::Alive { life: Life(life), tank: readiness.map(|readiness| Tank { slot: BACK, readiness }), wanted })
    }

    /// The keys a run of events holds, one per event.
    fn run(events: &[Event]) -> Vec<Option<TankKey>> {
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

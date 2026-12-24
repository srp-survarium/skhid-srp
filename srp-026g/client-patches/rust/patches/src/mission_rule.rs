//! Patch 600: a mission's rule in the game (docs/notes/client_patch.md).
//!
//! A mission is a Team Deathmatch whose options carry the rule's entry (`mission_rule::TAG`). The
//! rule's state is part of its world: saved after the respawn rule's bytes, loaded with them, and
//! changed by nothing but the match server's commands, which every game plays at their tick. What a
//! command does is the crate's (`mission_rule::State::step`). In any other match this patch does
//! nothing.
#![forbid(unsafe_code)]

use mission_rule::{Fault, Place, State, Stepped};

use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::{Context, Flow, GameCell, NoExit, OptionsRead, Thread, mission_rule as native, respawn};

/// The rule of the match whose options were read last; none if that is no mission.
static RULE: GameCell<Option<State>> = GameCell::new(None);

/// Whether the match is a mission.
pub fn running(thread: &Thread) -> bool {
    RULE.get(thread).is_some()
}

/// Whether the man of `place` is calm. A stand-in for a first try in the game, not to be merged.
pub fn calm(thread: &Thread, place: Place) -> bool {
    crate::calm_clips::calm(thread, place)
}

/// process_static_match_info after its deserialize.
pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx, OptionsRead::at_static_info(ctx))
}

/// A replay's options after their deserialize.
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx, OptionsRead::at_replay(ctx))
}

fn options_read(ctx: &Context<'_>, read: Option<OptionsRead<'_>>) -> Flow<NoExit> {
    let mission = read.is_some_and(|read| read.srp_entry(mission_rule::TAG) == Some(&[1]));
    RULE.set(ctx.thread(), mission.then_some(State::EMPTY));
    Flow::Continue
}

/// The respawn rule's bytes saved.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(rule) = RULE.get(ctx.thread()) {
        respawn::save(ctx, &rule.encode());
    }
    Flow::Continue
}

/// The respawn rule's bytes loaded (a rollback, a resync, a late join). The world check has refused a
/// mission's world that has no rule after them, so a load without one is a fault of ours: the game
/// stops.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if running(thread) {
        let loaded = respawn::load::<{ State::BYTES }>(ctx).and_then(|bytes| State::decode(&bytes));
        let Some(rule) = loaded else { panic!("mission rule: a mission's world loaded without its rule") };
        RULE.set(thread, Some(rule));
    }
    Flow::Continue
}

/// The respawn rule's tick, before the tick's spawns, so that a command counts for them.
pub fn on_respawn_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(mut rule) = RULE.get(thread) {
        for (lane, value) in native::values(ctx) {
            if let Stepped::Fault(fault) = rule.step(lane, value) {
                tell(thread, lane, fault);
            }
        }
        RULE.set(thread, Some(rule));
    }
    Flow::Continue
}

/// A line in the log of what the match server never sends, at most one a second.
fn tell(thread: &Thread, lane: Place, fault: Fault) {
    let what = match fault {
        Fault::Dropped => "a command began before the one coming was whole",
        Fault::DataWithoutCode => "data with no command coming",
        Fault::NoCommand => "a code with data that are no command",
        Fault::Decided(_) => "another verdict than the one that stands",
    };
    log::refusal(thread, &[Text("mission rule: lane "), Dec(u32::from(lane.get())), Text(": "), Text(what)]);
}

//! Patch 600: a mission's rule in the game (docs/notes/client_patch.md).
//!
//! A mission is a match whose options carry its tables of points and characters
//! (`mission_rule::Tables`), of a mode of its own without a rule of the engine's. The rule's state is
//! part of its world as its mode's rule: saved after the respawn rule's bytes, loaded with them, and
//! changed by nothing but the match server's commands, which every game plays at their tick, and by
//! who dies and who enters. What any of it does is the crate's (`mission_rule::State`). Each life of a
//! body begins at the point and as the character that the rule names for its place, and a body that
//! died stays dead until its place enters again. The mission's own traps lie where the rule says
//! (patch 605). In any other match this patch does nothing.
#![forbid(unsafe_code)]

use mission_rule::{Command, Fault, PLACES, Place, State, Stepped, Tables, TrapRow};

use crate::mission_traps;
use crate::vostok::artefact_hunt::RespawnTick;
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::{Context, Flow, Lock, NoExit, OptionsRead, Thread, mission_rule as native, respawn};

/// A match that is a mission.
struct Mission {
    /// Part of the world.
    rule: State,
    /// The match's own, which its options carry: the same for the whole of it.
    tables: Tables,
}

/// The match whose options were read last; none if that is no mission.
static MISSION: Lock<Option<Mission>> = Lock::new(None);

/// The tables of the match, if it is a mission.
pub fn tables(thread: &Thread) -> Option<Tables> {
    MISSION.with(thread, |mission| Some(mission.as_ref()?.tables.clone()))
}

/// Whether the match is a mission.
pub fn running(thread: &Thread) -> bool {
    MISSION.with(thread, |mission| mission.is_some())
}

/// Whether the one who lives at `place` is a body of a mission that walks calmly.
pub fn calm(thread: &Thread, place: Place) -> bool {
    MISSION.with(thread, |mission| mission.as_ref().is_some_and(|mission| mission.rule.calm(place)))
}

/// Whether `trap` lets the one who lives at `place` pass.
pub fn lets_pass(thread: &Thread, trap: TrapRow, place: Place) -> bool {
    MISSION.with(thread, |mission| {
        mission.as_ref().is_some_and(|Mission { tables, rule }| rule.lets_pass(tables, trap, place))
    })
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
    let thread = ctx.thread();
    let mission = read.and_then(|read| begun(thread, read.srp_block_from(mission_rule::TAG)?));
    MISSION.with(thread, |now| *now = mission);
    Flow::Continue
}

/// The mission whose tables' run begins srp's block here. With a run that does not read the match is
/// none, in every game alike.
fn begun(thread: &Thread, block: &[u8]) -> Option<Mission> {
    let Some((tables, _)) = Tables::read(block) else {
        log::refusal(thread, &[Text("mission rule: the options' tables do not read, so the match is no mission")]);
        return None;
    };
    Some(Mission { rule: State::EMPTY, tables })
}

/// The respawn rule's bytes saved.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(rule) = MISSION.with(ctx.thread(), |mission| Some(mission.as_ref()?.rule)) {
        respawn::save(ctx, &rule.encode());
    }
    Flow::Continue
}

/// The respawn rule's bytes loaded (a rollback, a resync, a late join). The world check has refused a
/// mission's world that has no rule after them, so a load without one is a fault of ours: the game
/// stops.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    MISSION.with(ctx.thread(), |mission| {
        let Some(mission) = mission else { return };
        let loaded = respawn::load::<{ State::BYTES }>(ctx).and_then(|bytes| State::decode(&bytes));
        let Some(rule) = loaded else { panic!("mission rule: a mission's world loaded without its rule") };
        mission.rule = rule;
    });
    Flow::Continue
}

/// An event of the respawn rule's: a kill, in the step of its hit.
pub fn on_event(ctx: &mut Context<'_>) -> Flow<NoExit> {
    happened(ctx.thread(), respawn::killed(ctx), State::died);
    Flow::Continue
}

/// A place enters the match, in the tick of its entry and before that tick's spawns.
pub fn on_entered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    happened(ctx.thread(), respawn::entered(ctx), State::entered);
    Flow::Continue
}

/// The rule of a mission hears what happened to a place.
fn happened(thread: &Thread, place: Option<srp_validate::Place>, what: fn(&mut State, Place)) {
    let Some(place) = place.and_then(|place| Place::new(place.get())) else { return };
    MISSION.with(thread, |mission| {
        if let Some(Mission { rule, .. }) = mission {
            what(rule, place);
        }
    });
}

/// The respawn rule's tick, before the tick's spawns: the commands of the tick, then what they change
/// about the traps, in their order; the held dead lose the time that the game gave them; the lives
/// that begin at the tick do so where the rule says. The players' lives are the game's own.
pub fn on_respawn_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    // At most one command a lane ends in a tick.
    let mut moved: [Option<(TrapRow, bool)>; PLACES as usize] = [None; PLACES as usize];
    MISSION.with(thread, |mission| {
        let Some(Mission { rule, .. }) = mission else { return };
        for (moved, (lane, value)) in moved.iter_mut().zip(native::values(ctx)) {
            let before = *rule;
            match rule.step(lane, value) {
                Stepped::Done(Command::LayTrap(trap) | Command::TakeTrap(trap)) => {
                    *moved = Some((trap, rule.laid(trap))).filter(|&(_, laid)| laid != before.laid(trap));
                }
                Stepped::Fault(fault) => tell(thread, "lane", lane, meaning(fault)),
                Stepped::Begun | Stepped::Received | Stepped::Done(_) => {}
            }
        }
    });
    let rule = MISSION.with(thread, |mission| Some(mission.as_ref()?.rule));
    if let Some((rule, tick)) = rule.zip(RespawnTick::at(ctx)) {
        moved.into_iter().flatten().for_each(|(trap, laid)| move_trap(&tick, trap, laid));
        let places = (0..PLACES).filter_map(Place::new);
        places.filter(|place| rule.held(*place)).for_each(|place| tick.void(place.get()));
        tick.due().filter_map(Place::new).for_each(|place| begin_life(&tick, place));
    }
    Flow::Continue
}

/// `trap` lies at its point from this tick on, or nowhere. One that the match's tables have not lies
/// nowhere.
fn move_trap(tick: &RespawnTick<'_>, trap: TrapRow, laid: bool) {
    let thread = tick.thread();
    let row = MISSION.with(thread, |mission| mission.as_ref()?.tables.trap(trap));
    if row.is_none() {
        log::refusal(thread, &[Text("mission rule: a command for trap "), Dec(u32::from(trap.get())), Text(", which the match has not")]);
    }
    let point = row.map(|(point, _)| point).filter(|_| laid);
    mission_traps::change(thread, trap, point, tick.time());
}

/// The next life of `place` begins where and as whom the rule says, if the server gives out its
/// lives. One that names what the match has not begins as the game would have it.
fn begin_life(tick: &RespawnTick<'_>, place: Place) {
    let named = MISSION.with(tick.thread(), |mission| {
        let Mission { rule, tables } = mission.as_ref()?;
        Some(tables.rows(rule.life(place)?))
    });
    let Some(rows) = named else { return };
    let begun = rows.is_some_and(|(point, character)| {
        tick.begin_life(place.get(), character.kit.get(), point.position(), point.yaw())
    });
    if !begun {
        tell(tick.thread(), "place", place, "a life of a point, a character or a kit that the match has not");
    }
}

fn meaning(fault: Fault) -> &'static str {
    match fault {
        Fault::Dropped => "a command began before the one coming was whole",
        Fault::DataWithoutCode => "data with no command coming",
        Fault::NoCommand => "a code with data that are no command",
        Fault::NoBody => "calm for a place that is no body",
        Fault::Decided(_) => "another verdict than the one that stands",
    }
}

/// A line in the log of what the match server never sends, at most one a second. `of`: whose place
/// or lane.
fn tell(thread: &Thread, of: &str, number: Place, what: &str) {
    log::refusal(thread, &[Text("mission rule: "), Text(of), Text(" "), Dec(u32::from(number.get())), Text(": "), Text(what)]);
}

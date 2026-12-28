//! Patch 600: a mission's rule in the game (docs/notes/client_patch.md).
//!
//! A mission is a match whose options carry its tables of points and characters
//! (`mission_rule::Tables`), of a mode of its own without a rule of the engine's. The rule's state is
//! part of its world as its mode's rule: saved after the respawn rule's bytes, loaded with them, and
//! changed by nothing but the match server's commands, which every game plays at their tick, and by
//! who dies and who enters. What any of it does is the crate's (`mission_rule::State`). Each life of a
//! body begins at the point and as the character that the rule names for its place, and a body that
//! died stays dead until its place enters again. The mission's own traps lie where the rule says
//! (patch 605). A player's life begins at the point that the rule names for him, and a checkpoint and a restart
//! are the rule's commands too (`mission_restart`). In any other match this patch does nothing.
#![forbid(unsafe_code)]

use mission_rule::tables::{Kit, Point};
use mission_rule::{
    CalmPace, ClipSlots, Comes, Command, DeathMen, Entry, Fault, Landing, PLACES, Place, Places, Playing, State, Stepped, Tables, TrapRow,
};
use srp_validate::world::Stored;

use crate::mission_men::{self, Men};
use crate::{mission_blasts, mission_doors, mission_restart, mission_traps};
use crate::vostok::artefact_hunt::RespawnTick;
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::mission_teleport::Footing;
use crate::vostok::types::GameTime;
use crate::vostok::world_event;
use crate::vostok::{
    Context, Flow, Lock, MissionRuleOnKillLineExit, MissionRuleOnPlaceEntersExit, MissionRuleOnPlaceLeavesExit, NoExit, OptionsRead, Thread,
    mission_rule as native, respawn,
};

/// A match that is a mission.
struct Mission {
    /// Part of the world.
    rule: State,
    /// The match's own, which its options carry: the same for the whole of it.
    tables: Tables,
    /// [`Tables::motion_clips`], worked out once: it is asked for at every tick.
    motion_clips: ClipSlots,
}

/// Who comes into a body's place.
pub struct Man {
    pub comes: Comes,
    /// He comes in this kit.
    pub kit: Kit,
    /// What a new man of the place has in store.
    pub stored: Stored,
}

/// The match whose options were read last; none if that is no mission.
static MISSION: Lock<Option<Mission>> = Lock::new(None);

/// What each place's profile had in store by the same options. The profile itself, which is their record, is what is
/// left of it.
static STORED: Lock<[Option<Stored>; PLACES as usize]> = Lock::new([None; PLACES as usize]);

/// The tables of the match, if it is a mission.
pub fn tables(thread: &Thread) -> Option<Tables> {
    MISSION.with(thread, |mission| Some(mission.as_ref()?.tables.clone()))
}

/// What `ask` says of the rule and the tables of the match, if it is a mission. It may play what the games
/// find out for themselves; the match server's commands are played here alone. `ask` runs under the rule's lock: it
/// calls nothing of the game's, but takes out what the caller then does with the lock free.
pub fn with_rule<R>(thread: &Thread, ask: impl FnOnce(&mut State, &Tables) -> R) -> Option<R> {
    MISSION.with(thread, |mission| mission.as_mut().map(|Mission { rule, tables, .. }| ask(rule, tables)))
}

/// Who comes into `place`, which enters the match now, if it is a body's and his life waits.
pub fn comes(thread: &Thread, place: srp_validate::Place) -> Option<Man> {
    let place = Place::new(place.get())?;
    let (comes, kit) = MISSION.with(thread, |mission| {
        let Mission { rule, tables, .. } = mission.as_ref()?;
        let Entry::Body { character, comes, .. } = rule.entry(place, tables) else { return None };
        Some((comes, character.kit))
    })?;
    let stored = STORED.with(thread, |stored| stored[usize::from(place.get())])?;
    Some(Man { comes, kit, stored })
}

/// Whether the match is a mission.
pub fn running(thread: &Thread) -> bool {
    MISSION.with(thread, |mission| mission.is_some())
}

/// How the one who lives at `place` goes calmly; none for whoever is no calm body of a mission.
pub fn calm(thread: &Thread, place: Place) -> Option<CalmPace> {
    MISSION.with(thread, |mission| mission.as_ref()?.rule.calm(place))
}

/// The clips of the motions that the match's men can be told to play.
pub fn motion_clips(thread: &Thread) -> ClipSlots {
    MISSION.with(thread, |mission| mission.as_ref().map(|mission| mission.motion_clips).unwrap_or_default())
}

/// What the calm body at `place` plays of his motion at `time`, its clip picked `ahead` ms before it is seen.
pub fn motion(thread: &Thread, place: Place, time: GameTime, ahead: u32) -> Option<Playing> {
    MISSION.with(thread, |mission| {
        let Mission { tables, rule, .. } = mission.as_ref()?;
        rule.motion(tables, place, time.0, ahead)
    })
}

/// What the man at `place` plays of the work of his hands at `time`.
pub fn job(thread: &Thread, place: Place, time: GameTime) -> Option<Playing> {
    MISSION.with(thread, |mission| {
        let Mission { tables, rule, .. } = mission.as_ref()?;
        rule.job(tables, place, time.0)
    })
}

/// Since when the man at `place` is at what he plays, if it has a way still to take him over.
pub fn began(thread: &Thread, place: Place) -> Option<u32> {
    MISSION.with(thread, |mission| mission.as_ref()?.rule.began(place))
}

/// Whether the man at `place` has his gun put away.
pub fn stowed(thread: &Thread, place: Place) -> bool {
    MISSION.with(thread, |mission| mission.as_ref().is_some_and(|mission| mission.rule.stowed(place)))
}

/// Whether the man at `place` stands or walks with no gun to be seen (`State::unarmed`).
pub fn unarmed(thread: &Thread, place: Place) -> bool {
    MISSION.with(thread, |mission| mission.as_ref().is_some_and(|mission| mission.rule.unarmed(place)))
}

/// Whether `place` is one whose lives the server gives out.
pub fn is_body(thread: &Thread, place: Place) -> bool {
    MISSION.with(thread, |mission| mission.as_ref().is_some_and(|mission| mission.tables.bodies().contains(place)))
}

/// Where the player at `place` begins a life; none if the game chooses.
pub fn players_point(thread: &Thread, place: Place) -> Option<Point> {
    MISSION.with(thread, |mission| {
        let Mission { rule, tables, .. } = mission.as_ref()?;
        rule.players_point(tables, place)
    })
}

/// Whether `trap` lets the one who lives at `place` pass.
pub fn lets_pass(thread: &Thread, trap: TrapRow, place: Place) -> bool {
    MISSION.with(thread, |mission| {
        mission.as_ref().is_some_and(|Mission { tables, rule, .. }| rule.lets_pass(tables, trap, place))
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
    STORED.with(thread, |stored| {
        for (place, stored) in (0..PLACES).zip(stored) {
            *stored = read.as_ref().and_then(|read| read.stored(place));
        }
    });
    mission_men::options_read(thread, read.as_ref());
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
    Some(Mission { rule: State::EMPTY, motion_clips: tables.motion_clips().iter().chain(::mission_rule::rest_clip()).collect(), tables })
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
    let men = MISSION.with(ctx.thread(), |mission| {
        let mission = mission.as_mut()?;
        let loaded = respawn::load::<{ State::BYTES }>(ctx).and_then(|bytes| State::decode(mission.tables.layout(), &bytes));
        let Some(rule) = loaded else { panic!("mission rule: a mission's world loaded without its rule") };
        mission.rule = rule;
        Some(Men::of(ctx.thread(), &mission.rule, &mission.tables))
    });
    if let Some(men) = men {
        men.show();
    }
    Flow::Continue
}

/// An event of the respawn rule's: a kill, in the step of its hit.
pub fn on_event(ctx: &mut Context<'_>) -> Flow<NoExit> {
    happened(ctx.thread(), respawn::killed(ctx), State::died);
    Flow::Continue
}

/// A place that is to enter the match, before anything of it is done. A body without a whole life
/// stays out, in every game that has not got it: in the match with nobody there it would stop each
/// game that loads the world. When what is missing comes, the world goes back and plays the entry again.
/// So it can be that a place is let in anew and then its first entry comes true: whoever is in stays
/// as he is.
pub fn on_place_enters(ctx: &mut Context<'_>) -> Flow<MissionRuleOnPlaceEntersExit> {
    let thread = ctx.thread();
    let Some(turn) = native::Turn::enters(ctx) else { return Flow::Continue };
    let entry = MISSION.with(thread, |mission| {
        let Mission { rule, tables, .. } = mission.as_ref()?;
        Some(rule.entry(turn.place(), tables))
    });
    let comes = match entry {
        None => return Flow::Continue,
        Some(_) if turn.is_in() => return Flow::Exit(MissionRuleOnPlaceEntersExit::StaysAsItIs),
        Some(Entry::Player(_)) => true,
        Some(Entry::Body { character, .. }) => turn.has_kit(character.kit),
        Some(Entry::Nobody) => false,
    };
    if comes {
        return Flow::Continue;
    }
    turn.stays_out();
    tell(thread, "place", turn.place(), "let in without a whole life, so it stays out");
    Flow::Exit(MissionRuleOnPlaceEntersExit::StaysAsItIs)
}

/// A place that is to leave the match, before anything of it is done: the rule hears of it, and what health
/// the man takes along. One that has stayed out has nothing to leave, and the game's own code asks no one.
pub fn on_place_leaves(ctx: &mut Context<'_>) -> Flow<MissionRuleOnPlaceLeavesExit> {
    let Some(turn) = native::Turn::leaves(ctx) else { return Flow::Continue };
    let health = if running(ctx.thread()) { turn.health() } else { None };
    MISSION.with(ctx.thread(), |mission| {
        let Some(Mission { rule, .. }) = mission else { return Flow::Continue };
        if !turn.is_in() {
            return Flow::Exit(MissionRuleOnPlaceLeavesExit::StaysAsItIs);
        }
        rule.left(turn.place(), health);
        Flow::Continue
    })
}

/// A place enters the match, in the tick of its entry and before that tick's spawns.
pub fn on_entered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    happened(thread, respawn::entered(ctx), State::entered);
    show_men(thread);
    Flow::Continue
}

/// generate_killed_event filling its event: who the two bodies are at the death's time goes with it.
pub fn on_kill_event(ctx: &mut Context<'_>) -> Flow<NoExit> {
    world_event::note_men(ctx, |victim, killer| {
        with_rule(ctx.thread(), |rule, _| Some(rule.death_men(Place::new(victim)?, Place::new(killer)).marks()))?
    });
    Flow::Continue
}

/// on_player_killed's start, for a line that is shown: the bodies are the men of the death's time while the game
/// writes it.
pub fn on_kill_line(ctx: &mut Context<'_>) -> Flow<MissionRuleOnKillLineExit> {
    let thread = ctx.thread();
    let Some(death) = world_event::line_kill(ctx) else { return Flow::Continue };
    let Some(victim) = Place::new(death.victim) else { return Flow::Continue };
    let records = with_rule(thread, |_, tables| {
        mission_men::line(thread, tables, victim, Place::new(death.killer), DeathMen::of_marks(death.marks))
    });
    if let Some(records) = records {
        mission_men::show_line(&records);
    }
    Flow::Continue
}

/// The line's names and sides are written: the bodies are who is worn now again.
pub fn on_kill_line_built(ctx: &mut Context<'_>) -> Flow<NoExit> {
    show_men(ctx.thread());
    Flow::Continue
}

/// Every frame: what the movies show of the bodies' men.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(men) = with_rule(thread, |rule, tables| Men::of(thread, rule, tables)) {
        men.tell(ctx);
    }
    Flow::Continue
}

/// Every body is shown as the man that it wears now.
fn show_men(thread: &Thread) {
    if let Some(men) = with_rule(thread, |rule, tables| Men::of(thread, rule, tables)) {
        men.show();
    }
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

/// The respawn rule's tick, before the tick's spawns: the held dead lose the time that the game gave
/// them; the lives that begin at the tick do so where the rule says; then the commands of the tick, so
/// that none of them changes the life of a body that has just entered, and what they change about the
/// traps, in their order, about a checkpoint and about the run's beginning anew.
pub fn on_respawn_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let rule = MISSION.with(thread, |mission| Some(mission.as_ref()?.rule));
    let Some((rule, tick)) = rule.zip(RespawnTick::at(ctx)) else { return Flow::Continue };
    let places = places_of_the_match();
    places.filter(|place| rule.held(*place)).for_each(|place| tick.void(place.get()));
    tick.due().filter_map(Place::new).for_each(|place| begin_life(&tick, place));

    // At most one command a lane ends in a tick.
    let mut moved: [Option<(TrapRow, bool)>; PLACES as usize] = [None; PLACES as usize];
    let mut checkpoint = false;
    let mut teleports: [Option<(Place, Landing)>; PLACES as usize] = [None; PLACES as usize];
    let mut put_back: [Option<Footing>; PLACES as usize] = [None; PLACES as usize];
    let now = MISSION.with(thread, |mission| {
        let Some(Mission { rule, tables, .. }) = mission else { return None };
        for ((moved, teleport), (lane, value)) in moved.iter_mut().zip(&mut teleports).zip(native::values(ctx)) {
            let before = *rule;
            match rule.step(tables, tick.time(), lane, value) {
                Stepped::Done(Command::LayTrap(trap) | Command::TakeTrap(trap)) => {
                    *moved = Some((trap, rule.laid(trap))).filter(|&(_, laid)| laid != before.laid(trap));
                }
                Stepped::Done(Command::PlayersFrom(_)) => checkpoint = true,
                Stepped::Done(Command::Teleport { place, to: Some(to) }) => *teleport = Some((place, to)),
                Stepped::Done(Command::PutBack(places)) => stood_before(&before, places, &mut put_back),
                Stepped::Fault(fault) => tell(thread, "lane", lane, meaning(fault)),
                Stepped::Begun | Stepped::Received | Stepped::Done(_) => {}
            }
        }
        Some(*rule)
    });
    moved.into_iter().flatten().for_each(|(trap, laid)| move_trap(&tick, trap, laid));
    // A teleport of the same tick was commanded behind the putting back, and wins.
    for (place, footing) in places_of_the_match().zip(put_back) {
        if let Some(Footing { feet, yaw }) = footing {
            tick.teleport(place.get(), feet, yaw);
        }
    }
    teleports.into_iter().flatten().for_each(|(place, to)| teleport(&tick, place, to));
    places_of_the_match().for_each(|place| ease(&tick, place));
    let Some(now) = now else { return Flow::Continue };
    if now.restarts() != rule.restarts() {
        mission_restart::begin_anew(&tick, &rule);
    } else if checkpoint {
        mission_restart::stand_up(&tick, &rule);
    }
    mission_doors::on_tick(&tick);
    mission_blasts::on_tick(&tick);
    Flow::Continue
}

fn places_of_the_match() -> impl Iterator<Item = Place> {
    (0..PLACES).filter_map(Place::new)
}

/// Whoever lives at `place` stands at the point of `to`, or beside it, from this tick on, looking the point's way. A
/// point that the match's tables have not moves nobody.
fn teleport(tick: &RespawnTick<'_>, place: Place, to: Landing) {
    let thread = tick.thread();
    let point = MISSION.with(thread, |mission| mission.as_ref()?.tables.point(to.point));
    match point {
        Some(point) => {
            tick.teleport(place.get(), to.aside.of(point.position()), point.yaw());
        }
        None => log::refusal(thread, &[Text("mission rule: a teleport to point "), Dec(u32::from(to.point.get())), Text(", which the match has not")]),
    }
}

/// Where the players of `places` stood, as `rule` kept it before it forgot.
fn stood_before(rule: &State, places: Places, put_back: &mut [Option<Footing>; PLACES as usize]) {
    for (place, footing) in places_of_the_match().zip(put_back).filter(|(place, _)| places.contains(*place)) {
        if let Some((feet, yaw)) = rule.stood(place) {
            *footing = Some(Footing { feet, yaw });
        }
    }
}

/// This tick's step of the man at `place` onto the spot of the motion that he begins, if he is on such a way.
fn ease(tick: &RespawnTick<'_>, place: Place) {
    let thread = tick.thread();
    tick.nudge(place.get(), |Footing { feet, yaw }, step_ms| {
        let eased = MISSION.with(thread, |mission| mission.as_ref()?.rule.eased(place, tick.time(), step_ms, feet, yaw))?;
        Some(Footing { feet: eased.feet, yaw: eased.yaw })
    });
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

/// A life that begins at this tick begins where the rule says: a player's at his point, if the match lays one, and
/// a body's where and as whom the rule names, for one who comes back as hurt as he left. A body's entry has seen to
/// it that there is such a life, so a body without it is a fault of ours: the game stops.
fn begin_life(tick: &RespawnTick<'_>, place: Place) {
    if !is_body(tick.thread(), place) {
        if players_point(tick.thread(), place).is_some() {
            mission_restart::begin_player_life(tick, place);
        }
        return;
    }
    let life = MISSION.with(tick.thread(), |mission| {
        let Mission { rule, tables, .. } = mission.as_ref()?;
        Some(rule.life(place).and_then(|life| tables.rows(life)).map(|rows| (rows, rule.begins_with(place))))
    });
    let Some(life) = life else { return };
    let begun = life.filter(|((point, character), _)| {
        tick.begin_life(place.get(), character.kit.get(), point.position(), point.yaw())
    });
    let Some((_, health)) = begun else { panic!("mission rule: a body in the match without a life") };
    let man = tick.world().and_then(|world| world.player(place.get()));
    if let Some((health, man)) = health.zip(man) {
        native::begin_with(&man, health, tick.time());
    }
}

fn meaning(fault: Fault) -> &'static str {
    match fault {
        Fault::Dropped => "a command began before the one coming was whole",
        Fault::DataWithoutCode => "data with no command coming",
        Fault::NoCommand => "a code with data that are no command",
        Fault::NoBody => "a life for a player's place",
        Fault::NoLife => "calm or a motion for a place that has had no life",
        Fault::NotCalm => "a motion for a man who is not calm",
        Fault::NoMotion => "a motion that the match has not",
        Fault::NoShot => "a shot that the match has not, or about other men than it asks for",
        Fault::Decided(_) => "another verdict than the one that stands, or a restart of an ended mission",
        Fault::NotNext => "a restart that is not the next one",
    }
}

/// A line in the log of what the match server never sends, at most one a second. `of`: whose place
/// or lane.
fn tell(thread: &Thread, of: &str, number: Place, what: &str) {
    log::refusal(thread, &[Text("mission rule: "), Text(of), Text(" "), Dec(u32::from(number.get())), Text(": "), Text(what)]);
}

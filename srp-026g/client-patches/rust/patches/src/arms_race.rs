//! Patch 279: Arms Race, mode 20 (docs/notes/arms-race.md, "The rule in the world"). Each player
//! his own side (patch 142's, by the options' entry `{11, 91, the ladder}`); the rule is
//! `srp_validate::arms_race_rule` (each place's rung, the outcome), its state in the world after the
//! spawn history.
//!
//! - **The rule object** is patch 270's class 482 (a native gather rule object with our vtable,
//!   type 7: its cook and rule are generated copies of the gather vtables, and the gather cook's
//!   two lohooks recognise that one cook). What it plays is decided once, at the options' read,
//!   into [`Rule482`]: patch 270's create, set_core, tick, serialize and deserialize hand a mode-20
//!   match to the functions here and play mode 19's as before. Its batteries (the config's
//!   `victory_items_count`, 20: one a place, registry ids 120 + place) stay out of the world.
//! - **The kill** (`player.killed_event`, simulation: once a death in every game, again at a
//!   rollback's step, none at a world's load): an [`Event::Kill`] of the killer, the victim and what
//!   killed (the ladder's gun by its dict id, a battery strike, anything else), only in play.
//! - **The hud**: the viewed place's rung and the kills it still takes (`arms_race_update`), every
//!   place's rung on Tab (`arms_race_rungs`), the start and end messages.
//!
//! Not built yet (docs/notes/arms-race.md, "Built"): the rung's gun and the battery put in the
//! hands. The rule's state says what each place's hands must hold ([`Rung`]); their arming is to be
//! a reconcile from it.

#![forbid(unsafe_code)]

use srp_validate::arms_race_rule::{Event, Ladder, Outcome, PLACES, Place, Rule, Rung, Weapon};

use crate::vostok::artefact_hunt::{RuleCore, RuleQuery, RuleReader, RuleWriter};
use crate::vostok::arms_race::{self as native, Killing};
use crate::vostok::catch_battery::{self as ctb, CatchWorld, CtbCook, CtbRule, RuleKey};
use crate::vostok::config::ConfigTable;
use crate::vostok::log::{self, Piece};
use crate::vostok::world::WorldKey;
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, Lock, MatchClock, NoExit, Thread};

/// What the rule of class 482 plays, decided at the options' read (patch 142's goal): Catch the
/// Artifact's (mode 19, patch 270) or Arms Race's with the match's ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule482 {
    CatchTheArtifact,
    ArmsRace(Ladder),
}

/// What the match the options last read plays with class 482.
pub fn rule_482(thread: &Thread) -> Rule482 {
    crate::free_for_all::ladder(thread).map_or(Rule482::CatchTheArtifact, Rule482::ArmsRace)
}

/// The batteries a config's gather cook makes: one a place.
const BATTERIES: u32 = PLACES as u32;

/// The match's rule: its object, its world once slot 11 gave it, the ladder and the state.
#[derive(Clone, Copy)]
struct Race {
    rule: RuleKey,
    world: Option<WorldKey>,
    ladder: Ladder,
    state: Rule,
}

static RACE: Lock<Option<Race>> = Lock::new(None);

/// The state of the rule `rule`'s slot is called for: its own, none for any other object.
fn with_rule<R>(rule: &CtbRule<'_>, f: impl FnOnce(&mut Race) -> R) -> Option<R> {
    let key = rule.key();
    RACE.with(rule.thread(), |race| race.as_mut().filter(|race| race.rule == key).map(f))
}

/// The race playing in the match being played, with its world.
fn playing(thread: &Thread) -> Option<(CatchWorld<'_>, Race)> {
    let world = CatchWorld::of_match(thread)?;
    let race = RACE.with(thread, |race| *race).filter(|race| race.world == Some(world.key()))?;
    Some((world, race))
}

/// Whether the match being played was won by a battery strike (patch 142 freezes the kd rule's
/// kills after it).
pub fn won(thread: &Thread) -> bool {
    playing(thread).is_some_and(|(_, race)| matches!(race.state.outcome(), Outcome::Won(_)))
}

// ---- the rule's slots (handed over by patch 270) -------------------------------

fn refused(what: &'static str) -> ! {
    log::line(&[Piece::Text("arms_race: the mode config's "), Piece::Text(what),
                Piece::Text(" is no value the rule plays with; the match cannot be played")]);
    panic!("arms_race: mode config {what}")
}

/// The mode config: `mode.parameters.victory_items_count`, one battery a place; nothing else is
/// read (no Catch the Artifact key).
fn read_config(root: &ConfigTable<'_>) -> Result<(), &'static str> {
    const COUNT: &str = "mode.parameters.victory_items_count";
    let mode = root.required(c"mode").and_then(|value| value.table()).map_err(|_| "mode")?;
    let parameters = mode.required(c"parameters").and_then(|value| value.table()).map_err(|_| "mode.parameters")?;
    let count = parameters.required(c"victory_items_count").and_then(|value| value.integer()).map_err(|_| COUNT)?;
    if count != BATTERIES {
        return Err(COUNT);
    }
    Ok(())
}

/// Slot 9 for mode 20 (patch 270's create hands it over): our rule, its config read; a config the
/// rule cannot play stops the game.
pub fn on_cook_create(cook: &mut CtbCook<'_>, query: &RuleQuery<'_>, ladder: Ladder) -> u32 {
    let Some(root) = query.config() else { refused("mode (no config)") };
    read_config(&root).unwrap_or_else(|what| refused(what));
    let Some(rule) = cook.make_rule(crate::vostok::catch_battery_rule_vtable_handle(), query) else { return 0 };
    RACE.with(cook.thread(), |race| *race = Some(Race { rule, world: None, ladder, state: Rule::NEW }));
    TOLD.set(cook.thread(), Told::NEW);
    rule.address()
}

/// Slot 11 for mode 20, after the native registration: the rule's world.
pub fn on_set_core(rule: &CtbRule<'_>, core: &RuleCore<'_>) {
    let world = core.catch_world(rule.thread()).map(|world| world.key());
    with_rule(rule, |race| race.world = world);
}

/// Slot 15 for mode 20: the state's fields, then its size.
pub fn on_serialize(rule: &CtbRule<'_>, writer: &RuleWriter<'_>) {
    let Some(state) = with_rule(rule, |race| race.state) else { return };
    let start = writer.written();
    let mut line = 0;
    state.fields(&mut |field| {
        ctb::write_race_field(writer, field, line);
        line += 1;
    });
    let size = match (start, writer.written()) {
        (Some(start), Some(end)) => u16::try_from(end.wrapping_sub(start)).unwrap_or(u16::MAX),
        _ => 0,
    };
    ctb::write_race_field(writer, Rule::size_field(size), line);
}

/// Slot 16 for mode 20: the state read back, then its size, which must be the bytes read. A state
/// the rule cannot read stops the game (patch 87 refuses such a world before).
pub fn on_deserialize(rule: &CtbRule<'_>, reader: &RuleReader<'_>) {
    if with_rule(rule, |_| ()).is_none() {
        return;
    }
    let start = reader.position();
    let Some(state) = reader.take(|bytes| Rule::read_head(bytes).ok()) else {
        log::line(&[Piece::Text("arms_race: a world's rule state the rule cannot read")]);
        panic!("arms_race: a world's rule state the rule cannot read");
    };
    let size = reader.take(|bytes| bytes.first_chunk::<2>().map(|size| (u16::from_le_bytes(*size), 2)));
    let read = match (start, reader.position()) {
        (Some(start), Some(end)) => end.checked_sub(start + 2),
        _ => None,
    };
    if size.map(usize::from) != read {
        log::line(&[Piece::Text("arms_race: a world's rule state of another size than it says")]);
        panic!("arms_race: a world's rule state of another size than it says");
    }
    with_rule(rule, |race| race.state = state);
}

// ---- the kill --------------------------------------------------------------------

/// What killed, as the rule hears it: a bullet of a ladder gun (by its kind), a battery strike,
/// anything else.
fn weapon_of(ladder: &Ladder, killing: Killing) -> Weapon {
    match killing {
        Killing::BatteryStrike => Weapon::BatteryStrike,
        Killing::Gun(dict_id) => ladder.of_dict_id(dict_id).map_or(Weapon::Other, Weapon::Ladder),
        Killing::Other => Weapon::Other,
    }
}

/// `player.killed_event` (generate_killed_event, after the ragdoll's and Scavenger's): a kill in
/// play is the rule's event. Its actions are the state itself: a place's hands follow its rung,
/// and the end is the outcome the server reads.
pub fn on_killed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((world, _)) = playing(thread) else { return Flow::Continue };
    let Some(kill) = native::kill(ctx) else { return Flow::Continue };
    if !matches!(world.clock(kill.time), Some(MatchClock::Playing { .. })) {
        return Flow::Continue;
    }
    let (Some(killer), Some(victim)) = (Place::new(kill.killer), Place::new(kill.victim)) else {
        return Flow::Continue;
    };
    let key = world.key();
    RACE.with(thread, |race| {
        let Some(race) = race.as_mut().filter(|race| race.world == Some(key)) else { return };
        let weapon = weapon_of(&race.ladder, kill.killing);
        let (state, action) = race.state.step(Event::Kill { killer, victim, weapon });
        race.state = state;
        if let Some(action) = action {
            log::line(&[Piece::Text("arms_race: place "), Piece::Dec(u32::from(killer.get())),
                        Piece::Text(match action {
                            srp_validate::arms_race_rule::Action::Arm { rung: Rung::Battery, .. } => " is on the battery",
                            srp_validate::arms_race_rule::Action::Arm { .. } => " is on its next gun",
                            srp_validate::arms_race_rule::Action::Won { .. } => " won by a battery strike",
                        }),
                        Piece::Text(" at "), Piece::Dec(kill.time), Piece::Text(" ms")]);
        }
    });
    Flow::Continue
}

// ---- the hud ---------------------------------------------------------------------

/// What the hud movie was last told, and which movie; where the match is for the end's message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Told {
    update: Option<(usize, [u32; 2])>,
    rungs: Option<(usize, [u32; PLACES])>,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Before,
    Playing,
    Ended,
}

impl Told {
    const NEW: Told = Told { update: None, rungs: None, phase: Phase::Before };
}

static TOLD: GameCell<Told> = GameCell::new(Told::NEW);
/// The hud's messages stay this long, as the game's welcome (0x23B35B).
const MESSAGE_MS: u32 = 6000;

/// The viewed place's update (`root.arms_race_update(rung, togo)`): its rung 1..16 and the kills it
/// still takes; 0, 0 for no place.
fn update_of(state: &Rule, viewed: Option<Place>) -> [u32; 2] {
    viewed.map_or([0, 0], |place| {
        let rung = state.rung(place);
        [u32::from(rung.number()), u32::from(rung.kills_to_go())]
    })
}

/// Every place's rung for Tab (`root.arms_race_rungs`): 1..16 for the match's places, 0 past them.
fn rungs_of(state: &Rule, places: u8) -> [u32; PLACES] {
    core::array::from_fn(|at| {
        let place = Place::new(at as u8).filter(|place| place.get() < places);
        place.map_or(0, |place| u32::from(state.rung(place).number()))
    })
}

/// Whether the viewed place is one of the winners: the battery strike's, or at the time limit the
/// leaders by progress.
fn won_by(state: &Rule, places: u8, viewed: Place) -> bool {
    state.leaders(places).any(|place| place == viewed)
}

/// update_player_icons' start, every frame of a match, after the rules: the movie told the rung
/// and the rungs when they changed, the match's end its message.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((_, race)) = playing(thread) else { return Flow::Continue };
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.hud_movie() else { return Flow::Continue };
    let Some(places) = ui.places() else { return Flow::Continue };
    let mut told = TOLD.get(thread);
    let viewed = ui.viewed_place().and_then(|place| Place::new(place.get())).filter(|place| place.get() < places);
    let update = (movie.id(), update_of(&race.state, viewed));
    if told.update != Some(update) && movie.invoke_uints(c"root.arms_race_update", &update.1) {
        told.update = Some(update);
    }
    let rungs = (movie.id(), rungs_of(&race.state, places));
    if told.rungs != Some(rungs) && movie.invoke_uints(c"root.arms_race_rungs", &rungs.1) {
        told.rungs = Some(rungs);
    }
    let over = match ui.clock() {
        Some(MatchClock::Pregame) | None => None,
        Some(MatchClock::Playing { .. }) => Some(matches!(race.state.outcome(), Outcome::Won(_))),
        Some(MatchClock::Finished) => Some(true),
    };
    match (told.phase, over) {
        (_, None) => {}
        (Phase::Before, Some(false)) => told.phase = Phase::Playing,
        (Phase::Playing, Some(true)) => {
            let won = viewed.is_some_and(|place| won_by(&race.state, places, place));
            let key = if won { c"st_finish_match_mode_20_winner_message" } else { c"st_finish_match_mode_20_loser_message" };
            let mut text = [0; 0x200];
            // A message the movie does not take is owed at the next frame; a viewer with no place
            // is told nothing.
            if viewed.is_none() || movie.show_message(ui.translate(key, &mut text), MESSAGE_MS) {
                told.phase = Phase::Ended;
            }
        }
        _ => {}
    }
    TOLD.set(thread, told);
    Flow::Continue
}

/// initialize_match's start: the movie is told everything again.
pub fn on_initialize_match(ctx: &mut Context<'_>) -> Flow<NoExit> {
    TOLD.update(ctx.thread(), |told| Told { update: None, rungs: None, ..told });
    Flow::Continue
}

/// update_ui's mark of the welcome message, once a world as its countdown ends: the mode's own.
pub fn on_welcome(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if playing(ctx.thread()).is_none() {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_welcome(ctx) else { return Flow::Continue };
    let mut text = [0; 0x200];
    let welcome = ui.translate(c"st_start_match_welcome_message_20", &mut text);
    if let Some(movie) = ui.hud_movie() {
        movie.show_message(welcome, MESSAGE_MS);
    }
    Flow::Continue
}

/// `game_world.deactivate`: the match's scene left; its rule forgotten (a later match's world can take
/// the same address).
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    RACE.with(ctx.thread(), |race| *race = None);
    TOLD.set(ctx.thread(), Told::NEW);
    Flow::Continue
}

/// The rung a place's hands are to hold: its gun of the ladder (dict id) or the battery; what the
/// arming (not built yet) reconciles the hands to.
pub fn held_by_rung(thread: &Thread, place: u8) -> Option<Option<u16>> {
    let (_, race) = playing(thread)?;
    let place = Place::new(place)?;
    Some(match race.state.rung(place) {
        Rung::Gun { gun, .. } => Some(race.ladder.gun(gun).gun),
        Rung::Battery => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use srp_validate::arms_race_rule::{GUNS, Gun, LadderGun};

    fn ladder() -> Ladder {
        Ladder::new(core::array::from_fn(|at| LadderGun {
            gun: 1000 + at as u16,
            ammo: 2000,
            gun_item: at as u8,
            ammo_item: GUNS as u8,
        }))
        .unwrap()
    }

    #[test]
    fn a_kill_is_the_ladders_gun_by_its_kind_or_a_strike() {
        let ladder = ladder();
        assert_eq!(weapon_of(&ladder, Killing::Gun(1003)), Weapon::Ladder(Gun::new(3).unwrap()));
        assert_eq!(weapon_of(&ladder, Killing::Gun(7)), Weapon::Other);
        assert_eq!(weapon_of(&ladder, Killing::BatteryStrike), Weapon::BatteryStrike);
        assert_eq!(weapon_of(&ladder, Killing::Other), Weapon::Other);
    }

    #[test]
    fn the_hud_gets_the_rung_and_the_kills_to_go() {
        let state = Rule::NEW;
        let first = Place::new(0).unwrap();
        assert_eq!(update_of(&state, Some(first)), [1, 2]);
        assert_eq!(update_of(&state, None), [0, 0]);
        let (state, _) = state.step(Event::Kill { killer: first, victim: Place::new(1).unwrap(), weapon: Weapon::Ladder(Gun::FIRST) });
        assert_eq!(update_of(&state, Some(first)), [1, 1]);
        let rungs = rungs_of(&state, 3);
        assert_eq!(&rungs[..4], &[1, 1, 1, 0]);
        assert!(won_by(&state, 3, first));
    }
}

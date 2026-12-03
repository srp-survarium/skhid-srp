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
//!   `victory_items_count`, 20: one a place, registry ids 120 + place) never lie in the world.
//! - **The battery in the hands**: a reconcile from the world (the place's rung, its held and
//!   pending ids), the same in every game and after any load: each tick a living player on the
//!   battery rung has his battery pending; tick_active_object's asks say yes for it (its own says
//!   yes only through a use), so the game's own switch holsters the gun and takes it; while held
//!   it is pending again before the switch looks (nothing puts it away); a drop (death, leaving, a
//!   load's put-away) is taken out of the world at once. In the world it is the carrier's, as a
//!   native battery mode's (the inventory's `m_carried_item` and the battery's own state).
//! - **The kill** (`player.killed_event`, simulation: once a death in every game, again at a
//!   rollback's step, none at a world's load): an [`Event::Kill`] of the killer, the victim and what
//!   killed (the ladder's gun by its dict id, a battery strike, anything else), only in play.
//! - **The rung's gun** (patch 85's machinery, `weapon_pickup`'s ladder part): a ladder gun past
//!   the first is a pick in slot 7 of recipe `Recipe::Ladder` in the place's pickup record (the
//!   world's), cooked from the holder's own profile (every profile holds the ladder's items). Each
//!   tick a living player whose slot 7 is not his rung's gun has the switch to it started (the
//!   game's own holster, then the draw: `ladder_arm`); a spawn on such a rung installs it before
//!   the spawn takes slot 7's gun in hand (`ladder_spawn`); a world's load installs what its
//!   records name (patch 85's loaded-record path). Copies are cooked ahead, outside any tick
//!   (`ladder_upkeep`), and kept and reused to the match's end.
//! - **The hud**: the viewed place's rung and the kills it still takes (`arms_race_update`), every
//!   place's rung on Tab (`arms_race_rungs`), the start and end messages.

#![forbid(unsafe_code)]

use srp_validate::arms_race_rule::{Event, GunKills, Ladder, Outcome, PLACES, Place, Rule, Rung, Weapon};
use weapon_pickup::LadderGun;

use crate::weapon_pickup::LadderPlace;

use crate::vostok::artefact_hunt::{RuleCore, RuleQuery, RuleReader, RuleWriter};
use crate::vostok::arms_race::{self as native, Killing};
use crate::vostok::catch_battery::{self as ctb, CatchWorld, CtbCook, CtbRule, RuleKey};
use crate::vostok::config::ConfigTable;
use crate::vostok::log::{self, Piece};
use crate::vostok::world::{GameWorld, WorldKey};
use crate::vostok::{ArmsRaceOnBringToBaseExit, ArmsRaceOnMarkExit, ArmsRaceOnMaySwitchExit, ArmsRaceOnMayTakeExit,
                    Context, Flow, GameCell, GameWorldUi, Lock, MatchClock, NoExit, Thread};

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

/// Whether an Arms Race match is being played (its rule's world the match's).
pub fn running(thread: &Thread) -> bool {
    playing(thread).is_some()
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
    let state = start(cook.thread());
    RACE.with(cook.thread(), |race| *race = Some(Race { rule, world: None, ladder, state }));
    TOLD.set(cook.thread(), Told::NEW);
    rule.address()
}

/// A local test's start (`SKHID_ARMS_RACE_RUNG`, 1 the first gun to 16 the battery; unset in
/// players' games): every place starts on that rung, to reach the battery or a late gun without
/// 30 kills. It changes what the match computes, so every game of the test must have it (a game
/// without it differs at the first world and is resynced to the others').
const START_VARIABLE: &core::ffi::CStr = c"SKHID_ARMS_RACE_RUNG";

fn start(thread: &Thread) -> Rule {
    let mut room = [0u8; 8];
    let len = crate::vostok::renderer::get_environment(thread, START_VARIABLE, &mut room);
    let Some(number) = room.get(..len).and_then(|text| core::str::from_utf8(text).ok()).and_then(|text| text.trim().parse().ok())
    else {
        return Rule::NEW;
    };
    let Some(state) = starting_on(number) else {
        log::line(&[Piece::Text("arms_race: SKHID_ARMS_RACE_RUNG is no rung (1 to 16): the first gun")]);
        return Rule::NEW;
    };
    log::line(&[Piece::Text("arms_race: every place starts on rung "), Piece::Dec(u32::from(number)),
                Piece::Text(" (SKHID_ARMS_RACE_RUNG)")]);
    state
}

/// The rule with every place on rung `number` (1..=16), nobody won: its world bytes read back.
fn starting_on(number: u8) -> Option<Rule> {
    let progress = match number {
        1..=15 => number.wrapping_sub(1).wrapping_mul(srp_validate::arms_race_rule::KILLS_A_GUN),
        16 => srp_validate::arms_race_rule::BATTERY_PROGRESS,
        _ => return None,
    };
    let mut bytes = [progress; srp_validate::arms_race_rule::BYTES];
    if let Some(winner) = bytes.get_mut(PLACES) {
        *winner = 0;
    }
    Rule::read_head(&bytes).ok().map(|(rule, _)| rule)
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
    crate::weapon_pickup::release_ladder_spares(ctx.thread());
    TOLD.set(ctx.thread(), Told::NEW);
    Flow::Continue
}

// ---- the battery in the hands --------------------------------------------------------------

/// What the arming does to a living player's hands on its tick, from its rung and what its hands
/// hold (all of it the world's: the rule's state, the held and pending ids): the same in every
/// game, a loaded one too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arming {
    /// Nothing of ours: a gun's rung, or the battery already on its way in.
    Leave,
    /// The battery in hands with something else pending (a weapon key, a quick slot, the Drop key
    /// or a fire press while carrying, a broken hand's fallback): the battery pending again, so the
    /// carry never sees another object to put it away for.
    Keep,
    /// The battery rung with the battery not in hands nor pending: the battery made pending and
    /// the switch looked at now (the gun's own hide, then the battery's take).
    Give,
}

fn arming(rung: Rung, holds: bool, pending: bool) -> Arming {
    match (rung, holds, pending) {
        (Rung::Battery, true, false) => Arming::Keep,
        (Rung::Battery, false, false) => Arming::Give,
        _ => Arming::Leave,
    }
}

fn arm(ctx: &Context<'_>, site: native::HandsSite) {
    let thread = ctx.thread();
    let Some((_, race)) = playing(thread) else { return };
    let Some(hands) = native::hands(ctx, site, native::RuleAddress(race.rule.address())) else { return };
    let Some(place) = Place::new(hands.place()) else { return };
    if !hands.playing() {
        return;
    }
    let rung = race.state.rung(place);
    // A gun's rung at the tick's entry: slot 7 made its gun (patch 85's switch).
    if site == native::HandsSite::Tick && let Rung::Gun { gun, .. } = rung {
        if let Some(player) = native::ticked(ctx) {
            crate::weapon_pickup::ladder_arm(&player, thread, LadderGun::new(gun.get()));
        }
        return;
    }
    match arming(rung, hands.holds_battery(), hands.battery_pending()) {
        Arming::Leave => {}
        Arming::Keep => {
            hands.pend_battery(false);
        }
        Arming::Give => {
            if hands.pend_battery(true) {
                log::line(&[Piece::Text("arms_race: place "), Piece::Dec(u32::from(place.get())),
                            Piece::Text(" takes its battery (the gun in hands holstered first)")]);
            }
        }
    }
}

/// base_player::tick's entry, each tick of each player: a living player on the battery rung has
/// its battery pending (given, or kept).
pub fn on_player_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    arm(ctx, native::HandsSite::Tick);
    Flow::Continue
}

/// base_player::initialize at a spawn (`arms_race.spawn_gun`, its kit set up, nothing in hand
/// yet): a place on a ladder gun's rung has it installed in slot 7, which the spawn then takes in
/// hand as the kit's own gun ("at respawn he holds his current rung's gun").
pub fn on_spawn_gun(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((_, race)) = playing(thread) else { return Flow::Continue };
    let Some(player) = native::spawning(ctx) else { return Flow::Continue };
    let Some(place) = Place::new(player.place()) else { return Flow::Continue };
    if let Rung::Gun { gun, .. } = race.state.rung(place)
        && let Some(gun) = LadderGun::new(gun.get()) {
        crate::weapon_pickup::ladder_spawn(&player, thread, gun);
    }
    Flow::Continue
}

/// Once a frame after the simulation's move, outside any tick: the ladder's copies cooked ahead
/// (`weapon_pickup::ladder_upkeep`): each gun once from the match's first frame, and one for each
/// place a kill away from it or on its rung without it.
pub fn on_after_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((_, race)) = playing(thread) else { return Flow::Continue };
    let (Some(world), Some(client)) = (race.world, GameWorld::at_after_move(ctx).and_then(|w| w.network_client()))
    else {
        return Flow::Continue;
    };
    let count = client.places().min(PLACES as u32) as u8;
    let mut places = [None; PLACES];
    for (room, place) in places.iter_mut().zip(Place::all().filter(|place| place.get() < count)) {
        *room = ladder_place(race.state.rung(place), place);
    }
    crate::weapon_pickup::ladder_upkeep(&client, thread, world, &places);
    Flow::Continue
}

/// What the copies ahead keep for `place` on `rung`: its rung's ladder gun (a pick: not the first,
/// not the battery), and the next one when a kill is all it takes.
fn ladder_place(rung: Rung, place: Place) -> Option<LadderPlace> {
    let place = weapon_pickup::Place::new(place.get())?;
    Some(match rung {
        Rung::Gun { gun, kills } => LadderPlace {
            place,
            rung: LadderGun::new(gun.get()),
            next: (kills == GunKills::One).then(|| gun.next()).flatten().and_then(|next| LadderGun::new(next.get())),
        },
        Rung::Battery => LadderPlace { place, rung: None, next: None },
    })
}

/// tick_active_object's entry, before the pending object is asked and the held one updated: the
/// same, so nothing set between the tick's entry and here (the input's quick slots) is seen.
pub fn on_tick_active(ctx: &mut Context<'_>) -> Flow<NoExit> {
    arm(ctx, native::HandsSite::TickActive);
    Flow::Continue
}

/// Whether tick_active_object's ask may say yes for the pending object without asking it: a
/// living player's own battery on the battery rung (the battery's own ask says yes only through
/// a use, `use_initialize` 0x3007E0, which the arming does not make).
fn may_hold(ctx: &Context<'_>, ask: native::Ask) -> bool {
    let thread = ctx.thread();
    let Some((_, race)) = playing(thread) else { return false };
    let Some((place, alive)) = native::asked_own_battery(ctx, ask, native::RuleAddress(race.rule.address())) else {
        return false;
    };
    alive && Place::new(place).is_some_and(|place| race.state.rung(place) == Rung::Battery)
}

pub fn on_may_take(ctx: &mut Context<'_>) -> Flow<ArmsRaceOnMayTakeExit> {
    if may_hold(ctx, native::Ask::Take) { Flow::Exit(ArmsRaceOnMayTakeExit::May) } else { Flow::Continue }
}

pub fn on_may_switch(ctx: &mut Context<'_>) -> Flow<ArmsRaceOnMaySwitchExit> {
    if may_hold(ctx, native::Ask::Switch) { Flow::Exit(ArmsRaceOnMaySwitchExit::May) } else { Flow::Continue }
}

/// victory_item_core::deactivate's drop of a battery of the race (its holder's death or
/// leaving, a loaded world's put-away of a battery this game had in hands): out of the world at
/// once, never lying there ("doesn't drop when you die"); its holder takes it again at his
/// respawn.
pub fn on_battery_dropped(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((_, race)) = playing(thread) else { return Flow::Continue };
    if native::take_out_dropped(ctx, native::RuleAddress(race.rule.address())) {
        log::line(&[Piece::Text("arms_race: a battery let go is out of the world")]);
    }
    Flow::Continue
}

/// on_victory_item_put_take at the viewer's own take of his battery: the battery modes' "bring the
/// battery to your base" is not his (there are no bases).
pub fn on_bring_to_base(ctx: &mut Context<'_>) -> Flow<ArmsRaceOnBringToBaseExit> {
    if playing(ctx.thread()).is_some() { Flow::Exit(ArmsRaceOnBringToBaseExit::Quiet) } else { Flow::Continue }
}

/// The icon record's carry test: in an Arms Race match a battery's holder gets no carrier mark
/// (no marker through walls; others see the battery in his hands and his rung on Tab).
pub fn on_mark(ctx: &mut Context<'_>) -> Flow<ArmsRaceOnMarkExit> {
    if playing(ctx.thread()).is_none() {
        return Flow::Continue;
    }
    native::unmark_carrier(ctx);
    Flow::Exit(ArmsRaceOnMarkExit::Carrier)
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

    #[test]
    fn the_battery_rung_has_the_battery_given_then_kept() {
        let gun = Rung::FIRST;
        // A gun's rung: the battery's arming leaves the hands (its gun is patch 85's switch).
        for (holds, pending) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(arming(gun, holds, pending), Arming::Leave);
        }
        // Neither held nor pending: given (the switch looked at now).
        assert_eq!(arming(Rung::Battery, false, false), Arming::Give);
        // On its way in (pending, the gun holstering): left to the game's switch.
        assert_eq!(arming(Rung::Battery, false, true), Arming::Leave);
        // In hands with another object pending (a weapon key, the Drop key): kept.
        assert_eq!(arming(Rung::Battery, true, false), Arming::Keep);
        assert_eq!(arming(Rung::Battery, true, true), Arming::Leave);
    }

    /// The copies ahead: the first gun's rung wants no pick, a later gun's its own; the next gun is
    /// wanted once a kill is all it takes, none after the last gun (the battery) nor on the battery.
    #[test]
    fn the_copies_ahead_follow_the_rung() {
        let place = Place::new(4).unwrap();
        let at = |gun: u8, kills| ladder_place(Rung::Gun { gun: Gun::new(gun).unwrap(), kills }, place).unwrap();
        let ladder = weapon_pickup::LadderGun::new;
        assert_eq!((at(0, GunKills::None).rung, at(0, GunKills::None).next), (None, None));
        assert_eq!((at(0, GunKills::One).rung, at(0, GunKills::One).next), (None, ladder(1)));
        assert_eq!((at(6, GunKills::None).rung, at(6, GunKills::None).next), (ladder(6), None));
        assert_eq!((at(6, GunKills::One).rung, at(6, GunKills::One).next), (ladder(6), ladder(7)));
        assert_eq!((at(14, GunKills::One).rung, at(14, GunKills::One).next), (ladder(14), None));
        let battery = ladder_place(Rung::Battery, place).unwrap();
        assert_eq!((battery.rung, battery.next, battery.place.get()), (None, None, 4));
    }

    #[test]
    fn a_test_start_puts_every_place_on_its_rung() {
        let place = Place::new(7).unwrap();
        assert_eq!(starting_on(1), Some(Rule::NEW));
        assert_eq!(starting_on(15).unwrap().rung(place), Rung::Gun { gun: Gun::LAST, kills: srp_validate::arms_race_rule::GunKills::None });
        let battery = starting_on(16).unwrap();
        assert!(Place::all().all(|place| battery.rung(place) == Rung::Battery));
        assert_eq!(battery.outcome(), Outcome::Playing);
        assert_eq!(starting_on(0), None);
        assert_eq!(starting_on(17), None);
    }
}

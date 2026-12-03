//! Patch 270: Catch the Artifact, mode 19 (docs/notes/catch-the-battery.md, "The exe"; Catch the
//! Battery until revision 81). Each player his own side (patch 142's, by the options' entry
//! `{10, 1, 1}`); the artefacts the rule's own, as Artifact Hunt's (`catch_battery_rule`): a rule
//! of class 482 (a native gather rule object with our vtable, type 7: nothing of the game looks
//! for it), its state in the world after the spawn history.
//!
//! - **The cook**: a copy of the client gather cook's vtable, create and size ours; its translate
//!   asks the project and `victory_items_count` batteries, which stay in the rule's items and the
//!   registry and never come into the world; at the two places the results read the project our
//!   cook's skip it and finish the query there.
//! - **The rule**: slot 11 the native registration, then our tick; slots 13 and 20 nothing; slots
//!   15 and 16 the state.
//! - **The tick** (the world's second list, after the time rule's): the carriers' held time and
//!   its score events (event 20, one a 10 s), a fallen carrier's artefact on the ground under him,
//!   the returns and the artefacts that come into play, at the config's places.
//! - **The input** (patch 78's `carry.input`, after Artifact Hunt's): Use with the view on a lying
//!   artefact takes it, as Artifact Hunt's take; the Drop key lets it go over the ground.
//! - **The carrier** keeps his weapons, his speed and his sprint; he wears Artifact Hunt's glow
//!   (drawn by each game for itself), and his dot is on everyone's minimap.
//! - **The hud**: the held times, the lying artefacts with their returns and the carriers
//!   (`catch_battery_update`, `catch_battery_held`), the take's prompt, the start and end
//!   messages. The lying artefacts' models and idle particles, drawn each frame from the rule.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use catch_battery_rule::{
    Action, Artefact, Event, MAX_ARTEFACTS, MAX_SPAWNERS, PLACES, Params, Place, Play, Position, REACH, RawItem,
    RawParams, Rule, Tick, Time, View, along,
};

use crate::vostok::artefact_hunt::{self as hunt, ArtefactScene, HuntWorld, RuleCore, RuleQuery, RuleReader, RuleWriter};
use crate::vostok::catch_battery::{self as native, CatchWorld, Cook, CookResults, CtbCook, CtbRule, CtbTickRule, RuleKey};
use crate::vostok::config::ConfigTable;
use crate::vostok::log::{self, Piece};
use crate::vostok::resources::{self, Arrived, ArrivedAssets, QueryResults, QueryTag};
use crate::vostok::statistics::ScoreEvent;
use crate::vostok::world::{GameWorld, Player, WorldKey};
use crate::vostok::{
    CatchBatteryOnBringToBaseExit, CatchBatteryOnContainersExit, CatchBatteryOnEnemyExit, CatchBatteryOnSpawnersExit,
    CatchBatteryOnStatisticsExit, Context, Flow, GameCell, GameWorldUi, Lock, MatchClock, NoExit, OrigCtbCookCreate,
    OrigCtbCookSize, OrigGatherRuleDeserialize, OrigGatherRuleMatchReady, OrigGatherRuleSelectSpawners,
    OrigGatherRuleSerialize, OrigGatherRuleSetCore, Thread,
};

/// A resource path of the config, kept as a C string (the config may go before a query is
/// asked).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Text([u8; TEXT]);

/// The longest path kept, its zero too.
const TEXT: usize = 128;

impl Text {
    fn of(text: &CStr) -> Option<Text> {
        let bytes = text.to_bytes_with_nul();
        let mut out = [0; TEXT];
        out.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(Text(out))
    }
    fn get(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.0).unwrap_or(c"")
    }
}

/// The artefact's assets, Artifact Hunt's (`mode.catch_battery.item`, the artefact-hunt pack's
/// paths): its model and idle particle, the carrier's glow on his body and in his own first-person
/// view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Item {
    model: Text,
    idle: Text,
    glow: Text,
    glow_first_person: Text,
}

/// The match's rule: one at a time (the cook's last), its world once slot 11 gave it; forgotten
/// when its scene is left (a later match's core can take the same address).
#[derive(Clone, Copy)]
struct Catch {
    rule: RuleKey,
    world: Option<WorldKey>,
    params: Params,
    item: Item,
    seed: u32,
    state: Rule,
}

static COOK: Cook = Cook::new();
static CATCH: Lock<Option<Catch>> = Lock::new(None);

/// The state of the rule `rule`'s slot is called for: its own, none for any other object.
fn with_rule<R>(rule: &CtbRule<'_>, f: impl FnOnce(&mut Catch) -> R) -> Option<R> {
    let key = rule.key();
    CATCH.with(rule.thread(), |catch| catch.as_mut().filter(|catch| catch.rule == key).map(f))
}

/// The limits of the match being played, for patch 87's check of a world
/// (srp_validate::world::Context::catch_the_battery).
pub fn limits(thread: &Thread) -> Option<catch_battery_rule::Limits> {
    playing(thread).map(|(_, catch)| catch.params.limits())
}

/// The state of the rule playing in the match being played.
fn playing(thread: &Thread) -> Option<(CatchWorld<'_>, Catch)> {
    let world = CatchWorld::of_match(thread)?;
    let catch = CATCH.with(thread, |catch| *catch).filter(|catch| catch.world == Some(world.key()))?;
    Some((world, catch))
}

/// The rule playing in the world a player is in, with that world.
fn of_player<'t>(player: &Player<'t>) -> Option<(HuntWorld<'t>, Catch)> {
    let world = HuntWorld::of_player(player)?;
    let key = world.key();
    let catch = CATCH.with(player.thread(), |catch| *catch).filter(|catch| catch.world == Some(key))?;
    Some((world, catch))
}

// ---- the cook ----------------------------------------------------------------

fn refused(key: &'static str) -> ! {
    log::line(&[Piece::Text("catch_battery: the mode config's "), Piece::Text(key),
                Piece::Text(" is no value the rule plays with; the match cannot be played")]);
    panic!("catch_battery: mode config key {key}")
}

fn table<'t>(table: &ConfigTable<'t>, key: &'static CStr) -> Result<ConfigTable<'t>, &'static str> {
    table.required(key).and_then(|value| value.table()).map_err(|_| key.to_str().unwrap_or("?"))
}

/// The mode config: `mode.parameters`, `mode.catch_battery.item` and `.spawners[] {position}`.
fn read_config(root: &ConfigTable<'_>) -> Result<(Params, Item), &'static str> {
    let mode = table(root, c"mode")?;
    let parameters = table(&mode, c"parameters")?;
    let int = |key: &'static CStr| {
        parameters.required(key).and_then(|value| value.integer()).map_err(|_| key.to_str().unwrap_or("?"))
    };
    let given = RawParams {
        seconds_to_win: int(c"seconds_to_win")?,
        victory_items_count: int(c"victory_items_count")?,
        players_per_battery: int(c"players_per_battery")?,
        return_after_s: int(c"return_after_s")?,
    };
    let catch = table(&mode, c"catch_battery")?;
    let item = table(&catch, c"item")?;
    let number = |key: &'static CStr| {
        item.required(key).and_then(|value| value.number()).map_err(|_| key.to_str().unwrap_or("?"))
    };
    let text = |key: &'static CStr| {
        item.required(key).ok().and_then(|value| value.text().ok()).and_then(Text::of).ok_or(key.to_str().unwrap_or("?"))
    };
    let numbers = RawItem { usable_radius: number(c"usable_radius")?, drop_lift: number(c"drop_lift")? };
    let assets = Item {
        model: text(c"model")?,
        idle: text(c"particle_idle")?,
        glow: text(c"carrier_particle")?,
        glow_first_person: text(c"carrier_particle_fp")?,
    };
    const SPAWNERS: &str = "catch_battery.spawners";
    let listed = catch.required(c"spawners").and_then(|value| value.entries()).map_err(|_| SPAWNERS)?;
    if listed.len() > MAX_SPAWNERS {
        return Err(SPAWNERS);
    }
    let mut spawners = [[0.0f32; 3]; MAX_SPAWNERS];
    for (out, entry) in spawners.iter_mut().zip(listed.iter()) {
        let entry = entry.and_then(|value| value.table()).map_err(|_| SPAWNERS)?;
        *out = entry.required(c"position").and_then(|value| value.vector()).map_err(|_| SPAWNERS)?;
    }
    let params = Params::new(given, numbers, &spawners[..listed.len()])
        .map_err(|_| "parameters, catch_battery.item's numbers or catch_battery.spawners")?;
    Ok((params, assets))
}

/// game::query_base_resources' start: the cook registered.
pub fn on_register(ctx: &mut Context<'_>) -> Flow<NoExit> {
    // A taken class leaves the mode unloaded (its rule cannot be made).
    COOK.register(ctx, crate::vostok::catch_battery_cook_vtable_handle());
    Flow::Continue
}

/// The cook's create (slot 9, from the gather cook's results): our rule, its config read; a
/// config the rule cannot play stops the game.
pub fn on_cook_create(_: &OrigCtbCookCreate, cook: &mut CtbCook<'_>, query: &RuleQuery<'_>) -> u32 {
    // Arms Race (patch 279) shares the class: its match is handed over, decided at the options' read.
    if let crate::arms_race::Rule482::ArmsRace(ladder) = crate::arms_race::rule_482(cook.thread()) {
        return crate::arms_race::on_cook_create(cook, query, ladder);
    }
    let Some(root) = query.config() else { refused("mode (no config)") };
    let (params, item) = read_config(&root).unwrap_or_else(|key| refused(key));
    let Some(rule) = cook.make_rule(crate::vostok::catch_battery_rule_vtable_handle(), query) else { return 0 };
    let seed = query.seed().unwrap_or(0);
    CATCH.with(cook.thread(), |catch| *catch = Some(Catch { rule, world: None, params, item, seed, state: Rule::NEW }));
    TOLD.set(cook.thread(), Told::NEW);
    rule.address()
}

/// Slot 10: the rule's size.
pub fn on_cook_size(_: &OrigCtbCookSize, _: &mut CtbCook<'_>) -> u32 {
    native::RULE_SIZE
}

/// The gather cook's results before the project's spawners: ours has none.
pub fn on_spawners(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnSpawnersExit> {
    match CookResults::at_spawners(ctx, &COOK) {
        Some(_) => Flow::Exit(CatchBatteryOnSpawnersExit::Skipped),
        None => Flow::Continue,
    }
}

/// The gather cook's results after the batteries, before the project's containers: ours has
/// none; its query is finished here, as the containers' callback finishes the game's.
pub fn on_containers(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnContainersExit> {
    match CookResults::at_containers(ctx, &COOK) {
        Some(results) => {
            results.finish();
            Flow::Exit(CatchBatteryOnContainersExit::Finished)
        }
        None => Flow::Continue,
    }
}

// ---- the rule's slots --------------------------------------------------------

/// Slot 11: the cook's batteries registered (the native, ids in the core's registry: they stay
/// out of the world), then our tick.
pub fn on_set_core(orig: &OrigGatherRuleSetCore, rule: &mut CtbRule<'_>, core: &RuleCore<'_>) {
    orig.call(rule, core);
    rule.add_tick(crate::vostok::catch_battery_on_tick_entry());
    if let crate::arms_race::Rule482::ArmsRace(_) = crate::arms_race::rule_482(rule.thread()) {
        crate::arms_race::on_set_core(rule, core);
        return;
    }
    let world = core.catch_world(rule.thread()).map(|world| world.key());
    with_rule(rule, |catch| catch.world = world);
}

/// Slot 13: no battery into the world, ever.
pub fn on_match_ready(_: &OrigGatherRuleMatchReady, _: &mut CtbRule<'_>, _: u32) {}

/// Slot 20: no spawners to choose.
pub fn on_select_spawners(_: &OrigGatherRuleSelectSpawners, _: &mut CtbRule<'_>, _: u32) {}

/// Slot 15: the state's fields, then its size.
pub fn on_serialize(_: &OrigGatherRuleSerialize, rule: &mut CtbRule<'_>, writer: &RuleWriter<'_>) {
    if let crate::arms_race::Rule482::ArmsRace(_) = crate::arms_race::rule_482(rule.thread()) {
        return crate::arms_race::on_serialize(rule, writer);
    }
    let Some(state) = with_rule(rule, |catch| catch.state) else { return };
    let start = writer.written();
    let mut line = 0;
    state.fields(&mut |field| {
        native::write_field(writer, field, line);
        line += 1;
    });
    let size = match (start, writer.written()) {
        (Some(start), Some(end)) => u16::try_from(end.wrapping_sub(start)).unwrap_or(u16::MAX),
        _ => 0,
    };
    native::write_field(writer, Rule::size_field(size), line);
}

/// Slot 16: the state read back, then its size, which must be the bytes read. A state the rule
/// cannot read stops the game (patch 87 refuses such a world before).
pub fn on_deserialize(_: &OrigGatherRuleDeserialize, rule: &mut CtbRule<'_>, reader: &RuleReader<'_>, _: u32) {
    if let crate::arms_race::Rule482::ArmsRace(_) = crate::arms_race::rule_482(rule.thread()) {
        return crate::arms_race::on_deserialize(rule, reader);
    }
    let Some(limits) = with_rule(rule, |catch| catch.params.limits()) else { return };
    let start = reader.position();
    let Some(state) = reader.take(|bytes| Rule::read_head(limits, bytes).ok()) else {
        log::line(&[Piece::Text("catch_battery: a world's rule state the rule cannot read")]);
        panic!("catch_battery: a world's rule state the rule cannot read");
    };
    let size = reader.take(|bytes| bytes.first_chunk::<2>().map(|size| (u16::from_le_bytes(*size), 2)));
    let read = match (start, reader.position()) {
        (Some(start), Some(end)) => end.checked_sub(start + 2),
        _ => None,
    };
    if size.map(usize::from) != read {
        log::line(&[Piece::Text("catch_battery: a world's rule state of another size than it says")]);
        panic!("catch_battery: a world's rule state of another size than it says");
    }
    with_rule(rule, |catch| catch.state = state);
}

// ---- the tick ----------------------------------------------------------------

fn position(at: [f32; 3]) -> Option<Position> {
    Position::from_metres(at)
}

/// Where `place` lets go of an artefact: the ground under him (patch 78's ray), else his feet.
fn ground_of(world: &HuntWorld<'_>, place: u8) -> Option<Position> {
    let at = world.ground_under(place).or_else(|| Some(world.body(place)?.feet))?;
    position(at)
}

/// The world at a step as the rule reads it: the living places' feet; where each carrier who is
/// in the match and not alive or not in the world lies.
fn tick_of(world: &CatchWorld<'_>, catch: &Catch, dt: u32, now: u32) -> Tick {
    let play = match world.clock(now) {
        Some(MatchClock::Playing { .. }) => Play::Playing,
        Some(MatchClock::Finished) => Play::TimeOut,
        Some(MatchClock::Pregame) | None => Play::Before,
    };
    let players = world.players();
    let mut living = [None; PLACES];
    let mut fallen = [None; PLACES];
    for place in 0..PLACES as u8 {
        let Some(body) = players.body(place) else { continue };
        if body.alive && body.inserted {
            living[usize::from(place)] = position(body.feet);
        }
    }
    for by in catch.state.carriers() {
        if living[by.index()].is_none() && players.body(by.get()).is_some() {
            fallen[by.index()] = ground_of(&players, by.get());
        }
    }
    Tick { now: Time::from_ms(now), dt, play, players: world.players_in(), seed: catch.seed, living, fallen }
}

/// The tick (the delegate's function): one step of the rule and its score events.
pub fn on_tick(rule: &CtbTickRule<'_>, dt: u32, time: u32, _step: u32) {
    let Some(rule) = rule.rule() else { return };
    let Some(world) = rule.world() else { return };
    with_rule(&rule, |catch| {
        let tick = tick_of(&world, catch, dt, time);
        for action in catch.state.step(&catch.params, Event::Tick(tick)).iter() {
            if let Action::Score { place, marks } = action {
                world.players().count(place, ScoreEvent::PUT_VICTORY_ITEM_IN_CONTAINER, u16::from(marks));
            }
        }
    });
}

// ---- the input ---------------------------------------------------------------

/// What an input is to the rule (asked by patch 78's `carry.input`, after Artifact Hunt).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A take: the use key's press is the rule's.
    Used,
    /// The game's (and patch 78's, 85's).
    Game,
}

/// The view's level hit along it within the reach, measured along it.
fn level_along(player: &Player<'_>, view: &View) -> Option<f32> {
    let hit = player.physics_world()?.ray_test(view.eye, view.forward, REACH, 0x24, 2)?;
    Some(along(view, hit.point))
}

/// The lying artefact `player`'s view takes now: the nearest along the view of those it reaches.
fn in_view(catch: &Catch, player: &Player<'_>) -> Option<u8> {
    let (eye, forward) = player.carry_eye();
    let view = View { eye, forward };
    let near = |at: [f32; 3]| {
        let d = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= (REACH + 1.0) * (REACH + 1.0)
    };
    let mut level = None;
    let mut best: Option<(u8, f32)> = None;
    for (number, artefact) in catch.state.artefacts().iter().enumerate() {
        let Artefact::Lying { at, .. } = *artefact else { continue };
        if !near(at.metres()) {
            continue;
        }
        // The level's ray once, and only near an artefact.
        let hit = *level.get_or_insert_with(|| level_along(player, &view));
        let distance = along(&view, at.metres());
        if catch.params.takes(&view, at, hit) && best.is_none_or(|(_, nearest)| distance < nearest) {
            best = Some((number as u8, distance));
        }
    }
    best.map(|(number, _)| number)
}

/// A player's input at its time `now`: `use_pressed` and `drop_pressed` its edges (the mask as sent
/// against the last). Use with the view on a lying artefact takes it; Drop lets the carried one
/// go over the ground under him (the input goes on: the game's own reader of the Drop bit needs a
/// carried battery, none in this mode).
pub fn input(player: &Player<'_>, now: u32, use_pressed: bool, drop_pressed: bool) -> Input {
    if !use_pressed && !drop_pressed {
        return Input::Game;
    }
    let Some((world, _)) = of_player(player) else { return Input::Game };
    let key = world.key();
    let decided = CATCH.with(player.thread(), |catch| {
        let catch = catch.as_mut().filter(|catch| catch.world == Some(key))?;
        let place = Place::new(player.hunt_place())?;
        if !player.alive() || !player.inserted() {
            return Some(Input::Game);
        }
        let now = Time::from_ms(now);
        if drop_pressed && catch.state.carried_by(place).is_some() {
            let ground = ground_of(&world, place.get())?;
            catch.state.step(&catch.params, Event::Drop { place, ground, now });
        }
        if !use_pressed || catch.state.carried_by(place).is_some() {
            return Some(Input::Game);
        }
        let artefact = in_view(catch, player)?;
        let taken = catch.state.step(&catch.params, Event::Take { place, artefact });
        Some(if taken.iter().next().is_some() { Input::Used } else { Input::Game })
    });
    decided.unwrap_or(Input::Game)
}

/// Whether Use by `player` would take an artefact now (the prompt): patch 78's and 85's prompts
/// give way to it.
pub fn offers(player: &Player<'_>) -> bool {
    let Some((_, catch)) = of_player(player) else { return false };
    let Some(place) = Place::new(player.hunt_place()) else { return false };
    player.alive() && player.inserted() && catch.state.carried_by(place).is_none() && in_view(&catch, player).is_some()
}

// ---- the statistics, the minimap ----------------------------------------------

/// shared_statistics::on_victory_item_event: with no battery rule (this mode's statistics keep
/// no battery records) a battery's event is not counted; the game's event manager would read the
/// rule it has not. (No battery of this mode comes into the world: kept as a guard.)
pub fn on_statistics(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnStatisticsExit> {
    if native::statistics_without_batteries(ctx) {
        Flow::Exit(CatchBatteryOnStatisticsExit::Quiet)
    } else {
        Flow::Continue
    }
}

/// on_victory_item_put_take at the viewer's own take: the battery modes' "bring the battery to
/// your base" is not shown in this mode (kept as a guard: no battery is taken here).
pub fn on_bring_to_base(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnBringToBaseExit> {
    match playing(ctx.thread()) {
        Some(_) => Flow::Exit(CatchBatteryOnBringToBaseExit::Quiet),
        None => Flow::Continue,
    }
}

/// update_minimap_players at an enemy: an artefact's carrier is on everyone's minimap (the movie
/// marks his dot from the update's carriers).
pub fn on_enemy(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnEnemyExit> {
    let Some((_, catch)) = playing(ctx.thread()) else { return Flow::Continue };
    match hunt::minimap_enemy(ctx).and_then(|player| Place::new(player.hunt_place())) {
        Some(place) if catch.state.carried_by(place).is_some() => Flow::Exit(CatchBatteryOnEnemyExit::Shown),
        _ => Flow::Continue,
    }
}

// ---- the hud -------------------------------------------------------------------

/// What the hud movie was last told, and which movie; where the match is for the end's message.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Told {
    /// The movie and the update as it shows it ([`shown`]), the frames since.
    update: Option<(usize, [f64; UPDATE])>,
    frames: u32,
    held: Option<(usize, [u32; PLACES])>,
    prompt: Option<(usize, bool)>,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Not seen in play yet.
    Before,
    Playing,
    /// Over, and its message shown.
    Ended,
}

impl Told {
    const NEW: Told = Told { update: None, frames: 0, held: None, prompt: None, phase: Phase::Before };
}

/// own, top, target, count, a return's whole ms; then x, y and the ms to its return of each lying
/// artefact; then the carried artefacts' count and their carriers' places ("HUD calls").
const HEAD: usize = 5;
const CARRIED: usize = HEAD + 3 * MAX_ARTEFACTS;
const UPDATE: usize = CARRIED + 1 + MAX_ARTEFACTS;
/// The movie gets the update at most this often unchanged (Artifact Hunt's): it counts the
/// returns down between.
const RESEND_FRAMES: u32 = 60;
static TOLD: GameCell<Told> = GameCell::new(Told::NEW);
/// The hud's messages stay this long, as the game's welcome (0x23B35B).
const MESSAGE_MS: u32 = 6000;

/// The update's numbers ("HUD calls"): the viewed place's held seconds, the most, the target;
/// the lying artefacts with the ms left to their returns (while `returns`); the carriers.
fn update_values(catch: &Catch, viewed: Option<usize>, now: Time, returns: bool) -> [f64; UPDATE] {
    let state = &catch.state;
    let mut update = [0f64; UPDATE];
    update[0] = f64::from(viewed.map_or(0, |place| state.held(place).seconds()));
    update[1] = f64::from(state.top().seconds());
    update[2] = f64::from(catch.params.limits().target().seconds());
    update[4] = if returns { f64::from(catch.params.return_after_ms()) } else { 0.0 };
    let (mut lying, mut carried) = (0, 0);
    for (number, artefact) in state.artefacts().iter().enumerate() {
        match *artefact {
            Artefact::Lying { at, .. } => {
                let [x, _, z] = at.metres();
                let slot = HEAD + 3 * lying;
                update[slot] = f64::from(x);
                update[slot + 1] = f64::from(-z);
                if returns {
                    update[slot + 2] = f64::from(state.return_left(&catch.params, number as u8, now).unwrap_or(0));
                }
                lying += 1;
            }
            Artefact::Carried { by } => {
                update[CARRIED + 1 + carried] = f64::from(by.get());
                carried += 1;
            }
        }
    }
    update[3] = lying as f64;
    update[CARRIED] = carried as f64;
    update
}

/// update_player_icons' start, every frame of a match, after the rules: the movie told the held
/// times, the lying artefacts with their returns and the carriers when they changed (and every
/// [`RESEND_FRAMES`] frames), the take's prompt, and the match's end its message.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((world, catch)) = playing(thread) else { return Flow::Continue };
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.hud_movie() else { return Flow::Continue };
    let mut told = TOLD.get(thread);
    let state = catch.state;
    let viewed = ui.viewed_place().map(|place| usize::from(place.get())).filter(|&place| place < PLACES);
    // A lying artefact returns while the rule steps: in play, nobody at the goal.
    let now = world.players().now();
    let returns = matches!(world.clock(now), Some(MatchClock::Playing { .. })) && !state.reached(catch.params.limits());
    let update = update_values(&catch, viewed, Time::from_ms(now), returns);
    told.frames = told.frames.saturating_add(1);
    let seen = Some((movie.id(), shown(&update)));
    if (told.update != seen || told.frames >= RESEND_FRAMES) && movie.invoke_numbers(c"root.catch_battery_update", &update) {
        told.update = seen;
        told.frames = 0;
    }
    let held: [u32; PLACES] = core::array::from_fn(|place| state.held(place).seconds());
    if told.held != Some((movie.id(), held)) && movie.invoke_uints(c"root.catch_battery_held", &held) {
        told.held = Some((movie.id(), held));
    }
    // The take's prompt, as Artifact Hunt's: the movie formats the key with the Use key.
    let offered = viewed.and_then(|place| world.players().player(place as u8)).is_some_and(|player| offers(&player));
    if told.prompt != Some((movie.id(), offered)) {
        let key = if offered { c"st_pickup_item" } else { c"" };
        if movie.invoke_text(c"root.show_artefact_offer", key) {
            told.prompt = Some((movie.id(), offered));
            crate::artefact_carry::forget_offer(thread);
        }
    }
    let over = match ui.clock() {
        Some(MatchClock::Pregame) | None => None,
        Some(MatchClock::Playing { .. }) => Some(state.reached(catch.params.limits())),
        Some(MatchClock::Finished) => Some(true),
    };
    match (told.phase, over) {
        (_, None) => {}
        (Phase::Before, Some(false)) => told.phase = Phase::Playing,
        (Phase::Playing, Some(true)) => {
            let won = viewed.is_some_and(|place| state.winners() & 1 << place != 0);
            let key = if won { c"st_finish_match_mode_19_winner_message" } else { c"st_finish_match_mode_19_loser_message" };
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

/// The update as the movie shows it: each return's ms as the whole seconds its countdown shows,
/// rounded up (the ms between are the movie's own).
fn shown(update: &[f64; UPDATE]) -> [f64; UPDATE] {
    let mut shown = *update;
    for artefact in 0..MAX_ARTEFACTS {
        let left = &mut shown[HEAD + 3 * artefact + 2];
        *left = f64::from((*left as u32).div_ceil(1000));
    }
    shown
}

/// initialize_match's start: the movie is told everything again.
pub fn on_initialize_match(ctx: &mut Context<'_>) -> Flow<NoExit> {
    TOLD.update(ctx.thread(), |told| Told { update: None, held: None, prompt: None, ..told });
    Flow::Continue
}

/// `seconds` as the timer shows a time, m:ss, into `out`.
fn clock_text(seconds: u32, out: &mut [u8; 8]) -> &[u8] {
    let (minutes, seconds) = (seconds / 60, seconds % 60);
    let mut len = 0;
    let mut digits = [0u8; 4];
    let mut first = digits.len();
    let mut rest = minutes;
    loop {
        first -= 1;
        digits[first] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 || first == 0 {
            break;
        }
    }
    for &digit in &digits[first..] {
        out[len] = digit;
        len += 1;
    }
    for byte in [b':', b'0' + (seconds / 10) as u8, b'0' + (seconds % 10) as u8] {
        out[len] = byte;
        len += 1;
    }
    &out[..len]
}

/// Where a text has the target.
const NUMBER: &[u8] = b"%1$s";

/// `text` with each [`NUMBER`] replaced by `with`, cut to fit `out`.
fn with_text<'o>(text: &[u8], with: &[u8], out: &'o mut [u8; 0x200]) -> &'o CStr {
    let room = out.len() - 1;
    let (mut at, mut len) = (0, 0);
    while at < text.len() && text[at] != 0 {
        let piece: &[u8] = if text[at..].starts_with(NUMBER) {
            at += NUMBER.len();
            with
        } else {
            at += 1;
            &text[at - 1..at]
        };
        if len + piece.len() > room {
            break;
        }
        out[len..len + piece.len()].copy_from_slice(piece);
        len += piece.len();
    }
    out[len] = 0;
    CStr::from_bytes_until_nul(out).unwrap_or(c"")
}

/// update_ui's mark of the welcome message, once a world as its countdown ends: the mode's start
/// line with the target.
pub fn on_welcome(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some((_, catch)) = playing(ctx.thread()) else { return Flow::Continue };
    let Some(ui) = GameWorldUi::at_welcome(ctx) else { return Flow::Continue };
    let (mut translated, mut text, mut clock) = ([0; 0x200], [0; 0x200], [0; 8]);
    let welcome = ui.translate(c"st_start_match_welcome_message_19", &mut translated);
    let target = clock_text(catch.params.limits().target().seconds(), &mut clock);
    let welcome = with_text(welcome.to_bytes(), target, &mut text);
    if let Some(movie) = ui.hud_movie() {
        movie.show_message(welcome, MESSAGE_MS);
    }
    Flow::Continue
}

// ---- the artefacts in the world, the glow --------------------------------------

/// The assets, one set an artefact (a scene shows a model or a particle system once), asked one
/// query after the other at the first frame of a match of this mode, kept for the process: each
/// query is the model, its idle particle and the carrier's glow on the body; the first also the
/// glow of his own first-person view.
#[derive(Clone, Copy)]
enum Assets {
    Unasked,
    /// The sets that came, in order, the next asked.
    Asking([Option<ArrivedAssets>; MAX_ARTEFACTS]),
    Ready([ArrivedAssets; MAX_ARTEFACTS]),
    /// A query failed (the pack lacks it): nothing of it this session.
    Missing,
}

static ASSETS: GameCell<Assets> = GameCell::new(Assets::Unasked);

/// A set's particles, in its query's order.
const IDLE: usize = 0;
const GLOW: usize = 1;
const GLOW_FIRST_PERSON: usize = 2;

fn ask_set(thread: &Thread, item: &Item, first: bool) {
    let paths = [item.idle.get(), item.glow.get(), item.glow_first_person.get()];
    let count = if first { 3 } else { 2 };
    resources::query_assets(thread, item.model.get(), &paths[..count], crate::vostok::catch_battery_on_loaded_entry());
}

/// The patch's queries came back (on the game's thread), in the order they were asked.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    let Arrived::Assets(set) = results.arrived(tag) else { return };
    let Assets::Asking(mut sets) = ASSETS.get(thread) else { return };
    if set.model.is_none() || set.particles[IDLE].is_none() {
        log::line(&[Piece::Text("catch_battery: the artefact's model or its particle did not load")]);
        ASSETS.set(thread, Assets::Missing);
        return;
    }
    let Some(slot) = sets.iter_mut().find(|slot| slot.is_none()) else { return };
    *slot = Some(set);
    let next = match sets {
        [Some(a), Some(b), Some(c)] => Assets::Ready([a, b, c]),
        _ => {
            if let Some((_, catch)) = playing(thread) {
                ask_set(thread, &catch.item, false);
            }
            Assets::Asking(sets)
        }
    };
    ASSETS.set(thread, next);
}

/// The carrier's glow as this game draws it, for each artefact: on whose body, or in the own
/// first-person view of this game's player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glow {
    Off,
    On { place: Place, first_person: bool },
}

/// What the scene shows of each artefact: where its model and idle particle are (lying), and its
/// carrier's glow, for the rule it is shown for.
#[derive(Clone, Copy, PartialEq)]
struct WorldView {
    rule: Option<RuleKey>,
    lying: [Option<[f32; 3]>; MAX_ARTEFACTS],
    glow: [Glow; MAX_ARTEFACTS],
}

impl WorldView {
    const NEW: WorldView = WorldView { rule: None, lying: [None; MAX_ARTEFACTS], glow: [Glow::Off; MAX_ARTEFACTS] };
}

static VIEW: GameCell<WorldView> = GameCell::new(WorldView::NEW);

/// The glow's particle of artefact `number`'s set: the body's, or the first set's first-person
/// one (one player of a game carries at most one artefact).
fn glow_particle(sets: &[ArrivedAssets; MAX_ARTEFACTS], number: usize, first_person: bool)
                 -> Option<resources::KeptParticle> {
    if first_person { sets[0].particles[GLOW_FIRST_PERSON] } else { sets[number].particles[GLOW] }
}

/// game_world::tick after the simulation's move: the lying artefacts' models and particles and the
/// carriers' glows reconciled with the rule's state, each frame (never in the simulation: Artifact
/// Hunt's glow put into the world desynced its carrier, 2026-11-21).
pub fn on_after_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(game_world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let Some((world, catch)) = playing(thread) else { return Flow::Continue };
    let sets = match ASSETS.get(thread) {
        Assets::Unasked => {
            ask_set(thread, &catch.item, true);
            ASSETS.set(thread, Assets::Asking([None; MAX_ARTEFACTS]));
            return Flow::Continue;
        }
        Assets::Ready(sets) => sets,
        Assets::Asking(_) | Assets::Missing => return Flow::Continue,
    };
    let Some(scene) = ArtefactScene::of(&game_world, thread) else { return Flow::Continue };
    let mut view = VIEW.get(thread);
    if view.rule != Some(catch.rule) {
        clear(&scene, &sets, view);
        view = WorldView { rule: Some(catch.rule), ..WorldView::NEW };
    }
    let local = game_world.network_client().and_then(|client| client.local_place());
    let players = world.players();
    let mut target = WorldView { rule: view.rule, ..WorldView::NEW };
    for (number, artefact) in catch.state.artefacts().iter().enumerate() {
        match *artefact {
            Artefact::Lying { at, .. } => target.lying[number] = Some(at.metres()),
            Artefact::Carried { by } if players.body(by.get()).is_some_and(|body| body.alive) => {
                target.glow[number] = Glow::On { place: by, first_person: local == Some(by.get()) };
            }
            Artefact::Carried { .. } => {}
        }
    }
    // What goes out first, then what comes in (a first-person glow may pass from one artefact to
    // another in a frame).
    for (number, set) in sets.iter().enumerate() {
        if view.lying[number] != target.lying[number] && view.lying[number].is_some() {
            if let Some(model) = set.model {
                scene.hide(model);
            }
            if let Some(idle) = set.particles[IDLE] {
                scene.stop(idle);
            }
        }
        if view.glow[number] != target.glow[number]
            && let Glow::On { first_person, .. } = view.glow[number]
            && let Some(particle) = glow_particle(&sets, number, first_person)
        {
            scene.stop(particle);
        }
    }
    for (number, set) in sets.iter().enumerate() {
        if view.lying[number] != target.lying[number] && let Some(at) = target.lying[number] {
            if let Some(model) = set.model {
                scene.show(model, at);
            }
            if let Some(idle) = set.particles[IDLE] {
                scene.play(idle, at);
            }
        }
        let Glow::On { place, first_person } = target.glow[number] else { continue };
        let Some(particle) = glow_particle(&sets, number, first_person) else { continue };
        let Some(player) = players.player(place.get()) else { continue };
        let (body, eye) = hunt::transforms(&player);
        let at = if first_person { eye } else { body };
        if view.glow[number] == target.glow[number] {
            scene.move_to(particle, &at);
        } else {
            scene.play_at(particle, &at);
        }
    }
    VIEW.set(thread, target);
    Flow::Continue
}

/// Everything of the view out of the scene.
fn clear(scene: &ArtefactScene<'_>, sets: &[ArrivedAssets; MAX_ARTEFACTS], view: WorldView) {
    for (number, set) in sets.iter().enumerate() {
        if view.lying[number].is_some() {
            if let Some(model) = set.model {
                scene.hide(model);
            }
            if let Some(idle) = set.particles[IDLE] {
                scene.stop(idle);
            }
        }
        if let Glow::On { first_person, .. } = view.glow[number]
            && let Some(particle) = glow_particle(sets, number, first_person)
        {
            scene.stop(particle);
        }
    }
}

/// The match's scene left: its rule forgotten, nothing of ours in the scene.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    CATCH.with(thread, |catch| *catch = None);
    TOLD.set(thread, Told::NEW);
    let view = VIEW.get(thread);
    if view.rule.is_some()
        && let Assets::Ready(sets) = ASSETS.get(thread)
        && let Some(world) = GameWorld::at_deactivate(ctx)
        && let Some(scene) = ArtefactScene::of(&world, thread)
    {
        clear(&scene, &sets, view);
    }
    VIEW.set(thread, WorldView::NEW);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_reads_as_the_timer_shows_it() {
        let mut out = [0; 8];
        assert_eq!(clock_text(120, &mut out), b"2:00");
        assert_eq!(clock_text(75, &mut out), b"1:15");
        let mut text = [0; 0x200];
        assert_eq!(with_text(b"Hold an artifact for %1$s to win", b"2:00", &mut text), c"Hold an artifact for 2:00 to win");
    }

    #[test]
    fn the_update_has_18_values_in_the_contracts_order() {
        let given = RawParams { seconds_to_win: 120, victory_items_count: 3, players_per_battery: 6, return_after_s: 60 };
        let places = [[0.0, 0.0, 0.0], [100.0, 0.0, 50.0], [0.0, 0.0, 100.0]];
        let params = Params::new(given, RawItem { usable_radius: 0.3, drop_lift: 0.13 }, &places).unwrap();
        let none = Text::of(c"").unwrap();
        let mut catch = Catch {
            rule: RuleKey::for_tests(1),
            world: None,
            params,
            item: Item { model: none, idle: none, glow: none, glow_first_person: none },
            seed: 1,
            state: Rule::NEW,
        };
        let living = [None; PLACES];
        let tick = Tick { now: Time::from_ms(0), dt: 50, play: Play::Playing, players: 13, seed: 1, living, fallen: [None; PLACES] };
        catch.state.step(&params, Event::Tick(tick));
        catch.state.step(&params, Event::Take { place: Place::new(7).unwrap(), artefact: 1 });
        let values = update_values(&catch, Some(7), Time::from_ms(10_000), true);
        assert_eq!(values.len(), 18);
        assert_eq!(values[2], 120.0);
        assert_eq!((values[3], values[4]), (2.0, 60_000.0), "two lie, a whole return a minute");
        assert_eq!((values[7], values[10]), (50_000.0, 50_000.0));
        assert_eq!(values[11..14], [0.0; 3], "no third lying");
        assert_eq!(values[14..18], [1.0, 7.0, 0.0, 0.0], "one carried, by place 7");
    }
}

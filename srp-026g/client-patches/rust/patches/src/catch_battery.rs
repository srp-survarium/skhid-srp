//! Patch 270: Catch the Battery, mode 19 (docs/notes/catch-the-battery.md,
//! "The exe"). Each player his own side (patch 142's, by the options' entry
//! `{10, 1, 1}`); the batteries the game's own, made by the gather cook's
//! query and owned by a rule of class 482 (a native gather rule object with
//! our vtable, type 7: nothing of the game looks for it); its state
//! (`catch_battery_rule`) in the world after the spawn history.
//!
//! - **The cook**: a copy of the client gather cook's vtable, create and size
//!   ours; its translate asks the project and `victory_items_count`
//!   batteries, its results take them; at the two places they read the
//!   project (the spawners, the containers) our cook's skip it and finish the
//!   query there.
//! - **The rule**: slot 11 the native registration of the batteries, then our
//!   tick; slot 13 nothing (no battery before the start); slot 20 nothing (no
//!   spawners); slots 15 and 16 the state and the lying batteries' records.
//! - **The tick** (the world's second list, after the time rule's): the
//!   carriers' held time and its score events (event 20, one a 10 s), the
//!   batteries that come into play and the ones that return, at the map's
//!   battery search spawners (as their battery), else at Free for all's
//!   points.
//! - **The statistics**: with no battery rule they keep no battery records;
//!   a take, a drop or a spot reports to them, and is not counted.
//! - **The hud**: the held times, the lying batteries and their returns (`catch_battery_update`,
//!   `catch_battery_held`), the start and end messages; a carrier on the
//!   minimap for everyone; no "bring the battery to your base" at a take.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use catch_battery_rule::{
    Action, BatteryNow, Carriers, MAX_BATTERIES, MAX_SPAWNERS, PLACES, Params, Play, Point, RawParams, RawSpawner, Rule,
    Spawners, Tick, Time, choose,
};

use crate::vostok::artefact_hunt::{self as hunt, RuleCore, RuleQuery, RuleReader, RuleWriter};
use crate::vostok::catch_battery::{
    self as native, Battery, CatchWorld, Cook, CookResults, CtbCook, CtbRule, CtbTickRule, MAX_POINTS, RuleKey,
    SoloPoint,
};
use crate::vostok::config::ConfigTable;
use crate::vostok::log::{self, Piece};
use crate::vostok::statistics::ScoreEvent;
use crate::vostok::world::WorldKey;
use crate::vostok::{
    CatchBatteryOnBringToBaseExit, CatchBatteryOnContainersExit, CatchBatteryOnEnemyExit, CatchBatteryOnSpawnersExit, CatchBatteryOnStatisticsExit,
    Context, Flow, GameCell, GameWorldUi, Lock, MatchClock, NoExit, OrigCtbCookCreate, OrigCtbCookSize,
    OrigGatherRuleDeserialize, OrigGatherRuleMatchReady, OrigGatherRuleSelectSpawners, OrigGatherRuleSerialize,
    OrigGatherRuleSetCore, Thread,
};

/// The match's rule: one at a time (the cook's last), its world once slot
/// 11 gave it; forgotten when its scene is left (a later match's core can
/// take the same address).
#[derive(Clone, Copy)]
struct Catch {
    rule: RuleKey,
    world: Option<WorldKey>,
    params: Params,
    /// Where the batteries appear: the map's battery search spawners; none,
    /// Free for all's points.
    spawners: Option<Spawners>,
    seed: u32,
    state: Rule,
}

static COOK: Cook = Cook::new();
static CATCH: Lock<Option<Catch>> = Lock::new(None);

/// The state of the rule `rule`'s slot is called for: its own, none for any
/// other object.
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

// ---- the cook ----------------------------------------------------------------

fn refused(key: &'static str) -> ! {
    log::line(&[Piece::Text("catch_battery: the mode config's "), Piece::Text(key),
                Piece::Text(" is no value the rule plays with; the match cannot be played")]);
    panic!("catch_battery: mode config key {key}")
}

fn table<'t>(table: &ConfigTable<'t>, key: &'static CStr) -> Result<ConfigTable<'t>, &'static str> {
    table.required(key).and_then(|value| value.table()).map_err(|_| key.to_str().unwrap_or("?"))
}

/// `mode.parameters` as the rule plays with them.
fn read_config(root: &ConfigTable<'_>) -> Result<Params, &'static str> {
    let parameters = table(&table(root, c"mode")?, c"parameters")?;
    let int = |key: &'static CStr| {
        parameters.required(key).and_then(|value| value.integer()).map_err(|_| key.to_str().unwrap_or("?"))
    };
    let values = RawParams {
        seconds_to_win: int(c"seconds_to_win")?,
        victory_items_count: int(c"victory_items_count")?,
        players_per_battery: int(c"players_per_battery")?,
        return_after_s: int(c"return_after_s")?,
    };
    Params::new(values).map_err(|_| "parameters (seconds_to_win, victory_items_count, players_per_battery, return_after_s)")
}

/// `mode.catch_battery.spawners[] {position, rotation}` as the rule puts
/// batteries at them; none without `mode.catch_battery`.
fn read_spawners(root: &ConfigTable<'_>) -> Result<Option<Spawners>, &'static str> {
    const KEY: &str = "catch_battery.spawners";
    let mode = table(root, c"mode")?;
    let Some(catch) = mode.get(c"catch_battery").map_err(|_| "catch_battery")? else { return Ok(None) };
    let listed = catch.table().and_then(|catch| catch.required(c"spawners")?.entries()).map_err(|_| KEY)?;
    if listed.len() > MAX_SPAWNERS {
        return Err(KEY);
    }
    let mut given = [RawSpawner { position: [0.0; 3], rotation: [0.0; 3] }; MAX_SPAWNERS];
    for (out, entry) in given.iter_mut().zip(listed.iter()) {
        let entry = entry.and_then(|value| value.table()).map_err(|_| KEY)?;
        let vector = |key: &CStr| entry.required(key).and_then(|value| value.vector()).map_err(|_| KEY);
        *out = RawSpawner { position: vector(c"position")?, rotation: vector(c"rotation")? };
    }
    Spawners::parse(&given[..listed.len()]).map(Some).map_err(|_| KEY)
}

/// game::query_base_resources' start: the cook registered.
pub fn on_register(ctx: &mut Context<'_>) -> Flow<NoExit> {
    // A taken class leaves the mode unloaded (its rule cannot be made).
    COOK.register(ctx, crate::vostok::catch_battery_cook_vtable_handle());
    Flow::Continue
}

/// The cook's create (slot 9, from the gather cook's results): our rule, its
/// config read; a config the rule cannot play stops the game.
pub fn on_cook_create(_: &OrigCtbCookCreate, cook: &mut CtbCook<'_>, query: &RuleQuery<'_>) -> u32 {
    let Some(root) = query.config() else { refused("mode (no config)") };
    let params = read_config(&root).unwrap_or_else(|key| refused(key));
    let spawners = read_spawners(&root).unwrap_or_else(|key| refused(key));
    let Some(rule) = cook.make_rule(crate::vostok::catch_battery_rule_vtable_handle(), query) else { return 0 };
    let seed = query.seed().unwrap_or(0);
    CATCH.with(cook.thread(), |catch| *catch = Some(Catch { rule, world: None, params, spawners, seed, state: Rule::NEW }));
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

/// The gather cook's results after the batteries, before the project's
/// containers: ours has none; its query is finished here, as the containers'
/// callback finishes the game's.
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

/// Slot 11: the batteries registered (the native, ids in the core's
/// registry), then our tick.
pub fn on_set_core(orig: &OrigGatherRuleSetCore, rule: &mut CtbRule<'_>, core: &RuleCore<'_>) {
    orig.call(rule, core);
    rule.add_tick(crate::vostok::catch_battery_on_tick_entry());
    let world = core.catch_world(rule.thread()).map(|world| world.key());
    with_rule(rule, |catch| catch.world = world);
}

/// Slot 13: no battery in the world before the match's start.
pub fn on_match_ready(_: &OrigGatherRuleMatchReady, _: &mut CtbRule<'_>, _: u32) {}

/// Slot 20: no spawners to choose.
pub fn on_select_spawners(_: &OrigGatherRuleSelectSpawners, _: &mut CtbRule<'_>, _: u32) {}

/// The batteries that lie (in play, nobody's, in the world): bit i.
fn lying_mask(rule: &CtbRule<'_>, state: &Rule) -> u16 {
    (0..state.batteries())
        .filter(|&number| rule.battery(number).is_some_and(|battery| !battery.held() && battery.inserted()))
        .fold(0, |mask, number| mask | 1 << number)
}

/// Slot 15: the state's head, each lying battery's record, the size.
pub fn on_serialize(_: &OrigGatherRuleSerialize, rule: &mut CtbRule<'_>, writer: &RuleWriter<'_>) {
    let Some(state) = with_rule(rule, |catch| catch.state) else { return };
    let start = writer.written();
    let mask = lying_mask(rule, &state);
    let mut line = 0;
    state.fields(mask, &mut |field| {
        native::write_field(writer, field, line);
        line += 1;
    });
    for number in (0..state.batteries()).filter(|number| mask & 1 << number != 0) {
        if let Some(battery) = rule.battery(number) {
            battery.serialize(writer);
        }
    }
    let size = match (start, writer.written()) {
        (Some(start), Some(end)) => u16::try_from(end.wrapping_sub(start)).unwrap_or(u16::MAX),
        _ => 0,
    };
    native::write_field(writer, Rule::size_field(size), line);
}

/// Slot 16: the state read back, each lying battery's record through its own
/// reader (into the world when it is not), the size; then out of the world
/// every battery not in play (a rollback before its coming). A battery in
/// play and not lying is carried: the player's own state takes it.
pub fn on_deserialize(_: &OrigGatherRuleDeserialize, rule: &mut CtbRule<'_>, reader: &RuleReader<'_>, dword: u32) {
    let Some(limits) = with_rule(rule, |catch| catch.params.limits()) else { return };
    let start = reader.position();
    let Some((state, mask)) =
        reader.take(|bytes| Rule::read_head(limits, bytes).ok().map(|(state, mask, used)| ((state, mask), used)))
    else {
        log::line(&[Piece::Text("catch_battery: a world's rule state the rule cannot read")]);
        panic!("catch_battery: a world's rule state the rule cannot read");
    };
    for number in (0..state.batteries()).filter(|number| mask & 1 << number != 0) {
        if let Some(battery) = rule.battery(number) {
            battery.deserialize(reader, dword);
        }
    }
    let size = reader.take(|bytes| bytes.first_chunk::<2>().map(|size| (u16::from_le_bytes(*size), 2)));
    let read = match (start, reader.position()) {
        (Some(start), Some(end)) => end.checked_sub(start + 2),
        _ => None,
    };
    if size.map(usize::from) != read {
        log::line(&[Piece::Text("catch_battery: a world's rule state of another size than it says")]);
        panic!("catch_battery: a world's rule state of another size than it says");
    }
    for number in state.batteries()..rule.battery_count().min(MAX_BATTERIES) as u8 {
        if let Some(battery) = rule.battery(number) {
            battery.take_out();
        }
    }
    with_rule(rule, |catch| catch.state = state);
}

// ---- the tick ----------------------------------------------------------------

/// The world at a step as the rule reads it.
fn tick_of(world: &CatchWorld<'_>, rule: &CtbRule<'_>, state: &Rule, dt: u32, now: u32) -> Tick {
    let play = match world.clock(now) {
        Some(MatchClock::Playing { .. }) => Play::Playing,
        Some(MatchClock::Finished) => Play::TimeOut,
        Some(MatchClock::Pregame) | None => Play::Before,
    };
    let players = world.players();
    let carriers = (0..PLACES as u8).fold(Carriers::NONE, |carriers, place| {
        let carries = players.player(place).is_some_and(|player| {
            player.carries_battery() && players.body(place).is_some_and(|body| body.alive && body.inserted)
        });
        if carries { carriers.with(place) } else { carriers }
    });
    let mut batteries = [BatteryNow::Lying; MAX_BATTERIES];
    for (number, now) in batteries.iter_mut().enumerate().take(usize::from(state.batteries())) {
        if rule.battery(number as u8).is_some_and(|battery| battery_now(&battery) == BatteryNow::Held) {
            *now = BatteryNow::Held;
        }
    }
    Tick { now: Time::from_ms(now), dt, play, players: world.players_in(), carriers, batteries }
}

/// A battery as the rule counts it, the tick's and the hud's one test: held
/// while someone carries it or is taking it. A battery being taken is no lying
/// one: its return would move it from under the taker, and its clock is the
/// step's (the hud would show it a whole return's time).
fn battery_now(battery: &Battery<'_>) -> BatteryNow {
    if battery.held() || battery.being_taken() { BatteryNow::Held } else { BatteryNow::Lying }
}

/// Battery `number` put at a point drawn among the map's spawners (as the
/// spawner puts its battery), else among Free for all's points (upright, a
/// little over it): nobody living near, no lying battery, a returning one not
/// where it lay.
fn place_battery(world: &CatchWorld<'_>, rule: &CtbRule<'_>, catch: &Catch, number: u8, now: u32) {
    let Some(battery) = rule.battery(number) else { return };
    let mut points = [Point { position: [0.0; 3], radius: 0.0 }; POINTS];
    let count = match &catch.spawners {
        Some(spawners) => {
            for (point, spawner) in points.iter_mut().zip(spawners.as_slice()) {
                *point = spawner.point();
            }
            spawners.as_slice().len()
        }
        None => {
            let mut solo = [SoloPoint { position: [0.0; 3], radius: 0.0 }; MAX_POINTS];
            let count = world.solo_points(&mut solo);
            for (point, at) in points.iter_mut().zip(&solo[..count]) {
                *point = Point { position: at.position, radius: at.radius };
            }
            count
        }
    };
    // Who stands near, and every lying battery: a returning one where it lies,
    // so that it appears at another point.
    let mut near = [[0.0f32; 3]; PLACES + MAX_BATTERIES];
    let mut len = 0;
    let players = world.players();
    for place in 0..PLACES as u8 {
        if let Some(body) = players.body(place).filter(|body| body.alive && body.inserted) {
            near[len] = body.feet;
            len += 1;
        }
    }
    for other in 0..catch.state.batteries() {
        if let Some(lying) = rule.battery(other).filter(|other| !other.held() && other.inserted()) {
            near[len] = lying.position();
            len += 1;
        }
    }
    let Some(index) = choose(&points[..count], &near[..len], catch.seed, Time::from_ms(now), number) else {
        log::line(&[Piece::Text("catch_battery: no point to put a battery at")]);
        return;
    };
    match catch.spawners.as_ref().and_then(|spawners| spawners.as_slice().get(index)) {
        Some(spawner) => battery.put_as_spawned(spawner),
        None => battery.put_at(points[index].position),
    }
}

/// The most points a battery is drawn among: a map's spawners or its Free
/// for all points.
const POINTS: usize = if MAX_SPAWNERS > MAX_POINTS { MAX_SPAWNERS } else { MAX_POINTS };

/// The tick (the delegate's function): one step of the rule and its actions.
pub fn on_tick(rule: &CtbTickRule<'_>, dt: u32, time: u32, _step: u32) {
    let Some(rule) = rule.rule() else { return };
    let Some(world) = rule.world() else { return };
    with_rule(&rule, |catch| {
        let tick = tick_of(&world, &rule, &catch.state, dt, time);
        let actions = catch.state.step(&catch.params, &tick);
        for action in actions.iter() {
            match action {
                Action::Place { battery } | Action::Return { battery } => place_battery(&world, &rule, catch, battery, time),
                Action::Score { place, marks } => {
                    world.players().count(place, ScoreEvent::PUT_VICTORY_ITEM_IN_CONTAINER, u16::from(marks))
                }
            }
        }
    });
}

// ---- the statistics, the minimap ----------------------------------------------

/// shared_statistics::on_victory_item_event: with no battery rule (this
/// mode's statistics keep no battery records) a take, a drop or a spot is not
/// counted; the game's event manager would read the rule it has not.
pub fn on_statistics(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnStatisticsExit> {
    if native::statistics_without_batteries(ctx) {
        Flow::Exit(CatchBatteryOnStatisticsExit::Quiet)
    } else {
        Flow::Continue
    }
}

/// on_victory_item_put_take at the viewer's own take: the battery modes'
/// "bring the battery to your base" is not shown, there are no bases.
pub fn on_bring_to_base(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnBringToBaseExit> {
    match playing(ctx.thread()) {
        Some(_) => Flow::Exit(CatchBatteryOnBringToBaseExit::Quiet),
        None => Flow::Continue,
    }
}

/// update_minimap_players at an enemy: a battery's carrier is on everyone's
/// minimap (the dot's is_carrying_item is the game's).
pub fn on_enemy(ctx: &mut Context<'_>) -> Flow<CatchBatteryOnEnemyExit> {
    if playing(ctx.thread()).is_none() {
        return Flow::Continue;
    }
    match hunt::minimap_enemy(ctx) {
        Some(player) if player.carries_battery() => Flow::Exit(CatchBatteryOnEnemyExit::Shown),
        _ => Flow::Continue,
    }
}

// ---- the hud -------------------------------------------------------------------

/// What the hud movie was last told, and which movie; where the match is for
/// the end's message.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Told {
    /// The movie and the update as it shows it ([`shown`]), the frames since.
    update: Option<(usize, [f64; UPDATE])>,
    frames: u32,
    held: Option<(usize, [u32; PLACES])>,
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
    const NEW: Told = Told { update: None, frames: 0, held: None, phase: Phase::Before };
}

/// own, top, target, count, a return's whole ms; then x, y and the ms to its
/// return of each lying battery ("HUD calls").
const HEAD: usize = 5;
const UPDATE: usize = HEAD + 3 * MAX_BATTERIES;
/// The movie gets the update at most this often unchanged (Artifact Hunt's):
/// it counts the returns down between.
const RESEND_FRAMES: u32 = 60;
static TOLD: GameCell<Told> = GameCell::new(Told::NEW);
/// The hud's messages stay this long, as the game's welcome (0x23B35B).
const MESSAGE_MS: u32 = 6000;

/// update_player_icons' start, every frame of a match, after the rules: the
/// movie told the held times and the lying batteries with their returns when
/// they changed (and every [`RESEND_FRAMES`] frames), and the match's end its
/// message.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((world, catch)) = playing(thread) else { return Flow::Continue };
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.hud_movie() else { return Flow::Continue };
    let mut told = TOLD.get(thread);
    let state = catch.state;
    let target = catch.params.limits().target();
    let viewed = ui.viewed_place().map(|place| usize::from(place.get())).filter(|&place| place < PLACES);
    let own = viewed.map(|place| state.held(place).seconds());
    let mut update = [0f64; UPDATE];
    update[0] = f64::from(own.unwrap_or(0));
    update[1] = f64::from(state.top().seconds());
    update[2] = f64::from(target.seconds());
    // A lying battery returns while the rule steps: in play, nobody at the goal.
    let now = world.players().now();
    let returns = matches!(world.clock(now), Some(MatchClock::Playing { .. })) && !state.reached(catch.params.limits());
    update[4] = if returns { f64::from(catch.params.return_after_ms()) } else { 0.0 };
    if let Some(rule) = world.rule() {
        let mut count = 0;
        for number in 0..state.batteries() {
            // Lying as the rule counts it (a take in progress is not), in the world.
            let Some(battery) =
                rule.battery(number).filter(|battery| battery_now(battery) == BatteryNow::Lying && battery.inserted())
            else {
                continue;
            };
            let [x, _, z] = battery.position();
            let at = HEAD + 3 * count;
            update[at] = f64::from(x);
            update[at + 1] = f64::from(-z);
            if returns {
                update[at + 2] = f64::from(state.return_left(&catch.params, number, Time::from_ms(now)).unwrap_or(0));
            }
            count += 1;
        }
        update[3] = count as f64;
    }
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
            // A message the movie does not take is owed at the next frame;
            // a viewer with no place is told nothing.
            if viewed.is_none() || movie.show_message(ui.translate(key, &mut text), MESSAGE_MS) {
                told.phase = Phase::Ended;
            }
        }
        _ => {}
    }
    TOLD.set(thread, told);
    Flow::Continue
}

/// The update as the movie shows it: each return's ms as the whole seconds
/// its countdown shows, rounded up (the ms between are the movie's own).
fn shown(update: &[f64; UPDATE]) -> [f64; UPDATE] {
    let mut shown = *update;
    for battery in 0..MAX_BATTERIES {
        let left = &mut shown[HEAD + 3 * battery + 2];
        *left = f64::from((*left as u32).div_ceil(1000));
    }
    shown
}

/// initialize_match's start: the movie is told everything again.
pub fn on_initialize_match(ctx: &mut Context<'_>) -> Flow<NoExit> {
    TOLD.update(ctx.thread(), |told| Told { update: None, held: None, ..told });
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

/// update_ui's mark of the welcome message, once a world as its countdown
/// ends: the mode's start line with the target.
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

/// The match's scene left: its rule forgotten.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    CATCH.with(ctx.thread(), |catch| *catch = None);
    TOLD.set(ctx.thread(), Told::NEW);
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
        assert_eq!(with_text(b"Hold a battery for %1$s to win", b"2:00", &mut text), c"Hold a battery for 2:00 to win");
    }
}

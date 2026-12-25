//! Patch 617: the thing that a mission has carried in both hands (docs/notes/client_patch.md). It is the game's own
//! battery, one in every mission's match: class 482's rule of patch 270 makes it, its holder and its fall are the
//! game's, and a world saves it (the rule's bytes while it lies, its carrier's own state while he has it).
//!
//! Where it is to be is the mission's rule's ([`mission_rule::State`], which the match server commands): nowhere, at a
//! point, in somebody's hands, or where it fell from them. Each tick of the world the battery is taken one step towards
//! that, decided by [`step`] from what the world holds alone, so a game that loads, rolls back or comes back does the
//! same as every other. Nobody takes it by a press, none of the battery modes' hints and marks are shown, and whoever
//! carries it strikes with it only where the command that gave it says that he may.
#![forbid(unsafe_code)]

use catch_battery_rule::{Field, Value};
use ::mission_rule::{PLACES, Place};

use crate::mission_rule;
use crate::vostok::artefact_hunt::{HuntWorld, RuleQuery, RuleReader, RuleWriter};
use crate::vostok::arms_race::Ask;
use crate::vostok::catch_battery::{self as native, CatchWorld, CtbCook, CtbRule, RuleKey};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::world::Player;
use crate::vostok::{
    Context, Flow, Lock, MissionThingOnBringToBaseExit, MissionThingOnCanUseExit, MissionThingOnItemLineExit,
    MissionThingOnMarkExit, MissionThingOnMaySwitchExit, MissionThingOnMayTakeExit, MissionThingOnUseInfoExit, NoExit,
    Thread, mission_thing as engine,
};

/// How far over a point or a man's feet it is put: it falls onto the floor (a pick, by look).
const LIFT: f32 = 0.3;

/// A thing that was laid at a point and lies no farther from it than this is left where it rolled (metres; a pick),
const AT_THE_POINT: f32 = 1.5;
/// unless it lies so much lower than the point: it has missed what the point is on, a desk or a shelf (metres; a pick).
const UNDER_THE_POINT: f32 = 0.5;

/// The match's rule object of class 482, when the match is a mission.
static RULE: Lock<Option<RuleKey>> = Lock::new(None);

/// Where the rule would have it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    /// Out of the match.
    Out,
    /// Lying here.
    At([f32; 3]),
    /// Where the game let it fall.
    Fallen,
    /// In the hands of whoever lives at `place`. `taken`: it has been there. `able`: he is alive, in the world and not
    /// lying.
    Hands { place: Place, taken: bool, able: bool },
}

/// Where the world has it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Is {
    /// Neither in the world nor in anybody's hands.
    Out,
    Lies([f32; 3]),
    /// He is taking it, or letting it go.
    Held(Place),
    Carried(Place),
}

/// What a tick does about it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Nothing,
    TakeOut,
    /// Into the world at this point.
    Lay([f32; 3]),
    /// Into the world at his feet: a gift from nowhere, which must lie somewhere should he fall before he has it.
    LayAtFeet(Place),
    /// His hands switch to it.
    Give(Place),
    /// His hands switch from it to his gun, and it drops.
    PutAway(Place),
    /// The rule hears that he has it.
    Takes(Place),
    /// The rule hears that he does not have it any more, or cannot.
    LetsGo(Place),
}

fn step(wanted: Wanted, is: Is) -> Step {
    match (wanted, is) {
        (Wanted::Hands { place, able: false, .. }, _) => Step::LetsGo(place),
        (Wanted::Hands { place, taken, .. }, Is::Held(holder) | Is::Carried(holder)) if holder == place => {
            if !taken && matches!(is, Is::Carried(_)) { Step::Takes(place) } else { Step::Nothing }
        }
        (_, Is::Held(holder) | Is::Carried(holder)) => Step::PutAway(holder),
        (Wanted::Hands { place, taken: true, .. }, Is::Out | Is::Lies(_)) => Step::LetsGo(place),
        (Wanted::Hands { place, .. }, Is::Out) => Step::LayAtFeet(place),
        (Wanted::Hands { place, .. }, Is::Lies(_)) => Step::Give(place),
        (Wanted::Out, Is::Lies(_)) => Step::TakeOut,
        (Wanted::At(point), Is::Out) => Step::Lay(point),
        (Wanted::At(point), Is::Lies(at)) if !near(at, point) => Step::Lay(point),
        (Wanted::At(_), Is::Lies(_)) | (Wanted::Out, Is::Out) | (Wanted::Fallen, Is::Out | Is::Lies(_)) => Step::Nothing,
    }
}

fn near(at: [f32; 3], point: [f32; 3]) -> bool {
    let square: f32 = at.iter().zip(point).map(|(at, point)| (at - point) * (at - point)).sum();
    let [_, under, _] = [0, 1, 2].map(|axis| point[axis] - at[axis]);
    square <= AT_THE_POINT * AT_THE_POINT && under <= UNDER_THE_POINT
}

fn lifted([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, y + LIFT, z]
}

// ---- the look -------------------------------------------------------------------

/// The options of the thing a mission has carried: the battery's, with the case for its models. The server goes by the
/// battery's own for its body in the world, which these keep.
const OPTIONS: &core::ffi::CStr = c"gameplay/victory_items/carried.options";

/// The cook is about to ask for the batteries of a mission: it asks for the carried thing's options.
pub fn on_battery_path(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if mission_rule::running(ctx.thread()) {
        engine::ask_for(ctx, OPTIONS);
    }
    Flow::Continue
}

// ---- the cook and the rule's slots (handed over by patch 270) ------------------

/// Slot 9 for a mission: our rule. The mode config must make one battery; anything else stops the game.
pub fn on_cook_create(cook: &mut CtbCook<'_>, query: &RuleQuery<'_>) -> u32 {
    let count = query.config().and_then(|root| {
        let mode = root.required(c"mode").and_then(|value| value.table()).ok()?;
        let parameters = mode.required(c"parameters").and_then(|value| value.table()).ok()?;
        parameters.required(c"victory_items_count").and_then(|value| value.integer()).ok()
    });
    if count != Some(1) {
        log::line(&[Text("mission thing: the mode config does not make one battery; the match cannot be played")]);
        panic!("mission_thing: mode config victory_items_count");
    }
    let Some(rule) = cook.make_rule(crate::vostok::catch_battery_rule_vtable_handle(), query) else { return 0 };
    RULE.with(cook.thread(), |kept| *kept = Some(rule));
    rule.address()
}

/// The battery of the rule `rule`'s slot is called for, once it has its world.
fn thing_of<'t>(rule: &CtbRule<'t>) -> Option<(CatchWorld<'t>, engine::Thing<'t>)> {
    let key = RULE.with(rule.thread(), |kept| *kept).filter(|&kept| kept == rule.key())?;
    let world = rule.world()?;
    let thing = engine::Thing::of(&world, key)?;
    Some((world, thing))
}

/// Slot 15: whether it lies in the world, its record if so, and the length of the two
/// (srp_validate::world::split_mission_thing).
pub fn on_serialize(rule: &CtbRule<'_>, writer: &RuleWriter<'_>) {
    let lying = thing_of(rule).map(|(_, thing)| thing).filter(|thing| thing.lies_at().is_some());
    let start = writer.written();
    native::write_field(writer, Field { name: c"m_thing_lies", value: Value::U8(u8::from(lying.is_some())) }, 0);
    if let Some(thing) = lying {
        thing.serialize(writer);
    }
    let length = match (start, writer.written()) {
        (Some(start), Some(end)) => u16::try_from(end.wrapping_sub(start)).unwrap_or(u16::MAX),
        _ => 0,
    };
    native::write_field(writer, Field { name: c"m_thing_bytes", value: Value::U16(length) }, 1);
}

/// Slot 16: the battery as the world has it. One that does not lie there is out of this world too, unless somebody has
/// it here: his own state, loaded with the players, says what becomes of that.
pub fn on_deserialize(rule: &CtbRule<'_>, reader: &RuleReader<'_>, dword: u32) {
    let start = reader.position();
    let lies = reader.take(|bytes| bytes.first().map(|&lies| (lies, 1)));
    let thing = thing_of(rule).map(|(_, thing)| thing);
    match (lies, &thing) {
        (Some(1), Some(thing)) => thing.deserialize(reader, dword),
        (Some(0), Some(thing)) => thing.take_out(),
        (Some(0), None) => {}
        _ => refused("a world's carried thing that cannot be read"),
    }
    let read = match (start, reader.position()) {
        (Some(start), Some(end)) => end.checked_sub(start),
        _ => None,
    };
    let length = reader.take(|bytes| bytes.first_chunk::<2>().map(|length| (u16::from_le_bytes(*length), 2)));
    if length.map(usize::from) != read {
        refused("a world's carried thing of another size than it says");
    }
}

fn refused(what: &'static str) -> ! {
    log::line(&[Text("mission thing: "), Text(what)]);
    panic!("mission_thing: {what}")
}

// ---- the tick ------------------------------------------------------------------

/// Where the carried thing lies in `world`, if the match has one and nobody has it.
pub fn lies_at(thread: &Thread, world: &HuntWorld<'_>) -> Option<[f32; 3]> {
    let rule = RULE.with(thread, |kept| *kept)?;
    engine::lies_in(world, rule)
}

/// The one who lives at `place`, if he is in the match.
fn player<'t>(world: &CatchWorld<'t>, place: Place) -> Option<Player<'t>> {
    world.players().player(place.get())
}

fn places() -> impl Iterator<Item = Place> {
    (0..PLACES).filter_map(Place::new)
}

fn is(world: &CatchWorld<'_>, thing: &engine::Thing<'_>) -> Is {
    let holder = places().find_map(|place| {
        let player = player(world, place)?;
        if thing.carried_by(&player) {
            Some(Is::Carried(place))
        } else {
            thing.in_hands_of(&player).then_some(Is::Held(place))
        }
    });
    holder.or_else(|| thing.lies_at().map(Is::Lies)).unwrap_or(Is::Out)
}

/// Where the mission's rule would have it. `up`: by place, who is alive and in the world.
fn wanted(rule: &::mission_rule::State, tables: &::mission_rule::Tables, up: &[bool]) -> Wanted {
    if let Some(place) = rule.carrier() {
        let able = up.get(usize::from(place.get())) == Some(&true) && !rule.holds(tables, place, false);
        return Wanted::Hands { place, taken: rule.thing_taken(), able };
    }
    if rule.thing_fell() {
        return Wanted::Fallen;
    }
    rule.thing_lies().and_then(|row| tables.point(row)).map_or(Wanted::Out, |point| Wanted::At(point.position()))
}

/// The rule's tick, in the world's list behind the time rule's: one step of the battery towards what the mission's rule
/// says.
pub fn on_tick(rule: &CtbRule<'_>) {
    let thread = rule.thread();
    let Some((world, thing)) = thing_of(rule) else { return };
    let up: [bool; PLACES as usize] = core::array::from_fn(|at| {
        let body = world.players().body(at as u8);
        body.is_some_and(|body| body.alive && body.inserted)
    });
    let Some(wanted) = mission_rule::with_rule(thread, |rule, tables| wanted(rule, tables, &up)) else { return };
    // Nothing of the game is called while the mission's rule is held: it asks the rule in turn.
    match step(wanted, is(&world, &thing)) {
        Step::Nothing => {}
        Step::TakeOut => thing.take_out(),
        Step::Lay(at) => thing.put_at(lifted(at)),
        Step::LayAtFeet(place) => {
            if let Some(body) = world.players().body(place.get()) {
                thing.put_at(lifted(body.feet));
            }
        }
        Step::Give(place) => {
            if let Some(player) = player(&world, place).filter(|player| !thing.pending_for(player)) {
                log::line(&[Text("mission thing: place "), Dec(u32::from(place.get())), Text(" takes it")]);
                thing.give_to(&player);
            }
        }
        Step::PutAway(place) => {
            if let Some(player) = player(&world, place) {
                thing.put_away(&player);
            }
        }
        Step::Takes(place) => {
            mission_rule::with_rule(thread, |rule, _| rule.takes(place));
        }
        Step::LetsGo(place) => {
            log::line(&[Text("mission thing: it has left place "), Dec(u32::from(place.get()))]);
            mission_rule::with_rule(thread, |rule, _| rule.lets_go(place));
        }
    }
}

// ---- what the game may do with it ------------------------------------------------

/// Whether a carrier of a battery may strike with it: any in a battery's mode, in a mission whoever was given its thing to
/// strike with.
pub fn may_strike(thread: &Thread) -> bool {
    !mission_rule::running(thread) || mission_rule::with_rule(thread, |rule, _| rule.thing_strikes()) == Some(true)
}

/// Whether the hands of the player that tick_active_object asks about are to hold the thing: then the battery's own ask,
/// which says yes only through a use, is not asked.
fn may_hold(ctx: &Context<'_>, ask: Ask) -> bool {
    let thread = ctx.thread();
    if !mission_rule::running(thread) {
        return false;
    }
    let Some(key) = RULE.with(thread, |kept| *kept) else { return false };
    let Some((place, alive)) = engine::asked(ctx, ask, key) else { return false };
    let carrier = mission_rule::with_rule(thread, |rule, _| rule.carrier()).flatten();
    alive && carrier.is_some_and(|carrier| carrier.get() == place)
}

pub fn on_may_take(ctx: &mut Context<'_>) -> Flow<MissionThingOnMayTakeExit> {
    if may_hold(ctx, Ask::Take) { Flow::Exit(MissionThingOnMayTakeExit::May) } else { Flow::Continue }
}

pub fn on_may_switch(ctx: &mut Context<'_>) -> Flow<MissionThingOnMaySwitchExit> {
    if may_hold(ctx, Ask::Switch) { Flow::Exit(MissionThingOnMaySwitchExit::May) } else { Flow::Continue }
}

/// A mission's battery cannot be taken by a press.
pub fn on_can_use(ctx: &mut Context<'_>) -> Flow<MissionThingOnCanUseExit> {
    if mission_rule::running(ctx.thread()) { Flow::Exit(MissionThingOnCanUseExit::No) } else { Flow::Continue }
}

/// Nor has it a prompt.
pub fn on_use_info(ctx: &mut Context<'_>) -> Flow<MissionThingOnUseInfoExit> {
    if !mission_rule::running(ctx.thread()) {
        return Flow::Continue;
    }
    engine::no_prompt(ctx);
    Flow::Exit(MissionThingOnUseInfoExit::Empty)
}

/// Nobody is told of its take as of a battery's: no line with the battery's icon, no base to bring it to.
pub fn on_item_line(ctx: &mut Context<'_>) -> Flow<MissionThingOnItemLineExit> {
    if mission_rule::running(ctx.thread()) { Flow::Exit(MissionThingOnItemLineExit::Quiet) } else { Flow::Continue }
}

/// Its carrier has no mark through walls.
pub fn on_mark(ctx: &mut Context<'_>) -> Flow<MissionThingOnMarkExit> {
    if !mission_rule::running(ctx.thread()) {
        return Flow::Continue;
    }
    crate::vostok::arms_race::unmark_carrier(ctx);
    Flow::Exit(MissionThingOnMarkExit::Carrier)
}

#[cfg(test)]
mod tests;

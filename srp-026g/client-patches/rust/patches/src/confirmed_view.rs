//! Patch 324: the confirmed-view trial (the owner, 2026-12-10; the design
//! docs/notes/confirmed-view-trial.md, the rules `crates/rewind`, ported
//! from patch 105 of PR #1291). Other players are shown from their confirmed
//! places, and a bullet's hit is tested where its shooter was shown the
//! target.
//!
//! **Only in a match that plays it**: srp's entry `{13, 2, cap, forward}`
//! in the static info ([`rewind::View`]). In any other match every hook
//! here returns at once: no record in a world, no age sent, nobody drawn
//! or tested elsewhere than the game does.
//!
//! - **The ring** (world state): at the end of every grid step
//!   (`core.ticked`), each place's living player's feet go into his place's
//!   ring of the last four grid points.
//! - **The declared age** (world state): a game declares how old the places
//!   are it shows the others from, in the byte of a kit choice (0xDE,
//!   relayed as 0xF3; [`rewind::Choice`]). At the same step's end the
//!   place's newest kit choice at or before it is taken: an age is in force
//!   for the place's shots fired after its tick.
//! - Both are the place's record, a block of his player's state
//!   (`carry.save` / `carry.load`, first of ours): in every history item,
//!   the hash and an uploaded world. A record is the world's: after a load
//!   (a frame's, a rollback's, a server's world) a place that world does not
//!   hold has none, and neither has a place nobody is in.
//! - **The hit** is patch 103's test (`subtick_hits`), which asks
//!   [`tested`] where a target is tested.
//! - **What this game draws** (display only): every other living player
//!   where [`rewind::Path::shown_back`] puts him for the age the player the
//!   camera looks from has in force (`game_world.after_move` works out the
//!   offsets, `player_draw.bones` moves his bones, so his held item, muzzle
//!   and shadow follow, `name_tag.eye` his tag).
//! - **The age this game declares** (client only): how late each other
//!   place's inputs reach it (`change_input.player`), a high percentile of
//!   its last samples and a margin; the most of the places', capped, rounded
//!   up to a level. Sent through this game's one queue of profile inputs
//!   (`technical_dead_man`): alone in its wire tick, at a grid time.
//! - **What this game counts** (client only, [`counts`]): in a match whose
//!   hit registration is recorded, what it showed against what the players
//!   finally did, the steps of a drawn place and the rewound hits of its
//!   player, told in the hit report's trial block.

#![forbid(unsafe_code)]

pub mod counts;

use rewind::{Age, Choice, Knot, Level, Path, Record, Ring, Rule, Time, View};

use self::counts::{Shown, Stood};

use crate::vostok::confirmed_view::{self as native, CoreTick, Loaded};
use crate::vostok::draw::{self, DrawnBones};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::ray_test::Shot;
use crate::vostok::types::{GameTime, Place};
use crate::vostok::world::{GameWorld, PlayerId};
use crate::vostok::{Context, Flow, InputChange, Lock, NoExit, OptionsRead, Thread, gun_cook, side, srp_entries};

const PLACES: usize = Place::COUNT;
/// A place's lateness samples kept: the estimate is the second latest of
/// them, about their 94th percentile.
const LATE_KEPT: usize = 16;
/// A place whose last input is older than this says nothing of now.
const LATE_FRESH_MS: u32 = 5_000;
/// A sample later than this is no input's way here (a load, a pause).
const LATE_MOST_MS: u32 = 2_000;
/// Above the estimate, for the jitter past it.
const MARGIN_MS: u32 = 10;
/// A game declares at most this often.
const DECLARE_EVERY_MS: u32 = 1_000;
/// A declared age is lowered only to one this many levels younger or more.
const LOWER_LEVELS: u8 = 2;

type Vec3 = [f32; 3];

/// How late a place's inputs reach this game (client only).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lateness {
    Unheard,
    /// The last `count` samples (ms) in a ring at `next`, the newest input's
    /// time and the world's newest time it came at.
    Heard { samples: [u16; LATE_KEPT], count: u8, next: u8, input: GameTime, at: GameTime },
}

impl Lateness {
    /// An input of the place, of time `input`, reaching this game when its
    /// world was at `at`. One older than the newest heard (a copy sent
    /// again, an input moved back) says nothing of the way.
    fn heard(self, input: GameTime, at: GameTime) -> Lateness {
        let late = at.since(input);
        if late > LATE_MOST_MS {
            return self;
        }
        let (mut samples, count, next) = match self {
            Lateness::Unheard => ([0; LATE_KEPT], 0, 0),
            Lateness::Heard { input: newest, .. } if input.not_after(newest) => return self,
            Lateness::Heard { samples, count, next, .. } => (samples, count, next),
        };
        samples[usize::from(next)] = late as u16;
        let count = (count + 1).min(LATE_KEPT as u8);
        Lateness::Heard { samples, count, next: (next + 1) % LATE_KEPT as u8, input, at }
    }

    /// How late its inputs come now: the second latest of the samples kept
    /// (the one of a single sample), none for a place unheard for
    /// LATE_FRESH_MS.
    fn estimate(self, now: GameTime) -> Option<u32> {
        let Lateness::Heard { samples, count, at, .. } = self else { return None };
        if now.since(at) > LATE_FRESH_MS {
            return None;
        }
        let (mut first, mut second) = (0, 0);
        for &sample in &samples[..usize::from(count)] {
            if sample > first {
                (first, second) = (sample, first);
            } else if sample > second {
                second = sample;
            }
        }
        Some(u32::from(if count > 1 { second } else { first }))
    }
}

/// The age this game wants to show the others at: the latest of the places'
/// estimates and the margin, no more than the match's cap, rounded up to a
/// level. None: no place heard of.
fn wanted(estimates: impl Iterator<Item = u32>, view: View) -> Option<Level> {
    let latest = estimates.max()?;
    let age = view.age(Age::new(latest + MARGIN_MS).unwrap_or(Age::MAX));
    Some(Level::at_least(age))
}

/// When this game last asked for an age to be declared (client only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sender {
    Quiet,
    Asked { at: GameTime },
}

impl Sender {
    /// The one transition, once a frame at `now`: the local player alive or
    /// not, the level this game wants and the one in force for its place in
    /// the world. The level to declare, if any.
    fn step(self, now: GameTime, alive: bool, wanted: Option<Level>, in_force: Level) -> (Sender, Option<Level>) {
        let ready = match self {
            Sender::Quiet => true,
            Sender::Asked { at } => now.since(at) >= DECLARE_EVERY_MS,
        };
        let Some(wanted) = wanted.filter(|_| alive && ready) else { return (self, None) };
        let lower = in_force.younger(LOWER_LEVELS).is_some_and(|younger| younger >= wanted);
        if wanted > in_force || lower {
            (Sender::Asked { at: now }, Some(wanted))
        } else {
            (self, None)
        }
    }
}

/// A place's player shown elsewhere this frame, for that player alone.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    player: PlayerId,
    offset: Vec3,
}

/// A place's record and the world load it is of (`side::Generation::loads`).
#[derive(Clone, Copy)]
struct Kept {
    load: u32,
    record: Record,
}

/// A match that plays the trial.
struct Trial {
    rule: Rule,
    /// The latest world load seen begun.
    load: u32,
    /// World state: each place's record, as the latest load gave it or a step wrote it since. One
    /// of an earlier load is gone (a place that load's world did not hold has an empty record, as
    /// in a game that began with that world): [`Trial::record`].
    places: [Option<Kept>; PLACES],
    /// Client only.
    late: [Lateness; PLACES],
    sender: Sender,
    drawn: [Option<Drawn>; PLACES],
}

impl Trial {
    const fn new(rule: Rule) -> Trial {
        Trial {
            rule,
            load: 0,
            places: [None; PLACES],
            late: [Lateness::Unheard; PLACES],
            sender: Sender::Quiet,
            drawn: [None; PLACES],
        }
    }

    fn view(&self) -> View {
        View::Confirmed(self.rule)
    }

    /// The place's record in the world as it is now.
    fn record(&self, place: usize) -> Record {
        match self.places[place] {
            Some(kept) if kept.load == self.load => kept.record,
            _ => Record::EMPTY,
        }
    }

    /// A player's state of the world load `load` holds `record` for its place.
    fn loaded(&mut self, load: u32, place: Place, record: Record) {
        self.load = load;
        self.places[place.index()] = Some(Kept { load, record });
    }

    /// A grid step's end at `now`, `load` the latest load begun: each place in the world (`steps`)
    /// takes its player's feet into its ring and its newest kit choice into its declared age; a
    /// place not in the world keeps nothing (who enters it next starts with an empty record).
    fn stepped(&mut self, load: u32, now: Time, steps: [Option<PlaceStep>; PLACES]) {
        let records: [Option<Record>; PLACES] = core::array::from_fn(|place| {
            let PlaceStep { feet, choice } = steps[place]?;
            let mut record = if load == self.load { self.record(place) } else { Record::EMPTY };
            if let Some(feet) = feet {
                record.ring.record(now, feet);
            }
            record.declared = record.declared.step(choice);
            Some(record)
        });
        self.load = load;
        self.places = records.map(|record| record.map(|record| Kept { load, record }));
    }
}

/// The match's state: none in a match that does not play the trial.
///
/// The logic thread (the steps, the saves and loads, the frame, the
/// inputs), the bullet manager's (the hit test) and mt_draw's tasks (the
/// bones) reach it.
static STATE: Lock<Option<Trial>> = Lock::new(None);

fn time(at: GameTime) -> Time {
    Time(at.0)
}

fn place_of(place: Place) -> rewind::Place {
    rewind::Place::new(place.get()).expect("both are 0..20")
}

/// The match's view from the bytes after its options: srp's entry, if it
/// has one. An entry no server writes is no trial (the message check
/// refused such a static info before it came here).
fn view_of(read: Option<&OptionsRead<'_>>) -> View {
    let entry = read.and_then(|read| srp_entries(read.rest()).find(|(tag, _)| *tag == View::TAG).map(|(_, entry)| entry));
    View::from_entry(entry).unwrap_or(View::Present)
}

/// A match's (or a replay's) options read: nothing of the last match is
/// kept. Counted when it plays the trial and patch 286 records its hit
/// registration (its handler of the site runs before this one).
fn options_read(thread: &Thread, read: Option<OptionsRead<'_>>) -> Flow<NoExit> {
    let rule = match view_of(read.as_ref()) {
        View::Present => None,
        View::Confirmed(rule) => Some(rule),
    };
    STATE.with(thread, |state| *state = rule.map(Trial::new));
    counts::start(thread, rule.is_some() && crate::hit_registration::kept(thread));
    Flow::Continue
}

/// process_static_match_info after its deserialize.
pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx.thread(), OptionsRead::at_static_info(ctx))
}

/// A replay's chunk 1 after its deserialize.
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx.thread(), OptionsRead::at_replay(ctx))
}

/// Whether this match plays the trial.
fn playing(thread: &Thread) -> bool {
    STATE.with(thread, |state| state.is_some())
}

/// What a grid step's end gives a place in the world: its living player's
/// feet, and its newest kit choice at or before the step (time, byte).
#[derive(Clone, Copy)]
struct PlaceStep {
    feet: Option<Vec3>,
    choice: Option<(Time, u8)>,
}

/// `core.ticked`: a step's end. On the grid, each place's player's feet
/// into its ring and its newest kit choice into its declared age.
pub fn on_ticked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !playing(ctx.thread()) {
        return Flow::Continue;
    }
    let Some(tick) = CoreTick::at(ctx) else { return Flow::Continue };
    let now = tick.time();
    if !time(now).on_grid() {
        return Flow::Continue;
    }
    let mut steps: [Option<PlaceStep>; PLACES] = [None; PLACES];
    let mut stood: [Option<Stood>; PLACES] = [None; PLACES];
    tick.each_place(|place, player| {
        let living = player.filter(|p| p.alive() && p.inserted());
        let feet = living.as_ref().map(|p| p.feet());
        stood[place.index()] = living.as_ref().map(|p| Stood { feet: p.feet(), crouched: p.crouched() });
        let choice = tick.newest_kit_choice(place, now).map(|(at, value)| (time(at), value));
        steps[place.index()] = Some(PlaceStep { feet, choice });
    });
    let generation = side::now(ctx.thread());
    STATE.with(ctx.thread(), |state| {
        if let Some(trial) = state {
            trial.stepped(generation.loads(), time(now), steps);
        }
    });
    counts::ticked(ctx.thread(), now, tick.horizon(), generation.timeline(), &stood);
    Flow::Continue
}

/// `carry.save` (first of ours): the player's place's record, in a match
/// that plays the trial.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(place) = native::saved_place(ctx) else { return Flow::Continue };
    let bytes = STATE.with(ctx.thread(), |state| state.as_ref().map(|trial| trial.record(place.index()).encode()));
    if let Some(bytes) = bytes {
        native::write_record(ctx, &bytes);
    }
    Flow::Continue
}

/// `carry.load` (first of ours): the place's record as the state has it. A
/// state of a trial match without one, or with one that does not decode, is
/// no state a game writes (the world check refuses it): an empty record,
/// logged.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some((place, loaded)) = native::loaded_record(ctx) else { return Flow::Continue };
    let record = match loaded {
        Loaded::Absent | Loaded::Cut => None,
        Loaded::Block(bytes) => Record::decode_checked(&bytes).ok(),
    };
    let load = side::now(ctx.thread()).loads();
    let lost = STATE.with(ctx.thread(), |state| {
        let Some(trial) = state else { return false };
        trial.loaded(load, place, record.unwrap_or(Record::EMPTY));
        record.is_none()
    });
    if lost {
        log::line(&[Text("confirmed_view: place "), Dec(u32::from(place.get())), Text("'s state has no record")]);
    }
    Flow::Continue
}

/// `change_input.player`: how late another place's input reaches this game.
pub fn on_input(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !playing(ctx.thread()) {
        return Flow::Continue;
    }
    let Some(change) = InputChange::at(ctx) else { return Flow::Continue };
    let Some((place, input, at)) = change.arrival() else { return Flow::Continue };
    STATE.with(ctx.thread(), |state| {
        if let Some(trial) = state {
            trial.late[place.index()] = trial.late[place.index()].heard(input, at);
        }
    });
    Flow::Continue
}

/// Where the hit test puts a target: how old the place is he is tested
/// from, how far on from it, and his ring.
pub struct Tested {
    /// The age the shooter's game had declared for the shot.
    pub declared: Age,
    /// The age applied: the declared one, no more than the cap.
    pub age: Age,
    /// The ms he is moved on from his place of that age.
    pub on: f32,
    pub ring: Ring,
    /// The age the target's own game had declared then (what it shows the
    /// others at).
    pub own: Age,
}

/// The hit test's placing of `target` for `shot`; none in a match that does
/// not play the trial (the test is then the game's and patch 103's own). A
/// bullet without a shooter in the world is tested at an age of 0.
pub fn tested(thread: &Thread, shot: Option<Shot>, target: Place) -> Option<Tested> {
    STATE.with(thread, |state| {
        let trial = state.as_ref()?;
        let declared = |of: Place, seen: Place, fired: GameTime| {
            trial.record(of.index()).declared.age_for(time(fired), place_of(seen))
        };
        let (declared, own) = shot.map_or((Age::ZERO, Age::ZERO), |shot| {
            (declared(shot.shooter, target, shot.fired), declared(target, shot.shooter, shot.fired))
        });
        let age = trial.view().age(declared);
        Some(Tested { declared, age, on: trial.rule.forward.of(age), ring: trial.record(target.index()).ring, own })
    })
}

/// `game_world.after_move`, once a frame after the simulation's move to the
/// frame's time: the age this game asks to declare, and where it draws each
/// other player.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !playing(thread) {
        // an age asked for in a match before this one is not this match's to send
        crate::technical_dead_man::declare_age(thread, None);
        return Flow::Continue;
    }
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let Some(now) = gun_cook::world_time(&world).map(GameTime) else { return Flow::Continue };
    let client = world.network_client();
    let local = client.as_ref().and_then(|client| client.local_player());
    // each place's player: shown from his ring unless the camera looks from him
    let mut players = [None; PLACES];
    let mut view = None;
    if let Some(client) = &client {
        for place in Place::all() {
            let Some(player) = client.player(u32::from(place.get())) else { continue };
            if player.has_view() {
                view = Some(place);
                continue;
            }
            if local.as_ref().is_some_and(|l| l.id() == player.id()) {
                continue;
            }
            if player.alive() && player.inserted() {
                players[place.index()] = Some((player.id(), player.feet(), GameTime(player.spawned())));
            }
        }
    }
    let alive = local.as_ref().is_some_and(|l| l.alive() && l.inserted());
    let local_place = local.as_ref().and_then(|l| Place::new(u32::from(l.place())));
    // the camera's player: the local one, or the one a spectator watches
    let view = view.or(local_place);
    let frame = STATE.with(thread, |state| {
        let trial = state.as_mut()?;
        let (rule, look) = (trial.rule, trial.view());
        let age_of = |trial: &Trial, place: Place| {
            look.age(trial.record(place.index()).declared.age_for(time(now), place_of(place)))
        };
        // shown at the age the view's player has in force (the one his next
        // shot is tested at)
        let shown_age = view.map_or(Age::ZERO, |place| age_of(trial, place));
        let on = rule.forward.of(shown_age);
        let mut shown: [Option<Shown>; PLACES] = [None; PLACES];
        for (place, player) in players.iter().enumerate() {
            trial.drawn[place] = player.and_then(|(player, feet, life)| {
                let path = Path::new(&trial.record(place).ring, time(now), feet, Knot::NOW, time(life));
                let back = path.shown_back(shown_age.ms() as f32, on);
                shown[place] = Some(Shown { at: [feet[0] - back[0], feet[1] - back[1], feet[2] - back[2]], life });
                (back != [0.0; 3]).then_some(Drawn { player, offset: back.map(|v| -v) })
            });
        }
        let declare = local_place.and_then(|local_place| {
            let estimates = trial.late.iter().enumerate().filter(|(p, _)| *p != local_place.index());
            let wanted = wanted(estimates.filter_map(|(_, late)| late.estimate(now)), look);
            let in_force = Level::at_least(age_of(trial, local_place));
            let (sender, declare) = trial.sender.step(now, alive, wanted, in_force);
            trial.sender = sender;
            declare
        });
        Some((shown_age, shown, declare))
    });
    let Some((shown_age, shown, declare)) = frame else { return Flow::Continue };
    counts::frame(thread, now, shown_age, local_place, &shown);
    if let Some(level) = declare {
        crate::technical_dead_man::declare_age(thread, Some(Choice::age_byte(level)));
    }
    Flow::Continue
}

/// A world-space displacement in a model's space whose transform's rotation
/// rows are `transform`'s first three (row vectors: world = local x R), so a
/// model-space translation by it moves the drawn model by `offset`.
fn in_model(offset: Vec3, transform: &[f32; 16]) -> Vec3 {
    core::array::from_fn(|row| {
        let axis = &transform[row * 4..row * 4 + 3];
        let square: f32 = axis.iter().map(|v| v * v).sum();
        if square > 0.0 { axis.iter().zip(offset).map(|(a, o)| a * o).sum::<f32>() / square } else { 0.0 }
    })
}

fn drawn_for(thread: &Thread, place: u8, player: PlayerId) -> Option<Vec3> {
    STATE.with(thread, |state| {
        let drawn = (*state.as_ref()?.drawn.get(usize::from(place))?)?;
        (drawn.player == player).then_some(drawn.offset)
    })
}

/// `player_draw.bones`: every bone of a player shown elsewhere moved by his
/// offset, in his model's space, so his body, the held item mt_draw poses
/// from the Weapon bone, its muzzle and his shadow follow.
pub fn on_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(bones) = DrawnBones::at(ctx) {
        let player = bones.player();
        if let Some(offset) = drawn_for(ctx.thread(), player.place(), player.id()) {
            let by = in_model(offset, &player.transform());
            for index in 0..bones.count() {
                if let Some(mut matrix) = bones.get(index) {
                    matrix[12] += by[0];
                    matrix[13] += by[1];
                    matrix[14] += by[2];
                    bones.set(index, matrix);
                }
            }
        }
    }
    Flow::Continue
}

/// `name_tag.eye`: a player shown elsewhere has his tag placed from his eye
/// moved by his offset.
pub fn on_name_tag(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(player) = draw::name_tag_player(ctx) else { return Flow::Continue };
    let Some(offset) = drawn_for(ctx.thread(), player.place(), player.id()) else { return Flow::Continue };
    let mut eye = player.eye_transform();
    eye[12] += offset[0];
    eye[13] += offset[1];
    eye[14] += offset[2];
    draw::place_name_tag_from(ctx, eye)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rewind::{Cap, Forward};

    fn at(ms: u32) -> GameTime {
        GameTime(ms)
    }

    fn level(ms: u32) -> Level {
        Level::of_ms(ms).unwrap()
    }

    fn view(cap: u8, forward: u8) -> View {
        View::Confirmed(Rule { cap: Cap::new(cap).unwrap(), forward: Forward::new(forward).unwrap() })
    }

    #[test]
    fn lateness_is_the_second_latest_of_the_last_sixteen() {
        let mut late = Lateness::Unheard;
        assert_eq!(late.estimate(at(1000)), None);
        late = late.heard(at(1000), at(1060));
        assert_eq!(late.estimate(at(1100)), Some(60), "one sample: itself");
        for (n, ms) in [70, 80, 300, 90].into_iter().enumerate() {
            let input = at(1050 + 50 * n as u32);
            late = late.heard(input, at(input.0 + ms));
        }
        assert_eq!(late.estimate(at(1400)), Some(90), "the one spike is left out");
        // a copy of an input heard already, or one moved back: nothing
        assert_eq!(late.heard(at(1100), at(1500)), late);
        // a sample no input's way takes: nothing
        assert_eq!(late.heard(at(2000), at(2000 + LATE_MOST_MS + 1)), late);
        // unheard for long: no estimate
        assert_eq!(late.estimate(at(1290 + LATE_FRESH_MS + 1)), None);
    }

    #[test]
    fn the_wanted_age_is_the_latest_places_with_the_margin_under_the_cap() {
        assert_eq!(wanted([].into_iter(), view(150, 100)), None);
        assert_eq!(wanted([60, 40].into_iter(), view(150, 100)), Some(level(75)), "70 up to a level");
        assert_eq!(wanted([65].into_iter(), view(150, 100)), Some(level(75)));
        assert_eq!(wanted([66].into_iter(), view(150, 100)), Some(level(90)));
        assert_eq!(wanted([400].into_iter(), view(150, 100)), Some(level(150)));
        assert_eq!(wanted([400].into_iter(), view(100, 100)), Some(level(105)), "the cap, up to a level");
    }

    #[test]
    fn the_sender_declares_up_at_once_and_down_by_two_levels_once_a_second() {
        let quiet = Sender::Quiet;
        // dead, or nothing wanted: nothing
        assert_eq!(quiet.step(at(1000), false, Some(level(90)), level(0)), (quiet, None));
        assert_eq!(quiet.step(at(1000), true, None, level(0)), (quiet, None));
        // more than in force: declared
        let (asked, declare) = quiet.step(at(1000), true, Some(level(90)), level(0));
        assert_eq!((asked, declare), (Sender::Asked { at: at(1000) }, Some(level(90))));
        // within a second: nothing more
        assert_eq!(asked.step(at(1900), true, Some(level(120)), level(90)), (asked, None));
        assert_eq!(asked.step(at(2000), true, Some(level(120)), level(90)).1, Some(level(120)));
        // one level less: kept; two: lowered
        assert_eq!(asked.step(at(2000), true, Some(level(75)), level(90)), (asked, None));
        assert_eq!(asked.step(at(2000), true, Some(level(60)), level(90)).1, Some(level(60)));
        assert_eq!(asked.step(at(2000), true, Some(level(90)), level(90)), (asked, None));
    }

    fn step(feet: Vec3) -> Option<PlaceStep> {
        Some(PlaceStep { feet: Some(feet), choice: None })
    }

    fn trial() -> Trial {
        let View::Confirmed(rule) = view(150, 100) else { unreachable!() };
        Trial::new(rule)
    }

    #[test]
    fn a_record_is_the_loaded_worlds_or_a_step_since() {
        let p = Place::new(2).unwrap();
        let mut steps = [None; PLACES];
        steps[2] = step([1.0, 0.0, 0.0]);
        steps[5] = step([2.0, 0.0, 0.0]);
        let mut trial = trial();
        trial.stepped(7, Time(1000), steps);
        trial.stepped(7, Time(1050), steps);
        assert_eq!(trial.record(2).ring.roots().count(), 2);
        // a rollback to a world that holds place 2 alone (place 5 entered after it): its record,
        // and nothing of place 5's later steps
        let mut world = Record::EMPTY;
        world.ring.record(Time(950), [0.5, 0.0, 0.0]);
        trial.loaded(8, p, world);
        assert_eq!(trial.record(2), world);
        assert_eq!(trial.record(5), Record::EMPTY, "not in the loaded world: as a game that began with it");
        // the step in which place 5 enters: its ring starts there, in every game alike
        trial.stepped(8, Time(1000), steps);
        assert_eq!(trial.record(5).ring.roots().map(|r| r.at).collect::<std::vec::Vec<_>>(), [Time(1000)]);
        assert_eq!(trial.record(2).ring.roots().count(), 2, "the world's root and the step's");
        // a load that gave no player a state (seen first at the step after it): nothing kept
        trial.stepped(9, Time(1050), steps);
        assert_eq!(trial.record(2).ring.roots().map(|r| r.at).collect::<std::vec::Vec<_>>(), [Time(1050)]);
        // a place nobody is in keeps nothing: who enters it next starts empty
        trial.stepped(9, Time(1100), steps);
        steps[5] = None;
        trial.stepped(9, Time(1150), steps);
        assert_eq!(trial.record(5), Record::EMPTY);
        steps[5] = step([9.0, 0.0, 0.0]);
        trial.stepped(9, Time(1200), steps);
        assert_eq!(trial.record(5).ring.roots().count(), 1);
        assert_eq!(trial.record(2).ring.roots().count(), 4);
    }

    #[test]
    fn a_model_space_offset_moves_the_model_by_the_world_offset() {
        // a model turned a quarter about y, scaled by 2: its rows are the
        // world's axes of its own
        let turned = [0.0, 0.0, -2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 5.0, 6.0, 7.0, 1.0];
        let by = in_model([1.0, 0.5, -3.0], &turned);
        // back to the world: local x R
        let world: Vec3 = core::array::from_fn(|col| (0..3).map(|row| by[row] * turned[row * 4 + col]).sum());
        for (w, o) in world.iter().zip([1.0, 0.5, -3.0]) {
            assert!((w - o).abs() < 1e-6, "{world:?}");
        }
        assert_eq!(in_model([1.0, 2.0, 3.0], &[0.0; 16]), [0.0; 3], "no model: no move");
    }
}

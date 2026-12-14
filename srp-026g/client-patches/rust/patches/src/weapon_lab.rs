//! Patch 330: the weapon lab (docs/notes/weapon-lab.md). In a match whose options carry the lab's
//! entry, `weapon-lab.txt` beside the game's exe is a table of weapon values: a save of it goes to
//! the server, which numbers it and announces it to every game; the saver's place then plays the
//! switch input, and every game's guns take the new version's values at that tick, in every
//! replay of it. The version in force is a part of the world (after the respawn rule's bytes).
//! In any other match the patch reads no file, takes no message and writes nothing in a world.
//!
//! - `apply`: a gun's values under a version, from its baseline (pure);
//! - `lab`: the match's state and its one transition (pure);
//! - `watch`: the file's looks (pure);
//! - `guns`, `bases`: the guns' baselines, the game data's values.
#![forbid(unsafe_code)]

mod apply;
mod bases;
mod guns;
mod lab;
mod motion;
mod watch;

use weapon_lab::gear::{Set, Sets, SET_TAG};
use weapon_lab::text::{self, Sink};
use weapon_lab::wire::{self, Answer, Message, Serial};
use weapon_lab::{Stat, Table, Version, WeaponId};

use crate::recoil;
use crate::vostok::console::{self, Line};
use crate::vostok::deserialize::MagazineBound;
use crate::vostok::files::{self, File, Find, FindData, Path, ReadRefusal};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::match_message::LabMessage;
use crate::vostok::packet_recovery::Connection;
use crate::vostok::parse::Reader;
use crate::vostok::second_sight;
use crate::vostok::technical_dead_man::FrameEnd;
use crate::vostok::weapon_lab::{self as native, Core, Dictionary, Gun, PlaceTick};
use crate::vostok::{self, Context, Flow, GameCell, Lock, NoExit, OptionsRead, Thread};

use apply::{Change, Values};
use bases::{Data, base};
use guns::Guns;
use lab::{Action, Event, Lab, Save};
use watch::{Look, Seen, Watch};

#[cfg(feature = "lab-template")]
const RECOIL_BANK: &[u8] = include_bytes!(env!("SRP_LAB_RECOIL"));
#[cfg(not(feature = "lab-template"))]
const RECOIL_BANK: &[u8] = &[];

pub(crate) fn pattern(thread: &Thread, id: second_sight::WeaponId) -> Option<::recoil::pattern::Rule> {
    if RECOIL_BANK.is_empty() { return None }
    GUNS.with(thread, |guns| guns.get_mut(id)?.pattern)
}

/// Only the held gun's active V2 table follows the animated sight.
#[cfg(feature = "lab-template")]
pub(crate) fn sight_item(thread: &Thread, id: second_sight::WeaponId) -> Option<weapon_modules::DictId> {
    GUNS.with(thread, |guns| {
        let gun = guns.get_mut(id)?;
        gun.pattern?;
        weapon_modules::DictId::new(gun.weapon.0)
    })
}

/// Copy the live identity before looking up its synchronized row. Never nest
/// the gun and version locks. No pointer to a retained table escapes a switch.
pub(crate) fn edit_step(thread: &Thread, gun: second_sight::WeaponId, step: &mut ::recoil::pattern::Selection) {
    let Some((id, version)) = GUNS.with(thread, |guns| {
        let known = guns.get_mut(gun)?;
        Some((WeaponId::new(known.weapon.0)?, known.holds))
    }) else { return };
    LAB.with(thread, |lab| {
        if let Lab::On(on) = lab && let Some(table) = on.tables.get(version) {
            table.edit_step(id, step, crate::vostok::recoil::sin_cos);
        }
    });
}

static SETS: Lock<Sets> = Lock::new(Sets::EMPTY);
static LAB: Lock<Lab> = Lock::new(Lab::Off);
static GUNS: Lock<Guns> = Lock::new(Guns::EMPTY);
/// The file's looks and when the last was (tick count, ms).
static WATCH: GameCell<(Watch, u32)> = GameCell::new((Watch::First, 0));
/// The newest version told on the console and written to `weapon-lab.current.txt`.
static TOLD: GameCell<Version> = GameCell::new(Version::GAME_DATA);
/// The core time the guns were last brought to the version in force at (a tick's first place).
static SYNCED: GameCell<Option<u32>> = GameCell::new(None);
/// Announcements this game holds whose answer found no room yet.
static UNANSWERED: GameCell<[Option<Serial>; ANSWERS]> = GameCell::new([None; ANSWERS]);
/// The tables a joiner gets at once (the kept ones and the one under way), with room.
const ANSWERS: usize = weapon_lab::KEPT + 4;

const FILE: &[u8] = b"weapon-lab.txt\0";
const CURRENT: &[u8] = b"weapon-lab.current.txt\0";
/// The most bytes of the file read (the game data template is about 130 KB).
const FILE_ROOM: usize = 1024 * 1024;

fn step(thread: &Thread, event: Event<'_>) -> Action {
    LAB.with(thread, |lab| lab.step(event))
}

pub(crate) fn active(thread: &Thread) -> bool {
    LAB.with(thread, |lab| matches!(lab, Lab::On(_)))
}

/// srp's block after the options names a lab match: tag 13, one byte 1.
fn lab_in(mut rest: Reader<'_>, sets: &mut Sets) -> bool {
    if rest.array::<4>() != Some(*b"SRPX") {
        return false;
    }
    let mut on = false;
    while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
        let Some(entry) = rest.take(usize::from(len)) else { break };
        if tag == SET_TAG && on && Set::parse(entry).and_then(|set| sets.insert(set)).is_none() {
            return false;
        }
        on |= [tag, len, entry.first().copied().unwrap_or(0)] == wire::OPTIONS_ENTRY && entry.len() == 1;
    }
    on
}

fn options(ctx: &Context<'_>, options: Option<OptionsRead<'_>>) {
    let thread = ctx.thread();
    let on = SETS.with(thread, |sets| {
        *sets = Sets::EMPTY;
        options.is_some_and(|options| lab_in(options.rest(), sets))
    });
    native::reset_equipment(thread);
    step(thread, Event::Options(on));
    native::motion::reset();
    GUNS.with(thread, Guns::clear);
    WATCH.set(thread, (Watch::First, 0));
    TOLD.set(thread, Version::GAME_DATA);
    SYNCED.set(thread, None);
    UNANSWERED.set(thread, [None; ANSWERS]);
    if on {
        log::line(&[Text("weapon_lab: a lab match")]);
    }
}

pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options(ctx, OptionsRead::at_static_info(ctx));
    Flow::Continue
}

/// A replay is never of a lab match (the server records none).
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options(ctx, None);
    Flow::Continue
}

pub fn on_finish(ctx: &mut Context<'_>) -> Flow<NoExit> {
    native::motion::reset();
    step(ctx.thread(), Event::End);
    Flow::Continue
}

/// The changes of `table` for the gun of `data`: each changed value with its game data base.
fn changes<'a>(table: &'a Table, data: &'a native::Weapon<'_>, weapon: WeaponId) -> impl Fn(Stat) -> Option<Change> + 'a {
    move |stat| {
        let new = table.get(weapon, stat)?;
        Some(Change { base: base(data, stat)?, new })
    }
}

/// Brings `gun` to `version` (`table` its table): its baseline first when it is new (its own
/// values and the recoil tuning patch 274 made it with); `fit`, a magazine holding more than its
/// size now holds its size (a switch's tick).
fn bring(thread: &Thread, gun: &Gun<'_>, version: Version, table: &Table, fit: bool) {
    let id = gun.id();
    if GUNS.with(thread, |guns| guns.get_mut(id).is_none())
        && let (Some(own), Some(weapon)) = (gun.read(), gun.dict_id())
    {
        let built = Values { gun: own, tuning: recoil::tuning(thread, id) };
        // A gun with no room is left as it was built.
        let _ = GUNS.with(thread, |guns| guns.add(id, weapon, built).is_ok());
    }
    let holder = gun.holder();
    let written = GUNS.with(thread, |guns| {
        let known = guns.get_mut(id)?;
        known.holder = holder;
        known.view = gun.view();
        if known.holds == version { return None }
        // A gun still being bound can lack its dictionary entry. Leave
        // the old version in place so the next tick retries the lookup.
        let weapon = WeaponId::new(known.weapon.0)?;
        let data = gun.weapon()?;
        known.holds = version;
        known.motion = motion::Motion::from_table(weapon, table);
        let pattern = table.pattern(weapon, RECOIL_BANK);
        // Only a live switch resets the controller. A world load restores
        // the very controller that belongs to the loaded table.
        let reset = fit && known.pattern.is_some() != pattern.is_some();
        known.pattern = pattern;
        Some((apply::under(&known.built, table, weapon, changes(table, &data, weapon)), reset))
    });
    if let Some((values, reset)) = written {
        if reset { gun.reset_recoil(); }
        gun.write(&values.gun);
        recoil::tune(thread, id, values.tuning);
    }
    if fit {
        gun.fit_loaded();
    }
}

/// Lab-only call from patch 296 before the engine mixes a shot into the pose.
pub fn on_sample(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(mut sample) = native::motion::Sample::at(ctx)
        && let Some((clip, phase)) = sample.clip(motion::is_fire)
        && let Some((motion, target)) = GUNS.with(ctx.thread(), |guns| {
            guns.motion(sample.actor, sample.item, sample.bone)
        })
    {
        let joint = motion.joint(target, clip, phase, sample.bone);
        let anchor = match target {
            native::motion::Target::Camera(_) => sample.bone.eq_ignore_ascii_case(b"Item"),
            native::motion::Target::Body(_) => sample.bone.eq_ignore_ascii_case(b"offset"),
        };
        let custom = if anchor { motion.sample(target, clip, phase) } else { None };
        if joint.is_some() || custom.is_some() {
            if anchor { sample.note(target, clip); }
            sample.pose(joint, custom);
        }
    }
    Flow::Continue
}

/// Brings every gun of the match to the version in force.
fn bring_all(core: &Core<'_>, fit: bool) {
    let thread = core.thread();
    let Some((version, table)) = LAB.with(thread, |lab| match lab {
        Lab::On(on) => on.tables.get(on.version).map(|table| (on.version, *table)),
        Lab::Off => None,
    }) else { return };
    core.for_each_gun(|_, gun| bring(thread, &gun, version, &table, fit));
    native::motion::select(&table);
    SETS.with(thread, |sets| core.equipment(version, &table, sets));
}

/// A gun bound to the match (a place's at its cook, a late joiner's): its baseline, and the values
/// of the version in force.
pub fn on_bound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if active(ctx.thread())
        && let Some((core, gun)) = native::bound(ctx)
    {
        let thread = core.thread();
        if let Some((version, table)) = LAB.with(thread, |lab| match lab {
            Lab::On(on) => on.tables.get(on.version).map(|table| (on.version, *table)),
            Lab::Off => None,
        }) {
            bring(thread, &gun, version, &table, false);
        }
    }
    Flow::Continue
}

/// A gun destroyed: its address may be another's next.
pub fn on_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(gun) = second_sight::destroyed(ctx) {
        GUNS.with(ctx.thread(), |guns| guns.remove(gun));
    }
    Flow::Continue
}

/// Each place's tick, every game, every replay of a tick: the switch input of the place plays the
/// next version; a tick's first place brings the guns made since (a picked copy) to the version
/// in force.
pub fn on_place_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !active(thread) {
        return Flow::Continue;
    }
    let Some(tick) = PlaceTick::at(ctx, wire::INPUT) else { return Flow::Continue };
    if tick.input {
        match step(thread, Event::Input) {
            Action::Apply { version, fit } => {
                bring_all(&tick.core, fit);
                log::line(&[Text("weapon_lab: version "), Dec(version.get()), Text(" in force at "), Dec(tick.now),
                            Text(" ms (place "), Dec(u32::from(tick.place)), Text(")")]);
            }
            Action::NoTable(version) => {
                log::line(&[Text("weapon_lab: a switch to version "), Dec(version.get()), Text(", not held")]);
                panic!("weapon_lab: a switch to a version this game does not hold")
            }
            _ => {}
        }
        SYNCED.set(thread, Some(tick.now));
    } else if SYNCED.get(thread) != Some(tick.now) {
        SYNCED.set(thread, Some(tick.now));
        bring_all(&tick.core, false);
    }
    Flow::Continue
}

/// The world's version, after the respawn rule's bytes (`weapon_lab::world`): a lab match only.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(version) = LAB.with(ctx.thread(), |lab| match lab {
        Lab::On(on) => Some(on.version),
        Lab::Off => None,
    }) {
        vostok::respawn::save(ctx, &weapon_lab::world::bytes(version));
    }
    Flow::Continue
}

pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !active(thread) {
        return Flow::Continue;
    }
    // The world check (patch 87) refused a world whose record does not read or names a version
    // this game does not hold; this game's own worlds name versions it played.
    let version = vostok::respawn::load::<{ weapon_lab::world::LEN }>(ctx)
        .and_then(|bytes| weapon_lab::world::read(&bytes))
        .expect("weapon_lab: a checked lab world's record");
    if let Action::UnknownWorld(version) = step(thread, Event::WorldLoaded(version)) {
        log::line(&[Text("weapon_lab: a world of version "), Dec(version.get()), Text(", not held")]);
        panic!("weapon_lab: a world of a version this game does not hold");
    }
    Flow::Continue
}

/// Every world's load's end: every gun to the world's version.
pub fn on_world_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if active(ctx.thread())
        && let Some(core) = native::loaded(ctx)
    {
        bring_all(&core, false);
        // The ticks replayed from here bring the guns registered in them again.
        SYNCED.set(ctx.thread(), None);
    }
    Flow::Continue
}

/// What bounds a weapon's loaded rounds at a world's load (patch 115).
pub fn magazine_bound(thread: &Thread) -> MagazineBound {
    if active(thread) { MagazineBound::Clips } else { MagazineBound::Capacity }
}

/// The versions a world may name in this game (patch 87's check), and how many: none in a match
/// without the lab.
pub fn held(thread: &Thread) -> Option<([Version; weapon_lab::KEPT + 2], usize)> {
    LAB.with(thread, |lab| match lab {
        Lab::On(on) => {
            let mut versions = [Version::GAME_DATA; weapon_lab::KEPT + 2];
            let mut count = 0;
            for (slot, version) in versions.iter_mut().zip(on.tables.versions().into_iter().flatten()) {
                *slot = version;
                count += 1;
            }
            Some((versions, count))
        }
        Lab::Off => None,
    })
}

/// A lab message of the server (patch 114's dispatch hands it over).
pub fn on_message(thread: &Thread, message: LabMessage<'_>) {
    let Some((match_id, decoded)) = message.decoded else {
        return log::line(&[Text("weapon_lab: a message that does not read: dropped")]);
    };
    let connection = message.connection;
    if connection.as_ref().is_some_and(|connection| match_id != connection.match_id()) {
        return log::line(&[Text("weapon_lab: a message of another match: dropped")]);
    }
    match step(thread, Event::Message(&decoded)) {
        Action::Holds(serial) => {
            if let Message::Table { version, table, .. } = decoded {
                log::line(&[Text("weapon_lab: holds version "), Dec(version.get()), Text(" ("),
                            Dec(table.len() as u32), Text(" values)")]);
            }
            match &connection {
                Some(connection) => answer(connection, serial),
                None => wait_to_answer(thread, serial),
            }
        }
        Action::Answered(answer) => {
            let mut line = Line::new();
            line.push("weapon lab: ");
            match answer {
                Answer::Full => line.push("shared table full. Reduce the overrides and save again."),
                Answer::Waits => line.push("your save waits for the change under way"),
                Answer::Replaced => line.push("a newer save took your waiting save's place"),
                Answer::NotAWeapon(weapon) => {
                    line.push("refused by the server: no weapon ");
                    line.number(u32::from(weapon.get()));
                }
            }
            say(thread, &line);
        }
        Action::Dropped => log::line(&[Text("weapon_lab: a message in a match without the lab: dropped")]),
        _ => {}
    }
}

/// Tells the server this game holds an announcement; when the pool has no room, at a frame's.
fn answer(connection: &Connection<'_>, serial: Serial) {
    if !connection.lab(&wire::holds(connection.match_id(), serial)) {
        wait_to_answer(connection.thread(), serial);
    }
}

fn wait_to_answer(thread: &Thread, serial: Serial) {
    UNANSWERED.update(thread, |mut waiting| {
        if let Some(slot) = waiting.iter_mut().find(|slot| slot.is_none() || **slot == Some(serial)) {
            *slot = Some(serial);
        }
        waiting
    });
}

/// A line on the console and in the patch log.
fn say(thread: &Thread, line: &Line) {
    console::game_line(thread, line.c_str());
    log::line(&[Text(line.text())]);
}

/// The frame's end, before the game's time moves on: the switch the server told this game to play
/// is queued when no profile input of this game has the wire tick yet.
pub fn on_frame_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !LAB.with(thread, |lab| matches!(lab, Lab::On(on) if matches!(on.switch, lab::Switch::Told(_)))) {
        return Flow::Continue;
    }
    let Some(frame) = FrameEnd::at(ctx) else { return Flow::Continue };
    if step(thread, Event::FrameEnd { busy: frame.busy() }) == Action::QueueSwitch && !frame.send_weapon_lab() {
        step(thread, Event::Unqueued);
    }
    Flow::Continue
}

/// Every frame: the answers and the save's parts that waited for room, the file's look twice a
/// second, the console's line and `weapon-lab.current.txt` at a new version.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !active(thread) {
        return Flow::Continue;
    }
    let Some(dictionary) = Dictionary::at_game_tick(ctx) else { return Flow::Continue };
    let connection = Connection::at_game_tick(ctx);
    if let Some(connection) = &connection {
        let waiting = UNANSWERED.get(thread);
        UNANSWERED.set(thread, [None; ANSWERS]);
        waiting.into_iter().flatten().for_each(|serial| answer(connection, serial));
        send_parts(thread, connection, step(thread, Event::PartSent(false)));
    }
    let (watch, last) = WATCH.get(thread);
    let now = files::tick_count();
    if now.wrapping_sub(last) >= watch::EVERY || watch == Watch::First {
        let (watch, look) = watch.look(seen());
        WATCH.set(thread, (watch, now));
        match look {
            Look::Nothing => {}
            Look::Make => {
                make_template();
                WATCH.set(thread, (Watch::Taken(seen()), files::tick_count()));
            }
            Look::Take => take(thread, &dictionary, connection.as_ref()),
        }
    }
    SETS.with(thread, |sets| tell_new_version(thread, &Data::of(&dictionary, sets)));
    Flow::Continue
}

/// Sends the parts `action` asks for while they go.
fn send_parts(thread: &Thread, connection: &Connection<'_>, mut action: Action) {
    while let Action::SendPart { id, part } = action {
        let sent = LAB.with(thread, |lab| match lab {
            Lab::On(on) => match on.save {
                Save::Reset(id) => wire::reset(connection.match_id(), id),
                Save::Sending { table, .. } => wire::save_part(&table, connection.match_id(), id, part),
                Save::None => None,
            },
            Lab::Off => None,
        });
        let went = sent.is_some_and(|(bytes, len)| connection.lab(bytes.get(..len).unwrap_or_default()));
        if !went {
            return;
        }
        action = step(thread, Event::PartSent(true));
    }
}

fn seen() -> Seen {
    let mut data = FindData::new();
    let Some(path) = Path::new(FILE) else { return Seen::Missing };
    match Find::first(path, &mut data) {
        Some(_) if !data.is_folder() => match data.size() {
            Some(size) => Seen::File { written: data.last_written(), size },
            None => Seen::File { written: data.last_written(), size: u32::MAX },
        },
        _ => Seen::Missing,
    }
}

/// File writes, a few KB at a time.
struct Writer {
    file: File,
    buffer: [u8; 4096],
    len: usize,
}

impl Writer {
    fn create(path: &[u8]) -> Option<Writer> {
        Some(Writer { file: File::create_always(Path::new(path)?)?, buffer: [0; 4096], len: 0 })
    }

    fn flush(&mut self) {
        self.file.write(self.buffer.get(..self.len).unwrap_or_default());
        self.len = 0;
    }
}

impl Sink for Writer {
    fn put(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(self.buffer.len()) {
            if self.len + chunk.len() > self.buffer.len() {
                self.flush();
            }
            if let Some(room) = self.buffer.get_mut(self.len..self.len + chunk.len()) {
                room.copy_from_slice(chunk);
                self.len += chunk.len();
            }
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.flush();
    }
}

impl Sink for Line {
    fn put(&mut self, bytes: &[u8]) {
        if let Ok(text) = core::str::from_utf8(bytes) {
            self.push(text);
        }
    }
}

/// The balance build carries defaults from its own server game data.
/// CREATE_NEW preserves any file the player has already edited.
fn make_template() {
    #[cfg(feature = "lab-template")]
    if let Some(mut file) = Path::new(FILE).and_then(File::create_new) {
        file.write(include_bytes!(env!("SRP_LAB_TEMPLATE")));
        log::line(&[Text("weapon_lab: created weapon-lab.txt from the lab game data")]);
    }
}

pub fn on_process_start(_: &mut Context<'_>) -> Flow<NoExit> {
    make_template();
    Flow::Continue
}

/// The file stood unchanged for two looks: read it whole; a refusal changes nothing.
fn take(thread: &Thread, dictionary: &Dictionary<'_>, connection: Option<&Connection<'_>>) {
    let started = vostok::clock::milliseconds(thread);
    let read = Path::new(FILE).map_or(Err(ReadRefusal::NotRead), |path| {
        files::read_whole(path, FILE_ROOM, |text| {
            if text.iter().all(u8::is_ascii_whitespace) {
                Ok(None)
            } else {
                SETS.with(thread, |sets| text::parse(text, &Data::of(dictionary, sets))).map(Some)
            }
        })
    });
    let took = vostok::clock::milliseconds(thread).wrapping_sub(started);
    let mut line = Line::new();
    line.push("weapon lab: weapon-lab.txt ");
    match read {
        Err(ReadRefusal::NotRead) => line.push("could not be read"),
        Err(ReadRefusal::TooBig) => line.push("is too big"),
        Err(ReadRefusal::NoRoom) => line.push("could not be read: no memory"),
        Ok(Err(error)) => {
            line.push("not taken: line ");
            line.number(error.line);
            line.push(": ");
            error.reason.describe(&mut line);
        }
        Ok(Ok(file)) => {
            let event = match &file {
                Some(table) => {
                    line.push("saved: ");
                    line.number(table.len() as u32);
                    line.push(" local overrides. Waiting for the shared version.");
                    Event::Saved(table)
                }
                None => {
                    line.push("blank: resetting everyone's changes");
                    Event::Reset
                }
            };
            say(thread, &line);
            log::line(&[Text("weapon_lab: read and parsed in "), Dec(took), Text(" ms")]);
            let action = step(thread, event);
            if let Some(connection) = connection {
                send_parts(thread, connection, action);
            }
            return;
        }
    }
    say(thread, &line);
}

/// Warn once per affected weapon on the console and mark each unused
/// field in the current file. A comment survives a copy back to the editor.
fn inactive_setting(table: &Table, entry: weapon_lab::Entry, data: &Data<'_, '_>) -> Option<Line> {
    use weapon_lab::tuning::RecoilMode;
    let required = table.recoil_mode(entry.weapon()).inactive(entry.stat())?;
    let mut line = Line::new();
    line.push("weapon lab: [");
    line.put(data.name(entry.weapon()).unwrap_or(b"?"));
    line.push("] ");
    line.push(entry.stat().name());
    if entry.index() != 0 {
        line.push("[");
        line.number(u32::from(entry.index()));
        line.push("]");
    }
    line.push(" inactive. Set recoil_version = ");
    line.push(match required { RecoilMode::V1 => "1", RecoilMode::V2 => "2" });
    line.push(" in this section and save again.");
    Some(line)
}

/// At a version newer than any told: the console's line and `weapon-lab.current.txt`.
fn tell_new_version(thread: &Thread, data: &Data<'_, '_>) {
    let Some(held) = LAB.with(thread, |lab| match lab {
        Lab::On(on) if on.version > TOLD.get(thread) => on.tables.held(on.version).copied(),
        _ => None,
    }) else { return };
    TOLD.set(thread, held.version);
    let mut line = Line::new();
    line.push("weapon lab: version ");
    line.number(held.version.get());
    line.push(" by place ");
    line.number(u32::from(held.saver.get()));
    line.push(": ");
    line.number(held.table.len() as u32);
    line.push(" values differ from the game data");
    say(thread, &line);
    let mut warned = None;
    for &entry in held.table.entries() {
        if warned != Some(entry.weapon()) && let Some(message) = inactive_setting(&held.table, entry, data) {
            say(thread, &message);
            warned = Some(entry.weapon());
        }
    }
    let Some(mut writer) = Writer::create(CURRENT) else { return };
    writer.put(b"# Shared settings in force. Check the same version on both computers.\r\n# ");
    writer.put(line.text().as_bytes());
    writer.put(b"\r\n");
    let mut last = None;
    for entry in held.table.entries() {
        if last != Some(entry.weapon()) {
            last = Some(entry.weapon());
            writer.put(b"\r\n");
            text::write_weapon(&mut writer, data.name(entry.weapon()).unwrap_or(b"?"));
            if entry.weapon().set_index().is_none() && entry.stat().for_gun() {
                let (ready, total) = GUNS.with(thread, |guns| guns.counts(entry.weapon(), held.version));
                let mut status = Line::new();
                status.push("# Matching weapons on this client at the switch: ");
                status.number(ready);
                status.push(" of ");
                status.number(total);
                status.push(" on this version");
                if total == 0 { status.push(". Check the equipped variant."); }
                writer.put(status.text().as_bytes());
                writer.put(b"\r\n");
            }
        }
        if let Some(message) = inactive_setting(&held.table, *entry, data) {
            writer.put(b"# ");
            writer.put(message.text().as_bytes());
            writer.put(b"\r\n");
        }
        text::write_entry(&mut writer, *entry);
    }
}

#[cfg(all(test, feature = "lab-template"))]
#[test]
fn included_patterns_switch_the_ak12_and_keep_the_original_default() {
    use ::recoil::{Aim, Game, GameTime, pattern::{Jitter, Shot}};
    use weapon_lab::Entry;

    struct Plain;
    impl Game for Plain {
        fn pow(&self, base: f32, exponent: f32) -> f32 { base.powf(exponent) }
        fn modified(&self, amount: f32) -> f32 { amount }
    }

    let id = WeaponId::new(363).unwrap();
    let mut table = Table::EMPTY;
    assert_eq!(weapon_lab::pattern::validate(RECOIL_BANK), Some(103));
    assert!(table.pattern(id, RECOIL_BANK).is_none());
    assert!(Entry::new(id, Stat::RecoilVersion, 1.5).is_none());
    table.insert(Entry::new(id, Stat::RecoilVersion, 2.0).unwrap()).unwrap();
    table.insert(Entry::new(id, Stat::V2Randomness, 0.0).unwrap()).unwrap();
    let rule = table.pattern(id, RECOIL_BANK).unwrap();
    let shot = Shot { at: GameTime(0), aim: Aim::Aimed, zoom: 1.0, jitter: Jitter { x: 0.2, y: 0.5 } };
    let first = rule.shot(None, 0.1, shot, &Plain);
    let hip = rule.shot(None, 0.1, Shot { aim: Aim::Hip, ..shot }, &Plain);
    assert!((first.speed[1] * 0.1 - 0.0125).abs() < 1e-7);
    assert!((hip.speed[1] * 0.1 - 0.014375).abs() < 1e-7);
    let next = rule.shot(Some(first), 0.1, Shot { at: GameTime(92), ..shot }, &Plain);
    assert!((next.speed[0] * 0.1 + 0.0004575684).abs() < 1e-7);
    assert!((next.speed[1] * 0.1 - 0.010460044).abs() < 1e-7);

    // A row can parse and travel in a V1 table without changing a V1
    // shot. Exercise the player's text through the live shot callback.
    struct Example(WeaponId);
    impl text::GameData for Example {
        fn weapon(&self, name: &[u8]) -> Option<WeaponId> {
            (name == b"wpn_ak_12").then_some(self.0)
        }
        fn base(&self, _: WeaponId, stat: Stat) -> Option<f32> {
            matches!(stat, Stat::RecoilVersion | Stat::V2Randomness | Stat::AimedRecoil).then_some(1.0)
        }
        fn profile(&self, id: WeaponId) -> Option<weapon_lab::pattern::Profile> {
            weapon_lab::pattern::Profile::find(RECOIL_BANK, id.get())
        }
    }

    use weapon_lab::tuning::RecoilMode::{V1, V2};
    let data = Example(id);
    let inactive = text::parse(b"[wpn_ak_12]\nrecoil_version = 1\nv2_aim[1] = 0, 0, 0\n", &data).unwrap();
    assert!(inactive.pattern(id, RECOIL_BANK).is_none());
    assert_eq!(inactive.recoil_mode(id).inactive(Stat::V2AimStrength), Some(V2));
    assert_eq!(inactive.recoil_mode(id).inactive(Stat::AimedRecoil), None);
    let active = text::parse(
        b"[wpn_ak_12]\nrecoil_version = 2\nv2_randomness = 0\nv2_aim[1] = 0, 0, 0\naimed_recoil = 3\n",
        &data,
    ).unwrap();
    assert_eq!(active.recoil_mode(id).inactive(Stat::AimedRecoil), Some(V1));
    assert_eq!(active.recoil_mode(id).inactive(Stat::V2AimStrength), None);
    let edited = active.pattern(id, RECOIL_BANK).unwrap();
    let fire = |aim| edited.shot_with(None, 0.1, Shot { aim, ..shot }, &Plain, |step| {
        active.edit_step(id, step, f32::sin_cos);
    });
    let (aimed, spread) = fire(Aim::Aimed);
    assert_eq!((aimed.speed[0], aimed.speed[1], spread), (0.0, 0.0, 0.0));
    assert_eq!(fire(Aim::Hip).0.speed, hip.speed);
}

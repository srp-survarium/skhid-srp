//! Patch 258: a key's tap and its hold are two bindings (the rules:
//! docs/notes/quick-slots.md, "Tap and hold"; client_patch.md section 3.120).
//!
//! A hold binding gives a key a second action, fired when the key stays down
//! the player's hold time ([`HoldTime`], the Settings' slider; 0.4 s by
//! default); a release before that is the key's own action (its tap).
//! The decision is made in the local game, where the keys' events are, before
//! the input builder reads them: a key with a hold is taken at
//! player_input_handler::on_keyboard_action once the binder answered
//! (`hold_keys.key`), its own event is not pushed, and what its machine
//! decides goes into the handler's event ring as a key's event does. So the
//! input's action bits are the only thing that leaves the game, as for any
//! key: nothing of a match, the server or a world changes.
//!
//! - A key with no hold binding is never looked at twice: the game's own code
//!   runs for it, untouched, with no delay.
//! - A key whose own action is held down for what it does (movement, fire,
//!   aim, use, ...) is not taken either: its hold binding does nothing while
//!   that is so, so nothing delays it ([`Tap::of`]).
//! - A press is a tap or a hold, never neither: released before the time, the
//!   tap's down goes into that frame and its up into the next (the shortest
//!   press the game's own keyboard makes); still down at a held tick at or
//!   past the time, the hold's down goes in, then its held state every frame,
//!   then its up at the release.
//! - A frame of the handler without the key's event ends its press with
//!   nothing fired: the focus lost (the keyboard's states are cleared, no up
//!   comes: keyboard::execute 0x3B9054), the menu, the chat or the console
//!   taking the keys, the match's end. The game's own held key ends the same
//!   way there: its action is just no longer in the ring.
//!
//! The hold table ([`Holds`]) and the hold time have one owner, [`HoldKeys`],
//! with the keys' machines beside them: user.cfg's `srp_hold_binds` and
//! `srp_hold_time` are read into it once, after the file ran
//! (`configs.texts`), and every change goes through it. The Bindings window
//! changes its own copy of the table (`staged`: `key_bindings.rs`'s calls,
//! the Controls tab's Default settings), which the Settings' Apply makes the
//! table in effect (the machines of the keys it moved reset, user.cfg
//! written) and Cancel, or the menu closed without either, throws away, as
//! the tab's key rows are kept (the owner, 2026-11-29: "I press default
//! settings, then cancel, but default settings are still set"). The slider
//! ([`on_time_call`]) sets the hold time when the tab is applied.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::num::NonZeroU8;

use artefact_carry::carry::QuickSlot;

use crate::item_hotkeys::{self, ItemKey};
use crate::quick_keys;
use crate::key_bindings::{parse_decimal, parse_pair};
use crate::mission_keys;
use crate::vostok::clock::RealTime;
use crate::vostok::key_text::{CellKey, HudCell};
use crate::vostok::language::ConsoleString;
use crate::vostok::log::{self, Piece::*};
use crate::vostok::settings::{ConsoleFloat, Menu, MenuKey, OptionsCall, SliderSteps, save_user_config};
use crate::vostok::{
    Action, ActionState, Context, Flow, HoldKeysOnCellKeyExit, HoldKeysOnKeyExit, HoldKeysOnMenuKeyExit, InputHandler, KeyAction,
    KeyboardAction,
    Lock, NoExit, Thread,
};

/// How long a key stays down before its hold fires, in real time, until the
/// player picks another ([`HoldTime`]). A default the owner can change
/// (2026-11-29: S.T.A.L.K.E.R. 2's own quick-slot hold is not public and
/// Unreal's 1.0 s default is long for a medkit).
pub const HOLD_TIME_MS: u32 = 400;

/// The player's hold time: 0.2 to 1.0 s in steps of 0.05 s, the Settings'
/// slider's positions (the owner, 2026-11-29: "a slider which tells how long
/// held button takes"), kept in milliseconds.
///
/// - 0.2 s at the least: a deliberate tap is a key down for some 0.1 s, and a
///   slow frame adds to what the game sees of it; under 0.2 s taps would fire
///   holds.
/// - 1.0 s at the most: Unreal's own default hold (S.T.A.L.K.E.R. 2's PDA), the
///   longest any game of the kind asks; past it a hold is no use in a fight.
/// - 0.05 s a step: three frames at 60 a second, about the least difference a
///   hand feels, and seventeen positions on the slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldTime(u16);

impl HoldTime {
    pub const DEFAULT: HoldTime = HoldTime(HOLD_TIME_MS as u16);
    const LEAST_MS: u32 = 200;
    const MOST_MS: u32 = 1000;
    const STEP_MS: u32 = 50;
    /// The Settings' slider counts hundredths of a second.
    const MS_A_HUNDREDTH: u32 = 10;

    pub const fn ms(self) -> u32 {
        self.0 as u32
    }

    const fn of_ms(ms: u32) -> Option<HoldTime> {
        if ms >= HoldTime::LEAST_MS && ms <= HoldTime::MOST_MS && ms.is_multiple_of(HoldTime::STEP_MS) {
            Some(HoldTime(ms as u16))
        } else {
            None
        }
    }

    /// The slider's position, in hundredths of a second: one of its own, or none.
    pub fn of_hundredths(steps: SliderSteps) -> Option<HoldTime> {
        HoldTime::of_ms(u32::from(steps.get()) * HoldTime::MS_A_HUNDREDTH)
    }

    pub fn hundredths(self) -> SliderSteps {
        SliderSteps::new((self.ms() / HoldTime::MS_A_HUNDREDTH) as u16)
    }

    /// user.cfg's seconds as a hold time: the nearest position of the slider
    /// (a hand-edited value between two, or out of the range).
    pub fn of_seconds(seconds: f32) -> HoldTime {
        let (least, most) = (HoldTime(HoldTime::LEAST_MS as u16).hundredths(), HoldTime(HoldTime::MOST_MS as u16).hundredths());
        let ms = u32::from(SliderSteps::nearest(seconds, 100.0, least, most).get()) * HoldTime::MS_A_HUNDREDTH;
        let stepped = (ms + HoldTime::STEP_MS / 2) / HoldTime::STEP_MS * HoldTime::STEP_MS;
        HoldTime(stepped.clamp(HoldTime::LEAST_MS, HoldTime::MOST_MS) as u16)
    }

    /// Its seconds, as user.cfg keeps it.
    pub fn seconds(self) -> f32 {
        self.ms() as f32 / 1000.0
    }
}

const _: () = assert!(HoldTime::of_ms(HOLD_TIME_MS).is_some());

/// An action whose whole effect is its press: one frame of it does all it
/// does, so it can be a tap fired at a key's release, or a hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// quick_use_1..6 (39h..3Eh).
    Quick(QuickSlot),
    /// Patch 149's item keys (4Ah..59h).
    Item(ItemKey),
    /// throw_grenade (20h).
    Grenade,
    /// spot (22h): the input builder takes its down alone.
    Spot,
    /// wpn_1 (1Dh).
    Weapon1,
    /// wpn_2 (1Eh).
    Weapon2,
    /// wpn_reload (27h).
    Reload,
}

/// quick_use_1's action; quick_use_n is the n - 1 after it.
const QUICK_USE_1: u32 = 0x39;

impl Press {
    const COUNT: usize = 27;

    /// The presses by index: the quick uses, the item keys in their order,
    /// then the five.
    fn at(index: usize) -> Option<Press> {
        Some(match index {
            0..=5 => Press::Quick(QuickSlot::parse(index as u8)?),
            6..=21 => Press::Item(ItemKey::ALL[index - 6]),
            22 => Press::Grenade,
            23 => Press::Spot,
            24 => Press::Weapon1,
            25 => Press::Weapon2,
            26 => Press::Reload,
            _ => return None,
        })
    }

    /// Its index: `at`'s inverse (the item keys' actions are 4Ah.. in their order).
    fn index(self) -> usize {
        match self {
            Press::Quick(slot) => usize::from(slot.get()),
            Press::Item(key) => 6 + (key.action().0 - ItemKey::ALL[0].action().0) as usize,
            Press::Grenade => 22,
            Press::Spot => 23,
            Press::Weapon1 => 24,
            Press::Weapon2 => 25,
            Press::Reload => 26,
        }
    }

    fn all() -> impl Iterator<Item = Press> {
        (0..Press::COUNT).filter_map(Press::at)
    }

    pub const fn action(self) -> Action {
        match self {
            Press::Quick(slot) => Action(QUICK_USE_1 + slot.get() as u32),
            Press::Item(key) => key.action(),
            Press::Grenade => Action(0x20),
            Press::Spot => Action::SPOT,
            Press::Weapon1 => Action(0x1D),
            Press::Weapon2 => Action(0x1E),
            Press::Reload => Action(0x27),
        }
    }

    pub fn parse(action: Action) -> Option<Press> {
        Press::all().find(|press| press.action() == action)
    }
}

/// An action a hold may fire: a press, or use (35h), which is held to its end
/// once fired (the hold's own held state goes on to the key's release).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Press(Press),
    Use,
}

impl Hold {
    pub const COUNT: usize = Press::COUNT + 1;

    fn at(index: usize) -> Option<Hold> {
        if index == Press::COUNT { Some(Hold::Use) } else { Press::at(index).map(Hold::Press) }
    }

    /// Every hold, in the table's order.
    pub fn all() -> impl Iterator<Item = Hold> {
        (0..Hold::COUNT).filter_map(Hold::at)
    }

    /// Its place in the table and among the machines.
    fn index(self) -> usize {
        match self {
            Hold::Press(press) => press.index(),
            Hold::Use => Press::COUNT,
        }
    }

    pub const fn action(self) -> Action {
        match self {
            Hold::Press(press) => press.action(),
            Hold::Use => Action(0x35),
        }
    }

    pub fn parse(action: Action) -> Option<Hold> {
        Hold::all().find(|hold| hold.action() == action)
    }
}

/// What a key with a hold does at a tap: its own binding's action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    /// The key has no binding of its own: a tap does nothing.
    None,
    Press(Press),
}

impl Tap {
    /// The tap of a key whose own binding gives `action`; None for an action
    /// that is no press (it is held down for what it does, or the patch does
    /// not know it): such a key is not the machine's, the game's own code
    /// runs for it at once.
    pub fn of(action: Action) -> Option<Tap> {
        if action == Action::NONE { Some(Tap::None) } else { Press::parse(action).map(Tap::Press) }
    }
}

/// A keyboard key a hold can be on: a DirectInput code but Esc's (which ends
/// a key wait and opens the menu). A mouse button is none: its events come
/// another way (on_mouse_key_action), which this patch does not take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(NonZeroU8);

impl Key {
    const ESCAPE: u32 = 1;

    pub fn parse(code: u32) -> Option<Key> {
        if code == Key::ESCAPE {
            return None;
        }
        u8::try_from(code).ok().and_then(NonZeroU8::new).map(Key)
    }

    pub fn code(self) -> u32 {
        u32::from(self.0.get())
    }
}

/// `srp_hold_binds`' room: a record of five bytes for each hold, and the zero.
const SAVED_SIZE: usize = 160;
const RECORD: usize = 5;

/// The hold table: each hold's key, if it has one; no key is two holds'.
/// user.cfg keeps it as `srp_hold_binds`, a record `AAKK|` for each bound
/// hold: the action's id and the key's code, two hex digits each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holds {
    keys: [Option<Key>; Hold::COUNT],
}

impl Holds {
    /// No hold bound: what every player starts with (no default pairs; the
    /// owner's to change, 2026-11-29).
    pub const NONE: Holds = Holds { keys: [None; Hold::COUNT] };

    pub fn key(&self, hold: Hold) -> Option<Key> {
        self.keys[hold.index()]
    }

    /// The hold `key` fires.
    pub fn hold_of(&self, key: Key) -> Option<Hold> {
        Hold::all().find(|&hold| self.key(hold) == Some(key))
    }

    /// Gives `key` to `hold`; the hold that had the key loses it and is returned.
    fn bind(&mut self, hold: Hold, key: Key) -> Option<Hold> {
        let loser = self.hold_of(key).filter(|&other| other != hold);
        if let Some(loser) = loser {
            self.keys[loser.index()] = None;
        }
        self.keys[hold.index()] = Some(key);
        loser
    }

    fn unbind(&mut self, hold: Hold) {
        self.keys[hold.index()] = None;
    }

    /// The saved text's table, and how many records were left out: one not of
    /// the form, of no hold's action or no key, a hold's second, a key's
    /// second (a hand-edited or cut file: never an error).
    pub fn parse(text: &[u8]) -> (Holds, u32) {
        let mut holds = Holds::NONE;
        let mut dropped = 0;
        for record in text.split(|&b| b == b'|').filter(|record| !record.is_empty()) {
            match parse_record(record) {
                Some((hold, key)) if holds.key(hold).is_none() && holds.hold_of(key).is_none() => {
                    holds.keys[hold.index()] = Some(key);
                }
                _ => dropped += 1,
            }
        }
        (holds, dropped)
    }

    /// Its text into `out`; the length.
    pub fn text(&self, out: &mut [u8; SAVED_SIZE]) -> usize {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let mut len = 0;
        for hold in Hold::all() {
            let Some(key) = self.key(hold) else { continue };
            for (i, byte) in [hold.action().0, key.code()].into_iter().enumerate() {
                out[len + 2 * i] = HEX[(byte >> 4 & 15) as usize];
                out[len + 2 * i + 1] = HEX[(byte & 15) as usize];
            }
            out[len + 4] = b'|';
            len += RECORD;
        }
        len
    }
}

const _: () = assert!(Hold::COUNT * RECORD < SAVED_SIZE);

/// `AAKK`: a hold's action and a key's code, two hex digits each.
fn parse_record(record: &[u8]) -> Option<(Hold, Key)> {
    let &[a, b, c, d] = record else { return None };
    let byte = |high: u8, low: u8| Some(char::from(high).to_digit(16)? << 4 | char::from(low).to_digit(16)?);
    Some((Hold::parse(Action(byte(a, b)?))?, Key::parse(byte(c, d)?)?))
}

/// A frame of the input handler, counted: what tells a key's event this frame
/// from one before. Only compared; it wraps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame(u32);

impl Frame {
    const fn next(self) -> Frame {
        Frame(self.0.wrapping_add(1))
    }
}

/// A key with a hold, between its events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    /// Up, as far as the handler knows.
    Idle,
    /// Down since `since`, last heard of in the frame `seen`; neither its tap
    /// nor its hold fired yet.
    Pressed { since: RealTime, seen: Frame },
    /// The hold fired and is held; the key last heard of in the frame `seen`.
    Holding { seen: Frame },
    /// Released as a tap in the frame `at`: the tap's down went into that
    /// frame, its up goes into the next.
    Tapped { tap: Press, at: Frame },
}

/// What happens to a key with a hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// It went down.
    Down { now: RealTime, frame: Frame },
    /// It is down this frame (the keyboard's held tick, every frame for every
    /// key down: keyboard::process 0x3B9B99).
    Held { now: RealTime, frame: Frame },
    /// It went up; `tap`: its own action as the binder answers now.
    Up { tap: Tap, frame: Frame },
    /// The frame's keys are all handed out. A key down that was not heard of
    /// in it is gone without an up: the focus lost, the menu, the chat or the
    /// console taking the keys, the match ended.
    FrameEnd { frame: Frame },
    /// Its hold binding changed or went.
    Rebound,
}

/// What a key's step puts among the frame's events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emit {
    Nothing,
    TapDown(Press),
    TapUp(Press),
    HoldDown,
    HoldHeld,
    HoldUp,
}

impl Machine {
    /// The one transition: total over the states and the events. `time`: the
    /// player's hold time.
    pub fn step(self, event: Event, time: HoldTime) -> (Machine, Emit) {
        use Machine::{Holding, Idle, Pressed, Tapped};
        match (self, event) {
            (_, Event::Rebound) => (Idle, Emit::Nothing),

            // a press begins: a down, or a held tick with no down before it (held from
            // before the handler got its keys back: the press counts from now)
            (Idle | Pressed { .. } | Holding { .. }, Event::Down { now, frame }) | (Idle, Event::Held { now, frame }) => {
                (Pressed { since: now, seen: frame }, Emit::Nothing)
            }
            (Tapped { tap: last, .. }, Event::Down { now, frame } | Event::Held { now, frame }) => {
                (Pressed { since: now, seen: frame }, Emit::TapUp(last))
            }

            (Pressed { since, .. }, Event::Held { now, frame }) => {
                if now.since(since) >= time.ms() {
                    (Holding { seen: frame }, Emit::HoldDown)
                } else {
                    (Pressed { since, seen: frame }, Emit::Nothing)
                }
            }
            (Holding { .. }, Event::Held { frame, .. }) => (Holding { seen: frame }, Emit::HoldHeld),

            // released before a held tick saw the time reached: a tap, whatever the time
            (Pressed { .. }, Event::Up { tap: Tap::Press(tap), frame }) => (Tapped { tap, at: frame }, Emit::TapDown(tap)),
            (Pressed { .. }, Event::Up { tap: Tap::None, .. }) => (Idle, Emit::Nothing),
            (Holding { .. }, Event::Up { .. }) => (Idle, Emit::HoldUp),
            (Idle | Tapped { .. }, Event::Up { .. }) => (self, Emit::Nothing),

            (Idle, Event::FrameEnd { .. }) => (Idle, Emit::Nothing),
            (Pressed { seen, .. } | Holding { seen }, Event::FrameEnd { frame }) => {
                (if seen == frame { self } else { Idle }, Emit::Nothing)
            }
            (Tapped { tap, at }, Event::FrameEnd { frame }) => {
                if at == frame { (self, Emit::Nothing) } else { (Idle, Emit::TapUp(tap)) }
            }
        }
    }
}

/// Where the hud shows a hold charging: on what the hold will fire, never on
/// the key's own action's cell (the owner, 2026-11-29: G his medkit's key and
/// the grenade's hold, "the medkit was filling in with the animation, not
/// the grenade").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the hud's quick cell the hold's action will use.
    Slot(QuickSlot),
    /// At the crosshair: the hold's action has no quick cell.
    Crosshair,
}

/// What the hud shows of the keys' holds: `root.srp_hold_charge(place, permille)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charge {
    None,
    /// A press charging: 1..=999 of the hold time gone.
    Filling { place: Place, permille: u16 },
    /// A hold fired: the movie flashes once and ends the fill itself.
    Fired { place: Place },
}

impl Charge {
    /// The crosshair's place for the movie: the one after the six quick slots.
    const CROSSHAIR: u32 = 6;

    fn filling(place: Place, held_ms: u32, time: HoldTime) -> Charge {
        // (32-bit arithmetic: the arena has no 64-bit division; a hold time is 1000 ms at most)
        let permille = (held_ms.min(time.ms()) * 1000 / time.ms()).clamp(1, 999);
        Charge::Filling { place, permille: permille as u16 }
    }

    /// The movie's arguments: the place (0..5 a quick slot, 6 the crosshair)
    /// and the charge (0 none, 1..999 filling, 1000 fired).
    fn arguments(self) -> [u32; 2] {
        let place = |place| match place {
            Place::Slot(slot) => u32::from(slot.get()),
            Place::Crosshair => Charge::CROSSHAIR,
        };
        match self {
            Charge::None => [Charge::CROSSHAIR, 0],
            Charge::Filling { place: at, permille } => [place(at), u32::from(permille)],
            Charge::Fired { place: at } => [place(at), 1000],
        }
    }
}

/// The Bindings window's wait for a hold's key (a press on a hold's row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    None,
    For(Hold),
}

/// The keys' holds: the table in effect (the machines', user.cfg's) and the
/// Bindings window's own (what the Settings' Apply puts in effect), the hold
/// time, each hold's key's machine, the handler's frame, the window's wait
/// and what the hud was last told. The one owner of all of it.
struct HoldKeys {
    holds: Holds,
    staged: Holds,
    time: HoldTime,
    machines: [Machine; Hold::COUNT],
    frame: Frame,
    wait: Wait,
    shown: Charge,
}

impl HoldKeys {
    const NEW: HoldKeys = HoldKeys {
        holds: Holds::NONE,
        staged: Holds::NONE,
        time: HoldTime::DEFAULT,
        machines: [Machine::Idle; Hold::COUNT],
        frame: Frame(0),
        wait: Wait::None,
        shown: Charge::None,
    };

    fn step(&mut self, hold: Hold, event: Event) -> Emit {
        let (next, emit) = self.machines[hold.index()].step(event, self.time);
        self.machines[hold.index()] = next;
        emit
    }

    /// The table and the hold time as user.cfg had them: every key up.
    fn load(&mut self, holds: Holds, time: HoldTime) {
        self.holds = holds;
        self.staged = holds;
        self.time = time;
        self.machines = [Machine::Idle; Hold::COUNT];
    }

    /// The window gives `key` to `hold` (the hold that had it loses it): its
    /// own table's, in effect at the Settings' Apply. Its wait is over.
    fn bind(&mut self, hold: Hold, key: Key) {
        self.staged.bind(hold, key);
        self.wait = Wait::None;
    }

    fn unbind(&mut self, hold: Hold) {
        self.staged.unbind(hold);
        self.wait = Wait::None;
    }

    /// Whether the window's table is not the one in effect: a change for Apply.
    fn pending(&self) -> bool {
        self.staged != self.holds
    }

    /// The Settings' Apply: the window's table in effect, the machine of
    /// every hold whose key it changed starting over. Whether it changed any.
    fn apply(&mut self) -> bool {
        let (staged, before) = (self.staged, self.holds);
        let mut changed = false;
        for hold in Hold::all().filter(|&hold| staged.key(hold) != before.key(hold)) {
            self.step(hold, Event::Rebound);
            changed = true;
        }
        self.holds = staged;
        changed
    }

    /// The Settings' Cancel, or the menu closed: the window's table is the
    /// one in effect again, its wait over.
    fn revert(&mut self) {
        self.staged = self.holds;
        self.wait = Wait::None;
    }

    /// The hold the hud shows charging and how long its key is down: the
    /// press begun last.
    fn charging(&self, now: RealTime) -> Option<(Hold, u32)> {
        Hold::all()
            .zip(&self.machines)
            .filter_map(|(hold, machine)| match *machine {
                Machine::Pressed { since, .. } => Some((hold, now.since(since))),
                _ => None,
            })
            .min_by_key(|&(_, held_ms)| held_ms)
    }
}

static KEYS: Lock<HoldKeys> = Lock::new(HoldKeys::NEW);

/// The table as user.cfg keeps it (`srp_hold_binds <records>`).
static SAVED: ConsoleString<SAVED_SIZE> = ConsoleString::new();

/// The hold time as user.cfg keeps it (`srp_hold_time <seconds>`, 0.2 to 1;
/// the console stores the least for a value out of the range).
static SAVED_TIME: ConsoleFloat = ConsoleFloat::new(
    HOLD_TIME_MS as f32 / 1000.0,
    HoldTime::LEAST_MS as f32 / 1000.0,
    HoldTime::MOST_MS as f32 / 1000.0,
);

/// The Settings' slider's call, and the variable's name.
pub const TIME_NAME: &CStr = c"srp_hold_time";
const TIME_LABEL: &CStr = c"st_srp_hold_time_option";

/// The player's hold time, as the Settings have it.
pub fn hold_time(thread: &Thread) -> HoldTime {
    KEYS.with(thread, |keys| keys.time)
}

/// game::on_configs_loaded's start: the variables in the engine's list, so
/// user.cfg's lines set them and the game's save writes them.
pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    SAVED.register(ctx.thread(), c"srp_hold_binds");
    SAVED_TIME.register(ctx.thread(), TIME_NAME);
    Flow::Continue
}

/// user.cfg ran: its table and its hold time read, once.
pub fn on_configs_texts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let (holds, dropped) = Holds::parse(SAVED.get(thread));
    if dropped != 0 {
        log::line(&[Text("hold_keys: srp_hold_binds: "), Dec(dropped), Text(" malformed or repeated records left out")]);
    }
    let time = HoldTime::of_seconds(SAVED_TIME.get(thread));
    KEYS.with(thread, |keys| keys.load(holds, time));
    Flow::Continue
}

/// The Settings' call of the hold time's slider (the Controls tab's, with the
/// Bindings button): `srp_hold_time` with a position in hundredths of a
/// second sets it (the owner's value and user.cfg at once; a text that is no
/// position of the slider sets nothing), and with or without one answers
/// `root.srp_slider_option(name, label, saved, least, most, default)`, all in
/// hundredths. Whether the call was it.
pub fn on_time_call(call: &OptionsCall<'_>, method: &CStr) -> bool {
    if method != TIME_NAME {
        return false;
    }
    let thread = call.thread();
    if let Some(time) = call.string_argument(0).and_then(SliderSteps::parse).and_then(HoldTime::of_hundredths) {
        KEYS.with(thread, |keys| keys.time = time);
        SAVED_TIME.set(thread, time.seconds());
        save_user_config(thread);
    }
    let time = KEYS.with(thread, |keys| keys.time);
    let mut label = [0; 0x200];
    let label = call.translate(TIME_LABEL, &mut label);
    let mut rooms = [[0; 8]; 4];
    let [saved, least, most, default] = &mut rooms;
    let times = [time, HoldTime(HoldTime::LEAST_MS as u16), HoldTime(HoldTime::MOST_MS as u16), HoldTime::DEFAULT];
    let [saved, least, most, default] = [
        times[0].hundredths().text(saved),
        times[1].hundredths().text(least),
        times[2].hundredths().text(most),
        times[3].hundredths().text(default),
    ];
    call.answer(c"root.srp_slider_option", &[TIME_NAME, label, saved, least, most, default]);
    true
}

/// Writes the table to user.cfg now.
fn save(thread: &Thread, holds: &Holds) {
    let mut text = [0; SAVED_SIZE];
    let len = holds.text(&mut text);
    SAVED.set(thread, &text[..len]);
    save_user_config(thread);
}

/// Where the hud shows `hold` charging: the cell of what it will fire. A
/// quick use's is its key's own cell (the hud's cell n is quick key n's place,
/// patch 256); an item key's is the cell of its item's place, the grenade
/// key's the first grenade's. An action with no cell (spot, a weapon slot,
/// reload, use; an item the kit has not, a place no quick key has) charges at
/// the crosshair.
fn place(hold: Hold, handler: &InputHandler<'_>, thread: &Thread) -> Place {
    let cell_of = |ordinal: Option<QuickSlot>| ordinal.and_then(|ordinal| quick_keys::cell_of(thread, handler, ordinal));
    let cell = match hold {
        Hold::Press(Press::Quick(key)) => Some(key),
        Hold::Press(Press::Item(key)) => cell_of(
            handler.local_inventory().and_then(|inventory| item_hotkeys::quick_slot(key, |slot| inventory.quick_item(slot))),
        ),
        Hold::Press(Press::Grenade) => cell_of(
            handler.local_inventory().and_then(|inventory| item_hotkeys::grenade_slot(|slot| inventory.quick_item(slot))),
        ),
        Hold::Press(Press::Spot | Press::Weapon1 | Press::Weapon2 | Press::Reload) | Hold::Use => None,
    };
    cell.map_or(Place::Crosshair, Place::Slot)
}

fn tell_hud(handler: &InputHandler<'_>, charge: Charge) {
    if let Some(movie) = handler.hud_movie() {
        movie.invoke_uints(c"root.srp_hold_charge", &charge.arguments());
    }
}

fn push(handler: &mut InputHandler<'_>, thread: &Thread, hold: Hold, emit: Emit) {
    let (action, state) = match emit {
        Emit::Nothing => return,
        Emit::TapDown(tap) => (tap.action(), ActionState::Down),
        Emit::TapUp(tap) => (tap.action(), ActionState::Up),
        Emit::HoldDown => (hold.action(), ActionState::Down),
        Emit::HoldHeld => (hold.action(), ActionState::Hold),
        Emit::HoldUp => (hold.action(), ActionState::Up),
    };
    // patch 603: an open talk takes a use and a weapon's or an item's action, however a key makes it
    if mission_keys::of_hold(thread, handler, action, state) == mission_keys::Whose::Game {
        handler.push_event(action, state);
    }
}

/// A key's event, the binder's answer in hand (`hold_keys.key`). A key with a
/// hold, whose own action is a press or none, is the machine's: what it
/// decides goes into the ring and the key's own event does not (the exit).
/// Any other key goes on as the game's.
pub fn on_key(ctx: &mut Context<'_>) -> Flow<HoldKeysOnKeyExit> {
    let Some(mut press) = KeyAction::at(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let Some(key) = Key::parse(press.key()) else { return Flow::Continue };
    let Some(tap) = Tap::of(press.action()) else { return Flow::Continue };
    let kind = press.kind();
    let stepped = KEYS.with(thread, |keys| {
        let hold = keys.holds.hold_of(key)?;
        let (now, frame) = (RealTime::now(thread), keys.frame);
        let event = match kind {
            KeyboardAction::Down => Event::Down { now, frame },
            KeyboardAction::Hold => Event::Held { now, frame },
            KeyboardAction::Up => Event::Up { tap, frame },
        };
        let emit = keys.step(hold, event);
        // a hold fired: the hud's fill ends in its flash
        if emit == Emit::HoldDown {
            keys.shown = Charge::None;
        }
        Some((hold, emit))
    });
    let Some((hold, emit)) = stepped else { return Flow::Continue };
    let handler = press.handler();
    push(handler, thread, hold, emit);
    if emit == Emit::HoldDown {
        tell_hud(handler, Charge::Fired { place: place(hold, handler, thread) });
    }
    Flow::Exit(HoldKeysOnKeyExit::Taken)
}

/// The frame's keys are handed out, its input not yet built
/// (`hold_keys.frame`): a tap's up goes in, a key not heard of this frame is
/// gone, and the hud is told the press that charges, when that changed.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut handler) = InputHandler::at_frame_keys_done(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let now = RealTime::now(thread);
    let mut emits = [(Hold::Use, Emit::Nothing); Hold::COUNT];
    let charging = KEYS.with(thread, |keys| {
        let frame = keys.frame;
        for (hold, emit) in Hold::all().zip(emits.iter_mut()) {
            *emit = (hold, keys.step(hold, Event::FrameEnd { frame }));
        }
        keys.frame = frame.next();
        keys.charging(now)
    });
    for (hold, emit) in emits {
        push(&mut handler, thread, hold, emit);
    }
    let time = KEYS.with(thread, |keys| keys.time);
    let charge =
        charging.map_or(Charge::None, |(hold, held_ms)| Charge::filling(place(hold, &handler, thread), held_ms, time));
    let changed = KEYS.with(thread, |keys| core::mem::replace(&mut keys.shown, charge) != charge);
    if changed {
        tell_hud(&handler, charge);
    }
    Flow::Continue
}

/// The hold table now: what a text's key names are made with (patch 212).
pub fn holds(thread: &Thread) -> Holds {
    KEYS.with(thread, |keys| keys.holds)
}

/// Whether the key `code`, whose own action is `action`, is its hold's machine's: it has a hold, and its own
/// action is a press or none. Its events never go to the game as they come.
pub fn machines(thread: &Thread, code: u32, action: Action) -> bool {
    Tap::of(action).is_some() && Key::parse(code).is_some_and(|key| holds(thread).hold_of(key).is_some())
}

/// The key `action` is the hold of, when it is one's.
pub fn key_of(thread: &Thread, action: Action) -> Option<Key> {
    Hold::parse(action).and_then(|hold| holds(thread).key(hold))
}

/// The quick keys' names as a text has them: `st_srp_quick_key_n` is
/// `{QUICK_USE_n}`, which patch 212 makes the key, "Hold G" for a hold alone.
const QUICK_KEY_TEXTS: [&CStr; 6] = [
    c"st_srp_quick_key_1",
    c"st_srp_quick_key_2",
    c"st_srp_quick_key_3",
    c"st_srp_quick_key_4",
    c"st_srp_quick_key_5",
    c"st_srp_quick_key_6",
];

/// The match hud's quick cell's key label (`hud.cell_key`): a quick key with
/// no key of its own that is a key's hold reads as the lobby's badge does,
/// "Hold G" (the game writes a key's name there, and nothing for none; the
/// owner, 2026-11-29: "it shows both as G, one should be hold G").
pub fn on_cell_key(ctx: &mut Context<'_>) -> Flow<HoldKeysOnCellKeyExit> {
    let holds = holds(ctx.thread());
    let Some(cell) = CellKey::at(ctx) else { return Flow::Continue };
    match cell.cell() {
        HudCell::Quick(n) => match u8::try_from(n).ok().and_then(QuickSlot::parse) {
            Some(key) if !cell.bound() && holds.key(Hold::Press(Press::Quick(key))).is_some() => {
                cell.label(QUICK_KEY_TEXTS[usize::from(key.get())]);
                Flow::Exit(HoldKeysOnCellKeyExit::Named)
            }
            _ => Flow::Continue,
        },
        // The tank's cell (patch 254): "Use oxygen tank"'s key, its hold, or none as a quick
        // cell with no key; never the binding the game would read for it (39h + 6, chat's).
        HudCell::Tank => {
            if cell.bound() || holds.key(Hold::Press(Press::Item(ItemKey::OxygenTank))).is_some() {
                cell.label(TANK_KEY_TEXT);
            } else {
                cell.unlabelled();
            }
            Flow::Exit(HoldKeysOnCellKeyExit::Named)
        }
    }
}

/// The tank cell's label: "Use oxygen tank"'s key, or "Hold <key>" (patch 212's {NAME}).
const TANK_KEY_TEXT: &CStr = c"st_srp_tank_key";

/// The Bindings window's calls about the holds (`key_bindings.rs` answers
/// each with its table).
pub const WAIT: &CStr = c"srp_hold_wait";
pub const BIND: &CStr = c"srp_bind_hold";
pub const MOVE: &CStr = c"srp_move_hold";
pub const UNBIND: &CStr = c"srp_unbind_hold";

/// How a request to give a hold a key ended, for the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Done, or nothing to say.
    Settled,
    /// The key (its code) cannot take a hold: no keyboard key the binder
    /// names, or its own action is held down for what it does.
    Refused { code: u32 },
    /// The key is another hold's: the window asks before it is moved.
    Taken { hold: Hold, key: Key, by: Hold },
}

/// Whether a key that is another hold's is taken from it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Other {
    Ask,
    Move,
}

/// Gives the key of `code` to `hold`, when it can take a hold: a keyboard key
/// the binder names whose action in a match, as the controls' rows have it
/// now, is a press or none.
fn give(thread: &Thread, menu: &Menu<'_>, hold: Hold, code: u32, other: Other) -> Outcome {
    let taps = Key::parse(code).zip(menu.binder_key(code)).and_then(|(key, named)| Some((key, Tap::of(menu.match_action(named))?)));
    let Some((key, _)) = taps else { return Outcome::Refused { code } };
    KEYS.with(thread, |keys| match keys.staged.hold_of(key) {
        Some(by) if by != hold && other == Other::Ask => {
            keys.wait = Wait::None;
            Outcome::Taken { hold, key, by }
        }
        _ => {
            keys.bind(hold, key);
            Outcome::Settled
        }
    })
}

/// The Controls tab's Default settings: no hold has a key, in the window's
/// table (`key_bindings.rs` gives the tab's rows their default keys there).
pub fn stage_defaults(thread: &Thread) {
    KEYS.with(thread, |keys| {
        keys.staged = Holds::NONE;
        keys.wait = Wait::None;
    });
}

/// The Settings' own calls that end a tab's changes, heard before the game
/// acts on them: `accept_changes` (Apply, or the yes of "apply the changes?")
/// puts the window's table in effect and writes user.cfg; `cancel_changes`
/// throws it away. Any other call: nothing.
pub fn on_settings(thread: &Thread, method: &CStr) {
    if method == c"accept_changes" {
        let (changed, holds) = KEYS.with(thread, |keys| (keys.apply(), keys.holds));
        if changed {
            save(thread, &holds);
        }
    } else if method == c"cancel_changes" {
        KEYS.with(thread, HoldKeys::revert);
    }
}

/// Answers a call of the Bindings window's about the holds; None for another call.
/// - `srp_hold_wait` "action": the next key pressed in the menu is that
///   hold's (`on_menu_key`); "" ends the wait;
/// - `srp_bind_hold` "action code": that key given to that hold (a key of
///   the window's keyboard pressed with the pointer);
/// - `srp_move_hold` "action code": the same, taking the key from the hold
///   that has it (the window asked);
/// - `srp_unbind_hold` "action": the hold has no key.
///
/// Each changes the window's own table: in effect at the Settings' Apply.
///
/// A text not of the form, or an action no hold has, changes nothing.
pub fn on_call(call: &OptionsCall<'_>, method: &CStr) -> Option<Outcome> {
    if ![WAIT, BIND, MOVE, UNBIND].contains(&method) {
        return None;
    }
    let thread = call.thread();
    let text = call.string_argument(0).map_or(&b""[..], CStr::to_bytes);
    let hold = |action: u32| Hold::parse(Action(action));
    if method == WAIT {
        let wait = parse_decimal(text).and_then(hold).map_or(Wait::None, Wait::For);
        KEYS.with(thread, |keys| keys.wait = wait);
    } else if method == UNBIND {
        if let Some(hold) = parse_decimal(text).and_then(hold) {
            KEYS.with(thread, |keys| keys.unbind(hold));
        }
    } else if let Some((hold, code)) = parse_pair(text).and_then(|(action, code)| Some((hold(action)?, code)))
        && let Some(menu) = call.menu()
    {
        return Some(give(thread, &menu, hold, code, if method == MOVE { Other::Move } else { Other::Ask }));
    }
    Some(Outcome::Settled)
}

/// A key pressed in the main menu (`options.key`). While the Bindings window
/// waits for a hold's key the press is that key (Esc: no key, the wait is
/// over), and the menu and its movie get nothing of it.
pub fn on_menu_key(ctx: &mut Context<'_>) -> Flow<HoldKeysOnMenuKeyExit> {
    let thread = ctx.thread();
    let Wait::For(hold) = KEYS.with(thread, |keys| keys.wait) else { return Flow::Continue };
    let Some(press) = MenuKey::at(ctx) else { return Flow::Continue };
    let outcome = if press.code() == Key::ESCAPE {
        KEYS.with(thread, |keys| keys.wait = Wait::None);
        Outcome::Settled
    } else {
        give(thread, press.menu(), hold, press.code(), Other::Ask)
    };
    crate::key_bindings::tell(press.menu(), thread, outcome);
    Flow::Exit(HoldKeysOnMenuKeyExit::Taken)
}

/// The main menu closes: its window's wait is over, and what it changed
/// without the Settings' Apply is thrown away.
pub fn on_menu_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    KEYS.with(ctx.thread(), HoldKeys::revert);
    Flow::Continue
}

/// What the Bindings window's table says of the holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// A hold and its key's code, if it has one; `tap`: a key with this
    /// action as its own can take a hold (it is a press: [`Tap::of`]).
    Hold { action: u32, key: Option<u32>, tap: bool },
    /// The hold the window waits for a key for.
    Wait { action: u32 },
    /// The key last refused.
    Refused { code: u32 },
    /// The key asked for is another hold's.
    Taken { action: u32, code: u32, by: u32 },
    /// The window's table is not the one in effect: a change for Apply.
    Pending,
}

/// The holds' lines of the table: every hold as the window has it, whether
/// that waits for Apply, the wait, the request's outcome.
pub fn lines(thread: &Thread, outcome: Outcome, mut line: impl FnMut(Line)) {
    let (holds, wait, pending) = KEYS.with(thread, |keys| (keys.staged, keys.wait, keys.pending()));
    if pending {
        line(Line::Pending);
    }
    for hold in Hold::all() {
        line(Line::Hold {
            action: hold.action().0,
            key: holds.key(hold).map(Key::code),
            tap: Tap::of(hold.action()).is_some(),
        });
    }
    if let Wait::For(hold) = wait {
        line(Line::Wait { action: hold.action().0 });
    }
    match outcome {
        Outcome::Settled => {}
        Outcome::Refused { code } => line(Line::Refused { code }),
        Outcome::Taken { hold, key, by } => line(Line::Taken { action: hold.action().0, code: key.code(), by: by.action().0 }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: Frame = Frame(7);
    const QUICK_1: Press = Press::Quick(QuickSlot::parse(0).unwrap());
    const TAP: Tap = Tap::Press(QUICK_1);

    fn key(code: u32) -> Key {
        Key::parse(code).unwrap()
    }

    fn at(ms: u32) -> RealTime {
        RealTime::at(ms)
    }

    /// A test key event: made for a frame and its time.
    type KeyEvent = fn(RealTime, Frame) -> Event;

    /// A key's frames: each frame's key events (None for a frame without the
    /// key), then the frame's end; what each frame put into the ring.
    fn frames(events: &[&[KeyEvent]], frame_ms: u32) -> (Machine, std::vec::Vec<std::vec::Vec<Emit>>) {
        let mut machine = Machine::Idle;
        let mut out = std::vec::Vec::new();
        for (n, frame_events) in events.iter().enumerate() {
            let (now, frame) = (at(1000 + n as u32 * frame_ms), Frame(n as u32));
            let mut emits = std::vec::Vec::new();
            for event in frame_events.iter().map(|event| event(now, frame)).chain([Event::FrameEnd { frame }]) {
                let (next, emit) = machine.step(event, HoldTime::DEFAULT);
                machine = next;
                if emit != Emit::Nothing {
                    emits.push(emit);
                }
            }
            out.push(emits);
        }
        (machine, out)
    }

    fn down(now: RealTime, frame: Frame) -> Event {
        Event::Down { now, frame }
    }
    fn held(now: RealTime, frame: Frame) -> Event {
        Event::Held { now, frame }
    }
    fn up(_: RealTime, frame: Frame) -> Event {
        Event::Up { tap: TAP, frame }
    }

    #[test]
    fn a_tap_is_its_down_then_its_up_a_frame_later() {
        // the keyboard's frames of a short press: down and held, held, up, nothing
        let (machine, emits) = frames(&[&[down, held], &[held], &[up], &[], &[]], 16);
        assert_eq!(emits, [vec![], vec![], vec![Emit::TapDown(QUICK_1)], vec![Emit::TapUp(QUICK_1)], vec![]]);
        assert_eq!(machine, Machine::Idle);
        // down and up within one frame
        let (_, emits) = frames(&[&[down, up], &[]], 16);
        assert_eq!(emits, [vec![Emit::TapDown(QUICK_1)], vec![Emit::TapUp(QUICK_1)]]);
    }

    #[test]
    fn a_hold_fires_at_the_time_and_is_held_to_the_release() {
        // 100 ms frames: the tick at 400 ms fires
        let (machine, emits) = frames(&[&[down, held], &[held], &[held], &[held], &[held], &[held], &[up], &[]], 100);
        assert_eq!(
            emits,
            [vec![], vec![], vec![], vec![], vec![Emit::HoldDown], vec![Emit::HoldHeld], vec![Emit::HoldUp], vec![]]
        );
        assert_eq!(machine, Machine::Idle);
    }

    #[test]
    fn the_time_is_the_hold_times_and_a_release_at_it_is_a_tap() {
        let pressed = Machine::Pressed { since: at(1000), seen: F };
        let tick = |ms| pressed.step(Event::Held { now: at(ms), frame: F }, HoldTime::DEFAULT).1;
        assert_eq!(tick(1000 + HOLD_TIME_MS - 1), Emit::Nothing);
        assert_eq!(tick(1000 + HOLD_TIME_MS), Emit::HoldDown);
        // no held tick saw the time: the up is a tap, however late it comes (a long frame)
        assert_eq!(
            pressed.step(Event::Up { tap: TAP, frame: F }, HoldTime::DEFAULT),
            (Machine::Tapped { tap: QUICK_1, at: F }, Emit::TapDown(QUICK_1))
        );
        // the clock's wrap is no hold
        let late = Machine::Pressed { since: at(u32::MAX - 10), seen: F };
        assert_eq!(late.step(Event::Held { now: at(20), frame: F }, HoldTime::DEFAULT).1, Emit::Nothing);
        assert_eq!(late.step(Event::Held { now: at(HOLD_TIME_MS), frame: F }, HoldTime::DEFAULT).1, Emit::HoldDown);
        // the player's own time: the same press fires at it
        let long = HoldTime::of_ms(1000).unwrap();
        let tick = |ms| pressed.step(Event::Held { now: at(ms), frame: F }, long).1;
        assert_eq!(tick(1000 + HOLD_TIME_MS), Emit::Nothing);
        assert_eq!(tick(1999), Emit::Nothing);
        assert_eq!(tick(2000), Emit::HoldDown);
    }

    #[test]
    fn a_key_gone_without_its_up_fires_nothing() {
        // pressed, then frames without the key (the focus lost): no tap, no hold, even past the time
        let (machine, emits) = frames(&[&[down, held], &[held], &[], &[], &[], &[], &[], &[]], 100);
        assert!(emits.iter().all(|frame| frame.is_empty()), "{emits:?}");
        assert_eq!(machine, Machine::Idle);
        // holding, then gone: the hold's events just stop, as a lost key's do in the game
        let (machine, emits) = frames(&[&[down, held], &[held], &[held], &[held], &[held], &[held], &[], &[]], 100);
        assert_eq!(emits[4..], [vec![Emit::HoldDown], vec![Emit::HoldHeld], vec![], vec![]]);
        assert_eq!(machine, Machine::Idle);
        // back down with no down event (the keyboard's states say so): a press from then
        let (machine, emits) = frames(&[&[down, held], &[], &[], &[], &[], &[held], &[held], &[up], &[]], 100);
        assert_eq!(emits[7..], [vec![Emit::TapDown(QUICK_1)], vec![Emit::TapUp(QUICK_1)]]);
        assert_eq!(machine, Machine::Idle);
    }

    #[test]
    fn a_key_with_no_action_of_its_own_only_holds() {
        let none = |_: RealTime, frame: Frame| Event::Up { tap: Tap::None, frame };
        let (machine, emits) = frames(&[&[down, held], &[none], &[]], 16);
        assert!(emits.iter().all(|frame| frame.is_empty()));
        assert_eq!(machine, Machine::Idle);
    }

    #[test]
    fn a_second_press_ends_the_tap_before_it() {
        let (machine, emits) = frames(&[&[down, held], &[up, down, held], &[held]], 16);
        assert_eq!(emits, [vec![], vec![Emit::TapDown(QUICK_1), Emit::TapUp(QUICK_1)], vec![]]);
        assert!(matches!(machine, Machine::Pressed { .. }));
    }

    #[test]
    fn every_state_takes_every_event() {
        let states = [
            Machine::Idle,
            Machine::Pressed { since: at(0), seen: F },
            Machine::Holding { seen: F },
            Machine::Tapped { tap: QUICK_1, at: F },
        ];
        let events = [
            Event::Down { now: at(5), frame: F },
            Event::Held { now: at(5), frame: F },
            Event::Up { tap: TAP, frame: F },
            Event::FrameEnd { frame: F },
            Event::FrameEnd { frame: F.next() },
            Event::Rebound,
        ];
        for state in states {
            for event in events {
                let (next, emit) = state.step(event, HoldTime::DEFAULT);
                // a rebinding leaves nothing behind, and nothing of the old binding goes in
                if event == Event::Rebound {
                    assert_eq!((next, emit), (Machine::Idle, Emit::Nothing));
                }
                // only a key down keeps a press going
                if matches!(event, Event::Up { .. }) {
                    assert!(!matches!(next, Machine::Pressed { .. } | Machine::Holding { .. }), "{state:?} {event:?}");
                }
            }
        }
    }

    #[test]
    fn the_holds_are_the_spec_s_and_distinct() {
        let actions: std::vec::Vec<u32> = Hold::all().map(|hold| hold.action().0).collect();
        assert_eq!(actions.len(), Hold::COUNT);
        let mut expected: std::vec::Vec<u32> = (0x39..=0x3E).chain(0x4A..=0x59).collect();
        expected.extend([0x20, 0x22, 0x1D, 0x1E, 0x27, 0x35]);
        assert_eq!(actions, expected);
        for (index, hold) in Hold::all().enumerate() {
            assert_eq!(hold.index(), index);
            assert_eq!(Hold::parse(hold.action()), Some(hold));
        }
        // use is a hold but no tap; movement, fire and the rest are neither
        assert_eq!(Tap::of(Action(0x35)), None);
        assert_eq!(Tap::of(Action::NONE), Some(Tap::None));
        assert_eq!(Tap::of(Action(0x27)), Some(Tap::Press(Press::Reload)));
        for held_down in [0x04, 0x05, 0x07, 0x0B, 0x0C, 0x0D, 0x0E, 0x26, 0x28, 0x2A, 0x23, 0x37, 0x47, 0x5B] {
            assert_eq!(Tap::of(Action(held_down)), None, "{held_down:#x}");
            assert_eq!(Hold::parse(Action(held_down)), None, "{held_down:#x}");
        }
    }

    #[test]
    fn the_hold_time_is_a_position_of_the_slider() {
        assert_eq!(HoldTime::DEFAULT.ms(), HOLD_TIME_MS);
        assert_eq!(HoldTime::DEFAULT.hundredths(), SliderSteps::new(40));
        assert_eq!(HoldTime::of_hundredths(SliderSteps::new(20)).map(HoldTime::ms), Some(200));
        assert_eq!(HoldTime::of_hundredths(SliderSteps::new(100)).map(HoldTime::ms), Some(1000));
        assert_eq!(HoldTime::of_hundredths(SliderSteps::new(65)).map(HoldTime::ms), Some(650));
        for no_position in [0, 15, 19, 42, 101, 105, 400] {
            assert_eq!(HoldTime::of_hundredths(SliderSteps::new(no_position)), None, "{no_position}");
        }
        // user.cfg's seconds: the nearest position, within the range
        for (seconds, ms) in [(0.4, 400), (0.2, 200), (1.0, 1000), (0.42, 400), (0.43, 450), (0.01, 200), (7.0, 1000)] {
            assert_eq!(HoldTime::of_seconds(seconds).ms(), ms, "{seconds}");
        }
        assert_eq!(HoldTime::of_seconds(HoldTime::of_ms(650).unwrap().seconds()).ms(), 650);
    }

    #[test]
    fn keys() {
        assert_eq!(Key::parse(0), None);
        assert_eq!(Key::parse(1), None, "Esc");
        assert_eq!(Key::parse(4).map(Key::code), Some(4));
        assert_eq!(Key::parse(0xFF).map(Key::code), Some(0xFF));
        assert_eq!(Key::parse(0x151), None, "a mouse button");
    }

    #[test]
    fn the_table_keeps_a_key_for_one_hold() {
        let (quick_2, onyx) = (Hold::parse(Action(0x3A)).unwrap(), Hold::parse(Action(0x4A)).unwrap());
        let mut holds = Holds::NONE;
        assert_eq!(holds.bind(quick_2, key(4)), None);
        assert_eq!(holds.bind(quick_2, key(4)), None, "its own key again");
        assert_eq!(holds.hold_of(key(4)), Some(quick_2));
        assert_eq!(holds.bind(onyx, key(4)), Some(quick_2));
        assert_eq!((holds.key(quick_2), holds.key(onyx)), (None, Some(key(4))));
        assert_eq!(holds.bind(onyx, key(5)), None);
        assert_eq!(holds.hold_of(key(4)), None, "a hold has one key");
        holds.unbind(onyx);
        assert_eq!(holds, Holds::NONE);
    }

    #[test]
    fn the_saved_text() {
        let mut holds = Holds::NONE;
        holds.bind(Hold::Use, key(0x12));
        holds.bind(Hold::parse(Action(0x3A)).unwrap(), key(4));
        holds.bind(Hold::parse(Action(0x4A)).unwrap(), key(0xC8));
        let mut text = [0; SAVED_SIZE];
        let len = holds.text(&mut text);
        assert_eq!(&text[..len], b"3A04|4AC8|3512|");
        assert_eq!(Holds::parse(&text[..len]), (holds, 0));
        assert_eq!(Holds::parse(b"3a04|4ac8|3512"), (holds, 0), "lower case, no last bar");
        assert_eq!(Holds::parse(b""), (Holds::NONE, 0));
        // no hold's action (forward), Esc, no key, a hold's second key, a key's second hold, not the form
        let (parsed, dropped) = Holds::parse(b"0B11|3A01|3A00|3A04|3A05|3B04|3C|zz04|3D0405|");
        assert_eq!(dropped, 8);
        assert_eq!(parsed.hold_of(key(4)), Hold::parse(Action(0x3A)));
        assert_eq!(parsed.keys.iter().flatten().count(), 1);
        // every hold bound fits the room
        let mut full = Holds::NONE;
        for (n, hold) in Hold::all().enumerate() {
            full.bind(hold, key(0x10 + n as u32));
        }
        assert_eq!(full.text(&mut text), Hold::COUNT * RECORD);
        assert_eq!(Holds::parse(&text[..Hold::COUNT * RECORD]), (full, 0));
    }

    #[test]
    fn a_rebinding_resets_the_keys_it_moves() {
        let (quick_2, onyx) = (Hold::parse(Action(0x3A)).unwrap(), Hold::parse(Action(0x4A)).unwrap());
        let mut keys = HoldKeys::NEW;
        keys.bind(quick_2, key(4));
        assert!(keys.pending() && keys.holds == Holds::NONE, "nothing in effect before Apply");
        assert!(keys.apply() && !keys.pending());
        assert_eq!(keys.holds.hold_of(key(4)), Some(quick_2));
        // the key moved to another hold: both keys' machines start over at Apply, not before
        keys.machines[quick_2.index()] = Machine::Holding { seen: F };
        keys.wait = Wait::For(onyx);
        keys.bind(onyx, key(4));
        assert_eq!(keys.wait, Wait::None);
        assert_eq!(keys.machines[quick_2.index()], Machine::Holding { seen: F });
        assert!(keys.apply());
        assert_eq!(keys.machines[quick_2.index()], Machine::Idle);
        assert_eq!(keys.holds.hold_of(key(4)), Some(onyx));
        // Cancel: the window's table is the one in effect again
        keys.unbind(onyx);
        keys.wait = Wait::For(quick_2);
        keys.revert();
        assert!(!keys.pending() && keys.wait == Wait::None);
        assert_eq!(keys.holds.hold_of(key(4)), Some(onyx));
        assert!(!keys.apply(), "nothing to apply");
    }

    #[test]
    fn the_hud_s_charge() {
        let slot = Place::Slot(QuickSlot::parse(2).unwrap());
        assert_eq!(Charge::None.arguments(), [6, 0]);
        let time = HoldTime::DEFAULT;
        assert_eq!(Charge::filling(slot, 0, time).arguments(), [2, 1], "shown from the press");
        assert_eq!(Charge::filling(slot, HOLD_TIME_MS / 2, time).arguments(), [2, 500]);
        assert_eq!(Charge::filling(Place::Crosshair, HOLD_TIME_MS * 3, time).arguments(), [6, 999]);
        assert_eq!(Charge::filling(slot, 500, HoldTime::of_ms(1000).unwrap()).arguments(), [2, 500]);
        assert_eq!(Charge::Fired { place: slot }.arguments(), [2, 1000]);
        // the press begun last is the one shown
        let mut keys = HoldKeys::NEW;
        keys.machines[0] = Machine::Pressed { since: at(100), seen: F };
        keys.machines[3] = Machine::Pressed { since: at(250), seen: F };
        keys.machines[5] = Machine::Holding { seen: F };
        assert_eq!(keys.charging(at(300)), Some((Hold::at(3).unwrap(), 50)));
    }
}

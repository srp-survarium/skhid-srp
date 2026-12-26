//! Patch 603: the keys of a mission's talk and of its notes (`docs/notes/mission_panel.md`). While a talk is open
//! the mouse's wheel moves the mark on its answers, the keys 1 to 6 pick one and the use key takes the marked one,
//! and no key changes the weapon or uses an item. While its list of answers takes choices, the arrows up and down
//! move the mark too and Enter (either one) takes the marked answer. When a key opens the chat is [`chat`]'s.
//! While Tab shows a mission's notes the wheel turns their list and 1
//! to 6 open a row; over the note that its finder has open the use key only closes it, and a shot of his closes it
//! too. Otherwise every key does what it always does, and the use key is told to the hud movie too, for the hold at
//! what a mission's prompt names.
//!
//! - the movie says what of it is there: `ExternalInterface.call("srp_mission_talk", 1 or 0)`, and the same of
//!   `srp_mission_list` (the talk's list takes choices), `srp_mission_page` (Tab shows notes) and
//!   `srp_mission_card` (the finder's note is open);
//! - a key with a hold of patch 258's (but 1 to 6) is left to the hold's machine, and each action it makes of
//!   it, the hold's or the tap's, is judged by itself before it is queued (`of_hold`);
//! - a key is the panel's or the game's from its press to its release, by what was open at the press: the game
//!   never gets a release without its press, or a press without its release.
//!
//! The call key (patch 611, the action call_companion) is told to the movie at its press, with the player's hold
//! time, and at its release, with 0: the movie times the hold and says the call. A key that goes without its
//! release (the focus lost; the menu, the chat or the console taking the keys) is told as let go at the end of the
//! first frame that has no event of it. The key is the game's as before.
//!
//! Only what the player's game makes of its own keys changes; nothing a match computes does.
#![forbid(unsafe_code)]

pub mod chat;

use crate::hold_keys::{self, HoldTime};
use crate::item_hotkeys::ItemKey;
use crate::mission_scene;
use crate::vostok::{
    Action, ActionState, ButtonAction, Context, Flow, GameCell, HudCall, InputHandler, KeyAction, KeyboardAction,
    MissionKeysOnButtonExit, MissionKeysOnChatKeyExit, MissionKeysOnHudCallExit, MissionKeysOnKeyExit,
    MissionKeysOnWheelExit, Movie, NoExit, Thread, WheelAction, chat_open_key,
};

/// The hud movie's calls that say whether a talk is open, whether its list takes choices, whether Tab shows notes
/// and whether the finder's note is open.
const SAY_TALK: &[u8] = b"srp_mission_talk";
const SAY_LIST: &[u8] = b"srp_mission_list";
const SAY_PAGE: &[u8] = b"srp_mission_page";
const SAY_CARD: &[u8] = b"srp_mission_card";
/// The DirectInput codes of the keys 1 to 6, as the answers are numbered on the screen.
const DIGITS: core::ops::RangeInclusive<u32> = 0x02..=0x07;
/// The DirectInput codes of the arrows up and down, and of the two Enter keys.
const ARROW_UP: u32 = 0xC8;
const ARROW_DOWN: u32 = 0xD0;
const ENTERS: [u32; 2] = [0x1C, 0x9C];
const SPACE: u32 = 0x39;

/// Whether a pressed key or button should wake the auto-hidden cutscene skip hint.
/// Excludes USE (handled via `Tell::Use`), unbound/menu keys, screenshots, and voice chat.
fn wakes_scene_skip(code: u32, action: Action) -> bool {
    code == SPACE
        || ENTERS.contains(&code)
        || (action != Action::NONE
            && action != Action::USE
            && action != Action::SCREENSHOT
            && action != Action::SCREENSHOT_NO_UI
            && action != Action::PTT
            && action != Action::PTT_NEARBY
            && action != Action::PTT_ALL)
}

/// What a key is to a list that takes choices, by its place on the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListKey {
    /// An arrow: the mark goes on by so many answers, -1 up, 1 down.
    Step(i8),
    /// Enter: the marked answer.
    Confirm,
}

impl ListKey {
    fn of(code: u32) -> Option<ListKey> {
        match code {
            ARROW_UP => Some(ListKey::Step(-1)),
            ARROW_DOWN => Some(ListKey::Step(1)),
            _ => ENTERS.contains(&code).then_some(ListKey::Confirm),
        }
    }
}

/// What a key is to the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// 1 to 6: the answer of that number.
    Answer(u8),
    /// The use key: the marked answer, or the hold at what the prompt names.
    Use,
    /// A key that would change the weapon or use an item.
    Blocked,
    /// The shot, which is always the game's.
    Fire,
    Other,
}

impl Role {
    /// A key of the keyboard, by its place and by the action it is bound to.
    fn of_key(code: u32, action: Action) -> Role {
        match DIGITS.contains(&code) {
            true => Role::Answer((code - DIGITS.start() + 1) as u8),
            false => Role::of(action),
        }
    }

    fn of(action: Action) -> Role {
        let weapon = [Action::WEAPON_1, Action::WEAPON_2, Action::WEAPON_NEXT, Action::WEAPON_PREV, Action::GRENADE];
        let quick = (Action::QUICK_USE_1.0..=Action::QUICK_USE_6.0).contains(&action.0);
        if action == Action::USE {
            Role::Use
        } else if action == Action::FIRE {
            Role::Fire
        } else if weapon.contains(&action) || quick || ItemKey::ALL.iter().any(|key| key.action() == action) {
            Role::Blocked
        } else {
            Role::Other
        }
    }
}

/// A key or button as the panel sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    /// What it is while a list takes choices; this goes before `role`.
    list: Option<ListKey>,
    /// What it is at all other times.
    role: Role,
}

impl Key {
    /// A key of the keyboard, by its place and by the action it is bound to.
    fn of_keyboard(code: u32, action: Action) -> Key {
        Key { list: ListKey::of(code), role: Role::of_key(code, action) }
    }

    /// A button, or an action patch 258's holds make: no place on the keyboard.
    fn of_action(action: Action) -> Key {
        Key { list: None, role: Role::of(action) }
    }
}

/// What the hud movie is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tell {
    /// The mark goes on by so many answers: -1 up, 1 down.
    Turn(i8),
    /// The answer of that number.
    Pick(u8),
    /// The marked answer.
    Confirm,
    /// Tab's list of notes goes on by so many rows.
    TurnNotes(i8),
    /// The row of that number of the list of notes.
    PickNote(u8),
    /// The use key, pressed or let go.
    Use(bool),
    /// The player fires while the finder's note is open.
    Shot,
    /// An action key was pressed during a cutscene: wake the auto-hidden skip hint.
    SceneKey,
}

/// Who has a key's event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Game,
    Panel,
}

/// What the movie has said the panel shows that takes keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    talk: bool,
    /// The talk's list of answers shows and takes choices.
    list: bool,
    page: bool,
    card: bool,
}

impl Shown {
    const NOTHING: Shown = Shown { talk: false, list: false, page: false, card: false };

    /// What the list makes of this key now.
    fn of_list(self, key: Key) -> Option<ListKey> {
        key.list.filter(|_| self.list)
    }

    /// Whether a press of this key is the panel's. A talk comes before the notes.
    fn claims(self, key: Key) -> bool {
        self.of_list(key).is_some()
            || match key.role {
                Role::Answer(_) => self.talk || self.page,
                Role::Use => self.talk || self.card,
                Role::Blocked => self.talk,
                Role::Fire | Role::Other => false,
            }
    }

    /// What the movie is told of this key in this state.
    fn tell(self, key: Key, state: ActionState, is_taken: bool) -> Option<Tell> {
        // a list's key tells at its press alone: held, it does not repeat, as the wheel's notch does not
        if let Some(list) = self.of_list(key) {
            return (is_taken && state == ActionState::Down).then_some(match list {
                ListKey::Step(steps) => Tell::Turn(steps),
                ListKey::Confirm => Tell::Confirm,
            });
        }
        match (key.role, state) {
            (Role::Use, ActionState::Down) => Some(Tell::Use(true)),
            (Role::Use, ActionState::Up) => Some(Tell::Use(false)),
            (Role::Answer(number), ActionState::Down) if is_taken && self.talk => Some(Tell::Pick(number)),
            (Role::Answer(number), ActionState::Down) if is_taken => Some(Tell::PickNote(number)),
            (Role::Fire, ActionState::Down) if self.card => Some(Tell::Shot),
            _ => None,
        }
    }
}

/// Where the codes of the holds' actions begin, past the keys' and the buttons'.
const HELD: u32 = 0x200;

/// The codes whose press the panel took: DirectInput keys, the mouse's buttons and, from [`HELD`], the actions
/// patch 258's holds make, all below 280h.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Taken([u32; 20]);

impl Taken {
    const NONE: Taken = Taken([0; 20]);

    fn has(self, code: u32) -> bool {
        self.0.get((code / 32) as usize).is_some_and(|word| word >> (code % 32) & 1 != 0)
    }

    fn with(mut self, code: u32, taken: bool) -> Taken {
        if let Some(word) = self.0.get_mut((code / 32) as usize) {
            *word = *word & !(1 << (code % 32)) | u32::from(taken) << (code % 32);
        }
        self
    }
}

/// The call key, as the movie was last told of it. It sends an event in every frame it is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CallKey {
    Up,
    /// Down, with an event in this frame.
    Heard,
    /// Down, with none in this frame yet.
    Awaited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Keys {
    shown: Shown,
    taken: Taken,
    call: CallKey,
}

impl Keys {
    const NONE: Keys = Keys { shown: Shown::NOTHING, taken: Taken::NONE, call: CallKey::Up };

    /// An event of the call key, and what the movie hears of it: the hold time at its press, 0 at its release.
    fn call(self, state: ActionState, time: HoldTime) -> (Keys, Option<u32>) {
        let (call, said) = match (state, self.call) {
            (ActionState::Down, _) => (CallKey::Heard, Some(time.ms())),
            (ActionState::Up, _) => (CallKey::Up, Some(0)),
            (ActionState::Hold, CallKey::Up) => (CallKey::Up, None),
            (ActionState::Hold, CallKey::Heard | CallKey::Awaited) => (CallKey::Heard, None),
        };
        (Keys { call, ..self }, said)
    }

    /// The frame's keys are all handed out: a call key that was not heard is gone without its release.
    fn frame_end(self) -> (Keys, Option<u32>) {
        let (call, said) = match self.call {
            CallKey::Up => (CallKey::Up, None),
            CallKey::Heard => (CallKey::Awaited, None),
            CallKey::Awaited => (CallKey::Up, Some(0)),
        };
        (Keys { call, ..self }, said)
    }

    /// Whether this event of a key is the panel's to judge before patch 258's holds see the key: a number always
    /// (it picks at once, whatever it holds), a list's key from the press that the list takes to its release.
    fn goes_before_holds(self, code: u32, state: ActionState, key: Key) -> bool {
        matches!(key.role, Role::Answer(_))
            || match state {
                ActionState::Down => self.shown.of_list(key).is_some(),
                ActionState::Hold | ActionState::Up => key.list.is_some() && self.taken.has(code),
            }
    }

    /// An event of the key or button `code`.
    fn key(self, code: u32, state: ActionState, key: Key) -> (Keys, Whose, Option<Tell>) {
        let (mine, taken) = match state {
            ActionState::Down => {
                let mine = self.shown.claims(key);
                (mine, self.taken.with(code, mine))
            }
            ActionState::Hold => (self.taken.has(code), self.taken),
            ActionState::Up => (self.taken.has(code), self.taken.with(code, false)),
        };
        let tell = self.shown.tell(key, state, mine);
        (Keys { taken, ..self }, if mine { Whose::Panel } else { Whose::Game }, tell)
    }

    /// A notch of the wheel, above 0 up.
    fn wheel(self, turned: i32) -> (Whose, Option<Tell>) {
        let steps = if turned > 0 { -1 } else { 1 };
        match self.shown {
            Shown { talk: true, .. } => (Whose::Panel, Some(Tell::Turn(steps))),
            Shown { page: true, .. } => (Whose::Panel, Some(Tell::TurnNotes(steps))),
            _ => (Whose::Game, None),
        }
    }
}

static KEYS: GameCell<Keys> = GameCell::new(Keys::NONE);

fn tell(handler: &InputHandler<'_>, tell: Option<Tell>) {
    let (Some(tell), Some(hud)) = (tell, handler.hud_movie()) else { return };
    // a hud without the function has no mission panel: nothing to tell
    match tell {
        Tell::Turn(steps) => hud.invoke_numbers(c"root.mission_talk_turn", &[f64::from(steps)]),
        Tell::Pick(number) => hud.invoke_uints(c"root.mission_talk_pick", &[u32::from(number)]),
        Tell::Confirm => hud.invoke_uints(c"root.mission_talk_confirm", &[]),
        Tell::TurnNotes(steps) => hud.invoke_numbers(c"root.mission_note_turn", &[f64::from(steps)]),
        Tell::PickNote(number) => hud.invoke_uints(c"root.mission_note_pick", &[u32::from(number)]),
        Tell::Shot => hud.invoke_uints(c"root.mission_shot", &[]),
        Tell::Use(held) => hud.invoke_bool(c"root.mission_use", held),
        Tell::SceneKey => hud.invoke_uints(c"root.mission_scene_key", &[]),
    };
}

fn tell_call(hud: Option<Movie<'_>>, ms: Option<u32>) {
    if let (Some(ms), Some(hud)) = (ms, hud) {
        hud.invoke_uints(c"root.mission_call", &[ms]);
    }
}

/// An event of the key or button bound to `action`, told to the movie when it is the call key's.
fn on_call_key(handler: &InputHandler<'_>, thread: &Thread, action: Action, state: ActionState) {
    if action != Action::CALL_COMPANION {
        return;
    }
    let (keys, ms) = KEYS.get(thread).call(state, hold_keys::hold_time(thread));
    KEYS.set(thread, keys);
    tell_call(handler.hud_movie(), ms);
}

/// A key's event at the player's handler: whether it is the panel's.
fn on_event(handler: &InputHandler<'_>, thread: &Thread, code: u32, state: ActionState, key: Key) -> Whose {
    let (keys, whose, said) = KEYS.get(thread).key(code, state, key);
    // kept before the movie is told, which may call back while it is (on_hud_call)
    KEYS.set(thread, keys);
    tell(handler, said);
    whose
}

/// An action patch 258 makes of a key, a hold's or a tap's, about to be queued: whose it is.
pub fn of_hold(thread: &Thread, handler: &InputHandler<'_>, action: Action, state: ActionState) -> Whose {
    on_event(handler, thread, HELD + action.0, state, Key::of_action(action))
}

pub fn on_key(ctx: &mut Context<'_>) -> Flow<MissionKeysOnKeyExit> {
    let Some(mut press) = KeyAction::at(ctx) else { return Flow::Continue };
    let state = match press.kind() {
        KeyboardAction::Down => ActionState::Down,
        KeyboardAction::Up => ActionState::Up,
        KeyboardAction::Hold => ActionState::Hold,
    };
    let action = press.action();
    on_call_key(press.handler(), ctx.thread(), action, state);
    let code = press.key();
    if state == ActionState::Down
        && mission_scene::is_on(ctx.thread())
        && !KEYS.get(ctx.thread()).shown.talk
        && wakes_scene_skip(code, action)
    {
        tell(press.handler(), Some(Tell::SceneKey));
    }
    let key = Key::of_keyboard(code, action);
    let is_before_holds = KEYS.get(ctx.thread()).goes_before_holds(code, state, key);
    if !is_before_holds && hold_keys::machines(ctx.thread(), code, press.action()) {
        return Flow::Continue;
    }
    match on_event(press.handler(), ctx.thread(), code, state, key) {
        Whose::Panel => Flow::Exit(MissionKeysOnKeyExit::Taken),
        Whose::Game => Flow::Continue,
    }
}

pub fn on_button(ctx: &mut Context<'_>) -> Flow<MissionKeysOnButtonExit> {
    let Some(mut press) = ButtonAction::at(ctx) else { return Flow::Continue };
    let (code, state, action) = (press.button(), press.state(), press.action());
    on_call_key(press.handler(), ctx.thread(), action, state);
    if state == ActionState::Down
        && mission_scene::is_on(ctx.thread())
        && !KEYS.get(ctx.thread()).shown.talk
        && wakes_scene_skip(0, action)
    {
        tell(press.handler(), Some(Tell::SceneKey));
    }
    match on_event(press.handler(), ctx.thread(), code, state, Key::of_action(action)) {
        Whose::Panel => Flow::Exit(MissionKeysOnButtonExit::Taken),
        Whose::Game => Flow::Continue,
    }
}

pub fn on_wheel(ctx: &mut Context<'_>) -> Flow<MissionKeysOnWheelExit> {
    let Some(mut wheel) = WheelAction::at(ctx) else { return Flow::Continue };
    let (whose, said) = KEYS.get(ctx.thread()).wheel(wheel.turned());
    tell(wheel.handler(), said);
    match whose {
        Whose::Panel => Flow::Exit(MissionKeysOnWheelExit::Taken),
        Whose::Game => Flow::Continue,
    }
}

/// The frame's keys are handed out (`hold_keys.frame`).
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(handler) = InputHandler::at_frame_keys_done(ctx) else { return Flow::Continue };
    let (keys, ms) = KEYS.get(ctx.thread()).frame_end();
    KEYS.set(ctx.thread(), keys);
    if ms.is_some() {
        tell_call(handler.hud_movie(), ms);
    }
    Flow::Continue
}

/// Every call of the hud movie: what the panel shows that takes keys.
pub fn on_hud_call(ctx: &mut Context<'_>) -> Flow<MissionKeysOnHudCallExit> {
    let Some(call) = HudCall::at(ctx) else { return Flow::Continue };
    let is_shown = call.number_argument(0) == Some(1.0);
    let mut keys = KEYS.get(call.thread());
    match call.method().to_bytes() {
        SAY_TALK => keys.shown.talk = is_shown,
        SAY_LIST => keys.shown.list = is_shown,
        SAY_PAGE => keys.shown.page = is_shown,
        SAY_CARD => keys.shown.card = is_shown,
        _ => return Flow::Continue,
    }
    KEYS.set(call.thread(), keys);
    Flow::Exit(MissionKeysOnHudCallExit::Done)
}

/// The match closes on the game: its talk, its notes and the keys held in them go with it.
pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    KEYS.set(ctx.thread(), Keys::NONE);
    Flow::Continue
}

/// The game is about to open the chat for a key (`chat.open_key`): a scene or the talk's list may keep it.
pub fn on_chat_key(ctx: &mut Context<'_>) -> Flow<MissionKeysOnChatKeyExit> {
    let thread = ctx.thread();
    let claim = chat::Claim { scene: mission_scene::is_on(thread), list: KEYS.get(thread).shown.list };
    if claim.opens_chat(chat_open_key(ctx)) {
        Flow::Continue
    } else {
        Flow::Exit(MissionKeysOnChatKeyExit::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Keys = Keys { shown: Shown { talk: true, ..Shown::NOTHING }, ..Keys::NONE };
    const PAGE: Keys = Keys { shown: Shown { page: true, ..Shown::NOTHING }, ..Keys::NONE };
    const CARD: Keys = Keys { shown: Shown { card: true, ..Shown::NOTHING }, ..Keys::NONE };
    const E: u32 = 0x12;
    /// A talk whose list takes choices.
    const LIST: Keys = Keys { shown: Shown { talk: true, list: true, ..Shown::NOTHING }, ..Keys::NONE };
    const ENTER: u32 = 0x1C;
    const NUMPAD_ENTER: u32 = 0x9C;
    const FORWARD: Action = Action(0x0B);

    fn of(role: Role) -> Key {
        Key { list: None, role }
    }

    fn keyboard(code: u32) -> Key {
        Key::of_keyboard(code, Action::NONE)
    }

    #[test]
    fn roles_are_the_screens_numbers_and_the_bound_actions() {
        assert_eq!(Role::of_key(0x02, Action::WEAPON_1), Role::Answer(1));
        assert_eq!(Role::of_key(0x07, Action::NONE), Role::Answer(6), "whatever is bound to 6");
        assert_eq!(Role::of_key(0x08, Action::QUICK_USE_6), Role::Blocked, "7 picks nothing");
        assert_eq!(Role::of_key(E, Action::USE), Role::Use);
        for blocked in [Action::WEAPON_1, Action::WEAPON_PREV, Action::GRENADE, ItemKey::Medikit.action()] {
            assert_eq!(Role::of(blocked), Role::Blocked, "{blocked:?}");
        }
        assert_eq!(Role::of(Action::FIRE), Role::Fire);
        for other in [Action::NONE, Action::SPOT, Action::PTT, Action::COMMIT_SUICIDE] {
            assert_eq!(Role::of(other), Role::Other, "{other:?}");
        }
    }

    #[test]
    fn a_talk_takes_a_key_from_its_press_to_its_release() {
        let (keys, whose, tell) = OPEN.key(0x04, ActionState::Down, of(Role::Answer(3)));
        assert_eq!((whose, tell), (Whose::Panel, Some(Tell::Pick(3))));
        assert_eq!(keys.key(0x04, ActionState::Hold, of(Role::Answer(3))).1, Whose::Panel);
        let closed = Keys { shown: Shown::NOTHING, ..keys };
        let (after, whose, tell) = closed.key(0x04, ActionState::Up, of(Role::Answer(3)));
        assert_eq!((whose, tell), (Whose::Panel, None), "the talk is over, the key was its");
        assert_eq!(after.taken, Taken::NONE);
        let (held, whose, _) = Keys::NONE.key(0x04, ActionState::Down, of(Role::Answer(3)));
        assert_eq!(whose, Whose::Game, "no talk, as always");
        let opened = Keys { shown: OPEN.shown, ..held };
        assert_eq!(opened.key(0x04, ActionState::Up, of(Role::Answer(3))).1, Whose::Game, "pressed before the talk");
        assert_eq!(OPEN.key(0x22, ActionState::Down, of(Role::Other)).1, Whose::Game);
        let (keys, whose, tell) = OPEN.key(0x154, ActionState::Down, of(Role::Blocked));
        assert_eq!((whose, tell), (Whose::Panel, None), "a side button");
        assert_eq!(keys.key(0x154, ActionState::Up, of(Role::Blocked)).1, Whose::Panel);
    }

    #[test]
    fn the_call_key_is_told_with_the_hold_time_at_its_press_and_0_at_its_release() {
        let time = HoldTime::DEFAULT;
        let (keys, said) = Keys::NONE.call(ActionState::Down, time);
        assert_eq!(said, Some(400));
        let (keys, said) = keys.frame_end();
        assert_eq!(said, None, "the frame of the press");
        let (keys, said) = keys.call(ActionState::Hold, time);
        assert_eq!(said, None);
        assert_eq!(keys.call(ActionState::Up, time), (Keys::NONE, Some(0)));
    }

    #[test]
    fn a_call_key_that_goes_without_its_release_is_told_as_let_go() {
        let (keys, _) = Keys::NONE.call(ActionState::Down, HoldTime::DEFAULT);
        let (keys, said) = keys.frame_end();
        assert_eq!(said, None);
        let (keys, said) = keys.frame_end();
        assert_eq!((keys, said), (Keys::NONE, Some(0)), "a frame without it");
        assert_eq!(keys.frame_end(), (Keys::NONE, None), "told once");
    }

    #[test]
    fn the_use_key_is_told_with_and_without_a_talk() {
        let (keys, whose, tell) = Keys::NONE.key(E, ActionState::Down, of(Role::Use));
        assert_eq!((whose, tell), (Whose::Game, Some(Tell::Use(true))));
        assert_eq!(keys.key(E, ActionState::Hold, of(Role::Use)).2, None, "held, not pressed again");
        assert_eq!(keys.key(E, ActionState::Up, of(Role::Use)).1, Whose::Game);
        let (keys, whose, tell) = OPEN.key(E, ActionState::Down, of(Role::Use));
        assert_eq!((whose, tell), (Whose::Panel, Some(Tell::Use(true))));
        assert_eq!(keys.key(E, ActionState::Up, of(Role::Use)).2, Some(Tell::Use(false)));
    }

    #[test]
    fn the_wheel_is_the_talks_while_one_is_open() {
        assert_eq!(OPEN.wheel(120), (Whose::Panel, Some(Tell::Turn(-1))));
        assert_eq!(OPEN.wheel(-240), (Whose::Panel, Some(Tell::Turn(1))));
        assert_eq!(Keys::NONE.wheel(120), (Whose::Game, None));
    }

    #[test]
    fn while_tab_shows_notes_the_wheel_and_the_numbers_turn_them_and_no_other_key() {
        assert_eq!(PAGE.wheel(120), (Whose::Panel, Some(Tell::TurnNotes(-1))));
        let (keys, whose, tell) = PAGE.key(0x03, ActionState::Down, of(Role::Answer(2)));
        assert_eq!((whose, tell), (Whose::Panel, Some(Tell::PickNote(2))));
        assert_eq!(keys.key(0x03, ActionState::Up, of(Role::Answer(2))).1, Whose::Panel);
        assert_eq!(PAGE.key(E, ActionState::Down, of(Role::Use)).1, Whose::Game);
        assert_eq!(PAGE.key(0x22, ActionState::Down, of(Role::Blocked)).1, Whose::Game);
    }

    #[test]
    fn over_the_finders_note_the_use_key_does_nothing_else_and_a_shot_is_told_and_stays_the_games() {
        let (keys, whose, tell) = CARD.key(E, ActionState::Down, of(Role::Use));
        assert_eq!((whose, tell), (Whose::Panel, Some(Tell::Use(true))));
        let closed = Keys { shown: Shown::NOTHING, ..keys };
        assert_eq!(closed.key(E, ActionState::Up, of(Role::Use)).1, Whose::Panel, "the note took the press");
        assert_eq!(closed.key(E, ActionState::Down, of(Role::Use)).1, Whose::Game, "pressed again");
        assert_eq!(CARD.key(0x100, ActionState::Down, of(Role::Fire)).1, Whose::Game);
        assert_eq!(CARD.key(0x100, ActionState::Down, of(Role::Fire)).2, Some(Tell::Shot));
        assert_eq!(CARD.key(0x02, ActionState::Down, of(Role::Answer(1))).1, Whose::Game);
        assert_eq!(CARD.wheel(120), (Whose::Game, None));
    }

    #[test]
    fn the_arrows_and_both_enters_are_the_lists_from_press_to_release() {
        let each = [
            (ARROW_UP, Tell::Turn(-1)),
            (ARROW_DOWN, Tell::Turn(1)),
            (ENTER, Tell::Confirm),
            (NUMPAD_ENTER, Tell::Confirm),
        ];
        for (code, told) in each {
            let key = keyboard(code);
            let (keys, whose, tell) = LIST.key(code, ActionState::Down, key);
            assert_eq!((whose, tell), (Whose::Panel, Some(told)), "{code:#x}");
            let (held, whose, tell) = keys.key(code, ActionState::Hold, key);
            assert_eq!((whose, tell), (Whose::Panel, None), "held, it does not repeat");
            assert_eq!(held.key(code, ActionState::Up, key).1, Whose::Panel);
            // the list is gone while the key is still down
            let closed = Keys { shown: Shown::NOTHING, ..held };
            assert_eq!(closed.key(code, ActionState::Hold, key).1, Whose::Panel);
            let (after, whose, tell) = closed.key(code, ActionState::Up, key);
            assert_eq!((after.taken, whose, tell), (Taken::NONE, Whose::Panel, None));
            assert_eq!(after.key(code, ActionState::Down, key).1, Whose::Game, "pressed again");
        }
    }

    #[test]
    fn without_a_list_that_takes_choices_the_arrows_and_enter_are_the_games() {
        // no talk, a talk whose words are read, Tab's notes, the finder's note; a scene without a talk is the first
        for keys in [Keys::NONE, OPEN, PAGE, CARD] {
            for code in [ARROW_UP, ARROW_DOWN, ENTER, NUMPAD_ENTER] {
                let (after, whose, tell) = keys.key(code, ActionState::Down, keyboard(code));
                assert_eq!((whose, tell), (Whose::Game, None), "{keys:?} {code:#x}");
                let opened = Keys { shown: LIST.shown, ..after };
                assert_eq!(opened.key(code, ActionState::Hold, keyboard(code)).1, Whose::Game, "held from before");
                assert_eq!(opened.key(code, ActionState::Up, keyboard(code)).2, None, "takes no answer");
            }
        }
    }

    #[test]
    fn an_arrow_bound_to_a_weapon_is_the_lists_step_and_blocked_in_the_rest_of_the_talk() {
        let key = Key::of_keyboard(ARROW_UP, Action::WEAPON_1);
        assert_eq!(LIST.key(ARROW_UP, ActionState::Down, key).2, Some(Tell::Turn(-1)));
        assert_eq!(OPEN.key(ARROW_UP, ActionState::Down, key).1, Whose::Panel);
        assert_eq!(OPEN.key(ARROW_UP, ActionState::Down, key).2, None);
        assert_eq!(Keys::NONE.key(ARROW_UP, ActionState::Down, key).1, Whose::Game);
    }

    #[test]
    fn a_lists_key_goes_before_the_holds_only_while_the_list_has_it() {
        let key = Key::of_keyboard(ARROW_DOWN, FORWARD);
        assert!(!Keys::NONE.goes_before_holds(ARROW_DOWN, ActionState::Down, key));
        assert!(!OPEN.goes_before_holds(ARROW_DOWN, ActionState::Down, key));
        assert!(LIST.goes_before_holds(ARROW_DOWN, ActionState::Down, key));
        let (keys, ..) = LIST.key(ARROW_DOWN, ActionState::Down, key);
        let closed = Keys { shown: Shown::NOTHING, ..keys };
        assert!(closed.goes_before_holds(ARROW_DOWN, ActionState::Up, key), "its release is the panel's too");
        assert!(!LIST.goes_before_holds(ARROW_DOWN, ActionState::Up, key), "pressed before the list: the hold's");
        assert!(Keys::NONE.goes_before_holds(0x02, ActionState::Down, keyboard(0x02)), "a number always");
    }

    #[test]
    fn beside_the_list_the_numbers_and_the_use_key_are_as_before() {
        assert_eq!(LIST.key(0x03, ActionState::Down, keyboard(0x03)).2, Some(Tell::Pick(2)));
        assert_eq!(LIST.key(E, ActionState::Down, of(Role::Use)).2, Some(Tell::Use(true)));
        assert_eq!(LIST.wheel(-120), (Whose::Panel, Some(Tell::Turn(1))));
    }

    #[test]
    fn scene_skip_wakes_on_action_keys_and_ignores_use_menu_screenshot_and_ptt() {
        assert!(wakes_scene_skip(SPACE, Action::NONE));
        assert!(wakes_scene_skip(ENTER, Action::NONE));
        assert!(wakes_scene_skip(NUMPAD_ENTER, Action::NONE));
        assert!(wakes_scene_skip(0, Action::FIRE));
        assert!(!wakes_scene_skip(E, Action::USE));
        assert!(!wakes_scene_skip(0x01, Action::NONE));
        assert!(!wakes_scene_skip(0, Action::SCREENSHOT));
        assert!(!wakes_scene_skip(0, Action::SCREENSHOT_NO_UI));
        assert!(!wakes_scene_skip(0, Action::PTT));
        assert!(!wakes_scene_skip(0, Action::PTT_NEARBY));
        assert!(!wakes_scene_skip(0, Action::PTT_ALL));
    }
}

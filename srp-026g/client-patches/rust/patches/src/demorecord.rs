//! Patch 420. A room with a PIN can lend its local player the world's free
//! camera. Commands and Escape only request a switch. game_world::tick
//! transfers input after dispatch and before submitting the player's actions.
//! The body stays in the match and the game can reclaim the camera at any time.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::camera::{self, Cameras, View};
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Line};
use crate::vostok::demorecord_gate_Flight as FLIGHT;
use crate::vostok::log::{self, Piece};
use crate::vostok::world::{PlayerId, match_shown};
use crate::vostok::{
    Context, DemorecordOnKeyExit, Dik, Flow, GameWorldKey, GateState, KeyKind, NoExit, OrigCcDelegateExecute, Thread,
    demorecord_methods_vtable_handle,
};

static COMMAND: Command = Command::new();
static ALIAS: Command = Command::new();

pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    COMMAND.register(ctx.thread(), c"demorecord", demorecord_methods_vtable_handle());
    ALIAS.register(ctx.thread(), c"demo_record", demorecord_methods_vtable_handle());
    Flow::Continue
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Access {
    Denied,
    PinRoom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Flight {
    Blocked,
    Ready,
    Starting,
    Flying(PlayerId),
    Stopping(PlayerId),
}

impl GateState for Flight {
    const INACTIVE: Self = Self::Blocked;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Request {
    Toggle,
    On,
    Off,
}

impl Request {
    fn parse(text: &[u8]) -> Option<Self> {
        match text.trim_ascii() {
            b"" => Some(Self::Toggle),
            word if word == b"1" || word.eq_ignore_ascii_case(b"on") => Some(Self::On),
            word if word == b"0" || word.eq_ignore_ascii_case(b"off") => Some(Self::Off),
            _ => None,
        }
    }
}

enum Event {
    Match(Access),
    Command(Request),
    Escape,
    Tick(Option<View>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    None,
    TakeKey,
    Tell(&'static str),
    Detach,
    Restore(PlayerId),
}

const PRIVATE: &str = "Only available in live rooms with a PIN.";
const SPAWN: &str = "Available after you spawn in first person.";
const CONTROLS: &str =
    "LMB/RMB forward/back, A/D strafe, W/S up/down, Ctrl fast, Shift slow, Alt fine look, Esc return.";

impl Flight {
    fn step(self, event: Event) -> (Self, Action) {
        use Flight::*;
        match event {
            Event::Match(access) => {
                let next = match access {
                    Access::Denied => Blocked,
                    Access::PinRoom => Ready,
                };
                match self {
                    Flying(owner) | Stopping(owner) => (next, Action::Restore(owner)),
                    _ => (next, Action::None),
                }
            }
            Event::Command(request) => match (self, request) {
                (Blocked, _) => (Blocked, Action::Tell(PRIVATE)),
                (Ready, Request::Off) | (Starting, Request::Off | Request::Toggle) => (Ready, Action::Tell("Off.")),
                (Ready | Starting, _) => (Starting, Action::None),
                (Flying(owner), Request::Off | Request::Toggle) | (Stopping(owner), Request::Off) => {
                    (Stopping(owner), Action::None)
                }
                (Flying(owner) | Stopping(owner), _) => (Flying(owner), Action::Tell(CONTROLS)),
            },
            Event::Escape => match self {
                Starting => (Ready, Action::TakeKey),
                Flying(owner) | Stopping(owner) => (Stopping(owner), Action::TakeKey),
                _ => (self, Action::None),
            },
            Event::Tick(view) => match (self, view) {
                (Starting, Some(View::Player(owner))) => (Flying(owner), Action::Detach),
                (Starting, _) => (Ready, Action::Tell(SPAWN)),
                (Flying(owner), Some(View::Flying(current))) if current == owner => (self, Action::None),
                (Stopping(owner), Some(View::Flying(current))) if current == owner => (Ready, Action::Restore(owner)),
                // A native switch (e.g. a new round) has already taken over.
                (Flying(_) | Stopping(_), _) => (Ready, Action::None),
                _ => (self, Action::None),
            },
        }
    }
}

fn step(thread: &Thread, event: Event) -> Action {
    FLIGHT.transition(thread, |flight| flight.step(event))
}

/// The same read as collision_view, including on a replay or a second
/// private match. Neither permission nor a request carries over.
pub(crate) fn new_match(thread: &Thread, access: Access) {
    if let Action::Restore(owner) = step(thread, Event::Match(access))
        && let Some(cameras) = Cameras::current(thread)
    {
        cameras.restore(owner);
    }
}

pub fn on_finish(ctx: &mut Context<'_>) -> Flow<NoExit> {
    new_match(ctx.thread(), Access::Denied);
    Flow::Continue
}

pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    on_finish(ctx)
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    on_finish(ctx)
}

fn tell(thread: &Thread, message: &str) {
    let mut line = Line::new();
    line.push("demorecord: ");
    line.push(message);
    console::game_line(thread, line.c_str());
    log::line(&[Piece::Text(line.text())]);
}

pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, arguments: &ConsoleArguments<'_>) {
    let thread = command.thread();
    let Some(request) = Request::parse(arguments.text().map_or(&[][..], CStr::to_bytes)) else {
        return tell(thread, "Use demorecord [on|off] or demo_record [1|0].");
    };
    if !match_shown(thread) {
        return tell(thread, PRIVATE);
    }
    if let Action::Tell(message) = step(thread, Event::Command(request)) {
        tell(thread, message);
    }
}

pub fn on_key(ctx: &mut Context<'_>) -> Flow<DemorecordOnKeyExit> {
    if let Some(key) = GameWorldKey::at_start(ctx)
        && key.key() == Dik::ESCAPE
        && key.kind() == KeyKind::Down
        && step(key.thread(), Event::Escape) == Action::TakeKey
    {
        key.take();
        return Flow::Exit(DemorecordOnKeyExit::Taken);
    }
    Flow::Continue
}

pub fn on_binding(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if matches!(FLIGHT.read(ctx.thread()), Flight::Flying(_)) {
        camera::hold_flight_key(ctx);
    }
    Flow::Continue
}

pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if matches!(FLIGHT.read(thread), Flight::Blocked | Flight::Ready) {
        return Flow::Continue;
    }
    let cameras = Cameras::at_tick(ctx);
    match (step(thread, Event::Tick(cameras.as_ref().map(Cameras::view))), cameras) {
        (Action::Detach, Some(cameras)) => {
            cameras.detach();
            tell(thread, CONTROLS);
        }
        (Action::Restore(owner), Some(cameras)) => {
            cameras.restore(owner);
            tell(thread, "Off.");
        }
        (Action::Tell(message), _) => tell(thread, message),
        _ => {}
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use Event::*;
    use Flight::*;

    #[test]
    fn only_a_toggle_or_an_explicit_switch() {
        for (text, request) in [
            ("", Request::Toggle),
            (" \t", Request::Toggle),
            (" ON ", Request::On),
            ("1", Request::On),
            ("Off", Request::Off),
            ("0", Request::Off),
        ] {
            assert_eq!(Request::parse(text.as_bytes()), Some(request));
        }
        for text in ["2", "1 0", "on now", "name"] {
            assert_eq!(Request::parse(text.as_bytes()), None);
        }
    }

    #[test]
    fn each_match_starts_over_and_never_arms_in_public() {
        let owner = PlayerId::for_test(1);
        for state in [Blocked, Ready, Starting, Flying(owner), Stopping(owner)] {
            let release = if matches!(state, Flying(_) | Stopping(_)) {
                Action::Restore(owner)
            } else {
                Action::None
            };
            assert_eq!(state.step(Match(Access::Denied)), (Blocked, release));
            assert_eq!(state.step(Match(Access::PinRoom)), (Ready, release));
        }
        for request in [Request::Toggle, Request::On, Request::Off] {
            assert_eq!(Blocked.step(Command(request)), (Blocked, Action::Tell(PRIVATE)));
        }
        assert_eq!(Blocked.step(Tick(Some(View::Player(owner)))), (Blocked, Action::None));
        assert_eq!(Blocked.step(Escape), (Blocked, Action::None));
    }

    #[test]
    fn only_the_tick_switches_input_and_only_our_camera_returns() {
        let owner = PlayerId::for_test(1);
        let another = PlayerId::for_test(2);
        let player = Some(View::Player(owner));
        let free = Some(View::Flying(owner));
        let on = || Event::Command(Request::On);
        let off = || Event::Command(Request::Off);
        let toggle = || Event::Command(Request::Toggle);

        assert_eq!(Ready.step(Escape), (Ready, Action::None));
        assert_eq!(Ready.step(toggle()), (Starting, Action::None));
        assert_eq!(Starting.step(on()), (Starting, Action::None));
        assert_eq!(Starting.step(toggle()).0, Ready);
        assert_eq!(Starting.step(Escape), (Ready, Action::TakeKey));
        assert_eq!(Starting.step(Tick(None)), (Ready, Action::Tell(SPAWN)));
        assert_eq!(Starting.step(Tick(free)), (Ready, Action::Tell(SPAWN)));
        assert_eq!(Starting.step(Tick(player)), (Flying(owner), Action::Detach));
        assert_eq!(Flying(owner).step(Tick(free)), (Flying(owner), Action::None));
        assert_eq!(Flying(owner).step(on()), (Flying(owner), Action::Tell(CONTROLS)));
        assert_eq!(Flying(owner).step(Escape), (Stopping(owner), Action::TakeKey));
        assert_eq!(Flying(owner).step(toggle()), (Stopping(owner), Action::None));
        assert_eq!(Flying(owner).step(off()), (Stopping(owner), Action::None));
        assert_eq!(Stopping(owner).step(off()), (Stopping(owner), Action::None));
        assert_eq!(Stopping(owner).step(toggle()).0, Flying(owner));
        assert_eq!(Stopping(owner).step(Tick(free)), (Ready, Action::Restore(owner)));
        for replacement in [None, player, Some(View::Player(another)), Some(View::Flying(another))] {
            assert_eq!(Flying(owner).step(Tick(replacement)), (Ready, Action::None));
            assert_eq!(Stopping(owner).step(Tick(replacement)), (Ready, Action::None));
        }
    }
}

//! Patch 441. A room with a PIN can lend its local player the world's free
//! camera. Commands and Escape only request a switch. game_world::tick
//! transfers input after dispatch and before submitting the player's actions.
//! The body stays in the match and the game can reclaim the camera at any time.

#![forbid(unsafe_code)]

mod path;

use core::ffi::CStr;
use path::{Path, Sample, Time};

use crate::ragdoll::{matrix_of, pose_of};
use crate::vostok::camera::{self, Cameras, View};
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Line};
use crate::vostok::demorecord_gate_Flight as FLIGHT;
use crate::vostok::log::{self, Piece};
use crate::vostok::memory_profile::{Room, reserve};
use crate::vostok::world::{PlayerId, match_shown};
use crate::vostok::{
    Context, DemorecordOnKeyExit, DemorecordOnPlayExit, Dik, Flow, GameWorldKey, GateState, KeyKind, Lock, NoExit,
    OrigCcDelegateExecute, Thread, demorecord_methods_vtable_handle,
};

static COMMAND: Command = Command::new();
static ALIAS: Command = Command::new();
// A single in-memory take. One MiB on the first flight, released at match
// teardown. No allocation on the camera's per-frame path.
const SAMPLES: usize = 32768;
static TAKE: Lock<Option<Path<Room<Sample>>>> = Lock::new(None);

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
    // None starts from the player, Some restarts from our own free camera.
    Requested(Option<PlayerId>),
    Playing(PlayerId, Time),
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
    Play,
    End,
    Escape,
    Tick(Option<View>, Time),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    None,
    TakeKey,
    Tell(&'static str),
    Detach,
    Record,
    Frame(u32),
    Restore(PlayerId),
}

const PRIVATE: &str = "Only available in live rooms with a PIN.";
const SPAWN: &str = "Available after you spawn in first person.";
const PLAYING: &str = "Playing camera path. Esc returns to your player.";
const NO_TAKE: &str = "Record a path with demorecord first.";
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
                    Flying(owner) | Stopping(owner) | Requested(Some(owner)) | Playing(owner, _) => {
                        (next, Action::Restore(owner))
                    }
                    _ => (next, Action::None),
                }
            }
            Event::Command(request) => match (self, request) {
                (Blocked, _) => (Blocked, Action::Tell(PRIVATE)),
                (Ready, Request::Off) | (Starting | Requested(None), Request::Off | Request::Toggle) => {
                    (Ready, Action::Tell("Off."))
                }
                (Ready | Starting | Requested(None), _) => (Starting, Action::None),
                (Playing(_, _) | Requested(Some(_)), Request::On) => (self, Action::Tell(PLAYING)),
                (Playing(owner, _) | Requested(Some(owner)), _) => (Stopping(owner), Action::None),
                (Flying(owner), Request::Off | Request::Toggle) | (Stopping(owner), Request::Off) => {
                    (Stopping(owner), Action::None)
                }
                (Flying(owner) | Stopping(owner), _) => (Flying(owner), Action::Tell(CONTROLS)),
            },
            Event::Play => match self {
                Blocked => (Blocked, Action::Tell(PRIVATE)),
                Ready | Starting | Requested(None) => (Requested(None), Action::None),
                Flying(owner) | Playing(owner, _) | Stopping(owner) | Requested(Some(owner)) => {
                    (Requested(Some(owner)), Action::None)
                }
            },
            Event::End => match self {
                Playing(owner, _) => (Stopping(owner), Action::None),
                _ => (self, Action::None),
            },
            Event::Escape => match self {
                Starting | Requested(None) => (Ready, Action::TakeKey),
                Flying(owner) | Stopping(owner) | Requested(Some(owner)) | Playing(owner, _) => {
                    (Stopping(owner), Action::TakeKey)
                }
                _ => (self, Action::None),
            },
            Event::Tick(view, now) => match (self, view) {
                (Starting, Some(View::Player(owner))) => (Flying(owner), Action::Detach),
                (Requested(None), Some(View::Player(owner))) => (Playing(owner, now), Action::Frame(0)),
                (Starting | Requested(None), _) => (Ready, Action::Tell(SPAWN)),
                (Requested(Some(owner)), Some(View::Flying(current))) if current == owner => {
                    (Playing(owner, now), Action::Frame(0))
                }
                (Playing(owner, start), Some(View::Flying(current))) if current == owner => {
                    (self, Action::Frame(now.since(start)))
                }
                (Flying(owner), Some(View::Flying(current))) if current == owner => (self, Action::Record),
                (Stopping(owner), Some(View::Flying(current))) if current == owner => (Ready, Action::Restore(owner)),
                // A native switch (e.g. a new round) has already taken over.
                (Flying(_) | Stopping(_) | Requested(Some(_)) | Playing(_, _), _) => (Ready, Action::None),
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
    drop(TAKE.with(thread, Option::take));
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

/// The console's original demo_play name. Keep the startup script's
/// native file player separate from our match-local path.
pub fn on_play(ctx: &mut Context<'_>) -> Flow<DemorecordOnPlayExit> {
    let Some(arguments) = console::demo_play(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    if arguments.text().is_some_and(|text| !text.to_bytes().trim_ascii().is_empty()) {
        tell(thread, "Use demo_play with no arguments.");
    } else if !match_shown(thread) {
        tell(thread, PRIVATE);
    } else if !TAKE.with(thread, |take| take.as_ref().is_some_and(Path::playable)) {
        tell(thread, NO_TAKE);
    } else if let Action::Tell(message) = step(thread, Event::Play) {
        tell(thread, message);
    }
    Flow::Exit(DemorecordOnPlayExit::Handled)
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
    let now = Time(cameras.as_ref().map_or(0, Cameras::time));
    match (step(thread, Event::Tick(cameras.as_ref().map(Cameras::view), now)), cameras) {
        (Action::Detach, Some(mut cameras)) => {
            cameras.detach();
            tell(thread, CONTROLS);
            let previous = TAKE.with(thread, Option::take);
            let take = pose_of(&cameras.transform()).and_then(|first| {
                let frames = previous.map(Path::into_frames).or_else(|| reserve(thread, SAMPLES))?;
                Some(Path::new(frames, now, first))
            });
            if take.is_none() {
                tell(thread, "Unable to record. Free flight is still available.");
            }
            TAKE.with(thread, |current| *current = take);
        }
        (Action::Record, Some(cameras)) => {
            if let Some(pose) = pose_of(&cameras.transform()) {
                TAKE.with(thread, |take| {
                    if let Some(take) = take {
                        take.record(now, pose);
                    }
                });
            }
        }
        (Action::Frame(ms), Some(mut cameras)) => {
            if let Some((pose, last)) = TAKE.with(thread, |take| take.as_mut().map(|path| path.at(ms))) {
                if ms == 0 {
                    cameras.detach();
                    tell(thread, PLAYING);
                }
                cameras.play_frame(matrix_of(pose));
                if last {
                    step(thread, Event::End);
                }
            } else {
                step(thread, Event::End);
            }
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
        for state in [
            Blocked, Ready, Starting, Flying(owner), Stopping(owner), Requested(None),
            Requested(Some(owner)), Playing(owner, Time(42)),
        ] {
            let release = if matches!(state, Flying(_) | Stopping(_) | Requested(Some(_)) | Playing(_, _)) {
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
        assert_eq!(Blocked.step(Tick(Some(View::Player(owner)), Time(0))), (Blocked, Action::None));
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
        assert_eq!(Starting.step(Tick(None, Time(0))), (Ready, Action::Tell(SPAWN)));
        assert_eq!(Starting.step(Tick(free, Time(0))), (Ready, Action::Tell(SPAWN)));
        assert_eq!(Starting.step(Tick(player, Time(0))), (Flying(owner), Action::Detach));
        assert_eq!(Flying(owner).step(Tick(free, Time(0))), (Flying(owner), Action::Record));
        assert_eq!(Flying(owner).step(on()), (Flying(owner), Action::Tell(CONTROLS)));
        assert_eq!(Flying(owner).step(Escape), (Stopping(owner), Action::TakeKey));
        assert_eq!(Flying(owner).step(toggle()), (Stopping(owner), Action::None));
        assert_eq!(Flying(owner).step(off()), (Stopping(owner), Action::None));
        assert_eq!(Stopping(owner).step(off()), (Stopping(owner), Action::None));
        assert_eq!(Stopping(owner).step(toggle()).0, Flying(owner));
        assert_eq!(Stopping(owner).step(Tick(free, Time(0))), (Ready, Action::Restore(owner)));
        for replacement in [None, player, Some(View::Player(another)), Some(View::Flying(another))] {
            assert_eq!(Flying(owner).step(Tick(replacement, Time(0))), (Ready, Action::None));
            assert_eq!(Stopping(owner).step(Tick(replacement, Time(0))), (Ready, Action::None));
        }
    }

    #[test]
    fn playback_uses_only_the_current_pilots_free_camera() {
        let owner = PlayerId::for_test(1);
        let other = PlayerId::for_test(2);
        let player = Some(View::Player(owner));
        let free = Some(View::Flying(owner));
        let playing = Playing(owner, Time(10));
        assert_eq!(Blocked.step(Play), (Blocked, Action::Tell(PRIVATE)));
        assert_eq!(Ready.step(Play), (Requested(None), Action::None));
        assert_eq!(Requested(None).step(Tick(None, Time(10))), (Ready, Action::Tell(SPAWN)));
        assert_eq!(Requested(None).step(Tick(player, Time(10))), (playing, Action::Frame(0)));
        assert_eq!(playing.step(Tick(free, Time(30))), (playing, Action::Frame(20)));
        assert_eq!(playing.step(Escape), (Stopping(owner), Action::TakeKey));
        assert_eq!(playing.step(End), (Stopping(owner), Action::None));
        for state in [Flying(owner), playing] {
            let restart = state.step(Play).0;
            assert_eq!(restart.step(Tick(free, Time(10))), (playing, Action::Frame(0)));
            for view in [None, player, Some(View::Flying(other))] {
                assert_eq!(restart.step(Tick(view, Time(20))), (Ready, Action::None));
                assert_eq!(playing.step(Tick(view, Time(20))), (Ready, Action::None));
            }
        }
    }
}

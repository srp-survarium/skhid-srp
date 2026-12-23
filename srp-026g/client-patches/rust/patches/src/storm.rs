//! Patch 496: the Storm (docs/notes/storm.md). Over a battery match's last
//! two minutes the sky turns crimson, lightning comes nearer, and as the
//! time runs out a blast passes behind the results. Drawn and heard only:
//! it reads the match's clock and changes one frame's environment on its
//! way to the renderer, never the match.
//!
//! The console command: `storm on` (battery modes, by the match's clock),
//! `storm off` (the default), `storm play` (the whole course in a minute, in
//! any match), `storm 45` (held as it is with 45 seconds left; 0: after the
//! end). `storm` alone says which.

#![forbid(unsafe_code)]

pub mod model;

use core::ffi::CStr;
use core::num::NonZeroU32;

use crate::vostok::clock::RealTime;
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Fault, Line};
use crate::vostok::geometry::WorldPoint;
use crate::vostok::resources::{self, Arrived, KeptTexture, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;
use crate::vostok::storm::{FrameBlur, FrameEnvironment};
use crate::vostok::{self, Context, Flow, Lock, MatchClock, NoExit, OrigCcDelegateExecute, Thread, storm_methods_vtable_handle};
use model::{Course, GATHERS_MS, Picture, TAKES, thunder, turned};

const NAME: &CStr = c"storm";
static COMMAND: Command = Command::new();

/// `storm play`'s course is twice as fast as a match's.
const PLAY_SPEED: u32 = 2;
/// How long it shows the aftermath.
const AFTERMATH_MS: u32 = 5_000;

/// What the command asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Off,
    /// In the battery modes, by the match's clock.
    On,
    /// The whole course, from `since`.
    Play { since: RealTime },
    /// Held at a moment of it.
    Hold { left_ms: u32 },
}

impl Asked {
    /// The command's word; None for one it does not know.
    fn parse(word: &[u8], now: RealTime) -> Option<Asked> {
        match word {
            b"off" => Some(Asked::Off),
            b"on" => Some(Asked::On),
            b"play" => Some(Asked::Play { since: now }),
            _ => {
                let seconds: u32 = core::str::from_utf8(word).ok()?.parse().ok()?;
                (seconds <= GATHERS_MS / 1000).then(|| Asked::Hold { left_ms: seconds * 1000 })
            }
        }
    }
}

struct Storm {
    asked: Asked,
    course: Course,
    /// The last frame's moment.
    frame: Option<RealTime>,
}

static STORM: Lock<Storm> = Lock::new(Storm { asked: Asked::Off, course: Course::Calm, frame: None });

impl Storm {
    /// The course at `now` and the one before it: `clock` a battery match's.
    fn step(&mut self, clock: Option<MatchClock>, now: RealTime) -> (Course, Course) {
        let frame_ms = self.frame.map_or(0, |frame| now.since(frame));
        self.frame = Some(now);
        let before = self.course;
        self.course = match self.asked {
            Asked::Off => Course::Calm,
            Asked::On => clock.map_or(Course::Calm, |clock| before.next(clock, frame_ms)),
            Asked::Hold { left_ms } => NonZeroU32::new(left_ms).map_or(Course::Aftermath, Course::before_the_end),
            Asked::Play { since } => {
                let played = now.since(since);
                match GATHERS_MS.checked_sub(played.saturating_mul(PLAY_SPEED)).and_then(NonZeroU32::new) {
                    Some(remaining_ms) => before.next(MatchClock::Playing { remaining_ms }, frame_ms),
                    None if played < GATHERS_MS / PLAY_SPEED + model::BLAST_MS + AFTERMATH_MS =>
                        before.next(MatchClock::Finished, frame_ms),
                    None => {
                        self.asked = Asked::Off;
                        Course::Calm
                    }
                }
            }
        };
        (before, self.course)
    }
}

/// A part of the storm from the game's data.
enum Part<T> {
    Unasked,
    Asked,
    Ready(T),
    /// Not in the game's data: told in the console, not drawn or heard.
    Missing,
}

struct Parts {
    grading: Part<KeptTexture>,
    thunder: [Part<Emitter>; TAKES],
}

static PARTS: Lock<Parts> = Lock::new(Parts { grading: Part::Unasked, thunder: [const { Part::Unasked }; TAKES] });

const GRADING: &CStr = c"color_grading/storm";
const THUNDER: [&CStr; TAKES] = [
    c"weather/thunder/thunder_01", c"weather/thunder/thunder_04", c"weather/thunder/thunder_07",
    c"weather/thunder/thunder_10", c"weather/thunder/thunder_13", c"weather/thunder/thunder_16",
];
static NO_GRADING: Fault = Fault::new(c"storm: textures/color_grading/storm.dds is not in the game's data; the sky keeps its colour");
static NO_THUNDER: Fault = Fault::new(c"storm: a thunder of sounds/single/weather/thunder is not in the game's data; it is not heard");

/// How much of the frame's colour grading is the storm's at its height, the map's own the rest.
const GRADING_MOST: f32 = 0.85;
/// The turn of the light's and the fog's own colours at its height.
const LIGHT_TURN: f32 = 0.6;

pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    COMMAND.register(ctx.thread(), NAME, storm_methods_vtable_handle());
    Flow::Continue
}

/// A frame's environment, before the renderer gets it.
pub fn on_environment(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(mut frame) = FrameEnvironment::at_blended(ctx) {
        let thread = ctx.thread();
        let clock = if frame.world.plays_batteries() { frame.world.clock() } else { None };
        let now = RealTime::now(thread);
        let (before, course) = STORM.with(thread, |storm| storm.step(clock, now));
        let seed = frame.world.match_id().map_or(0, |id| id.get());
        if let Some(picture) = course.picture(seed) {
            ask_parts(thread);
            draw(thread, &mut frame, picture);
            for strike in thunder(seed, before, course) {
                let Some(at) = WorldPoint::parse(strike.from(frame.listener())) else { continue };
                PARTS.with(thread, |parts| if let Part::Ready(sound) = &parts.thunder[strike.take.index()] {
                    frame.world.play_sound_at(sound, at);
                });
            }
        }
    }
    Flow::Continue
}

fn draw(thread: &Thread, frame: &mut FrameEnvironment<'_>, picture: Picture) {
    frame.recolor(|color| turned(color, LIGHT_TURN * picture.crimson));
    frame.light_clouds((1.0 - 0.5 * picture.dark) * (1.0 + 4.0 * picture.flash));
    // The lightning is white: for its moment the crimson gives way.
    let weight = GRADING_MOST * picture.crimson * (1.0 - 0.5 * picture.flash);
    if let Some(texture) = PARTS.with(thread, |parts| match parts.grading {
        Part::Ready(texture) => Some(texture),
        Part::Unasked | Part::Asked | Part::Missing => None,
    }) {
        frame.grade(texture, weight);
    }
    if let Some(b) = picture.blur {
        frame.blur(FrameBlur {
            bloom_ratio: b.bloom_ratio,
            channel_amount: b.channel_amount,
            channel_power: b.channel_power,
            radial_amount: b.radial_amount,
            radial_intensity: b.radial_intensity,
            radial_power: b.radial_power,
        });
    }
}

fn take_serial(index: usize) -> Serial {
    (0..index).fold(Serial::FIRST, |serial, _| serial.next())
}

/// Asks for the storm's parts once, at its first frame.
fn ask_parts(thread: &Thread) {
    let ask = PARTS.with(thread, |parts| match parts.grading {
        Part::Unasked => {
            *parts = Parts { grading: Part::Asked, thunder: [const { Part::Asked }; TAKES] };
            true
        }
        Part::Asked | Part::Ready(_) | Part::Missing => false,
    });
    if ask {
        resources::query_color_grading(thread, GRADING, vostok::storm_on_loaded_entry());
        for (index, path) in THUNDER.into_iter().enumerate() {
            resources::query_track(thread, path, take_serial(index), vostok::storm_on_loaded_entry());
        }
    }
}

/// A part's query came back, on the game's thread.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    match results.arrived(tag) {
        Arrived::Texture(texture) => {
            if texture.is_none() { NO_GRADING.tell(thread); }
            PARTS.with(thread, |parts| parts.grading = texture.map_or(Part::Missing, Part::Ready));
        }
        Arrived::Track(serial, sound) => {
            let Some(index) = (0..TAKES).find(|&index| take_serial(index) == serial) else { return };
            if sound.is_none() { NO_THUNDER.tell(thread); }
            PARTS.with(thread, |parts| parts.thunder[index] = sound.map_or(Part::Missing, Part::Ready));
        }
        Arrived::Bus(_) | Arrived::Effects(_) | Arrived::Particles(_) | Arrived::Assets(_) | Arrived::Data(_) => {}
    }
}

/// The console executes `storm`.
pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, arguments: &ConsoleArguments<'_>) {
    let thread = command.thread();
    let mut line = Line::new();
    if let Some(text) = arguments.text() {
        match Asked::parse(text.to_bytes().trim_ascii(), RealTime::now(thread)) {
            Some(asked) => STORM.with(thread, |storm| storm.asked = asked),
            None => {
                return console::game_error(thread, c"storm: on, off, play, or the seconds left to hold it at (0 to 120)");
            }
        }
    }
    describe(STORM.with(thread, |storm| storm.asked), &mut line);
    console::game_line(thread, line.c_str());
}

fn describe(asked: Asked, line: &mut Line) {
    line.push("storm: ");
    match asked {
        Asked::Off => line.push("off"),
        Asked::On => line.push("on, over the last two minutes of the battery modes"),
        Asked::Play { .. } => line.push("the whole storm plays in a minute"),
        Asked::Hold { left_ms } => {
            line.push("held at ");
            line.number(left_ms / 1000);
            line.push(" seconds left");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storm(asked: Asked) -> Storm { Storm { asked, course: Course::Calm, frame: None } }

    fn playing(left: u32) -> Option<MatchClock> {
        Some(MatchClock::Playing { remaining_ms: NonZeroU32::new(left).unwrap() })
    }

    #[test]
    fn the_commands_words() {
        let now = RealTime::at(5);
        assert_eq!(Asked::parse(b"on", now), Some(Asked::On));
        assert_eq!(Asked::parse(b"off", now), Some(Asked::Off));
        assert_eq!(Asked::parse(b"play", now), Some(Asked::Play { since: now }));
        assert_eq!(Asked::parse(b"45", now), Some(Asked::Hold { left_ms: 45_000 }));
        for word in [&b"121"[..], b"-1", b"4294967295", b"red", b""] {
            assert_eq!(Asked::parse(word, now), None);
        }
    }

    #[test]
    fn off_and_the_other_modes_have_no_storm() {
        assert_eq!(storm(Asked::Off).step(playing(1_000), RealTime::at(0)).1, Course::Calm);
        assert_eq!(storm(Asked::On).step(None, RealTime::at(0)).1, Course::Calm);
        assert_eq!(storm(Asked::On).step(playing(1_000), RealTime::at(0)).1, Course::Front { left_ms: 1_000 });
    }

    #[test]
    fn a_preview_plays_through_in_any_mode_and_turns_itself_off() {
        let start = u32::MAX - 20_000;
        let mut storm = storm(Asked::Play { since: RealTime::at(start) });
        let mut seen = vec![];
        for ms in (0..75_000).step_by(16) {
            let course = storm.step(None, RealTime::at(start.wrapping_add(ms))).1;
            if seen.last() != Some(&core::mem::discriminant(&course)) { seen.push(core::mem::discriminant(&course)); }
        }
        let phases = [Course::Gathering { left_ms: 1 }, Course::Front { left_ms: 1 }, Course::Blast { for_ms: 0 },
                      Course::Aftermath, Course::Calm];
        assert_eq!(seen, phases.map(|course| core::mem::discriminant(&course)));
        assert_eq!(storm.asked, Asked::Off);
    }

    #[test]
    fn a_held_moment_stays() {
        let mut storm = storm(Asked::Hold { left_ms: 20_000 });
        for ms in [0, 16, 90_000] {
            assert_eq!(storm.step(playing(500_000), RealTime::at(ms)).1, Course::Front { left_ms: 20_000 });
        }
        storm.asked = Asked::Hold { left_ms: 0 };
        assert_eq!(storm.step(None, RealTime::at(0)).1, Course::Aftermath);
    }
}

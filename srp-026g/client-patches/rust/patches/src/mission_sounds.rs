//! Patch 614: the sounds of a mission that are heard at a place (docs/notes/client_patch.md). The rule's state, patch
//! 600's part of the world, says since when each plays, and the crate which of its strokes is due
//! (`mission_rule::State::stroke`). So every game hears the same, and one that comes in while a sound goes on hears
//! it from the next stroke on. A stroke is played once: the game's newest time, which it is due by, stays when the game
//! goes back to play a late input.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::tables::Point;
use mission_rule::{SOUNDS, SoundKind, Stroke, sounds};

use crate::mission_rule::with_rule;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_sounds_on_loaded_entry};

/// The bell's takes (content pack alarm-bell): four short strikes, and one that rings out.
const TAKES: [&CStr; 5] = [
    c"props/alarm_bell_srp/strike_0",
    c"props/alarm_bell_srp/strike_1",
    c"props/alarm_bell_srp/strike_2",
    c"props/alarm_bell_srp/strike_3",
    c"props/alarm_bell_srp/ring_out",
];
/// The take of each of the bell's strokes.
const BELL: [usize; 8] = [0, 1, 2, 3, 0, 1, 2, 4];

/// A take: asked for in the first mission with a bell, kept for the process.
enum Take {
    Unasked,
    Asked,
    Ready(Emitter),
    /// Not in the game's data: it is silent.
    Missing,
}

static LOADED: Lock<[Take; TAKES.len()]> = Lock::new([const { Take::Unasked }; TAKES.len()]);

/// The stroke of each of the mission's sounds that is due.
type Strokes = [Option<Stroke>; SOUNDS as usize];

/// What this game has heard of its mission by its newest `time`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Heard {
    time: u32,
    /// The latest stroke of each sound.
    last: Strokes,
}

impl Heard {
    /// What it has heard once it has played what is `due` now, and what that is.
    fn on(self, now: u32, due: Strokes) -> (Heard, Strokes) {
        // The newest time goes back only in a recording that is wound back.
        if now < self.time {
            return (Heard { time: now, last: due }, Default::default());
        }
        let new = core::array::from_fn(|row| due[row].filter(|stroke| self.last[row].is_none_or(|last| *stroke > last)));
        let last = core::array::from_fn(|row| new[row].or(self.last[row]));
        (Heard { time: now, last }, new)
    }
}

/// None out of a mission.
static HEARD: GameCell<Option<Heard>> = GameCell::new(None);

/// Every frame after the simulation's move: the strokes that have come due are heard from their places.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let due = world.newest_time().and_then(|now| {
        with_rule(thread, |rule, tables| {
            let places: [Option<(Point, SoundKind)>; SOUNDS as usize] = row_by_row(|row| tables.sound(row));
            (now.0, places, row_by_row(|row| rule.stroke(tables, row, now.0)))
        })
    });
    let heard = HEARD.get(thread);
    let Some((now, places, due)) = due else {
        if heard.is_some() {
            HEARD.set(thread, None);
        }
        return Flow::Continue;
    };
    if places.iter().flatten().next().is_none() {
        return Flow::Continue;
    }
    ask(thread);
    // What is due as the game comes in has begun without it.
    let (heard, new) = heard.map_or((Heard { time: now, last: due }, Strokes::default()), |heard| heard.on(now, due));
    HEARD.set(thread, Some(heard));
    for (stroke, (point, kind)) in new.iter().zip(places).filter_map(|(stroke, place)| (*stroke).zip(place)) {
        play(thread, &world, kind, stroke, point);
    }
    Flow::Continue
}

fn row_by_row<T: Copy>(of: impl Fn(mission_rule::SoundRow) -> Option<T>) -> [Option<T>; SOUNDS as usize] {
    let mut rows = [None; SOUNDS as usize];
    for row in sounds() {
        rows[usize::from(row.get())] = of(row);
    }
    rows
}

fn play(thread: &Thread, world: &GameWorld<'_>, kind: SoundKind, stroke: Stroke, point: Point) {
    let take = match kind {
        SoundKind::Bell => BELL.get(stroke.number as usize),
    };
    let Some((&take, at)) = take.zip(WorldPoint::parse(point.position())) else { return };
    LOADED.with(thread, |takes| {
        if let Take::Ready(sound) = &takes[take] {
            world.play_sound_at(sound, at);
        }
    });
}

fn serial(take: usize) -> Serial {
    (0..take).fold(Serial::FIRST, |serial, _| serial.next())
}

/// The takes are asked for once.
fn ask(thread: &Thread) {
    let unasked = LOADED.with(thread, |takes| {
        let unasked = matches!(takes[0], Take::Unasked);
        if unasked {
            *takes = [const { Take::Asked }; TAKES.len()];
        }
        unasked
    });
    if unasked {
        for (take, path) in TAKES.iter().enumerate() {
            resources::query_track(thread, path, serial(take), mission_sounds_on_loaded_entry());
        }
    }
}

/// A take's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Track(arrived, sound) = results.arrived(tag) else { return };
    let Some(take) = (0..TAKES.len()).find(|&take| serial(take) == arrived) else { return };
    if sound.is_none() {
        log::line(&[Text("mission sounds: a stroke of the bell did not load, so it is silent")]);
    }
    LOADED.with(results.thread(), |takes| takes[take] = sound.map_or(Take::Missing, Take::Ready));
}

#[cfg(test)]
mod tests {
    use mission_rule::tables::Character;
    use mission_rule::{Command, Place, Sound, SoundRow, State, Tables};

    use super::*;

    const BEGUN: u32 = 5_000;
    const ROW: SoundRow = SoundRow::new(0).unwrap();

    /// A mission whose bell is struck from [`BEGUN`] on.
    fn struck() -> impl Fn(u32) -> Strokes {
        let tables = Tables::of(Default::default(), &[Point::default()], &[Character::default()], &[]).unwrap();
        let tables = tables.with_sounds(&[Sound::default()]).unwrap();
        let mut rule = State::EMPTY;
        for value in Command::BeginSound(ROW).values() {
            rule.step(&tables, BEGUN, Place::new(0).unwrap(), value);
        }
        move |now| row_by_row(|row| rule.stroke(&tables, row, now))
    }

    /// The strokes that a game plays in frames at these times, by the number of each.
    fn plays(times: impl IntoIterator<Item = u32>) -> Vec<u32> {
        let due = struck();
        let mut heard = None;
        let mut played = Vec::new();
        for now in times {
            let (next, new) = heard.map_or((Heard { time: now, last: due(now) }, Strokes::default()), |heard: Heard| heard.on(now, due(now)));
            heard = Some(next);
            played.extend(new.iter().flatten().map(|stroke| stroke.number));
        }
        played
    }

    #[test]
    fn every_stroke_has_its_take_and_is_heard_once() {
        let all: Vec<u32> = (0..BELL.len() as u32).collect();
        assert_eq!(plays((BEGUN - 100..BEGUN + 20_000).step_by(16)), all);
    }

    #[test]
    fn a_game_that_comes_in_hears_the_next_stroke_and_not_the_rest_of_one() {
        assert_eq!(plays((BEGUN + 1_600..BEGUN + 20_000).step_by(16)), [3, 4, 5, 6, 7]);
    }

    #[test]
    fn a_recording_that_is_wound_back_plays_them_again() {
        let twice = (BEGUN - 100..BEGUN + 1_000).chain(BEGUN - 100..BEGUN + 1_000);
        assert_eq!(plays(twice.step_by(10)), [0, 1, 0, 1]);
    }
}

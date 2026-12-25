//! Patch 614: the sounds of a mission that are heard at a place (docs/notes/client_patch.md). The rule's state, patch
//! 600's part of the world, says since when each plays, and the crate which of its strokes begins now
//! (`mission_rule::State::stroke_to_begin`). So every game hears the same, and one that comes in while a sound goes on
//! hears it from the next stroke on. A game plays a stroke once, whatever becomes of its clock. A door is heard in the
//! same way, from where its leaves stand, as the rule moves it.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::tables::Point;
use mission_rule::{DOORS, Leaf, SOUNDS, SoundKind, Stroke, doors, sounds};

use crate::mission_rule::with_rule;
use crate::this_match::ThisMatch;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::sound::Emitter;
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_sounds_on_loaded_entry};

/// The bell's takes (content pack alarm-bell): four short strikes, and one that rings out; then a door's two, the game's
/// own.
const TAKES: [&CStr; 7] = [
    c"props/alarm_bell_srp/strike_0",
    c"props/alarm_bell_srp/strike_1",
    c"props/alarm_bell_srp/strike_2",
    c"props/alarm_bell_srp/strike_3",
    c"props/alarm_bell_srp/ring_out",
    c"scapes/level_02/door_upstairs_01",
    c"scapes/level_02/door_closed",
];
const DOOR_OPENS: usize = 5;
const DOOR_SHUTS: usize = 6;
/// A door that moved longer ago than this is not heard any more by a game that comes to it, ms.
const DOOR_HEARD_MS: u32 = 1_000;
/// The take of each of the bell's strokes.
const BELL: [usize; 8] = [0, 1, 2, 3, 0, 1, 2, 4];
const _: () = assert!(BELL.len() == SoundKind::Bell.strokes().1 as usize);

/// A take: asked for in the first mission with a bell or a door, kept for the process.
enum Take {
    Unasked,
    Asked,
    Ready(Emitter),
    /// Not in the game's data: it is silent.
    Missing,
}

static LOADED: Lock<[Take; TAKES.len()]> = Lock::new([const { Take::Unasked }; TAKES.len()]);

/// A stroke of each of the mission's sounds, if it has one.
type Strokes = [Option<Stroke>; SOUNDS as usize];

/// When each of the mission's doors moved last, if that was just now.
type Moves = [Option<u32>; DOORS as usize];

/// Which of the strokes that begin now (or of the doors' moves) this game has not heard; `last` is the latest it has
/// heard of each. The
/// clock goes back when a match's world is sent anew, to 50 ms and then to that world's time, so in a match only a
/// later stroke is new. A recording that is wound back is heard again.
fn unheard<T: Ord + Copy, const N: usize>(playback: Playback, last: [Option<T>; N], begins: [Option<T>; N]) -> [Option<T>; N] {
    core::array::from_fn(|row| {
        begins[row].filter(|stroke| {
            last[row].is_none_or(|last| match playback {
                Playback::Match => *stroke > last,
                Playback::Replay => *stroke != last,
            })
        })
    })
}

/// The latest stroke that this game has heard of each sound of its mission.
static LAST: GameCell<ThisMatch<Strokes>> = GameCell::new(ThisMatch::NONE);
/// The same of each of its doors.
static LAST_MOVES: GameCell<ThisMatch<Moves>> = GameCell::new(ThisMatch::NONE);

/// A door's move that is heard: its take and where it is heard from.
#[derive(Clone, Copy)]
struct DoorMove {
    at: u32,
    take: usize,
    /// The middle of the door's leaves, halfway up.
    from: [f32; 3],
}

fn moved_now(rule: &mission_rule::State, tables: &mission_rule::Tables, now: u32) -> [Option<DoorMove>; DOORS as usize] {
    let mut moves = [None; DOORS as usize];
    for (door, heard) in doors().zip(&mut moves) {
        let moved = rule.door_moved(door).filter(|&at| now.saturating_sub(at) < DOOR_HEARD_MS);
        *heard = moved.zip(rule.door_leaves(tables, door)).zip(rule.door_open(tables, door)).map(|((at, leaves), is_open)| {
            DoorMove { at, take: if is_open { DOOR_OPENS } else { DOOR_SHUTS }, from: middle_of(leaves) }
        });
    }
    moves
}

/// Every frame after the simulation's move: the strokes that begin are heard from their places.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let begins = world.newest_time().and_then(|now| {
        with_rule(thread, |rule, tables| {
            let places: [Option<(Point, SoundKind)>; SOUNDS as usize] = row_by_row(|row| tables.sound(row));
            let has_doors = doors().next().and_then(|door| tables.door(door)).is_some();
            (places, row_by_row(|row| rule.stroke_to_begin(tables, row, now.0)), has_doors, moved_now(rule, tables, now.0))
        })
    });
    let Some((places, begins, has_doors, moves)) = begins else { return Flow::Continue };
    if places.iter().flatten().next().is_none() && !has_doors {
        return Flow::Continue;
    }
    ask(thread);
    let last = LAST.get(thread).of(thread).unwrap_or_default();
    let new = unheard(world.playback(), last, begins);
    LAST.set(thread, ThisMatch::now(thread, core::array::from_fn(|row| new[row].or(last[row]))));
    for (stroke, (point, kind)) in new.iter().zip(places).filter_map(|(stroke, place)| (*stroke).zip(place)) {
        play(thread, &world, kind, stroke, point);
    }
    let last = LAST_MOVES.get(thread).of(thread).unwrap_or_default();
    let new = unheard(world.playback(), last, moves.map(|heard| heard.map(|door| door.at)));
    LAST_MOVES.set(thread, ThisMatch::now(thread, core::array::from_fn(|row| new[row].or(last[row]))));
    for door in new.iter().zip(moves).filter_map(|(new, heard)| new.and(heard)) {
        play_door(thread, &world, door);
    }
    Flow::Continue
}

/// The mean of the middles of the leaves, halfway up.
fn middle_of(leaves: impl Iterator<Item = Leaf>) -> [f32; 3] {
    let (sum, count) = leaves.fold(([0.0; 3], 0.0), |(sum, count), Leaf { hinge, edge, high }| {
        let middle = [(hinge[0] + edge[0]) / 2.0, hinge[1] + high / 2.0, (hinge[2] + edge[2]) / 2.0];
        ([sum[0] + middle[0], sum[1] + middle[1], sum[2] + middle[2]], count + 1.0)
    });
    sum.map(|part| part / count)
}

fn play_door(thread: &Thread, world: &GameWorld<'_>, door: DoorMove) {
    let Some(at) = WorldPoint::parse(door.from) else { return };
    LOADED.with(thread, |takes| {
        if let Take::Ready(sound) = &takes[door.take] {
            world.play_sound_at(sound, at);
        }
    });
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
        log::line(&[Text("mission sounds: a take did not load, so it is silent")]);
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
        move |now| row_by_row(|row| rule.stroke_to_begin(&tables, row, now))
    }

    /// The strokes that a game plays in frames at these times, by the number of each.
    fn plays(playback: Playback, times: impl IntoIterator<Item = u32>) -> Vec<u32> {
        let begins = struck();
        let mut last = Strokes::default();
        let mut played = Vec::new();
        for now in times {
            let new = unheard(playback, last, begins(now));
            last = core::array::from_fn(|row| new[row].or(last[row]));
            played.extend(new.iter().flatten().map(|stroke| stroke.number));
        }
        played
    }

    #[test]
    fn every_stroke_has_its_take_and_is_heard_once() {
        let all: Vec<u32> = (0..BELL.len() as u32).collect();
        for playback in [Playback::Match, Playback::Replay] {
            assert_eq!(plays(playback, (BEGUN - 100..BEGUN + 20_000).step_by(16)), all);
        }
    }

    #[test]
    fn a_game_that_comes_in_hears_the_next_stroke_and_not_the_rest_of_one() {
        assert_eq!(plays(Playback::Match, (BEGUN + 1_800..BEGUN + 20_000).step_by(16)), [3, 4, 5, 6, 7]);
    }

    #[test]
    fn a_game_whose_world_is_sent_anew_hears_no_stroke_twice() {
        let resync = (BEGUN - 100..BEGUN + 800).chain([50]).chain(BEGUN + 100..BEGUN + 1_600);
        assert_eq!(plays(Playback::Match, resync), [0, 1, 2]);
    }

    #[test]
    fn a_recording_that_is_wound_back_plays_them_again() {
        let twice = (BEGUN - 100..BEGUN + 1_000).chain(BEGUN - 100..BEGUN + 1_000);
        assert_eq!(plays(Playback::Replay, twice.step_by(10)), [0, 1, 0, 1]);
    }
}

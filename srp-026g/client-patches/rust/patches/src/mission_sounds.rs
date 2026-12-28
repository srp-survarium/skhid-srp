//! Patch 614: the sounds of a mission that are heard at a place (docs/notes/client_patch.md). The rule's state, patch
//! 600's part of the world, says since when each plays, and the crate which of its strokes begins now
//! (`mission_rule::State::stroke_to_begin`). So every game hears the same, and one that comes in while a sound goes on
//! hears it from the next stroke on. A game plays a stroke once, whatever becomes of its clock. A door is heard in the
//! same way, once as its leaves set off. Most sounds have several takes (content pack mission-camp-sounds), and a
//! place or a man is never heard with the same one twice in a row; patch 625 plays the takes of a man's own noises
//! from him ([`noise`]).
#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::sync::atomic::AtomicBool;

use mission_rule::tables::Point;
use mission_rule::{DOORS, Leaf, PLACES, SOUNDS, SoundKind, Stroke, doors, faded, sounds};
use srp_validate::recording::{Slot, Unsought};

use crate::mission_rule::with_rule;
use crate::sought_sound::{self, SoughtSound};
use crate::this_match::ThisMatch;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::resources::{QueryResults, QueryTag, Serial};
use crate::vostok::sound::{Emitter, Voice};
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_sounds_on_loaded_entry};

/// The takes that have names of their own: the bell's four short strikes and the one that rings out (content pack
/// alarm-bell), then the game's own blade on thin metal and its charger's crackle of current, then its door that opens
/// and shuts, mixed to mono (content pack mission-door-sounds).
const OWN: [&CStr; 9] = [
    c"props/alarm_bell_srp/strike_0",
    c"props/alarm_bell_srp/strike_1",
    c"props/alarm_bell_srp/strike_2",
    c"props/alarm_bell_srp/strike_3",
    c"props/alarm_bell_srp/ring_out",
    c"material/melee_hit/metal_thin_hit/melee_metal_thin_01",
    c"devices/electric_device_charger/random_work_01",
    c"props/mission_door_srp/opens",
    c"props/mission_door_srp/shuts",
];
/// Where the pack mission-camp-sounds has the takes of each kind, as `<name>_<number from 1>`. They are asked for
/// after [`OWN`], kind after kind in the order of [`SoundKind::ALL`].
const CAMP: &str = "props/mission_camp_srp/";
const TAKES: usize = OWN.len() + camp_takes_before(SoundKind::ALL.len());

/// How many takes of the pack the first `kinds` of [`SoundKind::ALL`] have.
const fn camp_takes_before(kinds: usize) -> usize {
    let (mut at, mut takes) = (0, 0);
    while at < kinds {
        takes += SoundKind::ALL[at].takes() as usize;
        at += 1;
    }
    takes
}

/// The number of this take of this kind among all.
fn camp_take(kind: SoundKind, take: u8) -> usize {
    let at = SoundKind::ALL.iter().position(|&one| one == kind).unwrap_or(0);
    OWN.len() + camp_takes_before(at) + usize::from(take)
}

/// The take heard last from each point's row, and of each man's noise from each place.
struct LastTakes {
    at_points: [Option<u8>; SOUNDS as usize],
    of_men: [Option<u8>; PLACES as usize],
}

static LAST_TAKES: Lock<LastTakes> =
    Lock::new(LastTakes { at_points: [None; SOUNDS as usize], of_men: [None; PLACES as usize] });

const DOOR_OPENS: usize = 7;
const DOOR_SHUTS: usize = 8;
/// A door that moved longer ago than this is not heard any more by a game that comes to it, ms.
const DOOR_HEARD_MS: u32 = 1_000;
/// The take of each of the bell's strokes.
const BELL: [usize; 8] = [0, 1, 2, 3, 0, 1, 2, 4];
const CABLE_CUT: [usize; 2] = [5, 6];
const _: () = assert!(BELL.len() == SoundKind::Bell.strokes().1 as usize);
const _: () = assert!(CABLE_CUT.len() == SoundKind::CableCut.strokes().1 as usize);

/// A thing of the game's data that a mission's sounds and blasts show: asked for when the first mission has a use
/// for it, kept for the process.
pub(crate) enum Asset<T> {
    Unasked,
    Asked,
    Ready(T),
    /// Not in the game's data: nothing is heard or seen of it.
    Missing,
}

static LOADED: Lock<[SoughtSound; TAKES]> = Lock::new([const { Slot::Unasked }; TAKES]);
/// Set once a take was said to be missing.
static TOLD: AtomicBool = AtomicBool::new(false);

/// A stroke of each of the mission's sounds, if it has one.
pub(crate) type Strokes = [Option<Stroke>; SOUNDS as usize];

/// When each of the mission's doors moved last, if that was just now.
type Moves = [Option<u32>; DOORS as usize];

/// Which of the strokes that begin now (or of the doors' moves) this game has not heard; `last` is the latest it has
/// heard of each. The
/// clock goes back when a match's world is sent anew, to 50 ms and then to that world's time, so in a match only a
/// later stroke is new. A recording that is wound back is heard again.
pub(crate) fn unheard<T: Ord + Copy, const N: usize>(playback: Playback, last: [Option<T>; N], begins: [Option<T>; N]) -> [Option<T>; N] {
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
        let moved = rule.door_set_off(door).filter(|&(at, _)| now.saturating_sub(at) < DOOR_HEARD_MS);
        *heard = moved.zip(rule.door_leaves(tables, door)).map(|((at, opens), leaves)| {
            DoorMove { at, take: if opens { DOOR_OPENS } else { DOOR_SHUTS }, from: middle_of(leaves) }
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
            let since = row_by_row(|row| rule.sound(row));
            let begins = row_by_row(|row| rule.stroke_to_begin(tables, row, now.0));
            (now.0, places, since, begins, has_doors, moved_now(rule, tables, now.0))
        })
    });
    let Some((now, places, since, begins, has_doors, moves)) = begins else {
        drop(GOING.replace(thread, [const { None }; SOUNDS as usize]));
        return Flow::Continue;
    };
    // asked for in every mission: its men's own noises need them, too
    ask(thread);
    if places.iter().flatten().next().is_none() && !has_doors {
        // what a match before this one left held
        drop(GOING.replace(thread, [const { None }; SOUNDS as usize]));
        return Flow::Continue;
    }
    let last = LAST.get(thread).of(thread).unwrap_or_default();
    let new = unheard(world.playback(), last, begins);
    LAST.set(thread, ThisMatch::now(thread, core::array::from_fn(|row| new[row].or(last[row]))));
    let mut going = GOING.replace(thread, [const { None }; SOUNDS as usize]);
    for (row, ((going, stroke), place)) in going.iter_mut().zip(new).zip(places).enumerate() {
        hush(going, since[row], now);
        if let Some((stroke, (point, kind))) = stroke.zip(place)
            && let Some(voice) = play(thread, &world, row, kind, stroke, point)
        {
            keep(going, stroke.begun, voice);
        }
    }
    drop(GOING.replace(thread, going));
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
    if let Some(sound) = ready(thread, door.take) {
        world.play_sound_at(&sound, at);
    }
}

fn row_by_row<T: Copy>(of: impl Fn(mission_rule::SoundRow) -> Option<T>) -> [Option<T>; SOUNDS as usize] {
    let mut rows = [None; SOUNDS as usize];
    for row in sounds() {
        rows[usize::from(row.get())] = of(row);
    }
    rows
}

/// Plays the take of a stroke at its point; its voice, if it is of a sound that goes on.
fn play(thread: &Thread, world: &GameWorld<'_>, row: usize, kind: SoundKind, stroke: Stroke, point: Point) -> Option<Voice> {
    let number = stroke.number as usize;
    let take = match kind {
        SoundKind::Bell => BELL.get(number).copied(),
        SoundKind::CableCut => CABLE_CUT.get(number).copied(),
        // a sound that goes on takes its takes in turn, one that sounds once by when it began
        _ => LAST_TAKES.with(thread, |last| {
            let last = last.at_points.get_mut(row)?;
            let take = kind.take(stroke.begun.wrapping_add(stroke.number), *last)?;
            *last = Some(take);
            Some(camp_take(kind, take))
        }),
    };
    let (take, at) = take.zip(WorldPoint::parse(point.position()))?;
    let sound = ready(thread, take)?;
    if kind.goes_on() {
        world.play_moving_sound(thread, &sound, at)
    } else {
        world.play_sound_at(&sound, at);
        None
    }
}

/// A sound that goes on, as this game hears it: the take of its latest stroke and of the one before, which that one
/// crosses. A voice that is let go stops.
struct Going {
    /// Since when the server's sound has played.
    begun: u32,
    voices: [Option<Voice>; 2],
    /// Since when, by the world's time, this game knows that it has ended.
    ended: Option<u32>,
}

/// By the rows of the mission's sounds. Taken out of the lock while the game is called.
static GOING: Lock<[Option<Going>; SOUNDS as usize]> = Lock::new([const { None }; SOUNDS as usize]);

/// The quiet at `now` of the voices of a sound that was begun at `begun`, when the server's sound of its row has
/// played since `since`, or plays not at all; None once they are to be let go. `ended` is kept between the calls.
fn quiet_of(begun: u32, ended: &mut Option<u32>, since: Option<u32>, now: u32) -> Option<u16> {
    if ended.is_none() && since == Some(begun) {
        return Some(0);
    }
    let at = *ended.get_or_insert(now);
    // the clock went back: the world was sent anew, or a recording is wound back
    faded(now.checked_sub(at)?)
}

/// Fades out what the server has ended.
fn hush(going: &mut Option<Going>, since: Option<u32>, now: u32) {
    let Some(sound) = going else { return };
    match quiet_of(sound.begun, &mut sound.ended, since, now) {
        Some(quiet) => sound.voices.iter().flatten().for_each(|voice| voice.quiet(quiet)),
        None => *going = None,
    }
}

/// Keeps the voice of a new stroke beside the one before it.
fn keep(going: &mut Option<Going>, begun: u32, voice: Voice) {
    match going {
        Some(sound) if sound.begun == begun && sound.ended.is_none() => {
            sound.voices = [Some(voice), sound.voices[0].take()];
        }
        _ => *going = Some(Going { begun, voices: [Some(voice), None], ended: None }),
    }
}

/// A noise that the man at `place` makes himself, begun at `begun`: heard from `head`, where it can be moved with
/// him. None while its take has not come.
pub(crate) fn noise(thread: &Thread, world: &GameWorld<'_>, kind: SoundKind, place: u8, begun: u32, head: WorldPoint) -> Option<Voice> {
    let take = LAST_TAKES.with(thread, |last| {
        let last = last.of_men.get_mut(usize::from(place))?;
        let take = kind.take(begun, *last)?;
        *last = Some(take);
        Some(camp_take(kind, take))
    })?;
    let sound = ready(thread, take)?;
    world.play_moving_sound(thread, &sound, head)
}

/// A take that has arrived, to be played with its lock free.
fn ready(thread: &Thread, take: usize) -> Option<Emitter> {
    LOADED.with(thread, |takes| match &takes[take] {
        Slot::Ready(sound) => Some(sound.clone()),
        Slot::Unasked | Slot::Sought(_) | Slot::Asked(_) | Slot::Missing => None,
    })
}

fn serial(take: usize) -> Serial {
    (0..take).fold(Serial::FIRST, |serial, _| serial.next())
}

/// The takes are looked for once, and asked for once they are found.
fn ask(thread: &Thread) {
    let unasked = LOADED.with(thread, |takes| matches!(takes[0], Slot::Unasked));
    if !unasked {
        return;
    }
    let own = OWN.iter().map(|path| path.to_str().ok().and_then(|path| Unsought::of(&[path])));
    for (take, sound) in own.enumerate() {
        seek(thread, take, sound);
    }
    for &kind in SoundKind::ALL {
        for take in 0..kind.takes() {
            let digit = [b'1' + take];
            let sound = core::str::from_utf8(&digit).ok().and_then(|digit| Unsought::of(&[CAMP, kind.name(), "_", digit]));
            seek(thread, camp_take(kind, take), sound);
        }
    }
}

/// Looks for the files of one take.
fn seek(thread: &Thread, take: usize, sound: Option<Unsought>) {
    LOADED.with(thread, |takes| takes[take] = sound.map_or(Slot::Missing, Slot::Sought));
    if let Some(sound) = sound {
        sought_sound::look(thread, &sound, serial(take), mission_sounds_on_loaded_entry());
    }
}

/// A query of a take came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let QueryTag::Track(arrived) = tag else { return };
    let Some(take) = (0..TAKES).find(|&take| serial(take) == arrived) else { return };
    let next = LOADED.with(results.thread(), |takes| sought_sound::came(&results, tag, &mut takes[take]));
    sought_sound::follow(results.thread(), next, &TOLD, arrived, mission_sounds_on_loaded_entry());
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
    fn a_sound_that_the_server_ends_falls_silent_in_a_third_of_a_second() {
        for frame in [20, 25] {
            let mut ended = None;
            let playing = |now| if now < 6_000 { Some(BEGUN) } else { None };
            let quiets: Vec<(u32, u16)> = (BEGUN..)
                .step_by(frame)
                .map(|now| (now, quiet_of(BEGUN, &mut ended, playing(now), now)))
                .map_while(|(now, quiet)| quiet.map(|quiet| (now, quiet)))
                .collect();
            assert!(quiets.iter().all(|&(now, quiet)| (quiet == 0) == (now <= 6_000)), "{frame} ms: {quiets:?}");
            let last = quiets.last().map_or(0, |&(now, _)| now);
            assert!((6_300 - frame as u32..6_300).contains(&last), "{frame} ms: let go after {last}");
        }
    }

    /// One that the server began anew is not the one that was heard, and a clock that went back ends a fading one.
    #[test]
    fn a_voice_of_another_beginning_fades_and_stays_faded() {
        let mut ended = None;
        assert_eq!(quiet_of(BEGUN, &mut ended, Some(BEGUN + 500), 6_000), Some(0));
        assert!(quiet_of(BEGUN, &mut ended, Some(BEGUN), 6_100).is_some_and(|quiet| quiet > 0));
        assert_eq!(quiet_of(BEGUN, &mut ended, Some(BEGUN + 500), 5_900), None);
    }

    #[test]
    fn every_stroke_has_its_take_and_is_heard_once() {
        let all: Vec<u32> = (0..BELL.len() as u32).collect();
        for playback in [Playback::Match, Playback::Replay] {
            assert_eq!(plays(playback, (BEGUN - 100..BEGUN + 20_000).step_by(16)), all);
        }
    }

    #[test]
    fn every_take_of_the_pack_has_a_number_of_its_own() {
        let numbers: Vec<usize> =
            SoundKind::ALL.iter().flat_map(|&kind| (0..kind.takes()).map(move |take| camp_take(kind, take))).collect();
        assert_eq!(numbers, (OWN.len()..TAKES).collect::<Vec<usize>>());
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

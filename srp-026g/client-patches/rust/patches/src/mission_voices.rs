//! Patch 620: the recorded lines of a mission's men (docs/notes/client_patch.md). The rule's state, patch 600's
//! part of the world, says who says which take since when, so every game hears the same line from the same man.
//! It is heard from his head, goes where he goes, and is cut when he dies or says something else. The takes are
//! the content pack mission-voices': a game in Russian or Ukrainian has the Russian ones, every other the
//! English ones.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::fmt::Write;

use mission_rule::{LINES, Line, Speaker, TAKES, Take, Utterance, VoiceKind};

use crate::mission_rule::with_rule;
use crate::mission_sounds::Asset;
use crate::this_match::ThisMatch;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::language::current;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::sound::{Emitter, Voice};
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_voices_on_loaded_entry};

/// The voices of a language: its bandits, one of whom is each bandit's by his place, and its soldier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Set {
    folder: &'static str,
    bandits: u8,
}

const RUSSIAN: Set = Set { folder: "ru", bandits: 3 };
const ENGLISH: Set = Set { folder: "en", bandits: 1 };

/// The most voices a set has: its bandits and its soldier.
const VOICES: usize = 4;
const OF_A_VOICE: usize = VoiceKind::ALL.len() * TAKES as usize;
const FILES: usize = VOICES * OF_A_VOICE;

/// The head of a man who stands, above his feet, in metres.
const HEAD_M: f32 = 1.6;

fn set_of(language: &[u8]) -> Set {
    match language {
        b"russian" | b"ukrainian" => RUSSIAN,
        _ => ENGLISH,
    }
}

/// Which of the set's voices a man speaks in: the soldier's, or for a bandit one that goes with his place.
fn voice_of(set: Set, speaker: Speaker, place: u8) -> u8 {
    match speaker {
        Speaker::Bandit => place % set.bandits,
        Speaker::Soldier => set.bandits,
    }
}

fn file_of(set: Set, said: Utterance) -> usize {
    let voice = voice_of(set, said.speaker, said.place.get());
    usize::from(voice) * OF_A_VOICE + said.kind as usize * usize::from(TAKES) + usize::from(said.take.get())
}

/// A take's game path under sounds/single, a zero at its end.
struct Path {
    bytes: [u8; 64],
    len: usize,
}

impl Write for Path {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.len + text.len();
        // the last byte stays zero
        let room = self.bytes.get_mut(self.len..end).filter(|_| end < 64).ok_or(core::fmt::Error)?;
        room.copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

impl Path {
    fn of(set: Set, voice: u8, kind: VoiceKind, take: Take) -> Option<Path> {
        let mut path = Path { bytes: [0; 64], len: 0 };
        let folder = set.folder;
        write!(path, "vo/srp_mission/{folder}/").ok()?;
        if voice < set.bandits {
            write!(path, "bandit_{}", voice + 1).ok()?;
        } else {
            path.write_str("soldier").ok()?;
        }
        write!(path, "/{}_{}", kind.name(), take.get() + 1).ok()?;
        Some(path)
    }

    fn as_c_str(&self) -> Option<&CStr> {
        CStr::from_bytes_until_nul(&self.bytes).ok()
    }
}

/// The takes: asked for in the first mission, kept for the process.
static LOADED: Lock<[Asset<Emitter>; FILES]> = Lock::new([const { Asset::Unasked }; FILES]);

/// A line that is heard now.
struct Heard {
    said: Utterance,
    begun: u32,
    voice: Voice,
}

static PLAYING: Lock<[Option<Heard>; LINES as usize]> = Lock::new([const { None }; LINES as usize]);

/// When the latest line of each row that this game has begun was begun.
type Begun = [Option<u32>; LINES as usize];

static LAST: GameCell<ThisMatch<Begun>> = GameCell::new(ThisMatch::NONE);

/// Whether a line that the state has is one to begin now. The clock goes back when a match's world is sent anew,
/// so in a match only a later line is new; a recording that is wound back is heard again.
fn is_new(playback: Playback, last: Option<u32>, line: Line, now: u32) -> bool {
    line.begins_about(now)
        && last.is_none_or(|last| match playback {
            Playback::Match => line.begun > last,
            Playback::Replay => line.begun != last,
        })
}

/// Every frame after the simulation's move: the lines that begin are heard, those that go on go with their men,
/// and the others are cut.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let lines = world.newest_time().and_then(|now| {
        with_rule(thread, |rule, _| (now.0, core::array::from_fn::<_, { LINES as usize }, _>(|row| rule.line(row as u8))))
    });
    let Some((now, lines)) = lines else {
        PLAYING.with(thread, |playing| playing.iter_mut().for_each(|heard| *heard = None));
        return Flow::Continue;
    };
    let set = set_of(current(thread).as_bytes());
    ask(thread, set);
    let mut last = LAST.get(thread).of(thread).unwrap_or_default();
    PLAYING.with(thread, |playing| {
        for ((heard, line), last) in playing.iter_mut().zip(lines).zip(&mut last) {
            let head = line.filter(|line| line.goes_on(now)).and_then(|line| head_of(&world, line.said));
            let (Some(line), Some(head)) = (line, head) else {
                *heard = None;
                continue;
            };
            if is_new(world.playback(), *last, line, now) {
                *last = Some(line.begun);
                *heard = play(thread, &world, set, line, head);
            } else if let Some(going) = heard {
                if (going.said, going.begun) == (line.said, line.begun) {
                    going.voice.move_to(head);
                } else {
                    *heard = None;
                }
            }
        }
    });
    LAST.set(thread, ThisMatch::now(thread, last));
    Flow::Continue
}

/// Where his voice comes from; none for a man who is not in the world alive.
fn head_of(world: &GameWorld<'_>, said: Utterance) -> Option<WorldPoint> {
    let man = world.player(u32::from(said.place.get())).filter(|man| man.inserted() && man.alive())?;
    let [x, y, z] = man.feet();
    WorldPoint::parse([x, y + HEAD_M, z])
}

fn play(thread: &Thread, world: &GameWorld<'_>, set: Set, line: Line, head: WorldPoint) -> Option<Heard> {
    let Line { said, begun } = line;
    let voice = LOADED.with(thread, |takes| match &takes[file_of(set, said)] {
        Asset::Ready(sound) => world.play_moving_sound(thread, sound, head),
        Asset::Unasked | Asset::Asked | Asset::Missing => None,
    })?;
    Some(Heard { said, begun, voice })
}

fn serial(file: usize) -> Serial {
    (0..file).fold(Serial::FIRST, |serial, _| serial.next())
}

/// The takes of the game's language are asked for once.
fn ask(thread: &Thread, set: Set) {
    let unasked = LOADED.with(thread, |takes| {
        let unasked = matches!(takes[0], Asset::Unasked);
        if unasked {
            takes.iter_mut().for_each(|take| *take = Asset::Asked);
        }
        unasked
    });
    if !unasked {
        return;
    }
    for voice in 0..=set.bandits {
        for (kind, take) in VoiceKind::ALL.into_iter().flat_map(|kind| Take::all().map(move |take| (kind, take))) {
            let file = usize::from(voice) * OF_A_VOICE + kind as usize * usize::from(TAKES) + usize::from(take.get());
            if let Some(path) = Path::of(set, voice, kind, take).as_ref().and_then(Path::as_c_str) {
                resources::query_track(thread, path, serial(file), mission_voices_on_loaded_entry());
            }
        }
    }
}

/// A take's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Track(arrived, sound) = results.arrived(tag) else { return };
    let Some(file) = (0..FILES).find(|&file| serial(file) == arrived) else { return };
    if sound.is_none() {
        log::line(&[Text("mission voices: a take did not load, so that line is silent")]);
    }
    LOADED.with(results.thread(), |takes| takes[file] = sound.map_or(Asset::Missing, Asset::Ready));
}

#[cfg(test)]
mod tests {
    use mission_rule::Place;

    use super::*;

    fn said(speaker: Speaker, place: u8, kind: VoiceKind, take: u8) -> Utterance {
        let place = Place::new(place).expect("a place");
        Utterance { place, speaker, kind, take: Take::new(take).expect("a take") }
    }

    #[test]
    fn the_takes_of_a_line_are_its_languages_and_its_mans() {
        let path = |set, said: Utterance| {
            let path = Path::of(set, voice_of(set, said.speaker, said.place.get()), said.kind, said.take);
            path.expect("it fits").as_c_str().expect("it ends").to_bytes().to_vec()
        };
        let bandit = said(Speaker::Bandit, 7, VoiceKind::FightStart, 4);
        assert_eq!(path(RUSSIAN, bandit), b"vo/srp_mission/ru/bandit_2/fight_start_5");
        assert_eq!(path(ENGLISH, bandit), b"vo/srp_mission/en/bandit_1/fight_start_5");
        let soldier = said(Speaker::Soldier, 7, VoiceKind::Reload, 0);
        assert_eq!(path(set_of(b"ukrainian"), soldier), b"vo/srp_mission/ru/soldier/reload_1");
        assert_eq!(path(set_of(b"german"), soldier), b"vo/srp_mission/en/soldier/reload_1");
    }

    #[test]
    fn a_line_is_begun_once_and_again_only_in_a_recording_wound_back() {
        let line = Line { said: said(Speaker::Bandit, 2, VoiceKind::Calm, 0), begun: 5_000 };
        assert!(is_new(Playback::Match, None, line, 5_000) && is_new(Playback::Match, Some(4_000), line, 5_100));
        assert!(!is_new(Playback::Match, Some(5_000), line, 5_100) && !is_new(Playback::Match, Some(6_000), line, 5_100));
        assert!(is_new(Playback::Replay, Some(6_000), line, 5_100));
        assert!(!is_new(Playback::Match, None, line, 5_000 + mission_rule::LATE_MS));
    }
}

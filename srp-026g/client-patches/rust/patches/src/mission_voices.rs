//! Patch 620: the recorded lines of a mission's men (docs/notes/client_patch.md). The rule's state, patch 600's
//! part of the world, says who says which take since when, so every game hears the same line from the same man.
//! It is heard from his head, goes where he goes, and is cut when he dies or says something else. The takes are
//! the content pack mission-voices': a game in Russian or Ukrainian has the Russian ones, every other the
//! English ones.
//!
//! A line of text that somebody speaks (a talk's, the story's, the radio's) may have a recording too, in the
//! speaker's folder under vo/srp_test/. The match server names it beside the line's caption
//! (`V <place|->|<speaker>/<name>`, the panel's link, patch 601); it is asked for then and played once, from
//! the speaker's head, or in the player's own ear when it comes by radio. A game without the file shows the
//! caption alone.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::fmt::Write;

use mission_rule::{LINES, Line, Place, Speaker, TAKES, Take, Utterance, VoiceKind};

use crate::mission_rule::with_rule;
use crate::mission_sounds::Asset;
use crate::this_match::ThisMatch;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::language::current;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::sound::{Emitter, Voice};
use crate::vostok::world::{GameWorld, Playback};
use crate::vostok::{
    Context, Flow, GameCell, Lock, NoExit, Thread, mission_voices_on_loaded_entry, mission_voices_on_text_loaded_entry,
};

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

/// The folder of the recordings of text in the game's language.
fn text_folder(language: &[u8]) -> &'static str {
    match language {
        b"russian" => "ru",
        b"ukrainian" => "uk",
        _ => "en",
    }
}

/// The panel's line that names a recording of text.
const CUE: &str = "V ";

/// A recording of text to play, as the match server names it.
#[derive(Debug, PartialEq, Eq)]
struct Cue<'a> {
    /// The place of the speaker; none for one who comes by radio.
    from: Option<Place>,
    speaker: &'a str,
    name: &'a str,
}

impl<'a> Cue<'a> {
    /// What follows [`CUE`]; none for what names no file of ours.
    fn parse(rest: &'a str) -> Option<Cue<'a>> {
        let (from, file) = rest.split_once('|')?;
        let from = match from {
            "-" => None,
            place => Some(Place::new(place.parse().ok()?)?),
        };
        let (speaker, name) = file.split_once('/')?;
        let is_word = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        (is_word(speaker) && is_word(name)).then_some(Cue { from, speaker, name })
    }

    fn path(&self, folder: &str) -> Option<Path> {
        let mut path = Path { bytes: [0; 64], len: 0 };
        write!(path, "vo/srp_test/{}/{folder}/{}", self.speaker, self.name).ok()?;
        Some(path)
    }
}

/// The one line of text that is heard, or about to be: a later one takes its place.
enum Telling {
    Silent,
    /// Named by the server, to be asked for at the next frame.
    Named { path: Path, from: Option<Place> },
    Asked { serial: Serial, from: Option<Place> },
    Arrived { sound: Emitter, from: Option<Place> },
    Heard { _sound: Emitter, from: Option<Place>, voice: Voice },
}

static TELLING: Lock<Telling> = Lock::new(Telling::Silent);

/// The serial of the latest recording of text that was asked for.
static ASKED: GameCell<Option<Serial>> = GameCell::new(None);

/// A line of the match server's for the panel: whether it names a recording, which is then to be played.
pub fn cued(thread: &Thread, line: &str) -> bool {
    let Some(rest) = line.strip_prefix(CUE) else { return false };
    let folder = text_folder(current(thread).as_bytes());
    match Cue::parse(rest).and_then(|cue| Some((cue.path(folder)?, cue.from))) {
        Some((path, from)) => TELLING.with(thread, |telling| *telling = Telling::Named { path, from }),
        None => log::line(&[Text("mission voices: a line names no recording of ours")]),
    }
    true
}

/// Asks for what was named, plays what arrived, and keeps it with its speaker.
fn tells_text(thread: &Thread, world: &GameWorld<'_>) {
    // a line by radio is heard where the player himself is
    let own = || Place::new(world.network_client()?.local_place()?);
    let head = |from: Option<Place>| head_of(world, from.or_else(own)?);
    TELLING.with(thread, |telling| {
        *telling = match core::mem::replace(telling, Telling::Silent) {
            Telling::Named { path, from } => {
                let serial = ASKED.get(thread).map_or(Serial::FIRST, Serial::next);
                ASKED.set(thread, Some(serial));
                match path.as_c_str() {
                    Some(path) => {
                        resources::query_track(thread, path, serial, mission_voices_on_text_loaded_entry());
                        Telling::Asked { serial, from }
                    }
                    None => Telling::Silent,
                }
            }
            Telling::Arrived { sound, from } => {
                let voice = head(from).and_then(|head| world.play_moving_sound(thread, &sound, head));
                voice.map_or(Telling::Silent, |voice| Telling::Heard { _sound: sound, from, voice })
            }
            Telling::Heard { _sound, from, voice } => match head(from) {
                Some(head) => {
                    voice.move_to(head);
                    Telling::Heard { _sound, from, voice }
                }
                None => Telling::Silent,
            },
            waits @ (Telling::Silent | Telling::Asked { .. }) => waits,
        };
    });
}

/// A recording of text's query came back. None is the usual answer: most lines have no recording.
pub fn on_text_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Track(arrived, sound) = results.arrived(tag) else { return };
    TELLING.with(results.thread(), |telling| {
        if let Telling::Asked { serial, from } = *telling
            && serial == arrived
        {
            *telling = sound.map_or(Telling::Silent, |sound| Telling::Arrived { sound, from });
        }
    });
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
        TELLING.with(thread, |telling| *telling = Telling::Silent);
        return Flow::Continue;
    };
    tells_text(thread, &world);
    let set = set_of(current(thread).as_bytes());
    ask(thread, set);
    let mut last = LAST.get(thread).of(thread).unwrap_or_default();
    PLAYING.with(thread, |playing| {
        for ((heard, line), last) in playing.iter_mut().zip(lines).zip(&mut last) {
            let head = line.filter(|line| line.goes_on(now)).and_then(|line| head_of(&world, line.said.place));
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
fn head_of(world: &GameWorld<'_>, place: Place) -> Option<WorldPoint> {
    let man = world.player(srp_validate::Place::new(place.get())?).filter(|man| man.inserted() && man.alive())?;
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
    fn a_recording_of_text_is_one_of_ours_in_the_games_language() {
        let cue = Cue::parse("7|hawk/here_the_relay_goes_2b16b84d").expect("a cue");
        assert_eq!((cue.from, cue.speaker), (Place::new(7), "hawk"));
        let path = cue.path(text_folder(b"ukrainian")).expect("it fits");
        assert_eq!(path.as_c_str().expect("it ends").to_bytes(), b"vo/srp_test/hawk/uk/here_the_relay_goes_2b16b84d");
        assert_eq!(Cue::parse("-|radio/good_work_0").map(|cue| cue.from), Some(None));
        for other in ["20|hawk/a", "1|../x/a", "1|hawk/A", "1|hawk/", "hawk/a", "1|hawk"] {
            assert_eq!(Cue::parse(other), None, "{other}");
        }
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

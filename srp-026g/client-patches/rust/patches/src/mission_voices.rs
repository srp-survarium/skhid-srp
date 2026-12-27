//! Patch 625: the recorded lines of a mission's men (docs/notes/client_patch.md). The rule's state, patch 600's
//! part of the world, says who says which take since when, so every game hears the same line from the same man.
//! It is heard from his head, goes where he goes, and is cut when he dies or says something else. The takes are
//! the content pack mission-voices': a game in Russian has the Russian ones, every other the English ones. A man's
//! own noise (a cough, the bolt of his rifle) is said as a line is and heard as one, in every language the same
//! take of patch 614's.
//!
//! A line of text that somebody speaks (a talk's, the story's, the radio's) may have a recording too, in the
//! speaker's folder under vo/srp_test/. The match server names it beside the line's caption
//! (`V <place|->|<speaker>/<name>`, the panel's link, patch 601); it is asked for then and played once, from
//! the speaker's head, or in the player's own ear when it comes by radio. When a non-English recording of text is
//! missing, the English one is looked for before staying silent. A game without the file shows the caption alone. No take and no recording is asked for as a sound before its files are found (`sought_sound`): a
//! game without one of them is silent there.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::fmt::Write;
use core::sync::atomic::AtomicBool;

use mission_rule::{Heard as OfMan, LINES, Line, Place, Speaker, TAKES, Take, Utterance, VoiceKind};
use srp_validate::recording::{Next, Slot, Unsought};

use crate::mission_rule::with_rule;
use crate::mission_sounds;
use crate::sought_sound::{self, SoughtSound};
use crate::this_match::ThisMatch;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::language::current;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{QueryResults, QueryTag, Serial};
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
        b"russian" => RUSSIAN,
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

/// The number among the takes of the man at `place` saying this take of this kind.
fn file_of(set: Set, place: Place, speaker: Speaker, kind: VoiceKind, take: Take) -> usize {
    let voice = voice_of(set, speaker, place.get());
    usize::from(voice) * OF_A_VOICE + kind as usize * usize::from(TAKES) + usize::from(take.get())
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

/// The takes: looked for in the first mission, kept for the process.
static LOADED: Lock<[SoughtSound; FILES]> = Lock::new([const { Slot::Unasked }; FILES]);
/// Set once a take, or a recording of text, was said to be missing.
static TAKE_TOLD: AtomicBool = AtomicBool::new(false);
static TEXT_TOLD: AtomicBool = AtomicBool::new(false);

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

    fn recording(&self, folder: &str) -> Option<Unsought> {
        Unsought::of(&["vo/srp_test/", self.speaker, "/", folder, "/", self.name])
    }

    fn recordings(&self, language: &[u8]) -> Option<(Unsought, Option<Unsought>)> {
        let folder = text_folder(language);
        let primary = self.recording(folder)?;
        let fallback = (folder != "en").then(|| self.recording("en")).flatten();
        Some((primary, fallback))
    }
}

/// The one line of text that is heard, or about to be: a later one takes its place.
enum Telling {
    Silent,
    /// Named by the server, to be looked for at the next frame.
    Named { recording: Unsought, fallback: Option<Unsought>, from: Option<Place> },
    /// Looked for, then asked for; most lines have no recording.
    Coming { serial: Serial, sound: SoughtSound, fallback: Option<Unsought>, from: Option<Place> },
    Heard { _sound: Emitter, from: Option<Place>, voice: Voice },
}

static TELLING: Lock<Telling> = Lock::new(Telling::Silent);

/// The serial of the latest query of a recording of text.
static ASKED: GameCell<Option<Serial>> = GameCell::new(None);

/// A line of the match server's for the panel: whether it names a recording, which is then to be played.
pub fn cued(thread: &Thread, line: &str) -> bool {
    let Some(rest) = line.strip_prefix(CUE) else { return false };
    let language = current(thread);
    match Cue::parse(rest).and_then(|cue| {
        let (recording, fallback) = cue.recordings(language.as_bytes())?;
        Some((recording, fallback, cue.from))
    }) {
        Some((recording, fallback, from)) => {
            drop(TELLING.replace(thread, Telling::Named { recording, fallback, from }))
        }
        None => log::line(&[Text("mission voices: a line names no recording of ours")]),
    }
    true
}

fn next_serial(thread: &Thread) -> Serial {
    let serial = ASKED.get(thread).map_or(Serial::FIRST, Serial::next);
    ASKED.set(thread, Some(serial));
    serial
}

/// What is to be done now about the line of text, with its lock free.
enum Step {
    Look(Unsought, Serial),
    Tell(Telling),
}

/// Looks for what was named, plays what arrived, and keeps it with its speaker.
fn tells_text(thread: &Thread, world: &GameWorld<'_>) {
    let step = TELLING.with(thread, |telling| match telling {
        &mut Telling::Named { recording, fallback, from } => {
            let serial = next_serial(thread);
            // waited for before it is looked for: the answer may come in the same call
            *telling = Telling::Coming { serial, sound: Slot::Sought(recording), fallback, from };
            Some(Step::Look(recording, serial))
        }
        Telling::Coming { sound: Slot::Missing, fallback: Some(recording), from, .. } => {
            let (recording, from) = (*recording, *from);
            let serial = next_serial(thread);
            *telling = Telling::Coming { serial, sound: Slot::Sought(recording), fallback: None, from };
            Some(Step::Look(recording, serial))
        }
        Telling::Coming { sound: Slot::Ready(_) | Slot::Missing, .. } | Telling::Heard { .. } => {
            Some(Step::Tell(core::mem::replace(telling, Telling::Silent)))
        }
        Telling::Silent | Telling::Coming { .. } => None,
    });
    match step {
        Some(Step::Look(recording, serial)) => {
            sought_sound::look(thread, &recording, serial, mission_voices_on_text_loaded_entry());
        }
        Some(Step::Tell(telling)) => {
            let told = told_on(thread, world, telling);
            // a line that was named meanwhile takes its place
            let late = TELLING.with(thread, |telling| match telling {
                Telling::Silent => {
                    *telling = told;
                    None
                }
                _ => Some(told),
            });
            drop(late);
        }
        None => {}
    }
}

/// A line that has arrived begins, and one that is heard goes with its speaker: what it is from now on. It calls
/// the game.
fn told_on(thread: &Thread, world: &GameWorld<'_>, telling: Telling) -> Telling {
    // a line by radio is heard where the player himself is
    let own = || Place::new(world.network_client()?.local_place()?);
    let head = |from: Option<Place>| head_of(world, from.or_else(own)?);
    match telling {
        Telling::Coming { sound: Slot::Ready(sound), from, .. } => {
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
        Telling::Silent | Telling::Named { .. } | Telling::Coming { .. } => Telling::Silent,
    }
}

/// A query of a recording of text came back: the look for its files, or the sound.
pub fn on_text_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let QueryTag::Track(arrived) = tag else { return };
    let next = TELLING.with(results.thread(), |telling| match telling {
        Telling::Coming { serial, sound, fallback, .. } if *serial == arrived => {
            let next = sought_sound::came(&results, tag, sound);
            if matches!(next, Next::Missing(_)) && fallback.is_some() { Next::Nothing } else { next }
        }
        _ => Next::Nothing,
    });
    sought_sound::follow(results.thread(), next, &TEXT_TOLD, arrived, mission_voices_on_text_loaded_entry());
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
        drop(PLAYING.replace(thread, [const { None }; LINES as usize]));
        drop(TELLING.replace(thread, Telling::Silent));
        crate::face_speech::publish_proxies(&[0u32; crate::vostok::PLACES as usize]);
        return Flow::Continue;
    };
    tells_text(thread, &world);
    let set = set_of(current(thread).as_bytes());
    ask(thread, set);
    let mut last = LAST.get(thread).of(thread).unwrap_or_default();
    // the voices are out of their lock while the game is called: to play, to move, and to let go
    let mut playing = PLAYING.replace(thread, [const { None }; LINES as usize]);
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
    drop(PLAYING.replace(thread, playing));
    LAST.set(thread, ThisMatch::now(thread, last));
    let mut proxies = [0u32; crate::vostok::PLACES as usize];
    TELLING.with(thread, |telling| {
        if let Telling::Heard { from: Some(place), voice, .. } = telling {
            if let Some(slot) = proxies.get_mut(usize::from(place.get())) {
                *slot = voice.proxy().address();
            }
        }
    });
    PLAYING.with(thread, |list| {
        for heard in list.iter().flatten() {
            if matches!(heard.said.heard, OfMan::Line { .. }) {
                if let Some(slot) = proxies.get_mut(usize::from(heard.said.place.get())) {
                    *slot = heard.voice.proxy().address();
                }
            }
        }
    });
    crate::face_speech::publish_proxies(&proxies);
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
    let voice = match said.heard {
        OfMan::Line { speaker, kind, take } => {
            let file = file_of(set, said.place, speaker, kind, take);
            let sound = LOADED.with(thread, |takes| match &takes[file] {
                Slot::Ready(sound) => Some(sound.clone()),
                Slot::Unasked | Slot::Sought(_) | Slot::Asked(_) | Slot::Missing => None,
            })?;
            world.play_moving_sound(thread, &sound, head)
        }
        OfMan::Noise(kind) => mission_sounds::noise(thread, world, kind, said.place.get(), begun, head),
    }?;
    Some(Heard { said, begun, voice })
}

fn serial(file: usize) -> Serial {
    (0..file).fold(Serial::FIRST, |serial, _| serial.next())
}

/// The takes of the game's language are looked for once, and asked for once they are found.
fn ask(thread: &Thread, set: Set) {
    let unasked = LOADED.with(thread, |takes| matches!(takes[0], Slot::Unasked));
    if !unasked {
        return;
    }
    for voice in 0..=set.bandits {
        for (kind, take) in VoiceKind::ALL.into_iter().flat_map(|kind| Take::all().map(move |take| (kind, take))) {
            let file = usize::from(voice) * OF_A_VOICE + kind as usize * usize::from(TAKES) + usize::from(take.get());
            let path = Path::of(set, voice, kind, take);
            let sound = path.as_ref().and_then(Path::as_c_str).and_then(|path| Unsought::of(&[path.to_str().ok()?]));
            LOADED.with(thread, |takes| takes[file] = sound.map_or(Slot::Missing, Slot::Sought));
            if let Some(sound) = sound {
                sought_sound::look(thread, &sound, serial(file), mission_voices_on_loaded_entry());
            }
        }
    }
}

/// A query of a take came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let QueryTag::Track(arrived) = tag else { return };
    let Some(file) = (0..FILES).find(|&file| serial(file) == arrived) else { return };
    let next = LOADED.with(results.thread(), |takes| sought_sound::came(&results, tag, &mut takes[file]));
    sought_sound::follow(results.thread(), next, &TAKE_TOLD, arrived, mission_voices_on_loaded_entry());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(speaker: Speaker, place: u8, kind: VoiceKind, take: u8) -> Utterance {
        let place = Place::new(place).expect("a place");
        let take = Take::new(take).expect("a take");
        Utterance { place, heard: OfMan::Line { speaker, kind, take } }
    }

    #[test]
    fn the_takes_of_a_line_are_its_languages_and_its_mans() {
        let path = |set, said: Utterance| {
            let OfMan::Line { speaker, kind, take } = said.heard else { panic!("a line") };
            let path = Path::of(set, voice_of(set, speaker, said.place.get()), kind, take);
            path.expect("it fits").as_c_str().expect("it ends").to_bytes().to_vec()
        };
        let bandit = said(Speaker::Bandit, 7, VoiceKind::FightStart, 4);
        assert_eq!(path(RUSSIAN, bandit), b"vo/srp_mission/ru/bandit_2/fight_start_5");
        assert_eq!(path(ENGLISH, bandit), b"vo/srp_mission/en/bandit_1/fight_start_5");
        let soldier = said(Speaker::Soldier, 7, VoiceKind::Reload, 0);
        assert_eq!(path(set_of(b"russian"), soldier), b"vo/srp_mission/ru/soldier/reload_1");
        assert_eq!(path(set_of(b"ukrainian"), soldier), b"vo/srp_mission/en/soldier/reload_1");
        assert_eq!(path(set_of(b"german"), soldier), b"vo/srp_mission/en/soldier/reload_1");
    }

    #[test]
    fn a_recording_of_text_is_one_of_ours_in_the_games_language() {
        let cue = Cue::parse("7|hawk/here_the_relay_goes_2b16b84d").expect("a cue");
        assert_eq!((cue.from, cue.speaker), (Place::new(7), "hawk"));
        let (uk, uk_fb) = cue.recordings(b"ukrainian").expect("they fit");
        assert_eq!(
            uk.files().expect("they fit").paths()[1].to_bytes(),
            b"resources/sounds/single/vo/srp_test/hawk/uk/here_the_relay_goes_2b16b84d.high.rms"
        );
        assert_eq!(
            uk_fb.expect("en fallback").files().expect("they fit").paths()[1].to_bytes(),
            b"resources/sounds/single/vo/srp_test/hawk/en/here_the_relay_goes_2b16b84d.high.rms"
        );
        let (ru, ru_fb) = cue.recordings(b"russian").expect("they fit");
        assert_eq!(
            ru.files().expect("they fit").paths()[1].to_bytes(),
            b"resources/sounds/single/vo/srp_test/hawk/ru/here_the_relay_goes_2b16b84d.high.rms"
        );
        assert_eq!(
            ru_fb.expect("en fallback").files().expect("they fit").paths()[1].to_bytes(),
            b"resources/sounds/single/vo/srp_test/hawk/en/here_the_relay_goes_2b16b84d.high.rms"
        );
        let (en, en_fb) = cue.recordings(b"english").expect("it fits");
        assert_eq!(
            en.files().expect("they fit").paths()[1].to_bytes(),
            b"resources/sounds/single/vo/srp_test/hawk/en/here_the_relay_goes_2b16b84d.high.rms"
        );
        assert!(en_fb.is_none());
        let (de, de_fb) = cue.recordings(b"german").expect("it fits");
        assert_eq!(
            de.files().expect("they fit").paths()[1].to_bytes(),
            b"resources/sounds/single/vo/srp_test/hawk/en/here_the_relay_goes_2b16b84d.high.rms"
        );
        assert!(de_fb.is_none());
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

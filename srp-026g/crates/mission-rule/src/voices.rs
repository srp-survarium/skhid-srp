//! The recorded lines that a mission's men speak, and the noises that they make. The server says who says which take of which kind, and the
//! state keeps it with the time it began, so every game hears the same line from the same man, and his mouth
//! can follow it. The takes themselves are the content's: here stand their kinds and how long each lasts.

use crate::sounds::SoundKind;
use crate::state::State;
use match_place::Place;

/// How many lines can be heard at once: one a group.
pub const LINES: u8 = 8;

/// The takes of each kind that each speaker has.
pub const TAKES: u8 = 5;

/// By so much a game may begin a line late: a few ticks of a game that hangs, and too little to be heard as late.
pub const LATE_MS: u32 = 250;

/// Whose voice a line is in: each has recordings of his own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Speaker {
    Bandit,
    Soldier,
}

/// What a line is about. The number of each is its bits in a command and is never given to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VoiceKind {
    /// He has heard or seen something.
    Suspicion,
    /// He looks for the one he lost.
    Search,
    /// Nothing after all.
    Calm,
    /// The fight begins.
    FightStart,
    /// A shout in the fight.
    Fight,
    Reload,
    Grenade,
    ManDown,
}

impl VoiceKind {
    pub const ALL: [VoiceKind; 8] = [
        VoiceKind::Suspicion,
        VoiceKind::Search,
        VoiceKind::Calm,
        VoiceKind::FightStart,
        VoiceKind::Fight,
        VoiceKind::Reload,
        VoiceKind::Grenade,
        VoiceKind::ManDown,
    ];

    /// Its name in the table of short lines and in the files of its takes.
    pub const fn name(self) -> &'static str {
        match self {
            VoiceKind::Suspicion => "suspicion",
            VoiceKind::Search => "enemy_search",
            VoiceKind::Calm => "calm",
            VoiceKind::FightStart => "fight_start",
            VoiceKind::Fight => "fight",
            VoiceKind::Reload => "reload",
            VoiceKind::Grenade => "grenade",
            VoiceKind::ManDown => "man_down",
        }
    }

    pub fn named(name: &str) -> Option<VoiceKind> {
        VoiceKind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// How long this take of it lasts at most, whoever speaks and in whichever language, in ms.
    pub const fn length_ms(self, take: Take) -> u32 {
        let takes: [u32; TAKES as usize] = match self {
            VoiceKind::Suspicion => [1700, 2000, 1500, 1500, 1900],
            VoiceKind::Search => [2400, 3300, 4300, 3600, 3300],
            VoiceKind::Calm => [2200, 2300, 2000, 1500, 1800],
            VoiceKind::FightStart => [1800, 2500, 1900, 2100, 2200],
            VoiceKind::Fight => [2300, 2900, 2600, 2000, 2400],
            VoiceKind::Reload => [1800, 2800, 2000, 1900, 1800],
            VoiceKind::Grenade => [1400, 2300, 1700, 1600, 1700],
            VoiceKind::ManDown => [2200, 1700, 3100, 1700, 2800],
        };
        takes[take.0 as usize]
    }
}

/// One of a kind's takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Take(u8);

impl Take {
    pub const fn new(take: u8) -> Option<Take> {
        if take < TAKES { Some(Take(take)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    /// Each of them.
    pub fn all() -> impl Iterator<Item = Take> {
        (0..TAKES).map(Take)
    }
}

/// What is heard of a man.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// A recorded line: in whose voice, about what, and which take.
    Line { speaker: Speaker, kind: VoiceKind, take: Take },
    /// A sound that he makes himself, a cough say ([`SoundKind::is_of_a_man`]). Each game picks its take.
    Noise(SoundKind),
}

/// A line or a noise: who is heard, and what of him.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utterance {
    pub place: Place,
    pub heard: Heard,
}

impl Utterance {
    /// How long it lasts at most: no game hears it longer.
    pub const fn length_ms(self) -> u32 {
        match self.heard {
            Heard::Line { kind, take, .. } => kind.length_ms(take),
            Heard::Noise(kind) => kind.strokes().0,
        }
    }
}

/// A line that has begun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub said: Utterance,
    /// The world's time.
    pub begun: u32,
}

impl Line {
    /// Whether it is still spoken at the world's time `now`.
    pub fn goes_on(self, now: u32) -> bool {
        now.checked_sub(self.begun).is_some_and(|since| since < self.said.length_ms())
    }

    /// Whether a game that first sees it at `now` still begins it.
    pub fn begins_about(self, now: u32) -> bool {
        now.checked_sub(self.begun).is_some_and(|since| since < LATE_MS)
    }
}

impl State {
    /// The line in this row, if the server has said one there and its man has lived on.
    pub fn line(&self, row: u8) -> Option<Line> {
        self.lines.get(usize::from(row)).copied().flatten()
    }

    /// The man says it now. It takes the place of what he said before, else a free row, else the oldest.
    pub(crate) fn speak(&mut self, said: Utterance, now: u32) {
        let his = |line: &Option<Line>| line.is_some_and(|line| line.said.place == said.place);
        let free = |line: &Option<Line>| line.is_none_or(|line| !line.goes_on(now));
        let oldest = || (0..self.lines.len()).min_by_key(|&row| self.lines[row].map_or(0, |line| line.begun));
        let row = self.lines.iter().position(his).or_else(|| self.lines.iter().position(free)).or_else(oldest);
        if let Some(row) = row {
            self.lines[row] = Some(Line { said, begun: now });
        }
    }

    /// Nothing more is heard of the man at `place`: a dead man's line is cut.
    pub(crate) fn falls_silent(&mut self, place: Place) {
        self.lines.iter_mut().filter(|line| line.is_some_and(|line| line.said.place == place)).for_each(|line| *line = None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Layout;

    fn says(place: u8, take: u8) -> Utterance {
        let place = Place::new(place).expect("a place");
        line(place, Speaker::Bandit, VoiceKind::Calm, take)
    }

    fn line(place: Place, speaker: Speaker, kind: VoiceKind, take: u8) -> Utterance {
        Utterance { place, heard: Heard::Line { speaker, kind, take: Take(take) } }
    }

    #[test]
    fn a_man_has_one_line_and_the_oldest_row_is_taken_when_all_speak() {
        let mut state = State::EMPTY;
        (0..LINES).for_each(|man| state.speak(says(man, 0), 100 + u32::from(man)));
        state.speak(says(3, 1), 200);
        assert_eq!(state.line(3), Some(Line { said: says(3, 1), begun: 200 }));
        state.speak(says(LINES, 2), 300);
        assert_eq!(state.line(0), Some(Line { said: says(LINES, 2), begun: 300 }));
    }

    #[test]
    fn the_lines_are_carried_by_the_bytes_of_a_world() {
        let mut state = State::EMPTY;
        state.speak(says(0, 0), 100);
        state.speak(line(says(19, 0).place, Speaker::Soldier, VoiceKind::ManDown, TAKES - 1), u32::MAX);
        state.speak(Utterance { heard: Heard::Noise(SoundKind::Cough), ..says(7, 0) }, 200);
        let bytes = state.encode();
        assert_eq!(State::decode(Layout::NOW, &bytes), Some(state));
        let mut torn = State::EMPTY.encode();
        torn[State::BYTES - crate::wire::AFTER_THE_LINES - 1] = 1;
        assert_eq!(State::decode(Layout::NOW, &torn), None);
    }

    #[test]
    fn a_dead_mans_line_is_cut() {
        let mut state = State::EMPTY;
        state.speak(says(2, 0), 100);
        state.speak(says(3, 0), 100);
        state.falls_silent(says(2, 0).place);
        assert_eq!((state.line(0), state.line(1).is_some()), (None, true));
    }

    #[test]
    fn a_line_is_over_after_its_take_and_is_not_begun_late() {
        let line = Line { said: says(0, 0), begun: 1_000 };
        assert!(line.goes_on(1_000 + line.said.length_ms() - 1) && !line.goes_on(1_000 + line.said.length_ms()));
        assert!(line.begins_about(1_000 + LATE_MS - 1) && !line.begins_about(1_000 + LATE_MS) && !line.begins_about(999));
    }

    #[test]
    fn a_noise_is_sent_as_itself_and_lasts_its_longest_take() {
        for &kind in SoundKind::ALL.iter().filter(|kind| kind.is_of_a_man()) {
            let noise = Utterance { heard: Heard::Noise(kind), ..says(19, 0) };
            assert_eq!(Utterance::of(noise.bits()), Some(noise));
            assert_eq!(noise.length_ms(), kind.strokes().0);
        }
        // the bits of a noise that no man makes are none
        let bell = says(0, 0).bits() & 0x1F | u16::from(SoundKind::Bell.number()) << 5 | 7 << 9;
        assert_eq!(Utterance::of(bell), None);
    }

    #[test]
    fn every_kind_is_found_by_its_name() {
        for kind in VoiceKind::ALL {
            assert_eq!(VoiceKind::named(kind.name()), Some(kind));
        }
        assert_eq!(VoiceKind::named("chatter"), None);
    }
}

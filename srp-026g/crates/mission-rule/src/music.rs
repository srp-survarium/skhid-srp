//! The music that the server lets every game hear: one track at a time, or none. The state keeps the latest
//! command and since when it stands; how loud the track is at a time, and where in it a game that joins has to
//! begin, follow from the world's time.

use crate::state::State;

/// A theme of the game, or a track of the missions' own pack. The number of each is its byte in the world and is never given to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Track(u8);

impl Track {
    /// The login screen's and the lobby's themes, then those of the nine levels, then 0.69d's three PvE tracks
    /// (the content pack `mission-music`), by the names an author writes.
    const NAMES: [&str; 14] = [
        "theme_main",
        "theme_lobby",
        "theme_level_01",
        "theme_level_02",
        "theme_level_03",
        "theme_level_04",
        "theme_level_05",
        "theme_level_06",
        "theme_level_07",
        "theme_level_08",
        "theme_level_09",
        "theme_pve_outdoor",
        "theme_pve_laboratory",
        "theme_pve_battle",
    ];

    pub const COUNT: usize = Self::NAMES.len();

    pub fn named(name: &str) -> Option<Track> {
        Self::NAMES.iter().position(|known| *known == name).map(|place| Track(place as u8))
    }

    pub const fn of(number: u8) -> Option<Track> {
        if (number as usize) < Self::COUNT { Some(Track(number)) } else { None }
    }

    pub const fn number(self) -> u8 {
        self.0
    }
}

/// How long the track takes to come up or to fall silent, in tenths of a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fading(u8);

impl Fading {
    pub const fn tenths(tenths: u8) -> Fading {
        Fading(tenths)
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn ms(self) -> u32 {
        self.0 as u32 * 100
    }
}

/// What the server last said of the music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    /// None: silence, reached from the track that played.
    pub track: Option<Track>,
    pub fading: Fading,
}

impl State {
    /// The music's latest cue and since when it stands; none if the server has said nothing of it.
    pub fn music(&self) -> Option<(Cue, u32)> {
        self.music
    }

    /// The track that already plays goes on from where it is: it is not begun again.
    pub(crate) fn cue_music(&mut self, cue: Cue, now: u32) {
        if self.music.is_none_or(|(before, _)| before.track != cue.track) {
            self.music = Some((cue, now));
        }
    }

    pub(crate) fn has_music(&self, cue: Cue) -> bool {
        self.music.map_or(cue.track.is_none(), |(at, _)| at.track == cue.track)
    }
}

#[cfg(test)]
mod tests {
    use match_place::Place;

    use super::*;
    use crate::{Command, Layout, PointRow, Tables};

    const THEME: Cue = Cue { track: Some(Track(2)), fading: Fading(20) };
    const SILENCE: Cue = Cue { track: None, fading: Fading(5) };

    #[test]
    fn an_author_names_each_theme_by_a_number_of_its_own() {
        for number in 0..Track::COUNT as u8 {
            let track = Track::of(number).unwrap();
            assert_eq!(Track::named(Track::NAMES[usize::from(number)]), Some(track));
            assert_eq!(track.number(), number);
        }
        assert_eq!(Track::of(Track::COUNT as u8), None);
        assert_eq!(Track::named("theme_of_no_game"), None);
    }

    #[test]
    fn a_track_that_plays_is_not_begun_again_and_silence_is_told_from_when_it_is_said() {
        let mut state = State::EMPTY;
        assert!(state.has_music(SILENCE) && !state.has_music(THEME));
        state.cue_music(THEME, 1_000);
        state.cue_music(THEME, 9_000);
        assert_eq!(state.music(), Some((THEME, 1_000)));
        state.cue_music(SILENCE, 12_000);
        assert_eq!(state.music(), Some((SILENCE, 12_000)));
    }

    #[test]
    fn a_command_of_the_music_reaches_every_game_and_its_world_keeps_it_until_the_run_begins_anew() {
        let tables = Tables::of(Default::default(), &[Default::default()], &[Default::default()], &[]).unwrap();
        let mut state = State::EMPTY;
        let send = |state: &mut State, at, command: Command| {
            for value in command.values() {
                state.step(&tables, at, Place::new(0).unwrap(), value);
            }
        };
        let theme = Command::Music(THEME);
        send(&mut state, 1_000, theme);
        assert_eq!(state.music(), Some((THEME, 1_000)));
        assert!(state.has(theme) && !state.has(Command::Music(SILENCE)));
        assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
        send(&mut state, 2_000, Command::Restart { nth: 1, from: PointRow::FIRST });
        assert_eq!(state.music(), None);
    }
}

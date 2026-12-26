//! The squad's night vision as the server commands it: it has none, or it has it, put on for each player as it
//! reaches him or left for him to put on; and who has his goggles down, which each game says of its own player
//! (`night_vision::Goggles`) and whoever watches him reads. The state keeps the latest of both.

use match_place::Place;
use night_vision::Issue;

use crate::command::Command;
use crate::places::Places;
use crate::state::State;
use crate::tables::Tables;

/// As one number: the command's data and the world's byte.
pub(crate) const fn issue_bits(issue: Option<Issue>) -> u8 {
    match issue {
        None => 0,
        Some(Issue { put_on: false }) => 1,
        Some(Issue { put_on: true }) => 2,
    }
}

/// None for a number that says nothing.
pub(crate) const fn issue_of(bits: u8) -> Option<Option<Issue>> {
    match bits {
        0 => Some(None),
        1 => Some(Some(Issue { put_on: false })),
        2 => Some(Some(Issue { put_on: true })),
        _ => None,
    }
}

impl State {
    /// The night vision that the squad has; none: it has none.
    pub fn night_vision(&self) -> Option<Issue> {
        self.night_vision
    }

    /// Whether the player at `place` has his goggles down.
    pub fn goggles_down(&self, place: Place) -> bool {
        self.goggles_down.contains(place)
    }

    /// Whether the man at `place` wears the goggles' bag on his back.
    pub fn wears_bag(&self, place: Place) -> bool {
        self.bags_on.contains(place)
    }

    /// The squad's night vision is this from now on. One taken away is over nobody's eyes.
    pub(crate) fn give_night_vision(&mut self, issue: Option<Issue>) {
        self.night_vision = issue;
        if issue.is_none() {
            self.goggles_down = Places::NONE;
        }
    }
}

/// How a man's goggles are on his head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnHead {
    /// Pushed up on the brow.
    Up,
    /// Down over the eyes.
    Down,
}

impl State {
    /// How the man at `place` has goggles on his head at `now`; none: he has none there. A player has a pair while the
    /// squad has night vision, a man of the mission's while a bit says that they are over his eyes or pushed up. Whoever holds a
    /// pair in his hand has none on his head.
    pub fn goggles_on_head(&self, tables: &Tables, place: Place, now: u32) -> Option<OnHead> {
        let playing = self.job(tables, place, now).or_else(|| self.motion(tables, place, now, 0));
        if playing.and_then(|playing| playing.thing).is_some_and(|(thing, _)| thing.is_goggles()) {
            return None;
        }
        // who is pushed up wears them there, whatever else is said of him: a change of it is one command
        if self.goggles_up.contains(place) {
            return Some(OnHead::Up);
        }
        if self.goggles_down(place) {
            return Some(OnHead::Down);
        }
        (self.night_vision.is_some() && !tables.bodies().contains(place)).then_some(OnHead::Up)
    }
}

/// So far apart the server's commands of whose goggles are down are at least: each takes ticks of its lane, which
/// other commands wait for, and a player may press his key as often as he likes.
pub const GOGGLES_GAP_MS: u32 = 250;

/// What the server holds of whose goggles are down: what each player's game last said, and what the games were last
/// commanded.
#[derive(Clone, Copy, Debug, Default)]
pub struct GogglesBook {
    /// The players, as their games say.
    down: Places,
    /// The places of the mission's men who wear goggles, which the story says and no game.
    men: Places,
    /// Those of them who have theirs pushed up, and what the games were last commanded of that.
    up: Places,
    commanded_up: Places,
    commanded: Places,
    commanded_at: Option<u32>,
}

impl GogglesBook {
    /// The game of the player at `place` says where his are. `given`: the mission has given night vision; one who
    /// claims goggles without that is not believed.
    pub fn hears(&mut self, given: bool, place: Place, down: bool) {
        if given && down {
            self.down.put(place);
        } else {
            self.down.remove(place);
        }
    }

    /// Only those for whom `is_in` are still in the match: who left has nothing over his eyes.
    pub fn keeps(&mut self, is_in: impl Fn(Place) -> bool) {
        for place in (0..match_place::PLACES).filter_map(Place::new) {
            if !is_in(place) {
                self.down.remove(place);
            }
        }
    }

    /// The mission's men at these places wear goggles, and those at `up` have them pushed up on the brow.
    pub fn wear(&mut self, men: Places, up: Places) {
        (self.men, self.up) = (men, up.and(men));
    }

    /// The squad's night vision is taken away: the games take the goggles off every place's eyes, so what the men
    /// still wear is to be commanded again.
    pub fn taken_away(&mut self) {
        self.down = Places::NONE;
        self.commanded = Places::NONE;
    }

    /// What the games are to be commanded at `now`, the match's time.
    pub fn command(&mut self, now: u32) -> Option<Command> {
        let waits = self.commanded_at.is_some_and(|at| now.wrapping_sub(at) < GOGGLES_GAP_MS);
        if waits {
            return None;
        }
        // Who is pushed up first: it counts over the other, so that no pair is down on the way to it.
        if self.up != self.commanded_up {
            (self.commanded_up, self.commanded_at) = (self.up, Some(now));
            return Some(Command::GogglesUp(self.up));
        }
        let worn = self.down.and(self.men);
        if worn == self.commanded {
            return None;
        }
        (self.commanded, self.commanded_at) = (worn, Some(now));
        Some(Command::GogglesDown(worn))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Comes, Layout, Life, PointRow};

    fn send(state: &mut State, at: u32, command: Command) {
        let tables = Tables::of(Default::default(), &[Default::default()], &[Default::default()], &[]).unwrap();
        for value in command.values() {
            state.step(&tables, at, Place::new(0).unwrap(), value);
        }
    }

    fn tables() -> Tables {
        Tables::of(Default::default(), &[Default::default()], &[Default::default()], &[]).unwrap()
    }

    fn down(places: &[u8]) -> Command {
        Command::GogglesDown(places.iter().map(|&place| Place::new(place).unwrap()).collect())
    }

    fn who_is_down(state: &State) -> std::vec::Vec<u8> {
        (0..match_place::PLACES).filter(|&place| state.goggles_down(Place::new(place).unwrap())).collect()
    }

    fn given() -> State {
        let mut state = State::EMPTY;
        send(&mut state, 1_000, Command::NightVision(Some(Issue { put_on: false })));
        state
    }

    #[test]
    fn each_player_has_a_bit_of_his_own_and_every_world_keeps_them() {
        let mut state = given();
        for places in [&[0][..], &[0, 19], &[7], &[]] {
            send(&mut state, 2_000, down(places));
            assert_eq!(who_is_down(&state), places);
            assert!(state.has(down(places)));
            assert!(!state.has(down(&[3])));
            assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
        }
    }

    #[test]
    fn a_new_life_leaves_his_bit_as_it_was() {
        let mut state = given();
        send(&mut state, 2_000, down(&[0, 2]));
        let spawn = Command::Spawn { place: Place::new(2).unwrap(), life: Life::of(0), comes: Comes::New };
        send(&mut state, 3_000, spawn);
        assert_eq!(who_is_down(&state), [0, 2]);
    }

    #[test]
    fn night_vision_taken_away_is_over_nobodys_eyes() {
        let mut state = given();
        send(&mut state, 2_000, down(&[1, 4]));
        send(&mut state, 3_000, Command::NightVision(Some(Issue { put_on: true })));
        assert_eq!(who_is_down(&state), [1, 4]);
        send(&mut state, 4_000, Command::NightVision(None));
        assert_eq!(who_is_down(&state), [0u8; 0]);
    }

    #[test]
    fn a_restart_leaves_nobodys_goggles_down() {
        let mut state = given();
        send(&mut state, 2_000, down(&[0, 5]));
        send(&mut state, 3_000, Command::Restart { nth: 1, from: PointRow::FIRST });
        assert_eq!(who_is_down(&state), [0u8; 0]);
    }

    #[test]
    fn what_is_given_reaches_every_game_and_its_world_keeps_it_until_the_run_begins_anew() {
        let mut state = State::EMPTY;
        for issue in [Some(Issue { put_on: true }), Some(Issue { put_on: false }), None] {
            let command = Command::NightVision(issue);
            send(&mut state, 1_000, command);
            assert_eq!(state.night_vision(), issue);
            assert!(state.has(command));
            assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
        }
        send(&mut state, 2_000, Command::NightVision(Some(Issue { put_on: true })));
        send(&mut state, 3_000, Command::Restart { nth: 1, from: PointRow::FIRST });
        assert_eq!(state.night_vision(), None);
    }

    #[test]
    fn a_bag_stays_on_its_back_in_every_world_through_a_new_life_and_until_the_run_begins_anew() {
        let worn = Command::BagsOn([Place::new(19).unwrap()].into_iter().collect());
        let (mut state, place) = (State::EMPTY, Place::new(19).unwrap());
        send(&mut state, 1_000, worn);
        assert!(state.wears_bag(place) && state.has(worn));
        assert!(!state.wears_bag(Place::new(0).unwrap()));
        let spawn = Command::Spawn { place, life: Life::of(0), comes: Comes::New };
        send(&mut state, 2_000, spawn);
        assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state), "a late game reads it from the world");
        assert!(state.wears_bag(place));
        send(&mut state, 3_000, Command::Restart { nth: 1, from: PointRow::FIRST });
        assert!(!state.wears_bag(place));
    }

    #[test]
    fn the_book_commands_what_the_games_said_and_no_oftener_than_its_gap() {
        for tick in [20, 25] {
            let mut book = GogglesBook::default();
            let me = Place::new(1).unwrap();
            let mut commands = std::vec::Vec::new();
            for now in (0..2_000).step_by(tick as usize) {
                // the key is pressed over and over
                book.hears(true, me, now < 1_000 && now / 100 % 2 == 0);
                commands.extend(book.command(now).map(|command| (now, command)));
            }
            assert!(commands.windows(2).all(|pair| pair[1].0 - pair[0].0 >= GOGGLES_GAP_MS), "{commands:?}");
            assert_eq!(commands.last().unwrap().1, down(&[]), "what stands at the end is what the games have");
        }
    }

    #[test]
    fn the_mens_goggles_are_commanded_with_the_players_and_stay_when_the_squads_are_taken_away() {
        let mut book = GogglesBook::default();
        let places = |of: &[u8]| of.iter().map(|&place| Place::new(place).unwrap()).collect::<Places>();
        book.wear(places(&[5]), Places::NONE);
        assert_eq!(book.command(1_000), Some(down(&[5])), "no player needs to have been given any");
        book.hears(true, Place::new(0).unwrap(), true);
        assert_eq!(book.command(2_000), Some(down(&[0, 5])));
        assert_eq!(book.command(3_000), None);
        book.taken_away();
        assert_eq!(book.command(4_000), Some(down(&[5])), "the games had cleared every place");
    }

    #[test]
    fn a_mans_pair_is_pushed_up_and_lowered_by_one_command_each_and_is_never_off_his_head() {
        let (mut book, mut state) = (GogglesBook::default(), State::EMPTY);
        let places = |of: &[u8]| of.iter().map(|&place| Place::new(place).unwrap()).collect::<Places>();
        let (tables, man) = (tables(), Place::new(5).unwrap());
        book.wear(places(&[5]), Places::NONE);
        send(&mut state, 1_000, book.command(1_000).unwrap());
        assert_eq!(state.goggles_on_head(&tables, man, 1_000), Some(OnHead::Down));
        for (at, up, seen) in [(2_000, places(&[5]), OnHead::Up), (3_000, Places::NONE, OnHead::Down)] {
            book.wear(places(&[5]), up);
            let command = book.command(at).unwrap();
            assert_eq!(command, Command::GogglesUp(up));
            assert_eq!(book.command(at + 1_000), None, "nothing else is to be said");
            send(&mut state, at, command);
            assert_eq!(state.goggles_on_head(&tables, man, at), Some(seen));
            assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state), "a late game reads it from the world");
        }
    }

    #[test]
    fn the_book_believes_no_goggles_that_were_not_given() {
        let mut book = GogglesBook::default();
        book.hears(false, Place::new(0).unwrap(), true);
        assert_eq!(book.command(1_000), None);
    }

    #[test]
    fn who_leaves_and_what_is_taken_away_leave_the_book() {
        let mut book = GogglesBook::default();
        for place in [0, 3, 4] {
            book.hears(true, Place::new(place).unwrap(), true);
        }
        assert_eq!(book.command(0), Some(down(&[0, 3, 4])));
        book.keeps(|place| place.get() != 3);
        assert_eq!(book.command(1_000), Some(down(&[0, 4])));
        book.taken_away();
        assert_eq!(book.command(2_000), None, "the games took them off every eye with the night vision");
    }

    #[test]
    fn a_world_has_no_fourth_kind_of_it() {
        let mut bytes = State::EMPTY.encode();
        let kind = State::BYTES - 1 - 2 * Places::BYTES;
        bytes[kind] = 3;
        assert_eq!(State::decode(Layout::NOW, &bytes), None);
    }
}

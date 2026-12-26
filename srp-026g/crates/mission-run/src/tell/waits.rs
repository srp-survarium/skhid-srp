//! The row of the panel that says which friend waits by a player's word, or comes by one ([`friend_line`]).

use std::time::Duration;

use mission::Language;

use super::super::word::{Friend, FriendWord, LastWord};
use super::line::Line;
use super::{Moment, shown_name};

/// So long it stands there that he comes.
const COMES_FOR: Duration = Duration::from_secs(5);

/// The line for the player at `to`: the friend who was told something last, of those who wait and those who have just been told to come.
pub(super) fn friend_line(to: usize, language: Option<Language>, moment: Moment) -> String {
    let told = moment.friends.iter().filter_map(|(name, friend)| {
        // Whoever is dead has no place.
        let place = moment.around.place_of(name)?;
        Some((name, friend, place, stands_there(friend)?))
    });
    let Some((name, friend, place, last)) = told.min_by_key(|(.., last)| last.ago) else {
        return Line::NoFriend.to_string();
    };
    // Between two who both live there is a distance.
    let lives = moment.around.distance(to, name).is_some();
    let line = Line::Friend {
        does: last.word,
        place,
        by: (last.by != to).then_some(last.by),
        can_be_called: lives && last.word == FriendWord::Wait && friend.offers.is_some(),
        name: shown_name(&moment.run.mission().cast.character(name).person, language, moment),
    };
    line.to_string()
}

fn stands_there(friend: &Friend) -> Option<LastWord> {
    friend.last.filter(|last| last.word == FriendWord::Wait || last.ago < COMES_FOR)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mission::Name;
    use mission::map::Position;

    use super::super::super::meadow::{Bell, Play, name};
    use super::super::Around;
    use super::*;

    /// The baker is at place 7, and the player at place 4 is dead.
    struct There {
        baker_lives: bool,
    }

    impl Around for There {
        fn place_of(&self, _: &Name) -> Option<usize> {
            self.baker_lives.then_some(7)
        }

        fn distance(&self, player: usize, _: &Name) -> Option<f64> {
            (self.baker_lives && player != 4).then_some(300.0)
        }

        fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
            false
        }

        fn is_foe_within(&self, _: Position, _: f64) -> bool {
            false
        }

        fn away(&self, _: usize, _: Position) -> Option<f64> {
            None
        }
    }

    fn told(word: FriendWord, seconds: u64, offers: Option<FriendWord>) -> Friend {
        let ago = Duration::from_secs(seconds);
        Friend { offers, last: Some(LastWord { word, by: 3, ago }) }
    }

    fn line(to: usize, friend: Friend, baker_lives: bool) -> String {
        let play = Play::of(&Bell {
            stages: &[("waits", "\n    on enter=bank {\n        win\n    }")],
            ..Bell::default()
        });
        let moment = Moment {
            run: &play.run,
            world: &play.world,
            around: &There { baker_lives },
            offered: &BTreeMap::new(),
            friends: &BTreeMap::from([(name("baker"), friend)]),
            things: &BTreeMap::new(),
            at_work: &[],
            workers: &[],
            calling: &[],
        };
        friend_line(to, None, moment)
    }

    #[test]
    fn all_read_who_has_him_wait_and_whoever_lives_can_call_him_two_seconds_later() {
        let waits = |offers| told(FriendWord::Wait, 60, offers);
        let can_be_called = || waits(Some(FriendWord::Follow));
        assert_eq!(line(3, can_be_called(), true), "W waits 7 you call|Villager");
        assert_eq!(line(5, can_be_called(), true), "W waits 7 3 call|Villager");
        assert_eq!(line(4, can_be_called(), true), "W waits 7 3 -|Villager");
        assert_eq!(line(5, waits(None), true), "W waits 7 3 -|Villager");
    }

    #[test]
    fn that_he_comes_stands_there_for_five_seconds() {
        let comes = |seconds| told(FriendWord::Lead, seconds, Some(FriendWord::Wait));
        assert_eq!(line(5, comes(4), true), "W comes 7 3 -|Villager");
        assert_eq!(line(5, comes(5), true), "W - - - -|");
    }

    #[test]
    fn nothing_stands_there_of_a_friend_who_was_told_nothing_or_is_dead() {
        assert_eq!(line(5, Friend { offers: Some(FriendWord::Wait), last: None }, true), "W - - - -|");
        assert_eq!(line(5, told(FriendWord::Wait, 60, None), false), "W - - - -|");
    }
}

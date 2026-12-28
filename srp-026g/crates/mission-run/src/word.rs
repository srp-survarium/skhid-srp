//! What a man of a mission has been told: the story's order, and the word of a player who has him wait or come along ([`Orders`]).
//!
//! The order says what he does, and the word only holds him: it can never send him anywhere. A new order of the story lets him go, and
//! so does the end of the old one.

#![forbid(unsafe_code)]

use std::time::Duration;

use mission::story::{Led, Order};
use mission::words::GoPace;
use mission::Name;

/// So long after a word he takes no other: two players cannot pull him to and fro.
const BETWEEN_WORDS: Duration = Duration::from_secs(2);

/// What a player can tell him, as it is called where he goes behind the players or before them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendWord {
    Wait,
    Follow,
    Lead,
}

/// How it stands with a friend who goes with the players.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Friend {
    /// What a player can tell him now. None: he listens to nobody, or has just been told something.
    pub offers: Option<FriendWord>,
    /// The last word since his order. None: nobody has told him anything.
    pub last: Option<LastWord>,
}

impl Friend {
    /// Whether a player's word holds him.
    pub fn waits(&self) -> bool {
        self.last.is_some_and(|last| last.word == FriendWord::Wait)
    }
}

/// The player at this place in the match has told him this, so long ago.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastWord {
    pub word: FriendWord,
    pub by: usize,
    pub ago: Duration,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Orders {
    order: Option<Order>,
    /// How he goes to where a `go` of the story sends him; None: as he walks of himself.
    pace: Option<GoPace>,
    /// The last word of a player since that order.
    last: Option<Spoken>,
}

/// A word, of which player, and when it was spoken in the story's time.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spoken {
    word: FriendWord,
    by: usize,
    at: Duration,
}

impl Orders {
    /// The story gives him this order; None: he goes back to his own life.
    pub fn of_the_story(order: Option<&Order>) -> Self {
        Self {
            order: order.cloned(),
            pace: None,
            last: None,
        }
    }

    /// The story sends him to the point, to stay there, at this pace.
    pub fn going(to: &Name, pace: Option<GoPace>) -> Self {
        Self {
            pace,
            ..Self::of_the_story(Some(&Order::Stay { at: to.clone(), pose: None }))
        }
    }

    pub fn pace(&self) -> Option<GoPace> {
        self.pace
    }

    pub fn order(&self) -> Option<&Order> {
        self.order.as_ref()
    }

    /// Whether a player's word holds him.
    pub fn waits(&self) -> bool {
        self.last.is_some_and(|last| last.word == FriendWord::Wait)
    }

    pub fn stand(&self, now: Duration) -> Friend {
        let last = |last: &Spoken| LastWord {
            word: last.word,
            by: last.by,
            ago: now.saturating_sub(last.at),
        };
        Friend {
            offers: self.offers(now),
            last: self.last.as_ref().map(last),
        }
    }

    fn offers(&self, now: Duration) -> Option<FriendWord> {
        let comes = match self.order.as_ref()? {
            Order::Follow { listens: true, .. } => FriendWord::Follow,
            Order::Walk {
                led: Some(Led { listens: true, .. }),
                ..
            } => FriendWord::Lead,
            Order::Stay { .. }
            | Order::Follow { .. }
            | Order::Walk { .. }
            | Order::Hold(_)
            | Order::Attack(_)
            | Order::AttackThem { .. }
            | Order::Man(_)
            | Order::CallHelp { .. }
            | Order::Wreck { .. }
            | Order::Carry { .. }
            | Order::Ambush(_)
            | Order::Hunt(_) => return None,
        };
        let is_settled = |last: &Spoken| now >= last.at + BETWEEN_WORDS;
        self.last
            .as_ref()
            .is_none_or(is_settled)
            .then_some(if self.waits() { comes } else { FriendWord::Wait })
    }

    /// The player at `by` tells him this. Gives whether he does it: only what can be told him now counts.
    pub fn hears(&mut self, word: FriendWord, by: usize, now: Duration) -> bool {
        let takes_it = self.offers(now) == Some(word);
        if takes_it {
            self.last = Some(Spoken { word, by, at: now });
        }
        takes_it
    }
}

#[cfg(test)]
mod tests {
    use mission::{Name, Who};

    use super::*;

    const fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn follows(listens: bool) -> Order {
        Order::Follow {
            who: Who::Humans,
            listens,
        }
    }

    fn leads(listens: bool) -> Order {
        let led = Led {
            who: Who::Humans,
            wait_beyond: None,
            how: None,
            enemies: None,
            listens,
        };
        Order::Walk {
            route: Name::new("brook").unwrap(),
            led: Some(led),
        }
    }

    #[test]
    fn he_is_told_to_wait_and_then_to_come_as_his_order_has_him_go() {
        for (order, comes) in [(follows(true), FriendWord::Follow), (leads(true), FriendWord::Lead)] {
            let mut orders = Orders::of_the_story(Some(&order));
            assert_eq!(orders.stand(secs(5)), Friend { offers: Some(FriendWord::Wait), last: None });
            assert!(!orders.hears(comes, 3, secs(5)), "he comes already");
            assert_eq!((orders.hears(FriendWord::Wait, 3, secs(5)), orders.waits()), (true, true));
            assert_eq!((orders.hears(comes, 4, secs(9)), orders.waits()), (true, false));
            let last = LastWord { word: comes, by: 4, ago: secs(3) };
            assert_eq!(orders.stand(secs(12)), Friend { offers: Some(FriendWord::Wait), last: Some(last) });
            assert_eq!(orders.order(), Some(&order));
        }
    }

    #[test]
    fn for_two_seconds_after_a_word_he_takes_no_other() {
        let mut orders = Orders::of_the_story(Some(&follows(true)));
        orders.hears(FriendWord::Wait, 3, secs(5));
        assert!(!orders.hears(FriendWord::Follow, 3, Duration::from_millis(6_999)));
        assert!(orders.waits());
        assert!(orders.hears(FriendWord::Follow, 3, secs(7)));
    }

    #[test]
    fn who_does_not_go_with_the_players_or_is_not_to_listen_takes_no_word() {
        let stays = Order::Stay { at: Name::new("tree").unwrap(), pose: None };
        for order in [None, Some(stays), Some(follows(false)), Some(leads(false))] {
            assert!(!Orders::of_the_story(order.as_ref()).hears(FriendWord::Wait, 3, secs(5)), "{order:?}");
        }
    }
}

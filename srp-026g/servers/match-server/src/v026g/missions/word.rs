//! What a man of a mission has been told: the story's order, and the word of a player who has him wait or come along ([`Orders`]).
//!
//! The order says what he does, and the word only holds him: it can never send him anywhere. A new order of the story lets him go, and
//! so does the end of the old one.

#![forbid(unsafe_code)]

use std::time::Duration;

use mission::story::{Led, Order};

/// So long after a word he takes no other: two players cannot pull him to and fro.
const BETWEEN_WORDS: Duration = Duration::from_secs(2);

/// What a player can tell him, as it is called where he goes behind the players or before them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendWord {
    Wait,
    Follow,
    Lead,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Orders {
    order: Option<Order>,
    /// The last word of a player since that order.
    last: Option<Spoken>,
}

/// A word, and when it was spoken by the match's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spoken {
    word: FriendWord,
    at: Duration,
}

impl Orders {
    /// The story gives him this order; None: he goes back to his own life.
    pub fn of_the_story(order: Option<&Order>) -> Self {
        Self {
            order: order.cloned(),
            last: None,
        }
    }

    pub fn order(&self) -> Option<&Order> {
        self.order.as_ref()
    }

    /// Whether a player's word holds him.
    pub fn waits(&self) -> bool {
        self.last.is_some_and(|last| last.word == FriendWord::Wait)
    }

    /// What a player can tell him now. None: he listens to nobody, or has just been told something.
    pub fn offers(&self, now: Duration) -> Option<FriendWord> {
        let comes = match self.order.as_ref()? {
            Order::Follow { listens: true, .. } => FriendWord::Follow,
            Order::Walk {
                led: Some(Led { listens: true, .. }),
                ..
            } => FriendWord::Lead,
            Order::Stay(_) | Order::Follow { .. } | Order::Walk { .. } => return None,
        };
        let is_settled = |last: &Spoken| now >= last.at + BETWEEN_WORDS;
        self.last
            .as_ref()
            .is_none_or(is_settled)
            .then_some(if self.waits() { comes } else { FriendWord::Wait })
    }

    /// A player tells him what can be told him now. Gives what that was.
    pub fn hears(&mut self, now: Duration) -> Option<FriendWord> {
        let word = self.offers(now)?;
        self.last = Some(Spoken { word, at: now });
        Some(word)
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
            assert_eq!((orders.hears(secs(5)), orders.waits()), (Some(FriendWord::Wait), true));
            assert_eq!((orders.hears(secs(9)), orders.waits()), (Some(comes), false));
            assert_eq!(orders.offers(secs(12)), Some(FriendWord::Wait));
            assert_eq!(orders.order(), Some(&order));
        }
    }

    #[test]
    fn for_two_seconds_after_a_word_he_takes_no_other() {
        let mut orders = Orders::of_the_story(Some(&follows(true)));
        orders.hears(secs(5));
        assert_eq!(orders.hears(Duration::from_millis(6_999)), None);
        assert!(orders.waits());
        assert_eq!(orders.hears(secs(7)), Some(FriendWord::Follow));
    }

    #[test]
    fn who_does_not_go_with_the_players_or_is_not_to_listen_takes_no_word() {
        let stays = Order::Stay(Name::new("tree").unwrap());
        for order in [None, Some(stays), Some(follows(false)), Some(leads(false))] {
            assert_eq!(Orders::of_the_story(order.as_ref()).hears(secs(5)), None, "{order:?}");
        }
    }
}

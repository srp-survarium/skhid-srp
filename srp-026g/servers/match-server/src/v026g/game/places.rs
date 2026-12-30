//! What each of the match's places is now. One of the server's bots' places keeps its state here, with what drives it while it
//! has a driver ([`Places`]); what a human's place is now is read from what the match keeps of him: his quit, his admission, his
//! game and his registry seat ([`Game::place_state`]).

use super::driven::PlaceDriver;
use super::*;

/// A place of the roster, as [`Places`] keeps it.
enum Holder {
    Human,
    Bot(BotPlace),
}

/// One of the server's places. What drives it lives in the states that have a driver, so a place that left has none.
pub(super) enum BotPlace {
    /// It has its driver; its first entry is not sent yet.
    Coming(PlaceDriver),
    /// Its entry is sent.
    In(PlaceDriver),
    /// It left for a human.
    Out,
}

impl BotPlace {
    /// Its entry was sent. A place that is out has no driver to enter with.
    fn entered(self) -> Self {
        match self {
            Self::Coming(driver) | Self::In(driver) => Self::In(driver),
            Self::Out => Self::Out,
        }
    }
}

/// By place: whose it is, and what one of the server's is now.
pub(super) struct Places(Vec<Holder>);

impl Places {
    /// A match's places at its start: `drivers[place]` is what drives one of the server's; none: a human's.
    pub(super) fn new(drivers: impl IntoIterator<Item = Option<PlaceDriver>>) -> Self {
        let holder = |driver: Option<PlaceDriver>| driver.map_or(Holder::Human, |driver| Holder::Bot(BotPlace::Coming(driver)));
        Self(drivers.into_iter().map(holder).collect())
    }

    /// A place added to the match being played: a late joiner's, never one of the server's. Its index.
    pub(super) fn push_human(&mut self) -> usize {
        self.0.push(Holder::Human);
        self.0.len() - 1
    }

    /// The server's place at `index`; none for a human's.
    pub(super) fn bot(&self, index: usize) -> Option<&BotPlace> {
        match &self.0[index] {
            Holder::Bot(bot) => Some(bot),
            Holder::Human => None,
        }
    }

    pub(super) fn has_driver(&self, index: usize) -> bool {
        matches!(self.bot(index), Some(BotPlace::Coming(_) | BotPlace::In(_)))
    }

    pub(super) fn driver_mut(&mut self, index: usize) -> Option<&mut PlaceDriver> {
        match &mut self.0[index] {
            Holder::Bot(BotPlace::Coming(driver) | BotPlace::In(driver)) => Some(driver),
            Holder::Bot(BotPlace::Out) | Holder::Human => None,
        }
    }

    /// The places that have a driver, in place order.
    pub(super) fn with_driver(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.0.len()).filter(|&index| self.has_driver(index))
    }

    /// The entry of the place at `index` was sent. A human's place keeps nothing of it here.
    pub(super) fn entered(&mut self, index: usize) {
        if let Holder::Bot(bot) = &mut self.0[index] {
            *bot = std::mem::replace(bot, BotPlace::Out).entered();
        }
    }

    /// The leave of the place at `index` was sent: a server's place has nothing to drive it from then on.
    pub(super) fn left(&mut self, index: usize) {
        if let Holder::Bot(bot) = &mut self.0[index] {
            *bot = BotPlace::Out;
        }
    }

    /// TEST ONLY: the place at `index` is one of the server's, in the state `bot`.
    #[cfg(test)]
    pub(super) fn set_bot(&mut self, index: usize, bot: BotPlace) {
        self.0[index] = Holder::Bot(bot);
    }
}

/// What a place is now ([`Game::place_state`]).
pub(super) enum PlaceState<'a> {
    Human(HumanPlace),
    Bot(&'a BotPlace),
}

/// What a human's place is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HumanPlace {
    /// His game is connected: in the match, or a player of the start still on his way to it.
    In,
    /// A late joiner's place, reserved: he has neither entered nor failed.
    Coming,
    /// His game is not connected and his registry seat stands. The seats are read only while a newcomer is on the way in
    /// ([`Game::refresh_held_places`]): at any other time this goes by the last such read.
    Held,
    /// Nobody's: given up, a late joiner who failed, or no game and no seat.
    Open,
}

impl Game {
    pub(super) fn place_state(&self, index: usize) -> PlaceState<'_> {
        if let Some(bot) = self.places.bot(index) {
            return PlaceState::Bot(bot);
        }
        let connected = self.peers[index].as_ref().is_some_and(|peer| peer.stage != Stage::Gone);
        PlaceState::Human(if self.given_up.get(index).copied().unwrap_or(false) {
            HumanPlace::Open
        } else if self.coming(index) {
            HumanPlace::Coming
        } else if self.waiting_entry(index) {
            // Not entered, and not coming: it failed.
            HumanPlace::Open
        } else if connected {
            HumanPlace::In
        } else if self.held_places >> index & 1 != 0 {
            HumanPlace::Held
        } else {
            HumanPlace::Open
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn driven() -> Option<PlaceDriver> {
        Some(PlaceDriver::Target)
    }

    fn state(places: &Places, index: usize) -> &'static str {
        match places.bot(index) {
            None => "a human's",
            Some(BotPlace::Coming(_)) => "coming",
            Some(BotPlace::In(_)) => "in",
            Some(BotPlace::Out) => "out",
        }
    }

    /// A server's place is coming till its entry is sent, in till its leave is, and out from then on, with no driver.
    #[test]
    fn a_servers_place_has_a_driver_while_it_is_coming_or_in() {
        let mut places = Places::new([driven(), driven(), None]);
        assert_eq!([0, 1, 2].map(|index| state(&places, index)), ["coming", "coming", "a human's"]);
        assert_eq!(places.with_driver().collect::<Vec<_>>(), [0, 1]);
        places.entered(0);
        assert_eq!(state(&places, 0), "in");
        assert!(places.driver_mut(0).is_some());
        places.left(0);
        // One may leave before it ever entered.
        places.left(1);
        for index in [0, 1] {
            assert_eq!(state(&places, index), "out");
            assert!(!places.has_driver(index) && places.driver_mut(index).is_none());
            places.entered(index);
            assert_eq!(state(&places, index), "out", "nothing to enter with");
        }
        assert_eq!(places.with_driver().count(), 0);
    }

    /// A human's place keeps nothing of its roster changes, and a place added is a human's.
    #[test]
    fn a_humans_place_is_never_driven() {
        let mut places = Places::new([None]);
        assert_eq!(places.push_human(), 1);
        for index in [0, 1] {
            places.entered(index);
            places.left(index);
            assert_eq!(state(&places, index), "a human's");
            assert!(!places.has_driver(index));
        }
    }
}

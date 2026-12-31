//! What each of the match's places is now. One of the server's places keeps its state here, with what drives it while it has a
//! driver, and a human's what the match was told of its player's comings and goings ([`Places`]). What a place is now is read
//! from that and from what else the match keeps of a human: his quit, his admission, his game and his registry seat
//! ([`Game::place_state`]).

use std::time::Duration;

use session::matchmaking_policy::BotRefill;

use super::driven::PlaceDriver;
use super::*;
use crate::v026g::drive::{self, Drive};

/// A place of the roster, as [`Places`] keeps it.
enum Holder {
    Human(Attendance),
    Bot(BotPlace),
}

/// What a human's place keeps of its player's entries, leaves and connections, in match ms. A stand-in's entry and leave are
/// not his.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Attendance {
    /// Never in the match. `connected`: when his game connected ([`Places::connected`]).
    NeverIn { connected: Option<u32> },
    /// The last roster change of the place is an entry.
    In,
    /// He left at the tick `left`.
    Left { left: u32, connected: Option<u32> },
}

/// One of the server's places. What drives it lives in the states that have a driver, so a place that is out has none. A
/// shooting range's target is never out, and never returning. A place added to the match being played for a new bot is
/// installing first, and then coming or dropped for good.
pub(super) enum BotPlace {
    /// It has its driver; its first entry is not sent yet.
    Coming(PlaceDriver),
    /// Its entry is sent, for the tick `entered`.
    In { driver: PlaceDriver, entered: u32 },
    /// Out of the match since its leave at the tick `left`, for a human.
    Out { left: u32 },
    /// Out since `left`, and chosen at `since` to come back: its entry waits until every game has played that leave.
    Returning { left: u32, since: u32 },
    /// Added for a new bot at `since`: the games install the place before the bot is made.
    Installing { since: u32 },
    /// Added for a new bot that never came: the games have the place or get it, and it is nobody's for the rest of the
    /// match, as a roster only grows. A game that has not installed it is asked on and not let go for it (a player waiting
    /// for a later place has it let go, where the slow games are fewer than half). Until it installs the place or goes, no
    /// game's hashes are judged (`Game::installing`), so no desync is mended. And its worlds differ from those of the games
    /// with the place: of two games neither is then a majority and no world is trusted (no standing, no end by the mode's
    /// rule from a world, no bot leaves and in a team mode none comes back); of three or more the others are the majority.
    /// A player's late place does the same to a match of two games.
    Dropped,
}

/// An entry was sent for a server's place that is out of the match and was not on its way back: nothing drives it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct OutOfMatch;

/// A place was to come back that is not one of the server's, out of the match.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct NotOut;

/// A place was to stay out that is not one of the server's on its way into the match.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct NotOnItsWay;

/// A new bot's place was to be settled that is none being installed.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct NotInstalling;

/// By place: whose it is, and what one of the server's is now.
pub(super) struct Places(Vec<Holder>);

impl Places {
    /// A match's places at its start: `drivers[place]` is what drives one of the server's; none: a human's.
    pub(super) fn new(drivers: impl IntoIterator<Item = Option<PlaceDriver>>) -> Self {
        let holder = |driver: Option<PlaceDriver>| match driver {
            Some(driver) => Holder::Bot(BotPlace::Coming(driver)),
            None => Holder::Human(Attendance::NeverIn { connected: None }),
        };
        Self(drivers.into_iter().map(holder).collect())
    }

    /// A place added to the match being played for a late joiner. Its index.
    pub(super) fn push_human(&mut self) -> usize {
        self.0.push(Holder::Human(Attendance::NeverIn { connected: None }));
        self.0.len() - 1
    }

    /// A place added to the match being played for a new bot, at `since`. Its index.
    pub(super) fn push_bot(&mut self, since: u32) -> usize {
        self.0.push(Holder::Bot(BotPlace::Installing { since }));
        self.0.len() - 1
    }

    /// The server's place at `index`; none for a human's.
    pub(super) fn bot(&self, index: usize) -> Option<&BotPlace> {
        match &self.0[index] {
            Holder::Bot(bot) => Some(bot),
            Holder::Human(_) => None,
        }
    }

    /// The comings and goings of the human's place at `index`; none for a server's.
    pub(super) fn attendance(&self, index: usize) -> Option<Attendance> {
        match self.0[index] {
            Holder::Human(attendance) => Some(attendance),
            Holder::Bot(_) => None,
        }
    }

    pub(super) fn has_driver(&self, index: usize) -> bool {
        matches!(self.bot(index), Some(BotPlace::Coming(_) | BotPlace::In { .. }))
    }

    pub(super) fn driver_mut(&mut self, index: usize) -> Option<&mut PlaceDriver> {
        match &mut self.0[index] {
            Holder::Bot(BotPlace::Coming(driver) | BotPlace::In { driver, .. }) => Some(driver),
            Holder::Bot(
                BotPlace::Out { .. } | BotPlace::Returning { .. } | BotPlace::Installing { .. } | BotPlace::Dropped,
            )
            | Holder::Human(_) => None,
        }
    }

    /// The places that have a driver, in place order.
    pub(super) fn with_driver(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.0.len()).filter(|&index| self.has_driver(index))
    }

    /// The entry of the place at `index` was sent for the tick `at`. A server's place that was coming or returning is in from
    /// then on, its script told of the entry.
    pub(super) fn entered(&mut self, index: usize, at: u32) -> Result<(), OutOfMatch> {
        let bot = match &mut self.0[index] {
            Holder::Human(attendance) => {
                *attendance = Attendance::In;
                return Ok(());
            }
            Holder::Bot(bot) => bot,
        };
        let mut driver = match std::mem::replace(bot, BotPlace::Out { left: at }) {
            BotPlace::Coming(driver) => driver,
            BotPlace::Returning { .. } => PlaceDriver::Script(Drive::new(drive::stage_0())),
            entered @ BotPlace::In { .. } => {
                *bot = entered;
                return Ok(());
            }
            out @ (BotPlace::Out { .. } | BotPlace::Installing { .. } | BotPlace::Dropped) => {
                *bot = out;
                return Err(OutOfMatch);
            }
        };
        if let PlaceDriver::Script(drive) = &mut driver {
            drive.entered(at);
        }
        *bot = BotPlace::In { driver, entered: at };
        Ok(())
    }

    /// The leave of the place at `index` was sent for the tick `at`: a server's place has nothing to drive it from then on.
    /// A new bot's place that never had its bot has no leave to keep, and stays as it is.
    pub(super) fn left(&mut self, index: usize, at: u32) {
        match &mut self.0[index] {
            Holder::Human(attendance) => *attendance = Attendance::Left { left: at, connected: None },
            Holder::Bot(BotPlace::Installing { .. } | BotPlace::Dropped) => {}
            Holder::Bot(bot) => *bot = BotPlace::Out { left: at },
        }
    }

    /// A game of the human's place at `index` connected at `at`. Kept of the connections: the first since the wait for him
    /// began (his leave, or the start of play at `play_began`; [`kept_until`]); one before it gives way to a later one.
    pub(super) fn connected(&mut self, index: usize, at: u32, play_began: Option<u32>) {
        let (from, connected) = match &mut self.0[index] {
            Holder::Human(Attendance::NeverIn { connected }) => (play_began, connected),
            Holder::Human(Attendance::Left { left, connected }) => (Some(*left), connected),
            Holder::Human(Attendance::In) | Holder::Bot(_) => return,
        };
        let first_of_the_wait = from.zip(*connected).is_some_and(|(from, earlier)| earlier >= from);
        if !first_of_the_wait {
            *connected = Some(at);
        }
    }

    /// The server's place at `index`, out, is to come back, chosen at `since`.
    pub(super) fn choose(&mut self, index: usize, since: u32) -> Result<(), NotOut> {
        let Holder::Bot(bot) = &mut self.0[index] else {
            return Err(NotOut);
        };
        let BotPlace::Out { left } = *bot else {
            return Err(NotOut);
        };
        *bot = BotPlace::Returning { left, since };
        Ok(())
    }

    /// The server's place at `index`, on its way into the match, stays out of it: one on its way back is out again, a new
    /// bot's is dropped.
    pub(super) fn cancel(&mut self, index: usize) -> Result<(), NotOnItsWay> {
        let Holder::Bot(bot) = &mut self.0[index] else {
            return Err(NotOnItsWay);
        };
        *bot = match *bot {
            BotPlace::Returning { left, .. } => BotPlace::Out { left },
            BotPlace::Installing { .. } => BotPlace::Dropped,
            BotPlace::Coming(_) | BotPlace::In { .. } | BotPlace::Out { .. } | BotPlace::Dropped => {
                return Err(NotOnItsWay);
            }
        };
        Ok(())
    }

    /// The new bot's place at `index`, installed in the games, gets its bot: it is coming, on the stage 0 script as the
    /// bots of the start.
    pub(super) fn settle(&mut self, index: usize) -> Result<(), NotInstalling> {
        let Holder::Bot(bot @ BotPlace::Installing { .. }) = &mut self.0[index] else {
            return Err(NotInstalling);
        };
        *bot = BotPlace::Coming(PlaceDriver::Script(Drive::new(drive::stage_0())));
        Ok(())
    }

    /// Whether one of the server's is out of the match, or on its way into it and not yet to be entered: what the refill
    /// looks after.
    pub(super) fn any_bot_away(&self) -> bool {
        self.0.iter().any(|holder| {
            matches!(holder, Holder::Bot(BotPlace::Out { .. } | BotPlace::Returning { .. } | BotPlace::Installing { .. }))
        })
    }

    /// Whether the games still install a new bot's place.
    pub(super) fn any_bot_installing(&self) -> bool {
        self.0.iter().any(|holder| matches!(holder, Holder::Bot(BotPlace::Installing { .. })))
    }

    /// Whether one of the server's has its driver and waits to be entered.
    pub(super) fn any_bot_coming(&self) -> bool {
        self.0.iter().any(|holder| matches!(holder, Holder::Bot(BotPlace::Coming(_))))
    }

    /// TEST ONLY: the place at `index` is one of the server's, in the state `bot`.
    #[cfg(test)]
    pub(super) fn set_bot(&mut self, index: usize, bot: BotPlace) {
        self.0[index] = Holder::Bot(bot);
    }
}

/// Until when (match ms) a human not in the match is waited for, where the wait for him began at `from` (the tick of his last
/// leave, or the start of play for one never in) and his game's first connection since was at `connected`: `wait` from
/// `from`, and a connection inside that gives him `wait` once more from then.
pub(super) fn kept_until(from: u32, connected: Option<u32>, wait: Duration) -> u32 {
    let wait = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
    let end = from.saturating_add(wait);
    match connected {
        Some(at) if (from..end).contains(&at) => at.saturating_add(wait),
        Some(_) | None => end,
    }
}

/// What a place is now ([`Game::place_state`]).
pub(super) enum PlaceState<'a> {
    Human(HumanPlace),
    Bot(&'a BotPlace),
}

impl PlaceState<'_> {
    /// Whether its player is in the match or to come: what a side lacks of its fill is judged by these.
    pub(super) fn is_expected(&self) -> bool {
        match self {
            Self::Human(human) => matches!(human, HumanPlace::In | HumanPlace::Coming | HumanPlace::Kept),
            Self::Bot(bot) => matches!(
                bot,
                BotPlace::Coming(_) | BotPlace::In { .. } | BotPlace::Returning { .. } | BotPlace::Installing { .. }
            ),
        }
    }

    /// Whether its player is in the others' worlds (the refill on): what a side has past its fill is judged by these.
    pub(super) fn is_in(&self) -> bool {
        matches!(self, Self::Human(HumanPlace::In) | Self::Bot(BotPlace::In { .. }))
    }
}

/// What a human's place is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HumanPlace {
    /// With the bots' refill on: the last roster change of his place is an entry. Off: his game is connected, in the match or
    /// a player of the start still on his way to it.
    In,
    /// A late joiner's place, reserved: he has neither entered nor failed.
    Coming,
    /// Not in, and the place is his yet. Refill on: for the wait ([`kept_until`]); a player of the start, until play begins
    /// too. Refill off: his game is not connected and his registry seat stands. The seats are read only while a newcomer is
    /// on the way in ([`Game::refresh_held_places`]): at any other time this goes by the last such read.
    Kept,
    /// Refill on only: his place, but he is not in, and the wait for him is over.
    Away,
    /// Nobody's: given up, or a late joiner who failed; refill off, also no game and no seat.
    Open,
}

impl Game {
    /// What the place at `index` is at the match time `clock`.
    pub(super) fn place_state(&self, index: usize, clock: u32) -> PlaceState<'_> {
        if let Some(bot) = self.places.bot(index) {
            return PlaceState::Bot(bot);
        }
        let attendance = self.places.attendance(index).unwrap_or(Attendance::NeverIn { connected: None });
        let given_up = self.given_up.get(index).copied().unwrap_or(false);
        // Not on his way in, and not able to come by himself: given up, or a newcomer who failed.
        let gone_for_good = given_up || !self.coming(index) && self.waiting_entry(index);
        PlaceState::Human(match (self.settings.timing.bot_refill, attendance) {
            (BotRefill::On { .. }, Attendance::In) => HumanPlace::In,
            _ if gone_for_good => HumanPlace::Open,
            _ if self.coming(index) => HumanPlace::Coming,
            (BotRefill::Off, _) => {
                let connected = self.peers[index].as_ref().is_some_and(|peer| peer.stage != Stage::Gone);
                if connected {
                    HumanPlace::In
                } else if self.held_places >> index & 1 != 0 {
                    HumanPlace::Kept
                } else {
                    HumanPlace::Open
                }
            }
            (BotRefill::On { wait, .. }, Attendance::NeverIn { connected }) => {
                waited_for(self.rule.match_started_at(), connected, wait, clock)
            }
            (BotRefill::On { wait, .. }, Attendance::Left { left, connected }) => {
                waited_for(Some(left), connected, wait, clock)
            }
        })
    }
}

/// What a place is of one not in the match and not on his way, with the refill on: kept while he is waited for (`from`:
/// none before the wait begins), away after.
fn waited_for(from: Option<u32>, connected: Option<u32>, wait: Duration, clock: u32) -> HumanPlace {
    if from.is_none_or(|from| clock < kept_until(from, connected, wait)) {
        HumanPlace::Kept
    } else {
        HumanPlace::Away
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
            Some(BotPlace::In { .. }) => "in",
            Some(BotPlace::Out { .. }) => "out",
            Some(BotPlace::Returning { .. }) => "returning",
            Some(BotPlace::Installing { .. }) => "installing",
            Some(BotPlace::Dropped) => "dropped",
        }
    }

    /// A server's place is coming till its entry is sent, in till its leave is, and out from then on, with no driver; an
    /// entry of it then changes nothing and is told.
    #[test]
    fn a_servers_place_has_a_driver_while_it_is_coming_or_in() {
        let mut places = Places::new([driven(), driven(), None]);
        assert_eq!([0, 1, 2].map(|index| state(&places, index)), ["coming", "coming", "a human's"]);
        assert_eq!(places.with_driver().collect::<Vec<_>>(), [0, 1]);
        assert_eq!(places.entered(0, 100), Ok(()));
        assert_eq!(state(&places, 0), "in");
        assert!(places.driver_mut(0).is_some());
        places.left(0, 200);
        // One may leave before it ever entered.
        places.left(1, 200);
        for index in [0, 1] {
            assert_eq!(state(&places, index), "out");
            assert!(!places.has_driver(index) && places.driver_mut(index).is_none());
            assert_eq!(places.entered(index, 300), Err(OutOfMatch), "nothing to enter with");
            assert!(matches!(places.bot(index), Some(BotPlace::Out { left: 200 })));
        }
        assert_eq!(places.with_driver().count(), 0);
    }

    /// A place that is out comes back by being chosen: its entry then gives it a script of its own again, told of the entry.
    /// One whose return is off stays out, with the tick of its leave.
    #[test]
    fn a_place_that_returns_enters_with_a_script_of_its_own() {
        let mut places = Places::new([driven()]);
        // Only a place that is out is chosen, and only one on its way back stays out after all.
        assert_eq!(places.choose(0, 50), Err(NotOut));
        assert_eq!(places.cancel(0), Err(NotOnItsWay));
        assert_eq!(state(&places, 0), "coming");
        assert!(!places.any_bot_away());
        places.left(0, 100);
        assert!(places.any_bot_away());
        assert_eq!(places.cancel(0), Err(NotOnItsWay));
        assert_eq!(places.choose(0, 150), Ok(()));
        assert_eq!(places.choose(0, 160), Err(NotOut));
        assert!(places.any_bot_away());
        assert!(matches!(places.bot(0), Some(BotPlace::Returning { left: 100, since: 150 })));
        assert!(!places.has_driver(0));
        assert_eq!(places.cancel(0), Ok(()));
        assert!(matches!(places.bot(0), Some(BotPlace::Out { left: 100 })));
        assert_eq!(places.choose(0, 200), Ok(()));
        assert_eq!(places.entered(0, 1_000), Ok(()));
        assert!(matches!(places.bot(0), Some(BotPlace::In { entered: 1_000, .. })));
        let Some(PlaceDriver::Script(drive)) = places.driver_mut(0) else {
            panic!("a script drives it");
        };
        // Told of the entry: its script runs from then.
        assert!(drive.due(999).is_empty());
        assert!(!drive.due(3_000).is_empty());
    }

    /// A new bot's place has no driver while the games install it: nothing enters it, and it becomes a coming bot's or
    /// is dropped for good.
    #[test]
    fn a_new_bots_place_is_settled_or_dropped() {
        let mut places = Places::new([None]);
        assert_eq!([places.push_bot(10), places.push_bot(20)], [1, 2]);
        for index in [1, 2] {
            assert_eq!(state(&places, index), "installing");
            assert!(!places.has_driver(index) && places.driver_mut(index).is_none());
            assert_eq!(places.entered(index, 100), Err(OutOfMatch));
            places.left(index, 100);
            assert_eq!(places.choose(index, 100), Err(NotOut));
            assert_eq!(state(&places, index), "installing", "nothing of an entry or a leave reaches it");
        }
        assert!(places.any_bot_away() && !places.any_bot_coming());
        assert_eq!(places.settle(1), Ok(()));
        assert_eq!(state(&places, 1), "coming");
        assert!(places.any_bot_coming());
        assert_eq!(places.cancel(2), Ok(()));
        assert_eq!(state(&places, 2), "dropped");
        for index in [0, 1, 2] {
            assert_eq!(places.settle(index), Err(NotInstalling));
        }
        assert_eq!(places.cancel(2), Err(NotOnItsWay));
        assert_eq!(places.choose(2, 100), Err(NotOut));
        assert_eq!(places.entered(2, 100), Err(OutOfMatch));
        assert!(!places.any_bot_away());
    }

    /// A human's place keeps his last entry or leave, and of his connections the first of the wait for him; a place added is
    /// a human's.
    #[test]
    fn a_humans_place_is_never_driven() {
        let mut places = Places::new([None]);
        assert_eq!(places.push_human(), 1);
        for index in [0, 1] {
            assert_eq!(places.entered(index, 100), Ok(()));
            assert_eq!(places.attendance(index), Some(Attendance::In));
            places.left(index, 200);
            assert_eq!(places.attendance(index), Some(Attendance::Left { left: 200, connected: None }));
            assert_eq!(state(&places, index), "a human's");
            assert!(!places.has_driver(index));
        }
    }

    /// What a side lacks of its fill is judged by the expected, what it has past it by those in.
    #[test]
    fn a_place_is_expected_and_in_by_its_state() {
        use HumanPlace::{Away, Coming, In, Kept, Open};
        for (human, counts) in [(In, (true, true)), (Coming, (true, false)), (Kept, (true, false)), (Away, (false, false)), (Open, (false, false))]
        {
            let state = PlaceState::Human(human);
            assert_eq!((state.is_expected(), state.is_in()), counts, "{human:?}");
        }
        for (bot, counts) in [
            // A bot of the start that still waits for its map: its side asks for none.
            (BotPlace::Coming(PlaceDriver::Target), (true, false)),
            (BotPlace::In { driver: PlaceDriver::Target, entered: 0 }, (true, true)),
            (BotPlace::Returning { left: 0, since: 0 }, (true, false)),
            (BotPlace::Out { left: 0 }, (false, false)),
            (BotPlace::Installing { since: 0 }, (true, false)),
            (BotPlace::Dropped, (false, false)),
        ] {
            let state = PlaceState::Bot(&bot);
            assert_eq!((state.is_expected(), state.is_in()), counts);
        }
    }

    #[test]
    fn a_connection_counts_once_a_wait() {
        let mut places = Places::new([None]);
        let connected = |places: &Places| match places.attendance(0) {
            Some(Attendance::NeverIn { connected } | Attendance::Left { connected, .. }) => connected,
            Some(Attendance::In) | None => None,
        };
        // Before play: a later connection takes the earlier one's place.
        places.connected(0, 10, None);
        places.connected(0, 20, None);
        assert_eq!(connected(&places), Some(20));
        // Play began at 100: the first one after it stays.
        places.connected(0, 150, Some(100));
        places.connected(0, 170, Some(100));
        assert_eq!(connected(&places), Some(150));
        // In the match a connection is nothing to wait by; a leave begins a new wait.
        places.entered(0, 200).unwrap();
        places.connected(0, 250, Some(100));
        assert_eq!(places.attendance(0), Some(Attendance::In));
        places.left(0, 300);
        // A connection at a time before the leave's tick (a game started again while the old link stood).
        places.connected(0, 290, Some(100));
        places.connected(0, 400, Some(100));
        places.connected(0, 500, Some(100));
        assert_eq!(connected(&places), Some(400));
    }

    /// The wait for a player, once more from his first connection inside it.
    #[test]
    fn the_wait_is_given_once_more_to_one_who_connects_inside_it() {
        let wait = Duration::from_secs(30);
        assert_eq!(kept_until(1_000, None, wait), 31_000);
        assert_eq!(kept_until(1_000, Some(20_000), wait), 50_000);
        assert_eq!(kept_until(1_000, Some(1_000), wait), 31_000);
        // Before the wait began, or past its end: nothing.
        assert_eq!(kept_until(1_000, Some(999), wait), 31_000);
        assert_eq!(kept_until(1_000, Some(31_000), wait), 31_000);
        assert_eq!(kept_until(u32::MAX - 1, None, wait), u32::MAX);
    }
}

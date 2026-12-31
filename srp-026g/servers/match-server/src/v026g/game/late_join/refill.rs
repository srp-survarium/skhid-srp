//! The server's bots that left a match for humans come back when humans leave it ([`BotRefill`], `SRP_BOT_REFILL_S`), on each
//! poll of the roster ([`Game::refill_bots`]): a side with more players in it than its fill sends a bot out; one that lacks
//! players now or to come takes back the bot that has been out longest; a bot on its way back enters once every game has
//! played its leave. A side that lacks players and has no bot out asks the server for a new one
//! ([`Game::bots_to_ask_for`]): its place is added, every game installs it, and then the bot is made and comes in, or the
//! place is dropped ([`decide`] says which).

use std::cmp::Reverse;

use super::*;
use super::retire::Departures;
use crate::v026g::game::reentry::EntryWait;
use session::matchmaking_policy::{BotFill, BotSeats, FillGap};

/// Whether the match still asks the server for new bots, and what of its asks its log has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::v026g::game) enum BotAsks {
    /// By side of the fill ([`Game::fill_sides`]), the new bots said ([`Game::note_ask`]) of what the side still lacks.
    Asking { said: [usize; 2] },
    /// A new bot's place was not in every game in time ([`BOT_INSTALL_TIMEOUT`]): the match asks for no more.
    GaveUp,
}

impl BotAsks {
    pub(in crate::v026g::game) const NEW: Self = Self::Asking { said: [0; 2] };

    /// The roster grew: what was said is answered or moot, and a later ask is said anew.
    pub(super) fn roster_grew(&mut self) {
        if matches!(self, Self::Asking { .. }) {
            *self = Self::NEW;
        }
    }

    /// One poll of it, by side: the players the side is `short` of its fill, and the new bots it `wants` (none while none
    /// may come). Whether there is an ask to say: more than was said of a side that has been short since. So an ask that
    /// ended with its side whole is said anew, and one a shut or unseen door only held is not.
    fn hear(&mut self, short: [usize; 2], wants: [usize; 2]) -> bool {
        let Self::Asking { said } = self else {
            return false;
        };
        let mut anew = false;
        for ((said, short), wants) in said.iter_mut().zip(short).zip(wants) {
            let held = (*said).min(short);
            anew |= wants > held;
            *said = held.max(wants);
        }
        anew
    }
}

/// Why no bot comes into a side now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shut {
    /// No human's game is live.
    NoGame,
    /// Neither the countdown nor play.
    NotPlaying,
    /// The bots' map is not loaded: one that came now would only stand.
    NoMap,
    /// Where every player is alone: the leader is too near the mode's goal ([`Game::race_late`]).
    RaceLate,
    /// Too little of the match's time is left ([`policy::LOAD_MARGIN`]).
    LastSeconds,
    /// The team respawns no more.
    NoRespawn,
}

/// Whether a bot may come into a side now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    Open,
    /// No fresh world tells whether the team respawns: nothing comes in and nothing is given up until one does.
    Unseen,
    Shut(Shut),
}

/// A bot's place that is out, since the tick of its leave.
#[derive(Clone, Copy, Debug)]
struct OutBot {
    place: usize,
    left: u32,
}

/// What the games have of a new bot's place, and whether its time ([`BOT_INSTALL_TIMEOUT`]) is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Installed {
    /// A game that is waited for ([`Game::waits_for`]) still installs it.
    NotYet,
    /// And its time is up.
    TooLate,
    /// Every such game has it.
    Everywhere,
    /// And its time is up, the place not settled yet.
    Overdue,
}

/// How a bot on its way into the match got there.
#[derive(Clone, Copy, Debug)]
enum ComingFrom {
    /// Back to its own place, out since the tick `left`.
    Out { left: u32 },
    /// To a new place.
    New(Installed),
}

/// A bot's place on its way into the match since `since`: chosen to come back, or added.
#[derive(Clone, Copy, Debug)]
struct ComingBot {
    place: usize,
    since: u32,
    from: ComingFrom,
}

impl ComingBot {
    fn left(&self) -> Option<u32> {
        match self.from {
            ComingFrom::Out { left } => Some(left),
            ComingFrom::New(_) => None,
        }
    }
}

/// One side of the fill as [`decide`] sees it: a team, or where every player is alone the whole match.
#[derive(Debug)]
struct FillSide {
    door: Door,
    /// Those in it or to come, the bots on their way into it among these, against its fill.
    gap: FillGap,
    out: Vec<OutBot>,
    coming: Vec<ComingBot>,
}

impl FillSide {
    /// How many players it lacks.
    fn short(&self) -> usize {
        match self.gap {
            FillGap::Short(by) => by.get(),
            FillGap::Whole | FillGap::Over(_) => 0,
        }
    }
}

/// Why a bot on its way into the match stays out after all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StaysOut {
    Shut(Shut),
    /// Its side has its players without it.
    SideFull,
    /// Its new place is not in every game in time.
    NotInstalled,
    /// Every game has its new place, but no world told in time whether it may come in, or no game was live then.
    NotSettled,
}

impl StaysOut {
    fn why(self) -> &'static str {
        match self {
            Self::SideFull => "its side has its players without it",
            Self::NotInstalled => "a game did not install its place in time",
            Self::NotSettled => "it could not be judged in time",
            Self::Shut(Shut::NoGame) => "no player's game is live",
            Self::Shut(Shut::NotPlaying) => "the match is not being played",
            Self::Shut(Shut::NoMap) => "its map is not loaded",
            Self::Shut(Shut::RaceLate) => "the match is near its goal",
            Self::Shut(Shut::LastSeconds) => "the match is in its last seconds",
            Self::Shut(Shut::NoRespawn) => "its team respawns no more",
        }
    }
}

/// What becomes of a side's bots that are out or on their way into the match.
#[derive(Debug, Default, PartialEq, Eq)]
struct Decision {
    /// On their way in, to stay out: a new place is dropped.
    cancel: Vec<(usize, StaysOut)>,
    /// Out, to come back.
    choose: Vec<usize>,
    /// On their way back, the chosen among them: each enters once it can.
    enter: Vec<usize>,
    /// On a new place that every game has: each gets its bot.
    settle: Vec<usize>,
    /// A new place that every game has waits for a world to tell whether its team respawns: one is to be asked for.
    wants_world: bool,
}

/// A new place whose time is up is dropped: one not in every game, or one that no world or no live game lets the match
/// judge. With the door shut, every other bot on its way in stays out, but a new place still being installed (it is judged
/// once it is in the games) and one in the games while no game is live (which passes by itself, as an unseen door does).
/// Those past the side's fill stay out too, the one chosen last first; and through an open door a side short of players
/// takes back as many as it lacks, the longest out first (the lower place among equals), those on their way back may enter,
/// and a new place gets its bot.
fn decide(side: &FillSide) -> Decision {
    let out_of_time = |bot: &ComingBot| match (bot.from, side.door) {
        (ComingFrom::New(Installed::TooLate), _) => Some(StaysOut::NotInstalled),
        (ComingFrom::New(Installed::Overdue), Door::Unseen | Door::Shut(Shut::NoGame)) => Some(StaysOut::NotSettled),
        _ => None,
    };
    let mut cancel: Vec<(usize, StaysOut)> =
        side.coming.iter().filter_map(|bot| Some((bot.place, out_of_time(bot)?))).collect();
    let mut coming: Vec<ComingBot> = side.coming.iter().filter(|bot| out_of_time(bot).is_none()).copied().collect();
    coming.sort_unstable_by_key(|bot| Reverse((bot.since, bot.left(), bot.place)));
    let (short, over) = match side.gap {
        FillGap::Short(by) => (by.get(), 0),
        FillGap::Whole => (0, 0),
        FillGap::Over(by) => (0, by.get()),
    };
    // A place out of time leaves its side with one fewer.
    let mut over = over.saturating_sub(cancel.len());
    let mut staying = Vec::new();
    for bot in coming {
        let judged_by = |why: Shut| match bot.from {
            ComingFrom::New(Installed::NotYet) => false,
            ComingFrom::New(Installed::Everywhere) => why != Shut::NoGame,
            ComingFrom::New(Installed::TooLate | Installed::Overdue) | ComingFrom::Out { .. } => true,
        };
        let why = match side.door {
            Door::Shut(why) if judged_by(why) => Some(StaysOut::Shut(why)),
            Door::Shut(_) | Door::Open | Door::Unseen => (over > 0).then_some(StaysOut::SideFull),
        };
        match why {
            Some(why) => {
                over = over.saturating_sub(1);
                cancel.push((bot.place, why));
            }
            None => staying.push(bot),
        }
    }
    let in_every_game = |bot: &&ComingBot| matches!(bot.from, ComingFrom::New(Installed::Everywhere | Installed::Overdue));
    if side.door != Door::Open {
        let wants_world = side.door == Door::Unseen && staying.iter().any(|bot| in_every_game(&bot));
        return Decision { cancel, wants_world, ..Decision::default() };
    }
    let mut out = side.out.clone();
    out.sort_unstable_by_key(|bot| (bot.left, bot.place));
    let choose: Vec<usize> = out.iter().take(short).map(|bot| bot.place).collect();
    // In the order they set out.
    let back = staying.iter().rev().filter(|bot| matches!(bot.from, ComingFrom::Out { .. }));
    let enter = back.map(|bot| bot.place).chain(choose.iter().copied()).collect();
    let settle = staying.iter().rev().filter(in_every_game).map(|bot| bot.place).collect();
    Decision { cancel, choose, enter, settle, wants_world: false }
}

/// How many new bots `side` asks the server for: as many as it lacks, while one may come in and no bot of its own is out to
/// be taken back.
fn wanted(side: &FillSide) -> usize {
    match side.gap {
        FillGap::Short(by) if side.door == Door::Open && side.out.is_empty() => by.get(),
        FillGap::Short(_) | FillGap::Whole | FillGap::Over(_) => 0,
    }
}

/// The new bots the `sides` of `fill` ask for.
fn asked(fill: BotFill, sides: &[FillSide]) -> BotSeats {
    let of_side = |side: usize| sides.get(side).map_or(0, wanted);
    match fill {
        BotFill::Teams(_) => BotSeats::Teams(std::array::from_fn(of_side)),
        BotFill::Own(_) => BotSeats::Own(of_side(0)),
    }
}

impl Game {
    /// The bots' refill, after a group's entry on each poll of the roster: nothing with it off or in a match no bots fill.
    pub(super) fn refill_bots(&mut self, clock: u32, now: Instant) {
        let Some(fill) = self.refilled_to() else {
            return;
        };
        let Departures { leaving, passed_over } = self.bots_past_the_fill(fill, clock);
        for bot in leaving {
            let at = self.leave_tick(bot, now);
            let at = self.roster_change(None, bot, false, at, now);
            log::info!(
                "Match {:#x}: bot {bot} leaves at {at} ms: its side has more players in it than the match's fill",
                self.id
            );
        }
        self.hurry_entries(&passed_over, clock, now);
        if !self.places.any_bot_away() {
            return;
        }
        let mut awaits_world = false;
        for side in self.fill_sides(fill, clock, now) {
            let Decision { cancel, choose, enter, settle, wants_world } = decide(&side);
            awaits_world |= wants_world;
            for (bot, why) in cancel {
                self.keep_out(bot, why);
            }
            for bot in choose {
                if self.places.choose(bot, clock).is_err() {
                    log::error!("Match {:#x}: player {bot} was to come back, but is no bot that is out", self.id);
                    debug_assert!(false, "a place chosen that was not out");
                    continue;
                }
                log::info!("Match {:#x}: bot {bot} is to come back: its side is short of the match's fill", self.id);
            }
            for bot in enter {
                self.enter_returning(bot, clock, now);
            }
            for bot in settle {
                self.settle_new_bot(bot, clock);
            }
        }
        // With no bot in the match a world is asked for seldom (`Game::driven_refresh`), and a new place would wait for one.
        if awaits_world {
            self.request_upload(usize::MAX, now, RESYNC_REQUEST_GAP);
        }
    }

    /// The bot on its way into the match at `bot` stays out of it.
    fn keep_out(&mut self, bot: usize, why: StaysOut) {
        if self.places.cancel(bot).is_err() {
            log::error!("Match {:#x}: player {bot} was to stay out, but is no bot on its way into the match", self.id);
            debug_assert!(false, "a place kept out that was on no way in");
            return;
        }
        let asks_no_more = if why == StaysOut::NotInstalled {
            self.bot_asks = BotAsks::GaveUp;
            "; the match asks for no more bots"
        } else {
            ""
        };
        if matches!(self.places.bot(bot), Some(BotPlace::Dropped)) {
            log::info!("Match {:#x}: bot {bot}'s new place is dropped: {}{asks_no_more}", self.id, why.why());
        } else {
            log::info!("Match {:#x}: bot {bot} stays out after all: {}", self.id, why.why());
        }
    }

    /// TEST ONLY: the player of the place at `index` is noted in the match, or out of it, at the tick `at`: what the sides
    /// are counted by.
    #[cfg(test)]
    pub(crate) fn note_player(&mut self, index: usize, is_in: bool, at: u32) {
        if is_in {
            self.places.entered(index, at).expect("a player's place");
        } else {
            self.places.left(index, at);
        }
    }

    /// The fill the refill holds the match to; none with it off, or in a match no bots fill.
    fn refilled_to(&self) -> Option<BotFill> {
        match self.settings.timing.bot_refill {
            BotRefill::Off => None,
            BotRefill::On { .. } => self.formed.bots.map(|bots| bots.fill),
        }
    }

    /// The bots the match asks the server for now ([`crate::v026g::registry::Open::wants`]): new ones, on new places, for
    /// the sides short of players that have none of their own out. None once a new bot's place was not in every game in
    /// time.
    pub(super) fn bots_to_ask_for(&self, clock: u32, now: Instant) -> BotSeats {
        match self.refilled_to() {
            Some(fill) => self.asked_of(fill, &self.fill_sides(fill, clock, now)),
            None => BotSeats::NONE,
        }
    }

    /// [`Self::bots_to_ask_for`] of the `sides` of `fill` as they stand.
    fn asked_of(&self, fill: BotFill, sides: &[FillSide]) -> BotSeats {
        match self.bot_asks {
            BotAsks::Asking { .. } => asked(fill, sides),
            BotAsks::GaveUp => BotSeats::NONE,
        }
    }

    /// Says what bots the match begins to ask for, once an ask ([`BotAsks::hear`]).
    pub(super) fn note_ask(&mut self, now: Instant) {
        let Some(fill) = self.refilled_to() else {
            return;
        };
        let sides = self.fill_sides(fill, self.clock(now), now);
        let short = std::array::from_fn(|side| sides.get(side).map_or(0, FillSide::short));
        let wants = self.open_until(now).map_or(BotSeats::NONE, |_| self.asked_of(fill, &sides));
        let by_side = match wants {
            BotSeats::Teams(teams) => teams,
            BotSeats::Own(bots) => [bots, 0],
        };
        if self.bot_asks.hear(short, by_side) {
            log::info!("Match {:#x}: asks the server for new bots: {wants:?}", self.id);
        }
    }

    /// The sides of `fill` as they stand: each of two teams, or the whole match where every player is alone.
    fn fill_sides(&self, fill: BotFill, clock: u32, now: Instant) -> Vec<FillSide> {
        let shut = self.shut_to_bots(now);
        // The players in a side or to come, its bots out and its bots on their way into it.
        let tally = |of_side: &dyn Fn(usize) -> bool| {
            let mut expected = 0;
            let mut out = Vec::new();
            let mut coming = Vec::new();
            for place in (0..self.players()).filter(|&place| of_side(place)) {
                let state = self.place_state(place, clock);
                expected += usize::from(state.is_expected());
                match state {
                    PlaceState::Bot(&BotPlace::Out { left }) => out.push(OutBot { place, left }),
                    PlaceState::Bot(&BotPlace::Returning { left, since }) => {
                        coming.push(ComingBot { place, since, from: ComingFrom::Out { left } });
                    }
                    PlaceState::Bot(&BotPlace::Installing { since }) => {
                        let installed = self.installed(place, since, clock);
                        coming.push(ComingBot { place, since, from: ComingFrom::New(installed) });
                    }
                    PlaceState::Bot(BotPlace::Coming(_) | BotPlace::In { .. } | BotPlace::Dropped)
                    | PlaceState::Human(_) => {}
                }
            }
            (expected, out, coming)
        };
        match fill {
            BotFill::Teams(fill) => {
                let [first, second] = [Team::First, Team::Second]
                    .map(|team| tally(&|place| Team::of(self.formed.places[place].team) == Some(team)));
                let gaps = fill.gaps([first.0, second.0]);
                [(Team::First, first), (Team::Second, second)]
                    .into_iter()
                    .map(|(team, (_, out, coming))| FillSide {
                        door: shut.map_or_else(|| self.team_door(team, clock), Door::Shut),
                        gap: gaps[team.index()],
                        out,
                        coming,
                    })
                    .collect()
            }
            BotFill::Own(fill) => {
                let (expected, out, coming) = tally(&|_| true);
                vec![FillSide {
                    door: shut.map_or(Door::Open, Door::Shut),
                    gap: fill.gap(expected),
                    out,
                    coming,
                }]
            }
        }
    }

    /// What the games have of the new bot's place at `index`, added at `since`.
    fn installed(&self, index: usize, since: u32, clock: u32) -> Installed {
        let everywhere = !self.peers.iter().flatten().any(|peer| Self::waits_for(peer, index));
        let time_up = u128::from(clock.saturating_sub(since)) >= BOT_INSTALL_TIMEOUT.as_millis();
        match (everywhere, time_up) {
            (false, false) => Installed::NotYet,
            (false, true) => Installed::TooLate,
            (true, false) => Installed::Everywhere,
            (true, true) => Installed::Overdue,
        }
    }

    /// Why no bot comes into the match now, whatever its side; `None`: one may. A match that makes room for newcomers or
    /// not ([`Self::replaces_bots`]) is no matter: with every bot out it has none to make room with. A match that is ending
    /// is not asked: its roster is not polled ([`Self::poll_roster`]).
    fn shut_to_bots(&self, now: Instant) -> Option<Shut> {
        if !matches!(self.rule.state, rules::state::COUNTDOWN | rules::state::IN_PROCESS) {
            Some(Shut::NotPlaying)
        } else if self.live() == 0 {
            Some(Shut::NoGame)
        } else if self.walkers.as_ref().is_some_and(|walkers| !walkers.map_ready()) {
            Some(Shut::NoMap)
        } else if self.race_late() {
            Some(Shut::RaceLate)
        } else if self.time_to_come_in(now).is_err() {
            Some(Shut::LastSeconds)
        } else {
            None
        }
    }

    /// Whether `team` respawns, by the rules of the newest trusted world if it is fresh: a bot that came into a team that
    /// does not would only watch.
    fn team_door(&self, team: Team, clock: u32) -> Door {
        let rules = self
            .state
            .as_ref()
            .filter(|state| clock.saturating_sub(state.time) <= FRESH_SNAPSHOT_MS)
            .and_then(|state| state.rules.as_ref());
        match rules {
            Some(rules) if rules.team_respawn[team.index()] => Door::Open,
            Some(_) => Door::Shut(Shut::NoRespawn),
            None => Door::Unseen,
        }
    }

    /// Sends the entry of the bot at `index`, on its way back, once every game has played its leave. A game that has not for
    /// long enough since the bot was chosen is started again from a world with the entry, while another can give it one
    /// ([`Self::restart_behind`]).
    fn enter_returning(&mut self, index: usize, clock: u32, now: Instant) {
        let Some(&BotPlace::Returning { since, .. }) = self.places.bot(index) else {
            return;
        };
        let at = self.entry_tick(index, now);
        match self.entry_wait(index) {
            None => {}
            Some(EntryWait::LeaveNotPlayed { behind }) => {
                let waited = Duration::from_millis(u64::from(clock.saturating_sub(since)));
                if !self.restart_behind(&behind, waited, at, "a place's last leave", now) {
                    return;
                }
            }
            // A stand-in is in a human's place alone.
            Some(EntryWait::StandsIn) => return,
        }
        let at = self.bot_comes_back(index, at, now);
        log::info!("Match {:#x}: player {index} (the server's bot) comes back: entry at {at} ms", self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(by: usize) -> FillGap {
        FillGap::Short(by.try_into().expect("some"))
    }

    fn over(by: usize) -> FillGap {
        FillGap::Over(by.try_into().expect("some"))
    }

    /// A side that stands at `gap`, the bots of places `out` (place, tick of the leave) and `returning` (place, chosen
    /// at).
    fn side(door: Door, gap: FillGap, out: &[(usize, u32)], returning: &[(usize, u32)]) -> FillSide {
        let back = |&(place, since)| ComingBot { place, since, from: ComingFrom::Out { left: 0 } };
        FillSide {
            door,
            gap,
            out: out.iter().map(|&(place, left)| OutBot { place, left }).collect(),
            coming: returning.iter().map(back).collect(),
        }
    }

    /// `side` with the new places `added` (place, added at, what the games have of it) on their way in too.
    fn with_new(mut side: FillSide, added: &[(usize, u32, Installed)]) -> FillSide {
        let new = |&(place, since, installed)| ComingBot { place, since, from: ComingFrom::New(installed) };
        side.coming.extend(added.iter().map(new));
        side
    }

    fn decision(cancel: &[(usize, StaysOut)], choose: &[usize], enter: &[usize]) -> Decision {
        Decision { cancel: cancel.to_vec(), choose: choose.to_vec(), enter: enter.to_vec(), ..Decision::default() }
    }

    fn settles(settle: &[usize]) -> Decision {
        Decision { settle: settle.to_vec(), ..Decision::default() }
    }

    #[test]
    fn a_side_short_takes_back_the_bots_longest_out() {
        let out = [(3, 500), (5, 200), (4, 200)];
        assert_eq!(decide(&side(Door::Open, short(1), &out, &[])), decision(&[], &[4], &[4]));
        assert_eq!(decide(&side(Door::Open, short(2), &out, &[])), decision(&[], &[4, 5], &[4, 5]));
        assert_eq!(decide(&side(Door::Open, short(4), &out, &[])), decision(&[], &[4, 5, 3], &[4, 5, 3]));
        assert_eq!(decide(&side(Door::Open, FillGap::Whole, &out, &[])), decision(&[], &[], &[]));
    }

    /// The bot on its way back is one of its side's: it enters while nothing changes, and a second is not chosen for the
    /// place it takes.
    #[test]
    fn a_bot_on_its_way_back_enters_unless_its_side_fills_without_it() {
        let out = [(3, 500)];
        assert_eq!(decide(&side(Door::Open, FillGap::Whole, &out, &[(1, 10)])), decision(&[], &[], &[1]));
        // The human is back: the side has one too many with the bot.
        assert_eq!(
            decide(&side(Door::Open, over(1), &out, &[(1, 10)])),
            decision(&[(1, StaysOut::SideFull)], &[], &[])
        );
        // Two on their way, one human back: the one chosen last stays out.
        assert_eq!(
            decide(&side(Door::Open, over(1), &[], &[(1, 10), (2, 20)])),
            decision(&[(2, StaysOut::SideFull)], &[], &[1])
        );
    }

    /// A new place gets its bot once every game has it, through an open door.
    #[test]
    fn a_new_place_is_settled_once_every_game_has_it() {
        let added = |door, installed| with_new(side(door, FillGap::Whole, &[], &[]), &[(4, 10, installed)]);
        assert_eq!(decide(&added(Door::Open, Installed::NotYet)), decision(&[], &[], &[]));
        assert_eq!(decide(&added(Door::Open, Installed::Everywhere)), settles(&[4]));
        // Till a world tells whether the team respawns it waits, and one is asked for.
        let asks_a_world = Decision { wants_world: true, ..Decision::default() };
        assert_eq!(decide(&added(Door::Unseen, Installed::Everywhere)), asks_a_world);
        assert_eq!(decide(&added(Door::Unseen, Installed::NotYet)), decision(&[], &[], &[]));
        // And through a moment with no game live, which tells nothing.
        assert_eq!(decide(&added(Door::Shut(Shut::NoGame), Installed::Everywhere)), decision(&[], &[], &[]));
        // The door is asked once the place is in the games, not before.
        assert_eq!(decide(&added(Door::Shut(Shut::NoRespawn), Installed::NotYet)), decision(&[], &[], &[]));
        assert_eq!(
            decide(&added(Door::Shut(Shut::NoRespawn), Installed::Everywhere)),
            decision(&[(4, StaysOut::Shut(Shut::NoRespawn))], &[], &[])
        );
        for door in [Door::Open, Door::Unseen, Door::Shut(Shut::LastSeconds)] {
            assert_eq!(decide(&added(door, Installed::TooLate)), decision(&[(4, StaysOut::NotInstalled)], &[], &[]));
        }
    }

    /// A new place in every game whose time is up is judged one last time: it gets its bot through an open door, and is
    /// dropped otherwise, with what shuts the door or, where nothing tells, for its time.
    #[test]
    fn a_new_place_out_of_time_is_settled_only_through_an_open_door() {
        let added = |door| with_new(side(door, FillGap::Whole, &[], &[]), &[(4, 10, Installed::Overdue)]);
        let dropped = |why| decision(&[(4, why)], &[], &[]);
        assert_eq!(decide(&added(Door::Open)), settles(&[4]));
        assert_eq!(decide(&added(Door::Unseen)), dropped(StaysOut::NotSettled));
        assert_eq!(decide(&added(Door::Shut(Shut::NoGame))), dropped(StaysOut::NotSettled));
        assert_eq!(decide(&added(Door::Shut(Shut::LastSeconds))), dropped(StaysOut::Shut(Shut::LastSeconds)));
    }

    /// An ask is said once: not again when a door that shut or went unseen opens again, but anew once its side was whole,
    /// once the roster grew, or when a side asks for more.
    #[test]
    fn an_ask_is_said_once_until_its_side_is_whole() {
        let mut asks = BotAsks::NEW;
        assert!(!asks.hear([0, 0], [0, 0]));
        assert!(asks.hear([1, 0], [1, 0]));
        assert!(!asks.hear([1, 0], [1, 0]));
        assert!(!asks.hear([1, 0], [0, 0]), "the door is unseen");
        assert!(!asks.hear([1, 0], [1, 0]));
        assert!(!asks.hear([0, 0], [0, 0]), "the player is back");
        assert!(asks.hear([1, 0], [1, 0]));
        assert!(asks.hear([2, 0], [2, 0]));
        assert!(asks.hear([2, 1], [2, 1]));
        assert!(!asks.hear([1, 1], [1, 1]));
        asks.roster_grew();
        assert!(asks.hear([1, 1], [1, 1]));
        let mut gave_up = BotAsks::GaveUp;
        gave_up.roster_grew();
        assert!(!gave_up.hear([1, 0], [1, 0]));
    }

    /// A side that fills without it gives up the bot that set out last, a new one or one on its way back, a new place also
    /// while the games still install it; a place out of time leaves its side with one fewer.
    #[test]
    fn a_side_that_fills_gives_up_the_bot_that_set_out_last() {
        let both = |gap, installed| with_new(side(Door::Open, gap, &[], &[(1, 10)]), &[(4, 20, installed)]);
        assert_eq!(
            decide(&both(over(1), Installed::NotYet)),
            decision(&[(4, StaysOut::SideFull)], &[], &[1])
        );
        assert_eq!(
            decide(&both(over(2), Installed::Everywhere)),
            decision(&[(4, StaysOut::SideFull), (1, StaysOut::SideFull)], &[], &[])
        );
        assert_eq!(
            decide(&both(over(1), Installed::TooLate)),
            decision(&[(4, StaysOut::NotInstalled)], &[], &[1])
        );
    }

    /// A side asks for a new bot for each player it lacks, but not while it has one of its own out, nor past a shut or
    /// unseen door.
    #[test]
    fn a_side_short_with_no_bot_out_asks_for_new_ones() {
        assert_eq!(wanted(&side(Door::Open, short(2), &[], &[])), 2);
        assert_eq!(wanted(&side(Door::Open, short(1), &[], &[(1, 10)])), 1, "another is on its way back");
        assert_eq!(wanted(&side(Door::Open, short(2), &[(3, 500)], &[])), 0, "its own comes back first");
        assert_eq!(wanted(&side(Door::Unseen, short(2), &[], &[])), 0);
        assert_eq!(wanted(&side(Door::Shut(Shut::NotPlaying), short(2), &[], &[])), 0);
        assert_eq!(wanted(&side(Door::Open, FillGap::Whole, &[], &[])), 0);
        assert_eq!(wanted(&side(Door::Open, over(1), &[], &[])), 0);
        let teams = BotFill::Teams(session::matchmaking_policy::TeamFill { a_side: 4 });
        let sides = [side(Door::Open, short(1), &[], &[]), side(Door::Open, short(3), &[], &[])];
        assert_eq!(asked(teams, &sides), BotSeats::Teams([1, 3]));
        let alone = BotFill::Own(session::matchmaking_policy::OwnFill { start_in_all: 8, cap_in_all: 16 });
        assert_eq!(asked(alone, &sides[1..]), BotSeats::Own(3));
    }

    #[test]
    fn a_shut_door_keeps_every_bot_out_and_an_unseen_one_holds_them() {
        let (out, returning) = ([(3, 500)], [(1, 10), (2, 20)]);
        for why in [Shut::NoGame, Shut::NotPlaying, Shut::NoMap, Shut::RaceLate, Shut::LastSeconds, Shut::NoRespawn] {
            assert_eq!(
                decide(&side(Door::Shut(why), short(1), &out, &returning)),
                decision(&[(2, StaysOut::Shut(why)), (1, StaysOut::Shut(why))], &[], &[])
            );
        }
        // No world says yet: nobody comes in, nobody is given up but those past the fill.
        assert_eq!(decide(&side(Door::Unseen, short(1), &out, &returning)), decision(&[], &[], &[]));
        assert_eq!(
            decide(&side(Door::Unseen, over(1), &out, &returning)),
            decision(&[(2, StaysOut::SideFull)], &[], &[])
        );
    }
}

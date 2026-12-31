//! The server's bots that left a match for humans come back when humans leave it ([`BotRefill`], `SRP_BOT_REFILL_S`), on each
//! poll of the roster ([`Game::refill_bots`]): a side with more players in it than its fill sends a bot out; one that lacks
//! players now or to come takes back the bot that has been out longest; a bot on its way back enters once every game has
//! played its leave ([`decide`] says which).

use std::cmp::Reverse;

use super::*;
use super::retire::Departures;
use crate::v026g::game::places::PlaceState;
use crate::v026g::game::reentry::EntryWait;
use session::matchmaking_policy::{BotFill, FillGap};

/// Why no bot comes back to a side now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shut {
    /// No human's game is live.
    NoGame,
    /// Neither the countdown nor play.
    NotPlaying,
    /// Where every player is alone: the leader is too near the mode's goal ([`Game::race_late`]).
    RaceLate,
    /// Too little of the match's time is left ([`policy::LOAD_MARGIN`]).
    LastSeconds,
    /// The team respawns no more.
    NoRespawn,
}

/// Whether a bot may come back to a side now.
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

/// A bot's place on its way back, chosen at `since`.
#[derive(Clone, Copy, Debug)]
struct ReturningBot {
    place: usize,
    left: u32,
    since: u32,
}

/// One side of the fill as [`decide`] sees it: a team, or where every player is alone the whole match.
#[derive(Debug)]
struct FillSide {
    door: Door,
    /// Those in it or to come, the bots on their way back among these, against its fill.
    gap: FillGap,
    out: Vec<OutBot>,
    returning: Vec<ReturningBot>,
}

/// Why a bot on its way back stays out after all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StaysOut {
    Shut(Shut),
    /// Its side has its players without it.
    SideFull,
}

impl StaysOut {
    fn why(self) -> &'static str {
        match self {
            Self::SideFull => "its side has its players without it",
            Self::Shut(Shut::NoGame) => "no player's game is live",
            Self::Shut(Shut::NotPlaying) => "the match is not being played",
            Self::Shut(Shut::RaceLate) => "the match is near its goal",
            Self::Shut(Shut::LastSeconds) => "the match is in its last seconds",
            Self::Shut(Shut::NoRespawn) => "its team respawns no more",
        }
    }
}

/// What becomes of a side's bots that are out or on their way back.
#[derive(Debug, Default, PartialEq, Eq)]
struct Decision {
    /// On their way back, to stay out.
    cancel: Vec<(usize, StaysOut)>,
    /// Out, to come back.
    choose: Vec<usize>,
    /// On their way back, the chosen among them: each enters once it can.
    enter: Vec<usize>,
}

/// With the door shut, every bot on its way back stays out. Else those past the side's fill do, the one chosen last first;
/// and through an open door a side short of players takes back as many as it lacks, the longest out first (the lower place
/// among equals), and those on their way back may enter.
fn decide(side: &FillSide) -> Decision {
    let mut returning = side.returning.clone();
    returning.sort_unstable_by_key(|bot| Reverse((bot.since, bot.left, bot.place)));
    let (short, over) = match side.gap {
        FillGap::Short(by) => (by.get(), 0),
        FillGap::Whole => (0, 0),
        FillGap::Over(by) => (0, by.get()),
    };
    let (cancelled, why) = match side.door {
        Door::Shut(why) => (returning.len(), StaysOut::Shut(why)),
        Door::Open | Door::Unseen => (over.min(returning.len()), StaysOut::SideFull),
    };
    let (staying, coming) = returning.split_at(cancelled);
    let cancel = staying.iter().map(|bot| (bot.place, why)).collect();
    if side.door != Door::Open {
        return Decision { cancel, ..Decision::default() };
    }
    let mut out = side.out.clone();
    out.sort_unstable_by_key(|bot| (bot.left, bot.place));
    let choose: Vec<usize> = out.iter().take(short).map(|bot| bot.place).collect();
    let enter = coming.iter().rev().map(|bot| bot.place).chain(choose.iter().copied()).collect();
    Decision { cancel, choose, enter }
}

impl Game {
    /// The bots' refill, after a group's entry on each poll of the roster: nothing with it off or in a match no bots fill.
    pub(super) fn refill_bots(&mut self, clock: u32, now: Instant) {
        let (BotRefill::On { .. }, Some(fill)) = (self.settings.timing.bot_refill, self.formed.bot_fill) else {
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
        for side in self.fill_sides(fill, clock, now) {
            let Decision { cancel, choose, enter } = decide(&side);
            for (bot, why) in cancel {
                if self.places.cancel(bot).is_err() {
                    log::error!("Match {:#x}: player {bot} was to stay out, but is no bot on its way back", self.id);
                    debug_assert!(false, "a place kept out that was not returning");
                    continue;
                }
                log::info!("Match {:#x}: bot {bot} stays out after all: {}", self.id, why.why());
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
        }
    }

    /// The sides of `fill` as they stand: each of two teams, or the whole match where every player is alone.
    fn fill_sides(&self, fill: BotFill, clock: u32, now: Instant) -> Vec<FillSide> {
        let shut = self.shut_to_bots(now);
        // The players in a side or to come, its bots out and its bots on their way back.
        let tally = |of_side: &dyn Fn(usize) -> bool| {
            let mut expected = 0;
            let mut out = Vec::new();
            let mut returning = Vec::new();
            for place in (0..self.players()).filter(|&place| of_side(place)) {
                let state = self.place_state(place, clock);
                expected += usize::from(state.is_expected());
                match state {
                    PlaceState::Bot(&BotPlace::Out { left }) => out.push(OutBot { place, left }),
                    PlaceState::Bot(&BotPlace::Returning { left, since }) => {
                        returning.push(ReturningBot { place, left, since });
                    }
                    PlaceState::Bot(BotPlace::Coming(_) | BotPlace::In { .. }) | PlaceState::Human(_) => {}
                }
            }
            (expected, out, returning)
        };
        match fill {
            BotFill::Teams(fill) => {
                let [first, second] = [Team::First, Team::Second]
                    .map(|team| tally(&|place| Team::of(self.formed.places[place].team) == Some(team)));
                let gaps = fill.gaps([first.0, second.0]);
                [(Team::First, first), (Team::Second, second)]
                    .into_iter()
                    .map(|(team, (_, out, returning))| FillSide {
                        door: shut.map_or_else(|| self.team_door(team, clock), Door::Shut),
                        gap: gaps[team.index()],
                        out,
                        returning,
                    })
                    .collect()
            }
            BotFill::Own(fill) => {
                let (expected, out, returning) = tally(&|_| true);
                vec![FillSide {
                    door: shut.map_or(Door::Open, Door::Shut),
                    gap: fill.gap(expected),
                    out,
                    returning,
                }]
            }
        }
    }

    /// Why no bot comes back to the match now, whatever its side; `None`: one may. A match that makes room for newcomers or
    /// not ([`Self::replaces_bots`]) is no matter: with every bot out it has none to make room with. A match that is ending
    /// is not asked: its roster is not polled ([`Self::poll_roster`]).
    fn shut_to_bots(&self, now: Instant) -> Option<Shut> {
        if !matches!(self.rule.state, rules::state::COUNTDOWN | rules::state::IN_PROCESS) {
            Some(Shut::NotPlaying)
        } else if self.live() == 0 {
            Some(Shut::NoGame)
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
        FillSide {
            door,
            gap,
            out: out.iter().map(|&(place, left)| OutBot { place, left }).collect(),
            returning: returning.iter().map(|&(place, since)| ReturningBot { place, left: 0, since }).collect(),
        }
    }

    fn decision(cancel: &[(usize, StaysOut)], choose: &[usize], enter: &[usize]) -> Decision {
        Decision { cancel: cancel.to_vec(), choose: choose.to_vec(), enter: enter.to_vec() }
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

    #[test]
    fn a_shut_door_keeps_every_bot_out_and_an_unseen_one_holds_them() {
        let (out, returning) = ([(3, 500)], [(1, 10), (2, 20)]);
        for why in [Shut::NoGame, Shut::NotPlaying, Shut::RaceLate, Shut::LastSeconds, Shut::NoRespawn] {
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

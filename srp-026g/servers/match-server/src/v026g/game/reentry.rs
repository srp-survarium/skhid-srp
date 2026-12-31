//! A place is entered again only after its last leave was played.
//!
//! A game takes a roster change by who was in its match after the newest change it has **played**
//! before the new one's tick (the players-mask history, core+0x12280): a leave only of a place that
//! is in (`leave_match` 0x2D18A0, 0x2D1B4B..0x2D1B9D), an entry only of one that is not
//! (`enter_match` 0x2D1470, 0x2D183A..0x2D186E). Any other is dropped: no log line, and no second
//! try, for the server sends it once. A leave that has come but lies ahead is in another list and
//! does not count. So an entry that reaches a game before it played the place's leave is lost there,
//! and the player is in no world of that game.
//!
//! - **The entry waits** ([`EntryWait`], and a stand-in's in `start`) until every game in the match has shown a tick at or past
//!   the place's last leave ([`Game::not_played`]). The player's game has loaded by then as a rule
//!   and stands in [`Stage::EntryHeld`]; most leaves are played long before, and nothing waits.
//! - **A game that stands still** is waited for [`ENTRY_WAIT_CAP`], then started again from a world
//!   of the entry's tick or later ([`Game::start_past`]), and the entry goes. An earlier world would
//!   not do: the entry would come with its replay, before the world is loaded, while its history
//!   still has the place in. A game that no other could give a world is waited for as long as it
//!   takes: its world is the only one the player could start from, too.
//! - **A bot's leave that is wanted** and waits for a game to play the bot's entry (`late_join`'s
//!   `retire`) restarts such a game by the same rule; the leave itself still waits.

use super::*;

/// How long a game is waited for that has not played a roster change something waits on: a place's
/// leave, before the place is entered again, or a bot's entry, before the bot is sent out again. One
/// that has not by then stands still: a change is sent [`ROSTER_LEAD_MS`] ahead, and a game shows a
/// tick half a second after it.
const ENTRY_WAIT_CAP: Duration = Duration::from_secs(2);

/// Why the next entry of a place waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum EntryWait {
    /// The place stands in (`start`), its leave not sent yet.
    StandsIn,
    /// These games have not shown that they played its last leave.
    LeaveNotPlayed { behind: Vec<usize> },
}

impl Game {
    /// The games in the match that have not shown that they played the tick `at`: by hash reports
    /// that go on (of ticks an event horizon behind their present), or by a world they loaded. One
    /// that stands still may report its one tick again and again, which after some seconds reads as
    /// a later one: that shows nothing. One that is being started again counts: its history is the
    /// one it had, until its world is loaded.
    pub(super) fn not_played(&self, at: u32) -> Vec<usize> {
        (0..self.peers.len())
            .filter(|&index| {
                !self.is_bot(index)
                    && self.peers[index].as_ref().is_some_and(|peer| {
                        peer.stage.simulates() && peer.played_tick.is_none_or(|played| played < at)
                    })
            })
            .collect()
    }

    /// The tick of the place's last leave; none for a place never entered, or in the match.
    pub(super) fn last_leave(&self, index: usize) -> Option<u32> {
        let &(at, _, entered) = self.events.iter().rev().find(|(_, who, _)| *who == index)?;
        (!entered).then_some(at)
    }

    /// What the next entry of the place waits for, if anything. A place never entered, or in the
    /// match, waits for nothing.
    pub(super) fn entry_wait(&self, index: usize) -> Option<EntryWait> {
        if self.stands_in(index) {
            return Some(EntryWait::StandsIn);
        }
        let behind = self.not_played(self.last_leave(index)?);
        (!behind.is_empty()).then_some(EntryWait::LeaveNotPlayed { behind })
    }

    /// The game at `index` has loaded: it starts, or waits for its place.
    pub(super) fn loaded(&mut self, index: usize, now: Instant) {
        let Some(wait) = self.entry_wait(index) else {
            self.start_entering(index, now);
            return;
        };
        if let Some(peer) = self.peers[index].as_mut() {
            peer.stage = Stage::EntryHeld { since: now };
        }
        log::info!(
            "Match {:#x}: player {index}'s game waits for its place: {}",
            self.id,
            match wait {
                EntryWait::StandsIn => "a stand-in is in it".to_owned(),
                EntryWait::LeaveNotPlayed { behind } =>
                    format!("players {behind:?} have not played its last leave"),
            }
        );
    }

    /// A game held since `since` starts once its place is free for it.
    pub(super) fn poll_held_entry(&mut self, index: usize, since: Instant, now: Instant) {
        match self.entry_wait(index) {
            None => {}
            Some(EntryWait::StandsIn) => {
                // Its wait for the leave begins with the leave.
                if let Some(peer) = self.peers[index].as_mut() {
                    peer.stage = Stage::EntryHeld { since: now };
                }
                return;
            }
            Some(EntryWait::LeaveNotPlayed { behind }) => {
                let waited = now.saturating_duration_since(since);
                let at = self.entry_tick(index, now);
                if !self.restart_behind(&behind, waited, at, "a place's last leave", now) {
                    return;
                }
            }
        }
        self.start_entering(index, now);
    }

    /// The game at `index` starts, its place free: a player back in the match enters for the others
    /// first.
    fn start_entering(&mut self, index: usize, now: Instant) {
        if self.returns(index) {
            self.enter_early(index, now);
        }
        self.start_sync(index, true, now);
    }

    /// Starts the games `behind`, which have not played `what`, again from a world of the tick `at`
    /// or later, once they were waited for long enough; whether it did (an entry then goes past
    /// them). Not while one of them has nobody to give it a world.
    pub(super) fn restart_behind(
        &mut self,
        behind: &[usize],
        waited: Duration,
        at: u32,
        what: &str,
        now: Instant,
    ) -> bool {
        let another =
            |game: usize| self.possible_sources(game).iter().any(|source| !behind.contains(source));
        if waited < ENTRY_WAIT_CAP || !behind.iter().all(|&game| another(game)) {
            return false;
        }
        for &game in behind {
            self.start_past(game, at, what, now);
        }
        true
    }

    /// The game at `index` has not played `what` in time: it is started again, from a world of the
    /// tick `at` or later, which holds whatever of the roster it missed. One that is being started
    /// again already, its world not on its way yet, takes such a world.
    pub(super) fn start_past(&mut self, index: usize, at: u32, what: &str, now: Instant) {
        let id = self.id;
        let Some(peer) = self.peers[index].as_mut() else {
            return;
        };
        peer.resync_floor = peer.resync_floor.max(at);
        if peer.stage != Stage::Live {
            return;
        }
        log::warn!(
            "Match {id:#x}: player {index} has shown no tick past {what} in time (its last {:?}); \
             resynced from a world of {at} ms or later",
            peer.played_tick
        );
        peer.last_resync = Some(now);
        peer.resyncs += 1;
        self.start_sync(index, false, now);
    }
}

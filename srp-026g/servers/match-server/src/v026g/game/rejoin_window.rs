//! The places held for players whose link went silent, so that their games can come back to them.
//!
//! Live, 2026-12-05: a player on a relay timed out three times in an hour
//! (pings of 110-120 ms right before each), and each time his match was
//! over on the spot ("everyone left", `MatchEnd::Deserted`, no rewards),
//! one of them 13 minutes in. He was back in the lobby about 10 s later,
//! and the match was gone.
//!
//! So a match against the server's bots does not give the place of a player who **times out** up at once:
//! - no leave goes out for him, the registry and the lobby keep his seat, his body stays in the world as a game leaves a player
//!   whose link went quiet, and the match is not "left by everyone";
//! - his game comes back to that place the way a player with a seat always does: the lobby sends it back
//!   (`lobby_server::v026g::dead_line`, or his Play), its 0xD8 finds the seat, and [`Game::attach`] puts it in the place. It starts from
//!   the newest world, which has its player (no entry is sent to it: `Peer::entered_early`). With no other game simulating, that is
//!   the last world it uploaded before its link went quiet (`usable_snapshot` takes any for a game alone);
//! - if nobody is back within the window the place leaves.
//!
//! How long, and whose:
//! - a match against bots holds the place of its **last** player alone, for `Timing::pvb_rejoin` (`SRP_PVB_REJOIN_S`, 30 s unless set).
//!   The bots play on. The hold ends as soon as another player's game comes in;
//! - a mission holds the place of **every** player, for `Timing::mission_rejoin` (`SRP_MISSION_REJOIN_S`, 180 s unless set). While one
//!   of his mates is there it goes on, and its men neither see nor hear the one who is away. Without anybody it stands still
//!   ([`super::standstill`]), and gives their places up when it has stood still for as long as it may.
//!
//! 0 s: no place is held. Never for a player who left by his own word (0xE0), nor for one removed as idle (`afk_watch`).

use std::time::{Duration, Instant};

use super::{Game, Stage};
use crate::v026g::registry::{MatchEnd, RejoinHold};

/// The places held now.
#[derive(Default)]
pub(super) struct Window {
    held: Vec<Held>,
    /// The holds as the server was last told them ([`Game::take_rejoin_holds_change`]).
    told: Vec<RejoinHold>,
    /// The players whom a mission's men do not see until they play again.
    unseen: Vec<usize>,
}

#[derive(Clone, Copy)]
struct Held {
    index: usize,
    session_id: u32,
    since: Instant,
    until: Instant,
    /// The tick its leave would have had at the timeout.
    leave_at: u32,
}

impl Window {
    /// Whether a place is held now.
    pub(super) fn holds(&self) -> bool {
        !self.held.is_empty()
    }

    pub(super) fn holds_place(&self, index: usize) -> bool {
        self.held.iter().any(|held| held.index == index)
    }

    fn take(&mut self, index: usize) -> Option<Held> {
        let at = self.held.iter().position(|held| held.index == index)?;
        Some(self.held.remove(at))
    }

    fn holds_told(&self) -> Vec<RejoinHold> {
        let hold = |held: &Held| RejoinHold {
            place: held.index as u8,
            since: held.since,
            until: held.until,
        };
        self.held.iter().map(hold).collect()
    }
}

impl Game {
    /// The client at `index` timed out: its place is held for it, or it leaves.
    pub(super) fn time_out(&mut self, index: usize, now: Instant) {
        let window = self.holds_for(index);
        let session_id = self.peers[index].as_ref().map_or(0, |peer| peer.session_id);
        if !self.part(index) {
            return;
        }
        if window.is_zero() {
            self.leave_roster(index, now);
            return;
        }
        self.rejoin.held.push(Held {
            index,
            session_id,
            since: now,
            until: now + window,
            leave_at: self.leave_tick(index, now),
        });
        log::info!(
            "Match {:#x} (vs bots): player {index} (session {session_id:#x}) timed out; its place is held for {} s for it to come \
             back, no leave is sent for it",
            self.id,
            window.as_secs()
        );
    }

    /// While a mate plays, a mission's men do not see who is away, and see him again as soon as he plays. Who was alone in a mission
    /// that stands still comes back to men who know of him what they knew.
    pub(super) fn show_who_is_there(&mut self, now: Instant) {
        if !self.is_mission() {
            return;
        }
        let plays = |place: &usize| self.peers[*place].as_ref().is_some_and(|peer| peer.stage == Stage::Live);
        let back: Vec<usize> = self.rejoin.unseen.iter().copied().filter(plays).collect();
        let is_seen = |place: &usize| !self.rejoin.unseen.contains(place);
        let away: Vec<usize> = if self.live() > 0 {
            self.rejoin.held.iter().map(|held| held.index).filter(is_seen).collect()
        } else {
            Vec::new()
        };
        for &index in &back {
            self.show_to_the_men(index, true, now);
        }
        for &index in &away {
            self.show_to_the_men(index, false, now);
        }
        self.rejoin.unseen.retain(|index| !back.contains(index));
        self.rejoin.unseen.extend(away);
    }

    /// The players of a mission whose places are held. Their lines are dead, and they are in it all the same.
    pub(super) fn away_from_a_mission(&self) -> Vec<usize> {
        if !self.is_mission() {
            return Vec::new();
        }
        self.rejoin.held.iter().map(|held| held.index).collect()
    }

    /// The players of a mission that ends while their places are held, at its verdict or with a mate still playing: they were
    /// in it to its end. Nothing leaves any more.
    pub(super) fn away_at_the_end(&mut self, now: Instant) -> Vec<usize> {
        // Without a verdict and without anybody it is a match that everyone left.
        if !self.is_mission() || self.mode_end_at.is_none() && self.live() == 0 {
            return Vec::new();
        }
        let held = std::mem::take(&mut self.rejoin.held);
        for held in &held {
            let away = now.saturating_duration_since(held.since).as_secs_f32();
            log::info!("Match {:#x}: the mission ends with player {} away for {away:.1} s: he was in it", self.id, held.index);
        }
        held.into_iter().map(|held| held.index).collect()
    }

    /// How long the place at `index`, timing out now, is held; zero: it is not.
    fn holds_for(&self, index: usize) -> Duration {
        let is_played = self.clock_start.is_some() && self.finished_at.is_none();
        if !is_played || !self.formed.kind.vs_bots() || self.is_bot(index) || self.given_up.get(index).copied().unwrap_or(false) {
            return Duration::ZERO;
        }
        if self.is_mission() {
            return self.settings.timing.mission_rejoin;
        }
        let is_ending = self.ending.is_some() || self.mode_end_at.is_some();
        if is_ending || self.rejoin.holds() || self.is_a_player_connected_beside(Some(index)) {
            return Duration::ZERO;
        }
        self.settings.timing.pvb_rejoin
    }

    fn is_mission(&self) -> bool {
        self.formed.beyond.mission().is_some()
    }

    fn is_a_player_connected_beside(&self, index: Option<usize>) -> bool {
        (0..self.peers.len()).any(|other| {
            Some(other) != index
                && !self.is_bot(other)
                && self.peers[other]
                    .as_ref()
                    .is_some_and(|peer| peer.stage != Stage::Gone)
        })
    }

    /// A mission stands still from when none of its players is there until one plays.
    pub(super) fn check_standstill(&mut self, now: Instant) {
        if !self.is_mission() || self.finished_at.is_some() {
            return;
        }
        if self.live() > 0 {
            let stood = self.standstill.end(now);
            if let Some((start, _)) = self.clock_start.as_mut() {
                *start += stood;
            }
            if !stood.is_zero() {
                log::info!("Match {:#x}: the mission goes on; it stood still for {:.1} s", self.id, stood.as_secs_f32());
            }
        } else if self.rejoin.holds() && !self.is_a_player_connected_beside(None) {
            self.standstill.begin(now);
        }
    }

    /// A client connects (0xD8) for the place at `index`: if it is held, it is back, and its game starts as a player back in, whose
    /// player is in the world since its entry (`Peer::entered_early`).
    ///
    /// Outside a mission another human's game coming in (a player of the match back to its
    /// own seat, in a room with bots) ends the hold at once: the place held
    /// leaves now, at the current tick, as any player who times out with
    /// another one in the match. Its leave dated at the timeout would be up
    /// to the window behind that game's clock, and a game reads a tick only
    /// within 6.35 s of its own (match.md section 1.3): it would keep the
    /// body of the place held to the end of the match.
    pub(super) fn rejoin_returns(&mut self, index: usize, session_id: u32, now: Instant) -> Option<u32> {
        let Some(held) = self.rejoin.take(index) else {
            if !self.is_bot(index) && !self.is_mission() {
                for held in std::mem::take(&mut self.rejoin.held) {
                    log::info!(
                        "Match {:#x} (vs bots): player {index} comes in, so the place held for player {} ends after {:.1} s",
                        self.id,
                        held.index,
                        now.saturating_duration_since(held.since).as_secs_f32()
                    );
                    self.leave_roster(held.index, now);
                }
            }
            return None;
        };
        let entered_at = self
            .events
            .iter()
            .rev()
            .find(|(_, who, _)| *who == index)
            .filter(|(_, _, entered)| *entered)
            .map(|(at, _, _)| *at);
        log::info!(
            "Match {:#x} (vs bots): player {index} is back {:.1} s after it timed out (session \
             {:#x}, was {:#x}); its place was held: it starts from the newest world, which has \
             its player",
            self.id,
            now.saturating_duration_since(held.since).as_secs_f32(),
            session_id,
            held.session_id
        );
        entered_at
    }

    /// The places that nobody came back to within the window leave. The match is over as one everyone left if that was the last one.
    pub(super) fn check_rejoin_window(&mut self, now: Instant) {
        // A mission that has stood still for as long as it may waits for nobody.
        let is_late = |held: &&Held| now >= held.until || self.standstill.is_spent(now);
        let late: Vec<usize> = self.rejoin.held.iter().filter(is_late).map(|held| held.index).collect();
        // Its verdict was told, and it stood still before the time to read it was over.
        if !late.is_empty() && self.is_mission() && self.mode_end_at.is_some() && self.finished_at.is_none() {
            self.finish(MatchEnd::ModeRule, now);
            return;
        }
        for &index in &late {
            self.give_held_place_up(index, "nobody came back in time", now);
        }
        if !late.is_empty() && self.finished_at.is_none() && self.everyone_left(now) {
            log::info!("Match {:#x}: everyone left at {} ms; it is over", self.id, self.clock(now));
        }
    }

    /// The window ends for every place held (`why`): they leave the others' worlds. Whether a place was held.
    pub(super) fn end_rejoin_window(&mut self, why: &str, now: Instant) -> bool {
        let held: Vec<usize> = self.rejoin.held.iter().map(|held| held.index).collect();
        for &index in &held {
            self.give_held_place_up(index, why, now);
        }
        !held.is_empty()
    }

    fn give_held_place_up(&mut self, index: usize, why: &str, now: Instant) {
        let Some(held) = self.rejoin.take(index) else {
            return;
        };
        // A mission's clock has gone on since, if a mate was there, and his game plays: it takes no tick of the past.
        let at = if self.is_mission() { self.leave_tick(index, now) } else { held.leave_at };
        log::info!(
            "Match {:#x} (vs bots): the place held for player {index} expired after {:.1} s ({why}); it \
             leaves at {at} ms",
            self.id,
            now.saturating_duration_since(held.since).as_secs_f32(),
        );
        self.roster_change(Some(index), index, false, at, now);
    }

    /// The places held since the server last asked, if they changed: what the registry tells the lobby
    /// (`MatchRegistry::rejoin_hold`).
    pub fn take_rejoin_holds_change(&mut self) -> Option<Vec<RejoinHold>> {
        let holds = self.rejoin.holds_told();
        if holds == self.rejoin.told {
            return None;
        }
        self.rejoin.told.clone_from(&holds);
        Some(holds)
    }

    /// Whether a place is held for its player who timed out (tests).
    #[cfg(test)]
    pub fn holds_place_for_rejoin(&self) -> bool {
        self.rejoin.holds()
    }
}

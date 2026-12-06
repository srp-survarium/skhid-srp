//! A place held for the last player of a match against the server's bots
//! who timed out (`Timing::pvb_rejoin`, `SRP_PVB_REJOIN_S`, 30 s unless
//! set; 0 is off).
//!
//! Live, 2026-12-05: a player on a relay timed out three times in an hour
//! (pings of 110-120 ms right before each), and each time his match was
//! over on the spot ("everyone left", `MatchEnd::Deserted`, no rewards),
//! one of them 13 minutes in. He was back in the lobby about 10 s later,
//! and the match was gone.
//!
//! So a vs-bots match whose last player **times out** (its link went
//! silent) goes on for the window with that place held:
//! - the place is not given up (no `take_quits`, the registry and the
//!   lobby keep its seat), and the others' worlds get no leave for it: its
//!   body stays in the world as the game leaves a player whose link went
//!   quiet, and the match is not "left by everyone";
//! - the bots play on, as before;
//! - the player's game, started anew, comes back to that place the way a
//!   player with a seat always does: Play in the lobby sends it back to
//!   its match (`lobby_server::v026g::play::back_to_seat`), its 0xD8 finds
//!   the seat, and [`Game::attach`] puts it in the place. It starts from
//!   the newest world, which has its player (no entry is sent to it: as a
//!   player back in, `Peer::entered_early`). With no other game
//!   simulating, that is the last world it uploaded before its link went
//!   quiet (`usable_snapshot` takes any for a game alone): its catch-up
//!   plays from there to the match clock, and its uploads are the world
//!   from then on;
//! - nobody back within the window: the place leaves at the tick it would
//!   have left at when it timed out, and the match is over as one everyone
//!   left, as before.
//!
//! Never for a player who left by its own word (0xE0), nor for one removed
//! as idle (`afk_watch`): those leave at once, as before. Nor while
//! another human is in the match, nor for a match that is ending; and a
//! hold ends, the place leaving at the current tick, as soon as another
//! human's game comes in ([`Game::rejoin_returns`]). So while a place is
//! held no human's game is in the match, and its leave, dated at the
//! timeout, reaches only the bots.

use std::time::Instant;

use super::{Game, Stage};
use crate::v026g::registry::RejoinHold;

/// The place held, while it is.
#[derive(Default)]
pub(super) struct Window {
    held: Option<Held>,
    /// The hold as the server was last told it
    /// ([`Game::take_rejoin_hold_change`]).
    told: Option<RejoinHold>,
}

#[derive(Clone, Copy)]
struct Held {
    index: usize,
    session_id: u32,
    since: Instant,
    until: Instant,
    /// The tick its leave goes at if it does not come back: the one it
    /// would have had at the timeout.
    leave_at: u32,
}

impl Window {
    /// Whether a place is held now.
    pub(super) fn holds(&self) -> bool {
        self.held.is_some()
    }

    fn set(&mut self, held: Option<Held>) {
        self.held = held;
    }

    fn hold(&self) -> Option<RejoinHold> {
        self.held.map(|held| RejoinHold {
            place: held.index as u8,
            since: held.since,
            until: held.until,
        })
    }
}

impl Game {
    /// The client at `index` timed out: it leaves, or, the last player of a
    /// match against bots, its place is held for it.
    pub(super) fn time_out(&mut self, index: usize, now: Instant) {
        let holds = self.may_hold(index);
        let session_id = self.peers[index].as_ref().map_or(0, |peer| peer.session_id);
        if !self.part(index) {
            return;
        }
        let window = self.settings.timing.pvb_rejoin;
        if !holds {
            self.leave_roster(index, now);
            return;
        }
        let leave_at = self.leave_tick(index, now);
        self.rejoin.set(Some(Held {
            index,
            session_id,
            since: now,
            until: now + window,
            leave_at,
        }));
        log::info!(
            "Match {:#x} (vs bots): player {index} (session {session_id:#x}) timed out, the last \
             player in the match; its place is held for {} s for it to come back \
             (SRP_PVB_REJOIN_S): the match goes on, no leave is sent for it",
            self.id,
            window.as_secs()
        );
    }

    /// Whether the place at `index`, timing out now, is held: a human's in
    /// a match against bots being played, with the window on and no other
    /// human connected.
    fn may_hold(&self, index: usize) -> bool {
        !self.settings.timing.pvb_rejoin.is_zero()
            && self.formed.kind.vs_bots()
            && !self.is_bot(index)
            && !self.rejoin.holds()
            && self.clock_start.is_some()
            && self.finished_at.is_none()
            && self.ending.is_none()
            && self.mode_end_at.is_none()
            && !self.given_up.get(index).copied().unwrap_or(false)
            && !(0..self.peers.len()).any(|other| {
                other != index
                    && !self.is_bot(other)
                    && self.peers[other]
                        .as_ref()
                        .is_some_and(|peer| peer.stage != Stage::Gone)
            })
    }

    /// A client connects (0xD8) for the place at `index`: if it is the one
    /// held, it is back, and its game starts as a player back in, whose
    /// player is in the world since its entry (`Peer::entered_early`).
    ///
    /// Another human's game coming in (a player of the match back to its
    /// own seat, in a room with bots) ends the hold at once: the place held
    /// leaves now, at the current tick, as any player who times out with
    /// another one in the match. Its leave dated at the timeout would be up
    /// to the window behind that game's clock, and a game reads a tick only
    /// within 6.35 s of its own (match.md section 1.3): it would keep the
    /// body of the place held to the end of the match.
    pub(super) fn rejoin_returns(&mut self, index: usize, session_id: u32, now: Instant) -> Option<u32> {
        let held = self.rejoin.held?;
        if held.index != index {
            if !self.is_bot(index) {
                self.rejoin.set(None);
                let at = self.leave_tick(held.index, now);
                log::info!(
                    "Match {:#x} (vs bots): player {index} comes in, so the place held for player \
                     {} ends after {:.1} s; it leaves now, at {at} ms",
                    self.id,
                    held.index,
                    now.saturating_duration_since(held.since).as_secs_f32()
                );
                self.roster_change(Some(held.index), held.index, false, at, now);
            }
            return None;
        }
        self.rejoin.set(None);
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

    /// Nobody came back to the place held within the window: it leaves, at
    /// the tick it would have left at when it timed out, and the match is
    /// over as one everyone left.
    pub(super) fn check_rejoin_window(&mut self, now: Instant) {
        if self.rejoin.held.is_some_and(|held| now >= held.until) {
            self.end_rejoin_window("nobody came back in time", now);
            if self.finished_at.is_none() && self.everyone_left(now) {
                log::info!(
                    "Match {:#x}: everyone left at {} ms; it is over",
                    self.id,
                    self.clock(now)
                );
            }
        }
    }

    /// The window ends with nobody back (`why`): the place held leaves the
    /// others' worlds. Whether a place was held.
    pub(super) fn end_rejoin_window(&mut self, why: &str, now: Instant) -> bool {
        let Some(held) = self.rejoin.held else {
            return false;
        };
        self.rejoin.set(None);
        log::info!(
            "Match {:#x} (vs bots): the place held for player {} expired after {:.1} s ({why}); it \
             leaves at {} ms",
            self.id,
            held.index,
            now.saturating_duration_since(held.since).as_secs_f32(),
            held.leave_at
        );
        self.roster_change(Some(held.index), held.index, false, held.leave_at, now);
        true
    }

    /// The place held since the server last asked, if that changed: what
    /// the registry tells the lobby (`MatchRegistry::rejoin_hold`).
    pub fn take_rejoin_hold_change(&mut self) -> Option<Option<RejoinHold>> {
        let hold = self.rejoin.hold();
        if hold == self.rejoin.told {
            return None;
        }
        self.rejoin.told = hold;
        Some(hold)
    }

    /// Whether a place is held for its player who timed out (tests).
    #[cfg(test)]
    pub fn holds_place_for_rejoin(&self) -> bool {
        self.rejoin.holds()
    }
}

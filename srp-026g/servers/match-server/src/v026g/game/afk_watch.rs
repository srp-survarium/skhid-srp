//! Anti-AFK in the match (`docs/notes/anti-afk.md`, the rule in
//! [`super::afk`]): what each player is doing at a poll, and the removal of
//! a player idle too long, the way a player who leaves goes.

use std::time::Instant;

use session::v026g::match_kind::MatchKind;
use survarium::v026g::match_msgs::ServerMessage;
use survarium::v026g::match_msgs::rules;
use survarium::v026g::match_msgs::snapshot::{self, event};

use super::afk::{Deeds, Presence, RemoveReason, WatchAction};
use super::{Game, IdleRemoved, PutOut, Stage, afk, farewell_tick, send};

/// A player's alive or dead is read from the newest trusted world while
/// that world is at most this far behind the match clock (worlds come
/// every few seconds); with none so fresh, its time does not count.
const ALIVE_FRESH_MS: u32 = 10_000;

impl Game {
    /// Each player's idle and zero-activity timers go on or pause; a player
    /// over a limit is removed.
    pub(super) fn check_idle(&mut self, now: Instant) {
        if self.afk.is_exempt() {
            return;
        }
        let vs_bots = self.formed.kind.vs_bots();
        // Count connected human places, including dead/loading/resyncing
        // players. A departed player and a bot do not keep enforcement on in
        // normal PvP; bot matches always enforce on every human place (1..=N).
        let mut humans = self
            .peers
            .iter()
            .enumerate()
            .filter(|(index, peer)| {
                !self.is_bot(*index) && peer.as_ref().is_some_and(|peer| peer.stage != Stage::Gone)
            })
            .count();
        for index in 0..self.peers.len() {
            // A bot's place is never looked at.
            if self.is_bot(index) {
                continue;
            }
            let presence = if !vs_bots && humans <= 4 {
                Presence::Away
            } else {
                self.presence(index, now)
            };
            let deeds = if vs_bots { self.deeds(index) } else { Deeds::default() };
            if let WatchAction::Remove(reason) =
                self.afk.poll_with_activity(index, presence, deeds, now)
            {
                self.remove_idle(index, reason, now);
                humans = humans.saturating_sub(1);
            }
        }
    }

    /// [RL2] The player at `index`'s own deeds so far in the latest trusted world snapshot: kills (the kd rule's or the
    /// statistics', the larger), assists, bullet hits dealt, batteries put into the container, and score. Its deaths are
    /// no deed ([`Self::deaths`] is only for the removal line).
    fn deeds(&self, index: usize) -> Deeds {
        let Some(state) = self.state.as_ref() else {
            return Deeds::default();
        };
        let rule_kills = state
            .rules
            .as_ref()
            .and_then(|rules| rules.kills_deaths.get(index))
            .map_or(0, |kd| u32::from(kd.kills));
        let Some(player) = state
            .statistics
            .as_ref()
            .and_then(|statistics| statistics.players.get(index))
        else {
            return Deeds {
                kills: rule_kills,
                ..Deeds::default()
            };
        };
        Deeds {
            kills: rule_kills.max(player.total(event::KILL)),
            assists: player.total(event::ASSIST),
            hits: player.total(event::BULLET_HIT),
            batteries: player.total(event::PUT_VICTORY_ITEM_IN_CONTAINER),
            score: snapshot::score(player, &self.formed.score_weights),
        }
    }

    /// The player at `index`'s deaths so far in the latest trusted world snapshot (the kd rule's or the statistics', the
    /// larger): for the zero-activity removal line only, never a deed.
    fn deaths(&self, index: usize) -> u32 {
        let Some(state) = self.state.as_ref() else {
            return 0;
        };
        let rule = state
            .rules
            .as_ref()
            .and_then(|rules| rules.kills_deaths.get(index))
            .map_or(0, |kd| u32::from(kd.deaths));
        let statistics = state
            .statistics
            .as_ref()
            .and_then(|statistics| statistics.players.get(index))
            .map_or(0, |player| player.total(event::DEATH));
        rule.max(statistics)
    }

    /// Whether the player at `index` plays now: alive in a match in play
    /// (not loading, not before play or after it), its game in the world
    /// (not entering, not being resynced) and heard from.
    fn presence(&self, index: usize, now: Instant) -> Presence {
        let in_play = self.finished_at.is_none()
            && self.ending.is_none()
            && self.rule.state == rules::state::IN_PROCESS;
        let Some(peer) = self.peers[index].as_ref() else {
            return Presence::Away;
        };
        let in_world =
            peer.stage == Stage::Live && peer.resync_from.is_none() && !self.waiting_entry(index);
        let clock = self.clock(now);
        let alive = self
            .state
            .as_ref()
            .filter(|state| clock.saturating_sub(state.time) <= ALIVE_FRESH_MS)
            .and_then(|state| state.supplies.get(index)?.as_ref())
            .is_some_and(|supplies| supplies.alive);
        if in_play && in_world && alive && afk::heard(peer.simulating_at, now) {
            Presence::Playing
        } else {
            Presence::Away
        }
    }

    /// The players put out of the mission since the last call (`ResultsSink::put_out`).
    pub fn take_put_out(&mut self) -> Vec<PutOut> {
        std::mem::take(&mut self.put_out)
    }

    /// The players removed as idle since the last call: the lobby's chat
    /// says so (`ResultsSink::idle_removed`).
    pub fn take_idle_removed(&mut self) -> Vec<IdleRemoved> {
        std::mem::take(&mut self.idle_removed)
    }

    /// The player at `index` gave no input for the limit: out of the match
    /// as a player who leaves by its own word (0xE0) is, its place given up
    /// (`take_quits`), and its game told it left (0xEA with its own index,
    /// as at the end), which closes the match on it. The chat is told once
    /// (`take_idle_removed`).
    fn remove_idle(&mut self, index: usize, reason: RemoveReason, now: Instant) {
        if self.peers[index].as_ref().is_none_or(|peer| peer.stage == Stage::Gone) {
            return;
        }
        let vs_bots = self.formed.kind.vs_bots();
        let mission = matches!(self.formed.kind, MatchKind::Mission { .. });
        let why = match reason {
            RemoveReason::NoInput { limit } if mission => format!(
                "gave no input (a move key, a view turn or another key going down or up; FIRE, JUMP, CROUCH and SPRINT \
                 alone do not count) in its last {} s of play: the mission's anti-AFK rule",
                limit.as_secs()
            ),
            // [RL2] Against bots, the input rule and its limit; other matches keep their line.
            RemoveReason::NoInput { limit } if vs_bots => format!(
                "gave no input (a move key, a view turn or another key going down or up; FIRE, JUMP, CROUCH and SPRINT \
                 alone do not count) in its last {} s of play: the PvB anti-AFK rule",
                limit.as_secs()
            ),
            RemoveReason::NoInput { .. } => "gave no input in its play for the anti-AFK limit".to_owned(),
            // [RL2] The rule and the window's numbers: the deeds counted (match totals), and the deaths, which never count.
            RemoveReason::ZeroActivity { window, deeds } => format!(
                "did no deed of its own in its last {} s of alive play (kills {}, assists {}, hits dealt {}, batteries {}, \
                 score {} in the match; deaths {}, never counted): the PvB zero-activity rule",
                window.as_secs(),
                deeds.kills,
                deeds.assists,
                deeds.hits,
                deeds.batteries,
                deeds.score,
                self.deaths(index)
            ),
        };
        log::info!("Match {:#x}: player {index} {why}; removed as a player who leaves", self.id);
        if let Some((account_id, name)) = self.send_away(index, now) {
            self.idle_removed.push(IdleRemoved { match_id: self.id, account_id, name, vs_bots });
        }
    }

    /// The player at `index` is out of the match as a player who leaves by its own word (0xE0) is, its place given up
    /// (`take_quits`), and its game told it left (0xEA with its own index, as at the end), which closes the match on
    /// it. Gives the account and the name of who had the place; none if nobody was there to send away.
    pub(super) fn send_away(&mut self, index: usize, now: Instant) -> Option<(u32, String)> {
        let clock = self.clock(now);
        let place = self.formed.places.get(index).map(|place| (place.account_id, place.name.clone()));
        let peer = self.peers[index].as_mut().filter(|peer| peer.stage != Stage::Gone)?;
        let message = ServerMessage::PlayerLeft { tick: farewell_tick(peer, clock), player: index as u8 };
        peer.farewell = send(peer, &message).map(|serial| (serial, message));
        if let Some((account_id, _)) = place {
            self.quits.push((peer.session_id, account_id));
        }
        self.give_up(index);
        self.leave(index, now);
        place
    }
}

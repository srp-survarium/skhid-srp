//! A room's own chat (the owner's of 2026-10-20: "each room has its own
//! chat", "and you should be able to type in one"; `social.md` §9.8,
//! `rooms.md`).
//!
//! - **The channel** is srp's own, [`channel::ROOM`] (10): the game's
//!   client sends a line typed in a tab that sends on 10 with channel id 0
//!   and shows a received one in the tabs that list 10. The tab is srp's
//!   lobby movie's ("Room Chat", right of the general chat), up while its
//!   player is in a room.
//! - **Who hears it:** the room's members, each once its movie said its tab
//!   is up ([`RoomRequest::Chat`](survarium::v026g::lobby::rooms::RoomRequest),
//!   which also gives it the room's last lines,
//!   [`rooms::CHAT_KEPT`](session::v026g::rooms::CHAT_KEPT) at most), and as
//!   long as it is a member of that room. Not a room's queue. A game that
//!   never asks (no such tab) is sent nothing.
//! - **A member in a match** is not sent the room's lines as they are said
//!   (its game's match chat is its own). Its movie asks again after the
//!   match (`SrpRooms.afterMatch`), and its tab shows the room's last lines
//!   then, those said during the match among them.
//! - **A match's chat holds that match's lines only** (the owner's of
//!   2026-12-05: "they should only be shown if they are from the current
//!   match", "otherwise they are misdirected, since they might be very
//!   old"): no line of the room's own chat nor of an earlier match is ever
//!   sent into it; the room keeps them for its tab. The hud asks
//!   ([`HistoryAsk`], `RoomHistory.as`) once its match chat is up (empty: a
//!   new match clears it) and is given, on [`channel::ROOM`], the last
//!   [`MATCH_HISTORY`] lines of this match's all-chat said before its game
//!   was sent in ([`MatchChat`]), which never reached it: a late joiner's,
//!   or a rejoiner's whose game started anew. A game there from the start
//!   is given none (it heard them as said). Then "done"; it shows them in
//!   every match tab. Once a hud (its token): a retry is answered "done"
//!   only. Whatever else a match's hud sends on [`channel::ROOM`] (it has no
//!   tab that does), or a retry come after its match, is no line.
//! - **The match's all-chat** (the owner's of 2026-11-06: "show history
//!   across the previous match of messages to all"): a line a player of
//!   its room's match says on [`channel::MATCH`] is kept in the room's chat
//!   too ([`Said::InMatch`], kept apart from the room's own lines), so the
//!   tab shows it after the match. Team lines are not kept, nor another
//!   match's (one against bots). Members in the lobby (one who came during
//!   the match) hear it as it is said.
//! - **Moderation** is the other channels': the same allowance
//!   (`social::CHAT_BURST`), an ignored sender's lines not sent (nor in the
//!   last lines), the game's own length limit and its client's censor.
//! - **Who came and went** is not said (the owner's of 2026-11-06).
//! - **Kept** with the room only ([`session::v026g::rooms::Room::chat`]): a
//!   room gone, its chat is gone.

use std::collections::{HashMap, VecDeque};

use udp_transport::relay::Peer;

use session::v026g::rooms::{ChatLine, Said, Stage};
use survarium::v026g::lobby::{self, ServerMessage, channel, sender};

use super::core::{Core, Who};

/// How many of its match's last lines a hud is given: as many as its log
/// shows.
const MATCH_HISTORY: usize = 10;

/// How many of its last all-chat lines a match keeps: a hud's
/// [`MATCH_HISTORY`] said before its game was sent in, with room for those
/// said while it loads.
const MATCH_KEPT: usize = 3 * MATCH_HISTORY;

/// A match's all-chat, for the huds whose game came after some of it.
#[derive(Default)]
pub(super) struct MatchChat {
    /// Its last [`MATCH_KEPT`] lines, each with its number in the match.
    lines: VecDeque<(u64, ChatLine)>,
    /// How many lines were said in it.
    said: u64,
    /// By account: the game the lobby sent in last.
    games: HashMap<u32, MatchGame>,
}

/// A player's game in a match.
struct MatchGame {
    /// The number of the first line it was sent as said: those before it
    /// never reached it.
    came_at: u64,
    /// Its hud's last ask, by its token: a retry is given nothing.
    asked: Option<String>,
}

impl MatchChat {
    /// The lobby sent `account_id`'s game into the match (at its start,
    /// late, or again after its game started anew): it hears the all-chat
    /// from now on.
    pub(super) fn came(&mut self, account_id: u32) {
        self.games.insert(
            account_id,
            MatchGame {
                came_at: self.said,
                asked: None,
            },
        );
    }

    fn say(&mut self, line: ChatLine) {
        self.lines.push_back((self.said, line));
        self.said += 1;
        if self.lines.len() > MATCH_KEPT {
            self.lines.pop_front();
        }
    }

    /// The lines `account_id`'s hud is given on its ask by `token`: those
    /// said before its game came, the oldest first; none on a retry.
    fn ask(&mut self, account_id: u32, token: &str) -> Vec<ChatLine> {
        let Some(game) = self.games.get_mut(&account_id) else {
            return Vec::new();
        };
        if game.asked.as_deref() == Some(token) {
            return Vec::new();
        }
        game.asked = Some(token.to_owned());
        let came_at = game.came_at;
        self.lines
            .iter()
            .take_while(|(number, _)| *number < came_at)
            .map(|(_, line)| line.clone())
            .collect()
    }
}

/// A match hud's ask for its room's last lines, `#room-chat:<token>` on
/// [`channel::ROOM`] (`RoomHistory.as`); the token, 1 to 32 hex digits, is
/// the hud's, its retries share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HistoryAsk<'a>(&'a str);

impl<'a> HistoryAsk<'a> {
    pub(super) fn parse(body: &'a str) -> Option<Self> {
        let token = body.strip_prefix("#room-chat:")?;
        (!token.is_empty() && token.len() <= 32 && token.bytes().all(|b| b.is_ascii_hexdigit()))
            .then_some(Self(token))
    }

    fn token(self) -> &'a str {
        self.0
    }
}

fn message(line: &ChatLine, body: &str) -> ServerMessage {
    lobby::chat_text(
        sender::ACCOUNT,
        line.from,
        &line.name,
        &line.tag,
        channel::ROOM,
        body,
    )
}

impl Core<'_> {
    /// The links of room `key`'s members whose tab is up, with their
    /// accounts; none in a match.
    fn room_listeners(&self, key: u32) -> Vec<(Peer, u32)> {
        self.players()
            .into_iter()
            .filter_map(|addr| {
                let player = self.player(addr)?;
                (player.room_chat == Some(key)
                    && player.in_match.is_none()
                    && self.rooms.key_of(player.account_id) == Some(key))
                .then_some((addr, player.account_id))
            })
            .collect()
    }

    /// The key of the room whose match `match_id` is, when `account_id` is
    /// one of its members playing it; none for another match (one against
    /// bots, started from a room's vote).
    fn room_of_match(&self, account_id: u32, match_id: u32) -> Option<u32> {
        self.rooms
            .of(account_id)
            .filter(|room| {
                matches!(room.stage, Stage::InMatch { match_id: id, .. } if id == match_id)
                    && room.in_match.contains(&account_id)
            })
            .map(|room| room.key)
    }

    /// A line in room `key`'s chat: kept, and sent to its members but
    /// `except` (the sender: its game showed its own line) and those who
    /// ignore its sender.
    fn room_line(&mut self, key: u32, line: ChatLine, except: u32) {
        let from = line.from;
        self.rooms.say(key, line.clone());
        let mut reached = 0;
        for (addr, account_id) in self.room_listeners(key) {
            if account_id == except {
                continue;
            }
            let Some(body) = self.chat_body(account_id, from, &line.body) else {
                continue;
            };
            self.send(addr, message(&line, body));
            reached += 1;
        }
        log::debug!("Room {key}: a chat line reached {reached} member(s)");
    }

    /// A line of `who`, said where `said` is.
    fn chat_line(&self, said: Said, who: &Who, body: &str) -> ChatLine {
        ChatLine {
            said,
            from: who.account_id,
            name: who.name.clone(),
            tag: self.clan_tag_of(who.account_id),
            body: body.to_owned(),
        }
    }

    /// `4C` on [`channel::ROOM`]: a member's line, to its room. One in no
    /// room reaches nobody.
    pub(super) fn room_say(&mut self, who: &Who, body: &str) {
        let Some(key) = self.rooms.key_of(who.account_id) else {
            log::info!("{}: a room chat line, but in no room", who.name);
            return;
        };
        let line = self.chat_line(Said::InRoom, who, body);
        self.room_line(key, line, who.account_id);
    }

    /// `4C` on [`channel::MATCH`] from a player in match `match_id`: its
    /// all-chat line, kept in the match's chat, and in its room's chat too
    /// when it is the room's match.
    pub(super) fn keep_match_line(&mut self, who: &Who, match_id: u32, body: &str) {
        let line = self.chat_line(Said::InMatch(match_id), who, body);
        if let Some(running) = self.matches.get_mut(&match_id) {
            running.chat.say(line.clone());
        }
        if let Some(key) = self.room_of_match(who.account_id, match_id) {
            self.room_line(key, line, who.account_id);
        }
    }

    /// The movie's tab is up ([`RoomRequest::Chat`]): the member hears its
    /// room from now on, and gets its last lines (but an ignored sender's).
    /// Out of a room it hears none; in a match it is given no line (its
    /// movie asks again after it).
    ///
    /// [`RoomRequest::Chat`]: survarium::v026g::lobby::rooms::RoomRequest
    pub(super) fn room_chat_listen(&mut self, who: &Who) {
        let key = self.rooms.key_of(who.account_id);
        let Some(player) = self.player_mut(who.addr) else {
            return;
        };
        player.room_chat = key;
        if player.in_match.is_some() {
            return;
        }
        let lines = key.map_or_else(Vec::new, |key| self.room_history(key, who.account_id));
        for line in lines {
            self.send(who.addr, line);
        }
    }

    /// The hud's [`HistoryAsk`] from a player in match `match_id`: the last
    /// [`MATCH_HISTORY`] lines of the match's all-chat its game never heard
    /// ([`MatchChat::ask`]; an ignored sender's left out), once a hud; every
    /// ask is answered "done" after them, from "System", so the hud stops
    /// asking.
    pub(super) fn match_history(&mut self, who: &Who, match_id: u32, ask: HistoryAsk<'_>) {
        let token = ask.token();
        let unheard = self
            .matches
            .get_mut(&match_id)
            .map_or_else(Vec::new, |running| running.chat.ask(who.account_id, token));
        let mut lines = self.as_sent(who.account_id, unheard.iter().rev());
        lines.truncate(MATCH_HISTORY);
        log::info!(
            "{}: its hud asked for its match's last lines in match {match_id:#x}: {} given",
            who.name,
            lines.len()
        );
        for line in lines.into_iter().rev() {
            self.send(who.addr, line);
        }
        let done = format!("#room-chat:{token}:done");
        self.send(
            who.addr,
            lobby::chat_text(sender::ACCOUNT, 0, "System", "", channel::ROOM, &done),
        );
    }

    /// Room `key`'s lines as `account_id` is sent them, the oldest first;
    /// none for a room that is gone.
    fn room_history(&self, key: u32, account_id: u32) -> Vec<ServerMessage> {
        self.rooms
            .get(key)
            .map_or_else(Vec::new, |room| self.as_sent(account_id, room.chat.iter()))
    }

    /// `lines` as `account_id` is sent them: an ignored sender's left out.
    fn as_sent<'l>(
        &self,
        account_id: u32,
        lines: impl Iterator<Item = &'l ChatLine>,
    ) -> Vec<ServerMessage> {
        lines
            .filter_map(|line| {
                self.chat_body(account_id, line.from, &line.body)
                    .map(|body| message(line, body))
            })
            .collect()
    }

    /// Each tick: a member that left its room hears it no more.
    pub(super) fn room_chat_tick(&mut self) {
        for addr in self.players() {
            let Some(player) = self.player(addr) else {
                continue;
            };
            let left = player
                .room_chat
                .is_some_and(|key| self.rooms.key_of(player.account_id) != Some(key));
            if left && let Some(player) = self.player_mut(addr) {
                player.room_chat = None;
            }
        }
    }
}

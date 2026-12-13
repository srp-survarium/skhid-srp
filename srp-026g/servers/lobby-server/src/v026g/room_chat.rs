//! The chat lines the lobby keeps, by where they were said, and a room's own
//! chat (the owner's of 2026-10-20: "each room has its own chat", "and you
//! should be able to type in one"; `social.md` §9.8, `rooms.md`).
//!
//! - **Where a line was said** is its [`Place`], set once when the lobby
//!   takes it (the owner's of 2026-12-05: "properly (structurally)
//!   associating each message with match id or lobby", "and then you only
//!   give messages (last n) for this match id", "while for room you post
//!   both"): the general channel, a room's own chat, or a match's all-chat
//!   with the room it is the match of, if any. Each view keeps and gives the
//!   last lines of its place and nothing else: the general chat its last
//!   [`GENERAL_KEPT`], a room its last
//!   [`rooms::CHAT_KEPT`](session::v026g::rooms::CHAT_KEPT) said in it and in
//!   its matches together, in order (gone with the room), a match its last
//!   [`MATCH_KEPT`] (gone with the match). So a match's chat never shows a
//!   line of the room's own talk, of an earlier match or of the general
//!   channel: they are not that match's.
//! - **When a line was said** is kept with it ([`Line::at`]). A view given
//!   later than its lines were said (the general channel's to a game that
//!   signs in, a room's to a tab that comes up) is given as kept lines
//!   ([`lobby::kept_chat_text`]): each shows the time it was said, not the
//!   time the view came (the owner's of 2026-12-07: "general chat timings
//!   are wrong"). A match's view for its hud is plain lines: a match's chat
//!   shows no times.
//! - **The channel** is srp's own, [`channel::ROOM`] (10): the game's
//!   client sends a line typed in a tab that sends on 10 with channel id 0
//!   and shows a received one in the tabs that list 10. The tab is srp's
//!   lobby movie's ("Room Chat", right of the general chat), up while its
//!   player is in a room.
//! - **Who hears it:** the room's members, each once its movie said its tab
//!   is up ([`RoomRequest::Chat`](survarium::v026g::lobby::rooms::RoomRequest),
//!   which also gives it the room's view), and as long as it is a member of
//!   that room. Not a room's queue. A game that never asks (no such tab) is
//!   sent nothing.
//! - **A member in a match** is not sent the room's lines as they are said
//!   (its game's match chat is its own). Its movie asks again after the
//!   match (`SrpRooms.afterMatch`), and its tab shows the room's view then,
//!   the match's all-chat among it.
//! - **A match's chat** (its hud): the hud asks ([`HistoryAsk`],
//!   `RoomHistory.as`) once its match chat is up (empty: a new match clears
//!   it), and is given the match's view on [`channel::ROOM`], then "done"; it
//!   shows them in every match tab. The same at the start, for a late joiner
//!   and for a rejoiner whose game started anew. Once a hud (its token): a
//!   retry is answered "done" only. Whatever else a match's hud sends on
//!   [`channel::ROOM`] (it has no tab that does), or a retry come after its
//!   match, is no line.
//! - **The match's all-chat** (the owner's of 2026-11-06: "show history
//!   across the previous match of messages to all"): a line a player says on
//!   [`channel::MATCH`] is the match's, and its room's too when the match is
//!   its room's ([`Said::InMatch`] in the room's chat), so the tab shows it
//!   after the match. Team lines are not kept. A match against bots started
//!   from a room's vote is not the room's. Members in the lobby (one who came
//!   during the match) hear it as it is said.
//! - **Moderation** is the other channels': the same allowance
//!   (`social::CHAT_BURST`), an ignored sender's lines not sent (nor in a
//!   view), the game's own length limit and its client's censor.
//! - **Who came and went** is not said (the owner's of 2026-11-06).

use std::time::Instant;

use udp_transport::relay::Peer;

use session::v026g::rooms::{ChatLine, Said, Stage};
use survarium::v026g::lobby::{self, KeptView, ServerMessage, channel, sender};

use super::core::{Core, Who};

/// How many of the general channel's last lines the lobby keeps, for a game
/// that signs in (the owner's of 2026-12-05: "100 msgs in room (room +
/// matches) / global").
pub(super) const GENERAL_KEPT: usize = 100;

/// How many of its last all-chat lines a match keeps and gives a hud that
/// asks: as many as the hud's log shows.
pub(super) const MATCH_KEPT: usize = 10;

/// Where a line was said: the views that keep and show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The lobby's general channel.
    General,
    /// The own chat of the room of this key, in the lobby.
    Room(u32),
    /// The all-chat of the match of this id (the queue's), and of the room
    /// of key `room` when it is that room's match.
    Match { id: u32, room: Option<u32> },
}

/// A player's line as the lobby keeps it.
#[derive(Clone, Debug)]
pub(super) struct Line {
    pub from: u32,
    pub name: String,
    pub tag: String,
    pub body: String,
    /// When it was said.
    pub at: Instant,
}

impl Line {
    /// The line on `channel`, with `body` (the recipient's: muted or not),
    /// as one said now: the game shows it with the time it comes.
    pub(super) fn message(&self, channel: u8, body: &str) -> ServerMessage {
        lobby::chat_text(sender::ACCOUNT, self.from, &self.name, &self.tag, channel, body)
    }

    /// The line in the general channel's view given at `now`, with `body`:
    /// shown with the time it was said.
    pub(super) fn general_kept(&self, body: &str, now: Instant) -> ServerMessage {
        lobby::kept_chat_text(
            KeptView::General,
            now.saturating_duration_since(self.at),
            self.from,
            &self.name,
            &self.tag,
            body,
        )
    }

    fn in_room(self, said: Said) -> ChatLine {
        ChatLine {
            said,
            at: self.at,
            from: self.from,
            name: self.name,
            tag: self.tag,
            body: self.body,
        }
    }
}

/// A HistoryAsk of a match's hud, `#room-chat:<token>` on [`channel::ROOM`]
/// (`RoomHistory.as`); the token, 1 to 32 hex digits, is the hud's, its
/// retries share it.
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

/// `line` in its room's view given at `now`, with `body`: shown with the
/// time it was said.
fn room_kept(line: &ChatLine, body: &str, now: Instant) -> ServerMessage {
    lobby::kept_chat_text(
        KeptView::Room,
        now.saturating_duration_since(line.at),
        line.from,
        &line.name,
        &line.tag,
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

    /// `who`'s line with `body`, said at `now`, as kept.
    pub(super) fn line_of(&self, who: &Who, body: &str, now: Instant) -> Line {
        Line {
            from: who.account_id,
            name: who.name.clone(),
            tag: self.clan_tag_of(who.account_id),
            body: body.to_owned(),
            at: now,
        }
    }

    /// `who`'s `line`, said at `place`: kept in that place's views, and sent
    /// to its room's members in the lobby (but the sender, whose game showed
    /// it, and those who ignore it) when the place is a room's. The general
    /// channel and a match's all-chat are sent by `social::chat`.
    pub(super) fn keep_line(&mut self, place: Place, who: &Who, line: Line) {
        let room = match place {
            Place::General => {
                self.general_chat.push_back(line);
                if self.general_chat.len() > GENERAL_KEPT {
                    self.general_chat.pop_front();
                }
                return;
            }
            Place::Room(key) => Some((key, Said::InRoom)),
            Place::Match { id, room } => {
                if let Some(running) = self.matches.get_mut(&id) {
                    running.chat.push_back(line.clone());
                    if running.chat.len() > MATCH_KEPT {
                        running.chat.pop_front();
                    }
                }
                room.map(|key| (key, Said::InMatch(id)))
            }
        };
        let Some((key, said)) = room else {
            return;
        };
        let mut reached = 0;
        for (addr, account_id) in self.room_listeners(key) {
            if account_id == who.account_id {
                continue;
            }
            let Some(body) = self.chat_body(account_id, line.from, &line.body) else {
                continue;
            };
            self.send(addr, line.message(channel::ROOM, body));
            reached += 1;
        }
        log::debug!("Room {key}: a chat line reached {reached} member(s)");
        self.rooms.say(key, line.in_room(said));
    }

    /// `4C` on [`channel::ROOM`]: a member's line, to its room. One in no
    /// room reaches nobody.
    pub(super) fn room_say(&mut self, who: &Who, body: &str, now: Instant) {
        let Some(key) = self.rooms.key_of(who.account_id) else {
            log::info!("{}: a room chat line, but in no room", who.name);
            return;
        };
        let line = self.line_of(who, body, now);
        self.keep_line(Place::Room(key), who, line);
    }

    /// Where a line of `account_id` on [`channel::MATCH`] in match
    /// `match_id` was said: that match, and its room when it is the room's.
    pub(super) fn match_place(&self, account_id: u32, match_id: u32) -> Place {
        Place::Match {
            id: match_id,
            room: self.room_of_match(account_id, match_id),
        }
    }

    /// The movie's tab is up ([`RoomRequest::Chat`]): the member hears its
    /// room from now on, and is given its view (but an ignored sender's
    /// lines), each line with the time it was said. Out of a room it hears
    /// none; in a match it is given no line (its movie asks again after it).
    ///
    /// [`RoomRequest::Chat`]: survarium::v026g::lobby::rooms::RoomRequest
    pub(super) fn room_chat_listen(&mut self, who: &Who, now: Instant) {
        let key = self.rooms.key_of(who.account_id);
        let Some(player) = self.player_mut(who.addr) else {
            return;
        };
        player.room_chat = key;
        if player.in_match.is_some() {
            return;
        }
        let lines: Vec<ServerMessage> = key
            .and_then(|key| self.rooms.get(key))
            .map(|room| {
                room.chat
                    .iter()
                    .filter_map(|line| {
                        self.chat_body(who.account_id, line.from, &line.body)
                            .map(|body| room_kept(line, body, now))
                    })
                    .collect()
            })
            .unwrap_or_default();
        for line in lines {
            self.send(who.addr, line);
        }
    }

    /// The hud's [`HistoryAsk`] from a player in match `match_id`: the
    /// match's view (but an ignored sender's lines), once a hud (its token: a
    /// retry gets none, a new hud after its game started anew does); every
    /// ask is answered "done" after them, from "System", so the hud stops
    /// asking.
    pub(super) fn match_history(&mut self, who: &Who, match_id: u32, ask: HistoryAsk<'_>) {
        let token = ask.token();
        let lines: Vec<Line> = self
            .matches
            .get_mut(&match_id)
            .filter(|running| running.hud_asks.get(&who.account_id).map(String::as_str) != Some(token))
            .map(|running| {
                running.hud_asks.insert(who.account_id, token.to_owned());
                running.chat.iter().cloned().collect()
            })
            .unwrap_or_default();
        let lines: Vec<ServerMessage> = lines
            .iter()
            .filter_map(|line| {
                self.chat_body(who.account_id, line.from, &line.body)
                    .map(|body| line.message(channel::ROOM, body))
            })
            .collect();
        log::info!(
            "{}: its hud asked for its match's lines in match {match_id:#x}: {} given",
            who.name,
            lines.len()
        );
        for line in lines {
            self.send(who.addr, line);
        }
        let done = format!("#room-chat:{token}:done");
        self.send(
            who.addr,
            lobby::chat_text(sender::ACCOUNT, 0, "System", "", channel::ROOM, &done),
        );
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

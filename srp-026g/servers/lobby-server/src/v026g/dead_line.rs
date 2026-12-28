//! A player whose line to his match went dead gets his Play back.
//!
//! The game gives a match up that says nothing for 5 s: it closes it, stands in its lobby and tells the lobby server nothing
//! (`docs/notes/match.md`, `close_current_match(0)`). For the lobby server he stayed in his match, and the game keeps Play off for who
//! is in one (its log: `PlayBtn disabled reason is: state=2`). So he could not go back to the place that the match kept for him; only a
//! game started anew could.
//!
//! The match server counts him as gone after 10 s, and [`Line`] is what the lobby makes of it. [`GAME_GIVES_UP`] later he is in the lobby
//! for the lobby server too, and a message says so in his language. His seat is his as before: his Play takes him back to it
//! (`play::back_to_seat`), and his room does it by itself after its usual wait, as with any member whose game was started anew
//! (`rooms::room_late_join`). A room tries it once: if he did not get there, it leaves him in peace until he asks.
//!
//! The room of a mission does not wait, for the mission stands still without him, or his mates do without him: he is told at once that he
//! goes back, and is sent as soon as his game has given the match up.

use std::time::{Duration, Instant};

use session::v026g::match_kind::MatchKind;
use survarium::v026g::lobby::requests::id;
use survarium::v026g::lobby::rooms::rules;
use survarium::v026g::lobby::{self, ClientState};
use udp_transport::relay::Peer;

use super::core::Core;

/// The line can be dead one way, and the game still play when the match server counts it as gone. It hears nothing from then on, and has
/// given the match up when so much time is over.
const GAME_GIVES_UP: Duration = Duration::from_secs(6);
/// Who was sent to a running match is not there before his game has asked for his place, over the line that was dead a moment ago.
const ARRIVES_WITHIN: Duration = Duration::from_secs(30);

/// A player's line to the match that he is in for the lobby. The matches are told by the queue's ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Line {
    /// The match has shown him since he was sent to it.
    was_there: bool,
    /// Since when the match goes on without him.
    gone_since: Option<Instant>,
    /// The match for which he is in the lobby though he has his seat in it.
    freed_from: Option<u32>,
    /// The match that he was sent back to and did not reach.
    not_reached: Option<u32>,
}

/// What the match's word of a player means for the lobby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
enum Turn {
    /// His match has just lost him.
    IsLost,
    /// He is in the lobby.
    IsFreed,
    /// His game reached the match after all.
    IsThere,
}

impl Line {
    /// He is sent to a match.
    pub(super) fn is_sent(&mut self) {
        *self = Line { not_reached: self.not_reached, ..Line::default() };
    }

    /// Whether he was sent back to this match and did not reach it.
    pub(super) fn has_not_reached(&self, match_id: u32) -> bool {
        self.not_reached == Some(match_id)
    }

    /// The match in which he has his seat says whether he is there. `is_in_match`: he is in it for the lobby.
    fn hears(&mut self, match_id: u32, is_there: bool, is_in_match: bool, now: Instant) -> Option<Turn> {
        if is_there {
            let is_news = !is_in_match && self.freed_from == Some(match_id);
            if is_in_match || is_news {
                *self = Line { was_there: true, ..Line::default() };
            }
            return is_news.then_some(Turn::IsThere);
        }
        if !is_in_match {
            return None;
        }
        let Some(gone_since) = self.gone_since else {
            self.gone_since = Some(now);
            return self.was_there.then_some(Turn::IsLost);
        };
        let limit = if self.was_there { GAME_GIVES_UP } else { ARRIVES_WITHIN };
        if now < gone_since + limit {
            return None;
        }
        let not_reached = (!self.was_there).then_some(match_id);
        *self = Line { freed_from: Some(match_id), not_reached, ..Line::default() };
        Some(Turn::IsFreed)
    }
}

impl Core<'_> {
    /// Everybody whose match goes on without him gets his Play back.
    pub(super) fn free_who_lost_the_line(&mut self, now: Instant) {
        for addr in self.players() {
            let Some((match_id, place)) = self.player(addr).and_then(|player| self.store.matchmaking().seat_of_account(player.account_id)) else {
                continue;
            };
            let Some((ticket, kind)) = self.matches.get(&match_id).map(|running| (running.ticket.match_id, running.kind)) else {
                continue;
            };
            let Some(live) = self.host.live(ticket, now) else {
                continue;
            };
            let is_there = live.present >> place & 1 != 0;
            // Nothing can be told to a game whose line to the lobby is dead too. It connects again, and is freed then.
            if !is_there && !self.is_heard(addr, now) {
                continue;
            }
            let Some(player) = self.player_mut(addr) else {
                continue;
            };
            let (account_id, language) = (player.account_id, player.language);
            let turn = player.line.hears(match_id, is_there, player.in_match == Some(match_id), now);
            let goes_at_once = matches!(kind, MatchKind::Mission { .. });
            match turn {
                None => {}
                Some(Turn::IsLost) => {
                    if goes_at_once && self.room_sends_back(account_id, match_id) {
                        self.deny(addr, id::PLAY, &text(GoesBack::InAMoment, language));
                    }
                }
                Some(Turn::IsThere) => {
                    log::info!("{}: is in its match {ticket:#x} after all", player.name);
                    player.in_match = Some(match_id);
                }
                Some(Turn::IsFreed) => {
                    log::info!("{}: its line to match {ticket:#x} is dead; it is in the lobby, and its Play takes it back", player.name);
                    player.in_match = None;
                    player.connect = None;
                    let is_sent_back = self.room_sends_back(account_id, match_id);
                    if goes_at_once && is_sent_back && self.back_to_seat(addr, now) {
                        continue;
                    }
                    let goes_back = if is_sent_back {
                        GoesBack::InSeconds(rules().late_join_wait.as_secs())
                    } else {
                        let held = self.host.held_place(ticket, place);
                        GoesBack::ByPlay { within: held.map(|held| held.until.saturating_duration_since(now).as_secs()) }
                    };
                    self.send(addr, lobby::client_state(&ClientState::Lobby, None));
                    self.deny(addr, id::PLAY, &text(goes_back, language));
                }
            }
        }
    }

    /// Whether something came from this client of late.
    fn is_heard(&self, addr: Peer, now: Instant) -> bool {
        self.links.get(&addr).is_some_and(|link| !link.transport.is_gone_after(now, GAME_GIVES_UP))
    }
}

/// How a player gets back to his seat.
#[derive(Clone, Copy, Debug)]
enum GoesBack {
    InAMoment,
    /// His room takes him there after so many seconds.
    InSeconds(u64),
    /// `within`: the match holds his place for so many seconds more. None: as long as it lasts.
    ByPlay { within: Option<u64> },
}

/// In the game's language, as `replay::refusal_text`.
fn text(goes_back: GoesBack, language: Option<u8>) -> String {
    let lost = match language {
        Some(1) => "Связь с матчем прервалась.",
        Some(2) => "Зв'язок із матчем перервався.",
        Some(3) => "Die Verbindung zum Match ist abgebrochen.",
        Some(4) => "Połączenie z meczem zostało przerwane.",
        _ => "The connection to the match was lost.",
    };
    let way = match (goes_back, language) {
        (GoesBack::InAMoment, Some(1)) => "Сейчас вы вернётесь на своё место.".to_owned(),
        (GoesBack::InAMoment, Some(2)) => "Зараз ви повернетеся на своє місце.".to_owned(),
        (GoesBack::InAMoment, Some(3)) => "Du kommst gleich an deinen Platz zurück.".to_owned(),
        (GoesBack::InAMoment, Some(4)) => "Zaraz wrócisz na swoje miejsce.".to_owned(),
        (GoesBack::InAMoment, _) => "You will be back in your place in a moment.".to_owned(),
        (GoesBack::InSeconds(seconds), Some(1)) => format!("Вы вернётесь в него через {seconds} с, а по кнопке «Играть» сразу."),
        (GoesBack::InSeconds(seconds), Some(2)) => format!("Ви повернетеся до нього за {seconds} с, а кнопкою «Грати» одразу."),
        (GoesBack::InSeconds(seconds), Some(3)) => format!("In {seconds} s kommst du zurück, mit „Spielen“ sofort."),
        (GoesBack::InSeconds(seconds), Some(4)) => format!("Wrócisz do niego za {seconds} s, a przyciskiem „Graj” od razu."),
        (GoesBack::InSeconds(seconds), _) => format!("You go back to it in {seconds} s, or at once with Play."),
        (GoesBack::ByPlay { within: Some(seconds) }, Some(1)) => format!("Ваше место ждёт ещё {seconds} с: нажмите «Играть», чтобы вернуться."),
        (GoesBack::ByPlay { within: Some(seconds) }, Some(2)) => format!("Ваше місце чекає ще {seconds} с: натисніть «Грати», щоб повернутися."),
        (GoesBack::ByPlay { within: Some(seconds) }, Some(3)) => format!("Dein Platz wartet noch {seconds} s: Drücke „Spielen“, um zurückzukehren."),
        (GoesBack::ByPlay { within: Some(seconds) }, Some(4)) => format!("Twoje miejsce czeka jeszcze {seconds} s: naciśnij „Graj”, aby wrócić."),
        (GoesBack::ByPlay { within: Some(seconds) }, _) => format!("Your place waits for {seconds} s more: press Play to go back."),
        (GoesBack::ByPlay { within: None }, Some(1)) => "Пока он идёт, кнопка «Играть» вернёт вас в него.".to_owned(),
        (GoesBack::ByPlay { within: None }, Some(2)) => "Поки він триває, кнопка «Грати» поверне вас до нього.".to_owned(),
        (GoesBack::ByPlay { within: None }, Some(3)) => "Solange es läuft, bringt dich „Spielen“ zurück.".to_owned(),
        (GoesBack::ByPlay { within: None }, Some(4)) => "Dopóki trwa, przycisk „Graj” zabierze cię z powrotem.".to_owned(),
        (GoesBack::ByPlay { within: None }, _) => "As long as it lasts, Play takes you back to it.".to_owned(),
    };
    format!("{lost} {way}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATCH: u32 = 7;

    /// By the second at which each thing happens to a player of this match who is there or not at each second.
    fn turns(line: &mut Line, is_in_match: bool, begun: Instant, seconds: std::ops::Range<u64>, is_there: bool) -> Vec<(u64, Turn)> {
        let mut is_in_match = is_in_match;
        let hears = |second| {
            let turn = line.hears(MATCH, is_there, is_in_match, begun + Duration::from_secs(second))?;
            is_in_match = turn != Turn::IsFreed;
            Some((second, turn))
        };
        seconds.filter_map(hears).collect()
    }

    #[test]
    fn who_was_there_is_freed_after_six_seconds_and_who_is_on_his_way_after_thirty() {
        let begun = Instant::now();
        let mut line = Line::default();
        line.is_sent();
        assert_eq!(turns(&mut line, true, begun, 0..5, true), []);
        assert_eq!(turns(&mut line, true, begun, 5..60, false), [(5, Turn::IsLost), (11, Turn::IsFreed)]);
        assert!(!line.has_not_reached(MATCH));

        line.is_sent();
        assert_eq!(turns(&mut line, true, begun, 60..70, false), [], "he is on his way for ten seconds");
        assert_eq!(turns(&mut line, true, begun, 70..75, true), []);

        line.is_sent();
        assert_eq!(turns(&mut line, true, begun, 80..200, false), [(110, Turn::IsFreed)]);
        assert!(line.has_not_reached(MATCH));
    }

    /// A game that is freed on its way and comes in a moment later plays, and is in its match again.
    #[test]
    fn who_was_freed_and_arrives_is_in_his_match() {
        let begun = Instant::now();
        let mut line = Line::default();
        line.is_sent();
        assert_eq!(turns(&mut line, true, begun, 0..32, false), [(30, Turn::IsFreed)]);
        assert_eq!(turns(&mut line, false, begun, 32..40, true), [(32, Turn::IsThere)]);
        assert!(!line.has_not_reached(MATCH));
    }

    /// A player whom the lobby never freed from the match is not put into it: his game was started anew, and the match has not seen it yet.
    #[test]
    fn nobody_else_is_put_into_a_match() {
        assert_eq!(turns(&mut Line::default(), false, Instant::now(), 0..40, true), []);
        assert_eq!(turns(&mut Line::default(), false, Instant::now(), 0..40, false), []);
    }

    /// The message box takes 255 bytes.
    #[test]
    fn every_text_fits_the_message_box() {
        for language in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            for goes_back in [GoesBack::InAMoment, GoesBack::InSeconds(15), GoesBack::ByPlay { within: Some(300) }, GoesBack::ByPlay { within: None }] {
                let text = text(goes_back, language);
                assert!(text.len() <= 255, "{} bytes: {text}", text.len());
            }
        }
    }
}

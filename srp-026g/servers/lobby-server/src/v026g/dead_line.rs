//! A player whose line to his match went dead gets his Play back.
//!
//! The game gives a match up that says nothing for 5 s: it closes it, stands in its lobby and tells the lobby server nothing
//! (`docs/notes/match.md`, `close_current_match(0)`). For the lobby server he stayed in his match, and the game keeps Play off for who
//! is in one (its log: `PlayBtn disabled reason is: state=2`). So he could not go back to the place that the match kept for him; only a
//! game started anew could.
//!
//! The match server counts him as gone after 10 s. [`GAME_GIVES_UP`] after that he is in the lobby for the lobby server too: his Play
//! works and takes him back to his place (`play::back_to_seat`), and a message says so in his language.

use std::time::{Duration, Instant};

use survarium::v026g::lobby::requests::id;
use survarium::v026g::lobby::{self, ClientState};

use super::core::Core;
use super::play::HeldPlace;

/// The line can be dead one way, and the game still play when the match server counts it as gone. It hears nothing from then on, and has
/// given the match up when so much time is over.
const GAME_GIVES_UP: Duration = Duration::from_secs(6);

impl Core<'_> {
    /// Everybody whose match goes on without him gets his Play back.
    pub(super) fn free_who_lost_the_line(&mut self, now: Instant) {
        for addr in self.players() {
            let gone = self.goes_on_without(addr, now);
            let Some(player) = self.player_mut(addr) else {
                continue;
            };
            let Some((match_id, held)) = gone else {
                player.gone_since = None;
                continue;
            };
            if now < *player.gone_since.get_or_insert(now) + GAME_GIVES_UP {
                continue;
            }
            player.gone_since = None;
            player.in_match = None;
            player.connect = None;
            log::info!("{}: its line to match {match_id:#x} is dead; it is in the lobby, and its Play takes it back", player.name);
            let text = may_go_back_text(held.map(|held| held.until.saturating_duration_since(now)), player.language);
            self.send(addr, lobby::client_state(&ClientState::Lobby, None));
            self.deny(addr, id::PLAY, &text);
        }
    }

    /// The match (the match server's id) that the player at `addr` is in for the lobby, if it goes on and he is not there, and how it
    /// holds his place.
    fn goes_on_without(&self, addr: udp_transport::relay::Peer, now: Instant) -> Option<(u32, Option<HeldPlace>)> {
        let player = self.player(addr)?;
        let (match_id, place) = self.store.matchmaking().seat_of_account(player.account_id)?;
        if player.in_match != Some(match_id) {
            return None;
        }
        let ticket = self.matches.get(&match_id)?.ticket.match_id;
        let is_there = self.host.live(ticket, now)?.present >> place & 1 != 0;
        (!is_there).then(|| (ticket, self.host.held_place(ticket, place)))
    }
}

/// In the game's language, as `replay::refusal_text`. `held`: so long the match holds his place; `None`: as long as it lasts.
fn may_go_back_text(held: Option<Duration>, language: Option<u8>) -> String {
    let Some(seconds) = held.map(|held| held.as_secs()) else {
        let text = match language {
            Some(1) => "Связь с матчем прервалась. Нажмите «Играть», чтобы вернуться в него.",
            Some(2) => "Зв'язок із матчем перервався. Натисніть «Грати», щоб повернутися до нього.",
            Some(3) => "Die Verbindung zum Match ist abgebrochen. Drücke „Spielen“, um zurückzukehren.",
            Some(4) => "Połączenie z meczem zostało przerwane. Naciśnij „Graj”, aby do niego wrócić.",
            _ => "The connection to the match was lost. Press Play to go back to it.",
        };
        return text.to_owned();
    };
    match language {
        Some(1) => format!("Связь с матчем прервалась. Ваше место ждёт ещё {seconds} с: нажмите «Играть», чтобы вернуться."),
        Some(2) => format!("Зв'язок із матчем перервався. Ваше місце чекає ще {seconds} с: натисніть «Грати», щоб повернутися."),
        Some(3) => format!("Die Verbindung zum Match ist abgebrochen. Dein Platz wartet noch {seconds} s: Drücke „Spielen“, um zurückzukehren."),
        Some(4) => format!("Połączenie z meczem zostało przerwane. Twoje miejsce czeka jeszcze {seconds} s: naciśnij „Graj”, aby wrócić."),
        _ => format!("The connection to the match was lost. Your place waits for {seconds} s more: press Play to go back."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The message box takes 255 bytes.
    #[test]
    fn every_text_fits_the_message_box() {
        for language in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            for held in [None, Some(Duration::from_secs(300))] {
                let text = may_go_back_text(held, language);
                assert!(text.len() <= 255, "{} bytes: {text}", text.len());
            }
        }
    }
}

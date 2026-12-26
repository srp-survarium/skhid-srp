//! Which games have what the server has just relayed to them as its own: the transport knows what each has acknowledged,
//! and what it gave up sending, for a value goes no longer once a game could not take it at its tick ([`TooLate`]).
//!
//! [`TooLate`]: super::TooLate

use mission_run::teleport::Word;

use super::{Flight, Game, Peer};

/// The messages that went to the games at one call: the place of each game, and the message's number on its line.
#[derive(Debug, Default)]
pub(super) struct Receipt(Vec<(usize, u64)>);

impl Receipt {
    /// Only what went to the game of the player at `place`: no other game needs to have it.
    pub(super) fn only(mut self, place: usize) -> Receipt {
        self.0.retain(|&(game, _)| game == place);
        self
    }
}

impl Game {
    /// Does `send`, and keeps count of what it relays to the games that play.
    pub(super) fn receipted<T>(&mut self, send: impl FnOnce(&mut Game) -> T) -> (T, Receipt) {
        let newest = |peer: &Option<Peer>| peer.as_ref()?.in_flight.back().map(|one| one.serial);
        let before: Vec<Option<u64>> = self.peers.iter().map(newest).collect();
        let done = send(self);
        let games = self.peers.iter().zip(before).enumerate();
        let sent = games.flat_map(|(game, (peer, before))| {
            let in_flight = peer.iter().flat_map(|peer| &peer.in_flight);
            let new = in_flight.filter(move |one| one.flight == Flight::Relay && before.is_none_or(|before| one.serial > before));
            new.map(move |one| (game, one.serial))
        });
        (done, Receipt(sent.collect()))
    }

    /// What is known of the games having it: one has all of it, or every one lacks some of it for good. With no game to
    /// send it to there is nothing to miss: a game that is not yet playing is given it with its world.
    pub(super) fn word_of(&self, receipt: &Receipt) -> Word {
        let mut word = Word::Had;
        for games in receipt.0.chunk_by(|one, next| one.0 == next.0) {
            let Some(peer) = self.peers[games[0].0].as_ref() else { continue };
            if games.iter().all(|&(_, serial)| peer.transport.is_delivered(serial)) {
                return Word::Had;
            }
            if games.iter().any(|&(_, serial)| peer.transport.is_lost(serial)) {
                if word == Word::Had {
                    word = Word::Lost;
                }
            } else {
                word = Word::Unheard;
            }
        }
        word
    }
}

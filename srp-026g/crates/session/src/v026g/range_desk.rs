//! The shooting range's tokens (`docs/notes/shooting-range.md`): what the real lobby and the web
//! page share for one range start, as `replays` share a replay's download.
//!
//! - The lobby gives a setup's bytes a token ([`RangeDesk::offer`]) and sends the game the link
//!   `range <token>`. One token a session: a new one withdraws the old.
//! - The web page serves the bytes once, by the token ([`RangeDesk::take_setup`]: `GET
//!   /range/<token>`), and takes the updater's word of the local host: `ready` with its port
//!   ([`RangeDesk::ready`]) or `failed` with a code ([`RangeDesk::failed`]). Each is taken once,
//!   only after the setup was served.
//! - The lobby reads that word ([`RangeDesk::news`]) and withdraws the token when it is done with
//!   it ([`RangeDesk::withdraw`]): the match sent, refused, timed out, or the session over.
//!
//! A token is 128 bits from the system's generator, 32 lower-case hex digits; it lives
//! [`TOKEN_LIFE`] at most. Tokens are kept in memory only: a restart ends them. A log line shows
//! its first six digits ([`super::replays::token_tag`]).

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::num::NonZeroU16;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use password_hash::rand_core::{OsRng, RngCore};

use crate::LockExt;

/// How long a token lives: the lobby's wait for "ready" (200 s) and a little more.
pub const TOKEN_LIFE: Duration = Duration::from_secs(230);

/// Live tokens at most, the whole server's: past it the oldest goes.
const MAX_TOKENS: usize = 4096;

/// A token's 16 bytes.
type Key = [u8; 16];

/// What the updater said of the local host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The host listens on 127.0.0.1 at this port.
    Ready { port: NonZeroU16 },
    /// The updater's failure code (1 no host program, 2 it did not say ready, 3 anything else).
    Failed { code: u8 },
}

/// Where a token's start is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    /// Its setup waits for the web page's one `GET`.
    Offered(Vec<u8>),
    /// Served; the updater's word waits.
    Served,
    /// The updater spoke.
    Told(News),
}

#[derive(Debug)]
struct Ticket {
    session_id: u32,
    made: Instant,
    stage: Stage,
}

/// The shooting range's tokens of one server: one, shared by the lobby and the web page.
#[derive(Default)]
pub struct RangeDesk {
    tickets: Mutex<HashMap<Key, Ticket>>,
}

/// Why a `ready` or `failed` call is not taken: the web page answers each with "not found".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not a live token (malformed, unknown, past its life, withdrawn).
    Unknown,
    /// Its setup was not served yet, or the updater spoke already.
    OutOfTurn,
    /// A port of 0 or a code that is none.
    BadValue,
}

impl RangeDesk {
    pub fn new() -> Self {
        Self::default()
    }

    /// A token for `session_id`'s setup `bytes`; the session's earlier token, if any, is withdrawn.
    /// None when the system gives no randomness (logged).
    pub fn offer(&self, session_id: u32, bytes: Vec<u8>, now: Instant) -> Option<String> {
        let mut key = [0u8; 16];
        if let Err(error) = OsRng.try_fill_bytes(&mut key) {
            log::error!("Shooting range: no randomness for a token: {error}");
            return None;
        }
        let mut tickets = self.tickets.locked();
        tickets.retain(|_, ticket| ticket.session_id != session_id && now.saturating_duration_since(ticket.made) < TOKEN_LIFE);
        if tickets.len() >= MAX_TOKENS
            && let Some(oldest) = tickets.iter().min_by_key(|(_, ticket)| ticket.made).map(|(key, _)| *key)
        {
            tickets.remove(&oldest);
        }
        tickets.insert(
            key,
            Ticket {
                session_id,
                made: now,
                stage: Stage::Offered(bytes),
            },
        );
        Some(hex(&key))
    }

    /// The setup of a live token, once: a second take, or any of an unknown token, is none.
    pub fn take_setup(&self, token: &str, now: Instant) -> Option<Vec<u8>> {
        let key = super::replays::parse_token(token)?;
        let mut tickets = self.tickets.locked();
        let ticket = tickets.get_mut(&key).filter(|ticket| live(ticket, now))?;
        match std::mem::replace(&mut ticket.stage, Stage::Served) {
            Stage::Offered(bytes) => Some(bytes),
            other => {
                ticket.stage = other;
                None
            }
        }
    }

    /// The updater's `ready`: the local host listens at `port` (1 to 65 535).
    pub fn ready(&self, token: &str, port: u16, now: Instant) -> Result<(), Refused> {
        let port = NonZeroU16::new(port).ok_or(Refused::BadValue)?;
        self.tell(token, News::Ready { port }, now)
    }

    /// The updater's `failed` with its code (1 to 255).
    pub fn failed(&self, token: &str, code: u8, now: Instant) -> Result<(), Refused> {
        if code == 0 {
            return Err(Refused::BadValue);
        }
        self.tell(token, News::Failed { code }, now)
    }

    fn tell(&self, token: &str, news: News, now: Instant) -> Result<(), Refused> {
        let key = super::replays::parse_token(token).ok_or(Refused::Unknown)?;
        let mut tickets = self.tickets.locked();
        let ticket = tickets
            .get_mut(&key)
            .filter(|ticket| live(ticket, now))
            .ok_or(Refused::Unknown)?;
        match ticket.stage {
            Stage::Served => {
                ticket.stage = Stage::Told(news);
                Ok(())
            }
            Stage::Offered(_) | Stage::Told(_) => Err(Refused::OutOfTurn),
        }
    }

    /// What the updater said of the token's host, if it spoke; none for a token not live.
    pub fn news(&self, token: &str, now: Instant) -> Option<News> {
        let key = super::replays::parse_token(token)?;
        match self.tickets.locked().get(&key).filter(|ticket| live(ticket, now))?.stage {
            Stage::Told(news) => Some(news),
            Stage::Offered(_) | Stage::Served => None,
        }
    }

    /// Whether its setup was served (the updater has it).
    pub fn served(&self, token: &str) -> bool {
        let Some(key) = super::replays::parse_token(token) else {
            return false;
        };
        self.tickets
            .locked()
            .get(&key)
            .is_some_and(|ticket| !matches!(ticket.stage, Stage::Offered(_)))
    }

    /// The token is done with: nothing more is served or taken for it.
    pub fn withdraw(&self, token: &str) {
        if let Some(key) = super::replays::parse_token(token) {
            self.tickets.locked().remove(&key);
        }
    }

    /// Live tokens now (for the tests and the log).
    pub fn live_tokens(&self, now: Instant) -> usize {
        self.tickets.locked().values().filter(|ticket| live(ticket, now)).count()
    }
}

fn live(ticket: &Ticket, now: Instant) -> bool {
    now.saturating_duration_since(ticket.made) < TOKEN_LIFE
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_is_served_once_then_the_host_is_told_once() {
        let desk = RangeDesk::new();
        let now = Instant::now();
        let token = desk.offer(7, vec![1, 2, 3], now).unwrap();
        assert_eq!(token.len(), 32);
        assert!(token.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
        // Not ready before its setup is served.
        assert_eq!(desk.ready(&token, 4000, now), Err(Refused::OutOfTurn));
        assert!(!desk.served(&token));
        assert_eq!(desk.take_setup(&token, now), Some(vec![1, 2, 3]));
        assert_eq!(desk.take_setup(&token, now), None, "once");
        assert!(desk.served(&token));
        assert_eq!(desk.news(&token, now), None);
        assert_eq!(desk.ready(&token, 0, now), Err(Refused::BadValue));
        assert_eq!(desk.ready(&token, 4000, now), Ok(()));
        assert_eq!(desk.news(&token, now), Some(News::Ready { port: NonZeroU16::new(4000).unwrap() }));
        assert_eq!(desk.failed(&token, 2, now), Err(Refused::OutOfTurn), "told once");
        desk.withdraw(&token);
        assert_eq!(desk.news(&token, now), None);
        assert_eq!(desk.ready(&token, 4000, now), Err(Refused::Unknown));
    }

    #[test]
    fn tokens_are_the_sessions_own_and_short_lived() {
        let desk = RangeDesk::new();
        let now = Instant::now();
        let first = desk.offer(7, vec![1], now).unwrap();
        let other = desk.offer(8, vec![2], now).unwrap();
        let second = desk.offer(7, vec![3], now).unwrap();
        assert_ne!(first, second);
        assert_eq!(desk.take_setup(&first, now), None, "withdrawn by the session's new one");
        assert_eq!(desk.take_setup(&other, now), Some(vec![2]));
        let late = now + TOKEN_LIFE;
        assert_eq!(desk.take_setup(&second, late), None, "past its life");
        assert_eq!(desk.failed(&other, 1, late), Err(Refused::Unknown));
        for bad in ["", "abc", &"A".repeat(32), &"g".repeat(32), &"0".repeat(33)] {
            assert_eq!(desk.take_setup(bad, now), None);
            assert_eq!(desk.ready(bad, 1, now), Err(Refused::Unknown));
        }
        assert_eq!(desk.failed(&other, 0, now), Err(Refused::BadValue));
        assert_eq!(desk.failed(&other, 3, now), Ok(()));
        assert_eq!(desk.news(&other, now), Some(News::Failed { code: 3 }));
        assert_eq!(desk.live_tokens(now), 2);
    }
}

//! The secret of the optional direct paths between players (peer prediction,
//! `docs/notes/peer_prediction.md`): given once by the sign-in's encrypted
//! reply, it authenticates a game's rendezvous requests and keys the match
//! server's introductions to it. The public UDP session id authenticates
//! nothing. A key is never saved, logged or shown by `Debug`. The session owns
//! the introductions' nonce sequence and the requests' replay counter across
//! all of its matches and reconnects.

use password_hash::rand_core::{OsRng, RngCore};

use crate::{LockExt, SessionStore, switch_value};

/// `SRP_DIRECT_PATHS` (default off): whether a game that offers direct paths
/// gets their secret at its sign-in, and the match server introduces the
/// players of a match to each other. An introduction tells each player the
/// other's address. Off, the login server's reply stays the plain 11 bytes
/// and the match server drops the rendezvous datagrams unread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DirectPaths {
    #[default]
    Off,
    On,
}

impl DirectPaths {
    pub const SETTING: &'static str = "SRP_DIRECT_PATHS";

    /// The environment's setting.
    pub fn from_env() -> Self {
        Self::parse(std::env::var(Self::SETTING).ok().as_deref())
    }

    /// `on` or `off` ([`switch_value`]); unset or unreadable is off.
    pub fn parse(value: Option<&str>) -> Self {
        if switch_value(Self::SETTING, value, false) {
            Self::On
        } else {
            Self::Off
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
        }
    }
}

pub(super) struct Credentials {
    key: [u8; 32],
    /// The nonce of the next introduction; `None` once all were used.
    next_control: Option<u64>,
    /// The newest request accepted.
    last_request: Option<u64>,
}

impl Drop for Credentials {
    fn drop(&mut self) {
        self.key = [0; 32];
        // Keeps the wipe from being dropped as a dead store.
        std::hint::black_box(&self.key);
    }
}

impl SessionStore {
    /// For the sign-in, once, before its reply: the session's new secret.
    /// `None` if the system has no entropy, the session ended, or it has one
    /// already: its game then plays without direct paths.
    pub fn issue_prediction_credentials(&self, session_id: u32) -> Option<[u8; 32]> {
        let mut sessions = self.sessions.locked();
        let session = sessions.get_mut(&session_id)?;
        if session.ended || session.prediction.is_some() {
            return None;
        }
        let mut key = [0; 32];
        OsRng.try_fill_bytes(&mut key).ok()?;
        session.prediction = Some(Credentials {
            key,
            next_control: Some(0),
            last_request: None,
        });
        Some(key)
    }

    /// The key a rendezvous request of this session is checked with. A
    /// session restored from disk has none: its public id opens nothing.
    pub fn prediction_key(&self, session_id: u32) -> Option<[u8; 32]> {
        let sessions = self.sessions.locked();
        let session = sessions.get(&session_id)?;
        if session.ended {
            return None;
        }
        session
            .prediction
            .as_ref()
            .map(|credentials| credentials.key)
    }

    /// The key and a server-to-client AES-GCM nonce never used before, taken
    /// before the encryption: an introduction that is not sent uses its
    /// nonce too. Once all are used, no more introductions: a nonce never
    /// wraps or comes again.
    pub fn prediction_control_key(&self, session_id: u32) -> Option<([u8; 32], u64)> {
        let mut sessions = self.sessions.locked();
        let session = sessions.get_mut(&session_id)?;
        if session.ended {
            return None;
        }
        let credentials = session.prediction.as_mut()?;
        let sequence = credentials.next_control?;
        credentials.next_control = sequence.checked_add(1);
        Some((credentials.key, sequence))
    }

    /// An authenticated request whose endpoint was proven: whether its
    /// sequence is newer than every one accepted before, which it then is.
    /// Survives match changes and the rendezvous forgetting the session.
    pub fn accept_prediction_request(&self, session_id: u32, sequence: u64) -> bool {
        let mut sessions = self.sessions.locked();
        let Some(session) = sessions.get_mut(&session_id).filter(|s| !s.ended) else {
            return false;
        };
        let Some(credentials) = session.prediction.as_mut() else {
            return false;
        };
        if credentials
            .last_request
            .is_some_and(|last| sequence <= last)
        {
            return false;
        }
        credentials.last_request = Some(sequence);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SessionEnd;

    #[test]
    fn credentials_require_issuance_and_die_with_the_session() {
        let store = SessionStore::new();
        let account = store.get_or_create_account(std::net::Ipv4Addr::LOCALHOST.into(), "peer");
        let session = store.create_session(account);
        assert_eq!(store.prediction_key(session), None);
        assert_eq!(store.prediction_control_key(session), None);
        assert!(!store.accept_prediction_request(session, 0));
        let key = store.issue_prediction_credentials(session).unwrap();
        assert_eq!(store.issue_prediction_credentials(session), None);
        assert_eq!(store.prediction_key(session), Some(key));
        assert_eq!(store.prediction_control_key(session), Some((key, 0)));
        assert_eq!(store.prediction_control_key(session), Some((key, 1)));
        assert!(store.accept_prediction_request(session, u64::MAX));
        assert!(!store.accept_prediction_request(session, u64::MAX));
        assert!(!store.accept_prediction_request(session, 0));
        store
            .sessions
            .locked()
            .get_mut(&session)
            .unwrap()
            .prediction
            .as_mut()
            .unwrap()
            .next_control = Some(u64::MAX);
        assert_eq!(store.prediction_control_key(session), Some((key, u64::MAX)));
        assert_eq!(store.prediction_control_key(session), None);
        assert!(store.end_session(session, SessionEnd::SignedOut));
        assert_eq!(store.prediction_key(session), None);
        assert_eq!(store.issue_prediction_credentials(session), None);
    }

    #[test]
    fn direct_paths_are_off_unless_switched_on() {
        assert_eq!(DirectPaths::default(), DirectPaths::Off);
        assert_eq!(DirectPaths::parse(None), DirectPaths::Off);
        assert_eq!(DirectPaths::parse(Some("")), DirectPaths::Off);
        assert_eq!(DirectPaths::parse(Some("off")), DirectPaths::Off);
        assert_eq!(DirectPaths::parse(Some("maybe")), DirectPaths::Off);
        assert_eq!(DirectPaths::parse(Some("on")), DirectPaths::On);
        assert_eq!(DirectPaths::parse(Some(" ON ")), DirectPaths::On);
    }
}

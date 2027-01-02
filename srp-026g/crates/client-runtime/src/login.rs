//! The login server's peer credentials, from the TLS thread to the game thread.
//!
//! A game that advertised the peer protocol gets, after the usual 11-byte TLS
//! connection reply, `SPK1` and a 32-byte secret: 47 bytes in all. The TLS
//! callback publishes what one reply says into this mailbox; the game thread
//! takes it when it connects to a match ([`Mailbox::take`]), and the
//! rendezvous then owns the key and its request sequence (`rendezvous::Login`).
//!
//! The rules are the frozen C reference's (`pp_tls_reply` and `pp_connect` in
//! `tests/rendezvous_baseline/peer_prediction_runtime_026g.c`): a reply is
//! dropped while the other side holds the mailbox, never waited for; any
//! reply but a complete credential one clears the login at the next connect;
//! a connect that finds the mailbox busy keeps the login it has. The storage
//! is plain atomics, so no `unsafe`; every slot is zeroed once it is read or
//! replaced.

use crate::rendezvous::{CredentialUpdate, Credentials, SessionId};
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

/// A complete credential reply: the stock 11 bytes, `SPK1`, the secret.
pub const REPLY: usize = 47;

const EMPTY: u8 = 0;
const CLEAR: u8 = 1;
const CREDENTIALS: u8 = 2;

/// What a reply did to the mailbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Published {
    /// The game thread held the mailbox: the reply is dropped, as in C.
    Busy,
    /// Not a credential reply: the next connect forgets the login.
    Cleared,
    /// A session and its secret wait for the next connect.
    Credentials,
}

/// One reply's worth of credentials, shared by the TLS callback and the game
/// thread. Lives in a `static`. Its layout is fixed (C: the lock, the state
/// byte, the session at 4, the secret at 8) so a check of the exe can fill it
/// as a reply would.
#[repr(C)]
pub struct Mailbox {
    lock: AtomicBool,
    state: AtomicU8,
    session: AtomicU32,
    key: [AtomicU32; 8],
}

impl Default for Mailbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Mailbox {
    pub const fn new() -> Self {
        Self {
            lock: AtomicBool::new(false),
            state: AtomicU8::new(EMPTY),
            session: AtomicU32::new(0),
            key: [const { AtomicU32::new(0) }; 8],
        }
    }

    fn acquire(&self) -> Option<Held<'_>> {
        // Made only when this side took it: a Held dropped releases the lock.
        (!self.lock.swap(true, Ordering::Acquire)).then(|| Held(self))
    }

    fn wipe(&self) {
        self.session.store(0, Ordering::Relaxed);
        for word in &self.key {
            word.store(0, Ordering::Relaxed);
        }
    }

    /// The TLS callback's reply (`bytes` what the callback says it received).
    pub fn publish(&self, bytes: &[u8]) -> Published {
        let Some(_held) = self.acquire() else {
            return Published::Busy;
        };
        self.wipe();
        let credential = bytes.len() == REPLY && bytes[0] == 8 && bytes[11..15] == *b"SPK1";
        if !credential {
            self.state.store(CLEAR, Ordering::Relaxed);
            return Published::Cleared;
        }
        self.session.store(
            u32::from_le_bytes(bytes[1..5].try_into().unwrap()),
            Ordering::Relaxed,
        );
        for (word, chunk) in self.key.iter().zip(bytes[15..].chunks_exact(4)) {
            word.store(
                u32::from_le_bytes(chunk.try_into().unwrap()),
                Ordering::Relaxed,
            );
        }
        self.state.store(CREDENTIALS, Ordering::Relaxed);
        Published::Credentials
    }

    /// What a connect hands the rendezvous. `key` takes the secret into its
    /// own erasing storage; the bytes it is given are zeroed after it returns.
    pub fn take<K>(&self, key: impl FnOnce(&mut [u8; 32]) -> K) -> CredentialUpdate<K> {
        let Some(_held) = self.acquire() else {
            return CredentialUpdate::Unchanged;
        };
        let update = match self.state.swap(EMPTY, Ordering::Relaxed) {
            CREDENTIALS => {
                let mut secret = [0; 32];
                for (chunk, word) in secret.chunks_exact_mut(4).zip(&self.key) {
                    chunk.copy_from_slice(&word.load(Ordering::Relaxed).to_le_bytes());
                }
                let session = SessionId(self.session.load(Ordering::Relaxed));
                let owned = key(&mut secret);
                secret.fill(0);
                core::hint::black_box(&secret);
                CredentialUpdate::Replace(Credentials::new(session, owned))
            }
            CLEAR => CredentialUpdate::Clear,
            _ => CredentialUpdate::Unchanged,
        };
        self.wipe();
        update
    }

    /// Whether every slot of the secret and session is zero (tests and checks).
    pub fn is_wiped(&self) -> bool {
        self.session.load(Ordering::Relaxed) == 0
            && self.key.iter().all(|word| word.load(Ordering::Relaxed) == 0)
    }
}

/// The mailbox held by one side; released on drop.
struct Held<'a>(&'a Mailbox);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.lock.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(session: u32, fill: u8) -> [u8; REPLY] {
        let mut p = [0; REPLY];
        p[0] = 8;
        p[1..5].copy_from_slice(&session.to_le_bytes());
        p[11..15].copy_from_slice(b"SPK1");
        p[15..].fill(fill);
        p
    }

    #[test]
    fn a_reply_waits_for_one_connect_and_is_wiped_when_taken() {
        let mailbox = Mailbox::new();
        assert!(matches!(mailbox.take(|k| *k), CredentialUpdate::Unchanged));
        assert_eq!(mailbox.publish(&reply(9, 0x31)), Published::Credentials);
        assert!(!mailbox.is_wiped());
        let mut seen = [0; 32];
        let CredentialUpdate::Replace(credentials) = mailbox.take(|k| {
            seen = *k;
            k.fill(0);
        }) else {
            panic!("credentials expected")
        };
        drop(credentials);
        assert_eq!(seen, [0x31; 32]);
        assert!(mailbox.is_wiped());
        assert!(matches!(mailbox.take(|k| *k), CredentialUpdate::Unchanged));
    }

    #[test]
    fn a_legacy_or_partial_reply_clears_and_a_newer_one_replaces() {
        let mailbox = Mailbox::new();
        let full = reply(9, 0x31);
        assert_eq!(mailbox.publish(&full[..11]), Published::Cleared);
        assert!(matches!(mailbox.take(|k| *k), CredentialUpdate::Clear));
        assert_eq!(mailbox.publish(&full), Published::Credentials);
        assert_eq!(mailbox.publish(&reply(10, 0x42)), Published::Credentials);
        let CredentialUpdate::Replace(c) = mailbox.take(|k| *k) else {
            panic!()
        };
        let _ = c;
        assert_eq!(mailbox.publish(&full), Published::Credentials);
        assert_eq!(mailbox.publish(&full[..46]), Published::Cleared);
        assert!(mailbox.is_wiped(), "a clearing reply wipes the older secret at once");
        let mut wrong = full;
        wrong[0] = 9;
        assert_eq!(mailbox.publish(&wrong), Published::Cleared);
        wrong = full;
        wrong[14] = b'2';
        assert_eq!(mailbox.publish(&wrong), Published::Cleared);
    }

    #[test]
    fn a_held_mailbox_drops_the_reply_and_keeps_the_login() {
        let mailbox = Mailbox::new();
        assert_eq!(mailbox.publish(&reply(9, 0x31)), Published::Credentials);
        let held = mailbox.acquire().unwrap();
        assert_eq!(mailbox.publish(&reply(10, 0x42)), Published::Busy);
        assert!(matches!(mailbox.take(|k| *k), CredentialUpdate::Unchanged));
        drop(held);
        let CredentialUpdate::Replace(c) = mailbox.take(|k| *k) else {
            panic!()
        };
        let _ = c;
    }
}

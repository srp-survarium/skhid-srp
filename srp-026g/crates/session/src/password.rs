//! Passwords, kept only as salted argon2id hashes in the PHC string form
//! (`$argon2id$v=19$m=...,t=...,p=...$<salt>$<hash>`). The password itself
//! is never stored or logged. Hashing and checking take tens of
//! milliseconds: call them with no lock held.

use std::sync::{Condvar, Mutex, PoisonError};

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use password_hash::rand_core::OsRng;

/// Hashes made or checked at once, at most: each holds argon2's default
/// 19 MiB while it runs, so all of them together hold 38 MiB at the most,
/// and one CPU is as busy with two as with more. The others wait their turn.
pub const MAX_HASHES_AT_ONCE: usize = 2;

/// How many hashes are being made or checked now.
static HASHING: Mutex<usize> = Mutex::new(0);
static HASH_DONE: Condvar = Condvar::new();

/// One of the [`MAX_HASHES_AT_ONCE`] turns, given back when dropped (a
/// panic's unwinding too).
struct HashTurn;

impl HashTurn {
    fn wait() -> Self {
        let hashing = HASHING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut hashing = HASH_DONE
            .wait_while(hashing, |hashing| *hashing >= MAX_HASHES_AT_ONCE)
            .unwrap_or_else(PoisonError::into_inner);
        *hashing += 1;
        Self
    }
}

impl Drop for HashTurn {
    fn drop(&mut self) {
        *HASHING.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        HASH_DONE.notify_one();
    }
}

/// A new hash of `password`, with a fresh random salt. `None` only if the
/// hasher fails, which its default parameters never make it do.
pub fn hash(password: &[u8]) -> Option<String> {
    let salt = SaltString::generate(&mut OsRng);
    let _turn = HashTurn::wait();
    Argon2::default()
        .hash_password(password, &salt)
        .ok()
        .map(|hash| hash.to_string())
}

/// Whether `password` is the one `hash` was made from. The comparison takes
/// the same time however much of it matches. A hash that can't be read
/// matches nothing.
pub fn verify(hash: &str, password: &[u8]) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    let _turn = HashTurn::wait();
    Argon2::default().verify_password(password, &parsed).is_ok()
}

/// Whether `digest` is what the 0.26g client sends in place of a password:
/// the SHA-1 of the password as 40 lower-case hex characters
/// (`docs/notes/login_chat.md` 4.3). It is that account's whole
/// secret, so it is hashed, checked and never logged as a password is.
pub fn is_sha1_digest(digest: &[u8]) -> bool {
    digest.len() == 40
        && digest
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_argon2id_salted_and_never_holds_the_password() {
        let first = hash(b"test-password-1").unwrap();
        assert!(first.starts_with("$argon2id$"));
        assert!(!first.contains("test-password-1"));
        // A fresh salt every time.
        assert_ne!(first, hash(b"test-password-1").unwrap());
        assert!(verify(&first, b"test-password-1"));
        assert!(!verify(&first, b"test-password-2"));
        assert!(!verify(&first, b""));
        assert!(!verify("not a hash", b"test-password-1"));
    }

    #[test]
    fn a_sha1_digest_is_forty_lower_case_hex_characters() {
        assert!(is_sha1_digest(b"da39a3ee5e6b4b0d3255bfef95601890afd80709"));
        // Upper case, too short, too long, not hex.
        assert!(!is_sha1_digest(b"DA39A3EE5E6B4B0D3255BFEF95601890AFD80709"));
        assert!(!is_sha1_digest(b"da39a3ee5e6b4b0d3255bfef95601890afd8070"));
        assert!(!is_sha1_digest(
            b"da39a3ee5e6b4b0d3255bfef95601890afd807090"
        ));
        assert!(!is_sha1_digest(b"ga39a3ee5e6b4b0d3255bfef95601890afd80709"));
        assert!(!is_sha1_digest(b""));
    }
}

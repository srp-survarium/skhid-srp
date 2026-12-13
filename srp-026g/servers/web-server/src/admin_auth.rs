//! Who may use the admin page (`/admin`): the accounts whose role is admin
//! (`session::Role`), signing in with their game account's user name and
//! password, checked against its hash as a game's sign-in is
//! (`SessionStore::admin_sign_in`). A sign-in opens a session: a random
//! cookie (`HttpOnly`, `Secure`, `SameSite=Strict`, for [`SESSION_LIFE`])
//! and a form token every form of the page sends back, so no other site can
//! make a signed-in browser act. Each request checks the account again: one
//! banned or made a player since is signed out ([`Gate::end_sessions_of`]).
//! A script (`release/moderate`) sends the name and password with each form
//! instead ([`Gate::script`]). Failed sign-ins are limited per address and
//! per name ([`MAX_FAILURES`] in [`FAILURE_WINDOW`]). Sessions live in
//! memory: a restart signs everyone out.

use sha1::Digest as _;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use session::{LockExt, SessionStore};

use crate::locked;

/// Where the page is. Nothing on the site links to it.
pub(crate) const PATH: &str = "/admin";
/// The session cookie: `__Host-` makes browsers keep it for this host and
/// HTTPS only.
const COOKIE: &str = "__Host-skhid-admin";
/// How long a session lasts from its sign-in.
const SESSION_LIFE: Duration = Duration::from_secs(12 * 3600);
/// Sessions kept at most; the oldest goes for a new one.
const MAX_SESSIONS: usize = 64;
/// Failed sign-ins an address, or a name, may make in [`FAILURE_WINDOW`];
/// then every sign-in of it is refused until the window is over.
pub(crate) const MAX_FAILURES: u32 = 5;
const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Addresses and names whose failures are remembered, at most.
const MAX_FAILURE_KEYS: usize = 4096;

/// An admin whose request is let in: their account, and the token their
/// forms carry (empty for a script, whose forms carry the password instead).
pub(crate) struct SignedIn {
    pub(crate) account_id: u32,
    /// The account's user name.
    pub(crate) login: String,
    pub(crate) form_token: String,
}

/// Why a request is not let in.
pub(crate) enum Refused {
    /// No session, an expired one, or a form without its token.
    NotSignedIn,
    /// A wrong name or password, or an account that is not an admin.
    Wrong,
    /// Too many failed sign-ins of the address or the name lately.
    Locked,
}

/// A session: whose, its form token, until when.
struct Session {
    account_id: u32,
    form_token: String,
    until: Instant,
}

/// What a failed sign-in counts against.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Attempt {
    From(Option<IpAddr>),
    Name(String),
}

/// The failed sign-ins of one address or name, since the first in the window.
struct Failures {
    count: u32,
    since: Instant,
}

/// The admin page's sessions and failed sign-ins.
#[derive(Default)]
pub(crate) struct Gate {
    sessions: Mutex<HashMap<String, Session>>,
    failures: Mutex<HashMap<Attempt, Failures>>,
}

impl Gate {
    /// The admin whose session the request's `Cookie` header names, if it
    /// is open and the account still an admin; else its sessions end.
    pub(crate) fn session(&self, store: &SessionStore, cookies: &str, now: Instant) -> Option<SignedIn> {
        let id = session_id(cookies)?;
        let (account_id, form_token) = {
            let mut sessions = locked(&self.sessions);
            sessions.retain(|_, session| now < session.until);
            let session = sessions.get(id)?;
            (session.account_id, session.form_token.clone())
        };
        if !store.is_admin(account_id) {
            self.end_sessions_of(account_id);
            return None;
        }
        Some(SignedIn {
            account_id,
            login: login(store, account_id),
            form_token,
        })
    }

    /// A sign-in: the admin and the `Set-Cookie` value of the new session.
    pub(crate) fn sign_in(
        &self,
        store: &SessionStore,
        name: &str,
        password: &str,
        client: Option<IpAddr>,
        now: Instant,
    ) -> Result<(SignedIn, String), Refused> {
        let account_id = self.check(store, name, password, client, now)?;
        let (id, form_token) = (random_token(), random_token());
        let mut sessions = locked(&self.sessions);
        sessions.retain(|_, session| now < session.until);
        if sessions.len() >= MAX_SESSIONS
            && let Some(oldest) = sessions
                .iter()
                .min_by_key(|(_, session)| session.until)
                .map(|(id, _)| id.clone())
        {
            sessions.remove(&oldest);
        }
        sessions.insert(
            id.clone(),
            Session {
                account_id,
                form_token: form_token.clone(),
                until: now + SESSION_LIFE,
            },
        );
        let cookie = format!(
            "{COOKIE}={id}; Path=/; Max-Age={}; HttpOnly; Secure; SameSite=Strict",
            SESSION_LIFE.as_secs()
        );
        let admin = SignedIn {
            account_id,
            login: login(store, account_id),
            form_token,
        };
        Ok((admin, cookie))
    }

    /// A script's form, with the admin's name and password in it: no
    /// session is opened.
    pub(crate) fn script(
        &self,
        store: &SessionStore,
        name: &str,
        password: &str,
        client: Option<IpAddr>,
        now: Instant,
    ) -> Result<SignedIn, Refused> {
        let account_id = self.check(store, name, password, client, now)?;
        Ok(SignedIn {
            account_id,
            login: login(store, account_id),
            form_token: String::new(),
        })
    }

    /// Ends the session the cookies name; the `Set-Cookie` value that
    /// clears it.
    pub(crate) fn sign_out(&self, cookies: &str) -> String {
        if let Some(id) = session_id(cookies) {
            locked(&self.sessions).remove(id);
        }
        format!("{COOKIE}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict")
    }

    /// Ends every session of the account (banned, or no longer an admin).
    pub(crate) fn end_sessions_of(&self, account_id: u32) {
        locked(&self.sessions).retain(|_, session| session.account_id != account_id);
    }

    /// The name and password, against the failures of the address and the
    /// name: a locked one is refused without a check, a failure counts
    /// against both, a success clears the name's.
    fn check(
        &self,
        store: &SessionStore,
        name: &str,
        password: &str,
        client: Option<IpAddr>,
        now: Instant,
    ) -> Result<u32, Refused> {
        let keys = [Attempt::From(client), Attempt::Name(name.to_lowercase())];
        {
            let mut failures = locked(&self.failures);
            failures.retain(|_, failed| now.saturating_duration_since(failed.since) < FAILURE_WINDOW);
            if keys
                .iter()
                .any(|key| failures.get(key).is_some_and(|failed| failed.count >= MAX_FAILURES))
            {
                return Err(Refused::Locked);
            }
        }
        // The hash's check takes a while: no lock is held.
        if let Some(account_id) = store.admin_sign_in(name, client_digest(password).as_bytes()) {
            locked(&self.failures).remove(&keys[1]);
            return Ok(account_id);
        }
        let mut failures = locked(&self.failures);
        for key in keys {
            if failures.len() >= MAX_FAILURE_KEYS && !failures.contains_key(&key) {
                continue;
            }
            failures
                .entry(key)
                .or_insert(Failures {
                    count: 0,
                    since: now,
                })
                .count += 1;
        }
        Err(Refused::Wrong)
    }
}

/// What the 0.26g client sends for a password: the SHA-1 of its bytes in
/// lower-case hex (`SessionStore::sign_in_with_digest_from`).
pub(crate) fn client_digest(password: &str) -> String {
    sha1::Sha1::digest(password.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The account's user name.
fn login(store: &SessionStore, account_id: u32) -> String {
    store
        .account(account_id)
        .map(|account| account.locked().login.clone())
        .unwrap_or_default()
}

/// The session id of a `Cookie` header, if it has the page's cookie.
fn session_id(cookies: &str) -> Option<&str> {
    cookies
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value)
        .filter(|value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// 32 random bytes, in hex.
fn random_token() -> String {
    let mut bytes = [0_u8; 32];
    getrandom::getrandom(&mut bytes).expect("the system's random bytes");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A test's admin: the account `login` with `password`, made an admin.
#[cfg(test)]
pub(crate) fn make_admin(store: &SessionStore, login: &str, password: &str) -> u32 {
    let id = store.sign_in(login, client_digest(password).as_bytes()).unwrap();
    store.set_role(id, session::Role::Admin).unwrap();
    id
}

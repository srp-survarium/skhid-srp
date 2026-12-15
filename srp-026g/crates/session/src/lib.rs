//! The session/account store shared between the mock servers.
//!
//! It is a **mock** (see the repo `CLAUDE.md`) of the game's servers, but
//! accounts are real: one per user name, with a password kept as a salted
//! hash (see [`SessionStore::sign_in`]), and kept across restarts when the
//! store has a repository ([`persist`]). Each sign-in gets a fresh
//! `session_id`; the lobby (and the match server) map that id back to the
//! shared [`Account`].
//!
//! The store lives in one process and is shared as an `Arc<SessionStore>` across
//! the server threads (see PLAN Phase 2). Accounts are handed out as
//! `Arc<Mutex<Account>>` so a mutation in the lobby is visible everywhere that
//! holds the same account. Whoever changes an account marks it with
//! [`SessionStore::mark_dirty`]; the saver writes it soon after.
//!
//! Sessions that have not ended are kept too: a restart of srp doesn't
//! send a client in the lobby back to the login screen. Only the account a
//! session id maps to and its last sighting are kept; its connections, the
//! queue, its match and its squad are not.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use survarium::dictionary::Dictionary;
use survarium::v021d;

mod afk;
pub mod bans;
mod identity;
pub use identity::AdminRename;
mod nickname_key;
pub mod chat_mutes;
pub mod client_text;
pub use client_text::{UserName, UserNameError};
pub mod limits;
mod matchmaking;
pub mod matchmaking_policy;
pub mod password;
pub mod persist;
mod roles;
pub use roles::{Role, RoleChanged, RoleRefused};
mod squads;
pub mod utc;
// The 0.26g account model, beside the 0.21d one (`resources/notes/v026g/`).
pub mod v026g;
pub use bans::{Ban, IpBan, Net};
pub use matchmaking::{
    DEFAULT_GATHER_WINDOW, FormedMatch, Level, MAX_PLAYERS_PER_MATCH, Matchmaking, Player,
    QueuePool, QueueState, Seat, Strength, fill_from_env, quiet_from_env,
};
use persist::{AccountRecord, AccountRepository, PersistError, StoredSession};
use v026g::names::Nickname;
pub use squads::{
    Action as SquadAction, Event as SquadEvent, MAX_SQUAD_MEMBERS, Member as SquadMember, Presence,
    Squad, SquadError, Squads,
};

/// The `on`/`off` setting `name` of the environment ([`switch_value`]).
pub fn switch(name: &str, default: bool) -> bool {
    switch_value(name, std::env::var(name).ok().as_deref(), default)
}

/// An `on`/`off` setting (`1`/`0`, `yes`/`no`, `true`/`false`, any case):
/// unset or empty is `default`, anything else an error in the log and `default`.
pub fn switch_value(name: &str, value: Option<&str>, default: bool) -> bool {
    let value = value.map(|value| value.trim().to_ascii_lowercase());
    match value.as_deref() {
        None | Some("") => default,
        Some("on" | "1" | "true" | "yes") => true,
        Some("off" | "0" | "false" | "no") => false,
        Some(other) => {
            log::error!("{name} is `{other}`; it must be `on` or `off`. Using {default}");
            default
        }
    }
}

/// Locking that survives a panic. The servers share this state across
/// threads, and a thread that panics while holding a lock poisons it; with
/// `lock().unwrap()` every server would then fail on it until srp restarts.
/// What the panicking thread left is used as it is.
pub trait LockExt<T> {
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T> LockExt<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A new `session_id`: random, from the operating system's secure
/// generator, between 0x10000 and 0x7FFF_FFFF. The id is all a lobby, chat
/// or match connection shows to prove whose it is, so it must not be
/// guessable from one's own (ids used to be handed out in order).
fn random_session_id() -> u32 {
    use password_hash::rand_core::{OsRng, RngCore};
    OsRng.next_u32() % 0x7FFE_0000 + 0x1_0000
}

/// The wall clock, Unix seconds.
fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// How often the saver writes the accounts changed since its last pass.
pub const SAVE_INTERVAL: Duration = Duration::from_secs(2);
/// Wrong passwords in a row a user name may give before it must wait.
pub const MAX_FAILED_SIGN_INS: u32 = 5;
/// How long it waits, from its last wrong password.
pub const SIGN_IN_LOCKOUT: Duration = Duration::from_secs(60);
/// Names and addresses whose wrong passwords are counted, at most (about
/// 250 bytes each); past it, those older than [`SIGN_IN_LOCKOUT`] go. Each
/// wrong password costs a hash ([`password::MAX_HASHES_AT_ONCE`]), so far
/// fewer can come in a [`SIGN_IN_LOCKOUT`].
const MAX_FAILURE_KEYS: usize = 16_384;
/// How long an account the admin made waits for its first sign-in
/// ([`SessionStore::create_account`]): from then on nobody signs in to it.
pub const UNCLAIMED_LIMIT: Duration = Duration::from_secs(24 * 3600);

/// Why a sign-in was refused. The client is told the same for the first
/// two as for a name no account can have (`invalid_user_name_or_password`),
/// so nothing tells a guesser which.
/// What a sign-in does with an account that has no password ([`Password::Unset`], [`Password::Unclaimed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unset {
    /// The game's own sign-in: the password given becomes the account's.
    Claim,
    /// An offline server's sync: refused.
    Refuse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInError {
    WrongPassword,
    /// [`MAX_FAILED_SIGN_INS`] wrong passwords in a row, less than
    /// [`SIGN_IN_LOCKOUT`] ago.
    TooManyAttempts,
    /// The password is right, but the account is banned.
    Banned,
    /// Its address asked for too many sign-ins lately.
    TooManyFromAddress,
    /// Its address registered as many accounts as it may for now.
    RegistrationLimit,
    /// New accounts are not taken now ([`SessionStore::set_registrations_open`]).
    RegistrationsClosed,
    /// The admin made the account, and nobody signed in to it before its
    /// deadline ([`Password::Unclaimed`]).
    Expired,
}

/// What an account's sign-in is checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Password {
    /// The argon2id hash of its password ([`password`]).
    Hash(String),
    /// None (the admin reset it): its next sign-in sets it.
    Unset,
    /// The admin made the account and nobody signed in to it yet: its first
    /// sign-in before `until` (Unix seconds) sets it; from `until` on, none
    /// does ([`UNCLAIMED_LIMIT`]).
    Unclaimed { until: u64 },
}

impl Password {
    /// The hash, once a sign-in set one.
    pub fn hash(&self) -> Option<&str> {
        match self {
            Self::Hash(hash) => Some(hash),
            Self::Unset | Self::Unclaimed { .. } => None,
        }
    }
}

/// Why the admin's new account was refused ([`SessionStore::create_account`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateAccountError {
    /// An account signs in with that user name already.
    UserNameTaken,
    /// The shown name, or one like it, is another account's.
    NameTaken,
}

/// The account the admin made ([`SessionStore::create_account`]).
#[derive(Debug)]
pub struct NewAccount {
    pub id: u32,
    /// The user name it signs in with, in lower case.
    pub login: String,
    /// The name other players see.
    pub name: String,
    /// Unix seconds: its first sign-in must come before.
    pub until: u64,
    /// Whether it is in the database.
    pub written: ResetWrite,
}

/// What a player did in one match, for the lobby to reward and charge when
/// the player is back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchResult {
    pub kills: u32,
    /// Batteries taken from the enemy base.
    pub steals: u32,
    /// Whether the player was still in the match when it finished.
    pub finished: bool,
    /// Rounds, medkits, bandages, anesthetics and traps used, by dict id.
    pub used: Vec<(u16, u32)>,
}

/// Full per-account state: what the lobby serves the client, and the chat's
/// friend and ignore lists.
pub struct Account {
    pub id: u32,
    /// The user name it signs in with, in lower case
    /// ([`UserName::key`]).
    pub login: String,
    /// What its sign-in is checked against.
    pub password: Password,
    name: String,
    /// Profiles, inventory, money and reputations, as 0.21d has them.
    pub game: v021d::account::Account,

    /// The accounts on its friend list, in the order they were added.
    pub friends: Vec<u32>,
    /// Per-account chat mute policies (hide completely or replace the body).
    pub ignored: chat_mutes::ChatMutes,
    /// The profile the client last chose (`29 04`); squad mates see it.
    pub active_profile: Option<u32>,
    /// Its Play, while it waits: a squad queues once every member has one.
    pub play: Option<Player>,
    /// Important messages (type, text) for its chat client: quest results
    /// and reputation levels.
    pub notices: Vec<(u8, String)>,
    /// Whether, and how long, it may not sign in.
    pub ban: Option<Ban>,
    /// Whether, and how long, the admin muted its chat: nobody gets its
    /// lines (`docs/notes/admin-chat-mute.md`).
    pub chat_ban: Option<Ban>,
    /// Daily AFK removals; mutated only by `record_afk_kick`.
    pub(crate) afk_kicks: Option<afk::DailyKicks>,
    /// Whether it may use the admin page ([`roles`]).
    pub role: Role,
    /// Where it last signed in from: what banning its address bans.
    pub last_ip: Option<IpAddr>,
    /// When it last signed in (Unix seconds), since srp started: not kept,
    /// so `None` after a restart until its next sign-in. The admin's
    /// password reset shows it.
    pub last_sign_in: Option<u64>,
    /// Counts the admin's password resets since srp started: a sign-in
    /// checked against the password before a reset makes no session after
    /// it ([`SignedIn`]). Not kept: it only orders what happens while srp
    /// runs.
    pub password_epoch: u64,
}

/// A sign-in that passed: the account, and which of its passwords it was
/// checked against. A session is made from it only while that password
/// stands ([`SessionStore::create_signed_in_session`]): a reset by the admin
/// between the check and the session refuses the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedIn {
    account_id: u32,
    password_epoch: u64,
}

impl SignedIn {
    /// The account it signed in. Only the store makes a `SignedIn`.
    pub fn account_id(&self) -> u32 {
        self.account_id
    }
}

/// What the admin's password reset did ([`SessionStore::reset_password`]).
#[derive(Debug)]
pub struct PasswordReset {
    /// The user name the account signs in with.
    pub login: String,
    /// The sessions it ended now (not those that had ended before and are
    /// kept only for a match result).
    pub sessions_ended: usize,
    /// Whether the cleared password and the ended sessions' rows are in the
    /// database.
    pub written: ResetWrite,
}

/// How the password reset's write went ([`PasswordReset::written`]). In
/// every case the password is cleared and the sessions ended in memory.
#[derive(Debug)]
pub enum ResetWrite {
    /// In the database now.
    Written,
    /// The saver was writing (it holds the database for its whole pass) for
    /// longer than the reset waits ([`RESET_WRITE_WAIT`]): the saver, woken,
    /// writes it on its next pass, within seconds.
    Pending,
    /// The database refused it; the saver retries.
    Failed(PersistError),
}

/// How long the password reset waits for the database while the saver is
/// writing: the admin's request should not hang on a long pass.
pub const RESET_WRITE_WAIT: Duration = if cfg!(test) {
    Duration::from_millis(50)
} else {
    Duration::from_secs(2)
};

impl Account {
    /// The display name. Changes go through the store's shared namespace.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A new account: one profile in the game's test loadout.
    pub fn new(id: u32, name: String) -> Self {
        Self {
            id,
            login: String::new(),
            password: Password::Unset,
            game: v021d::account::Account::new(&name, Dictionary::shared()),
            name,
            friends: Vec::new(),
            ignored: chat_mutes::ChatMutes::default(),
            active_profile: None,
            play: None,
            notices: Vec::new(),
            ban: None,
            chat_ban: None,
            afk_kicks: None,
            role: Role::Player,
            last_ip: None,
            last_sign_in: None,
            password_epoch: 0,
        }
    }

    /// Its ban, if it holds at `now` (Unix seconds).
    pub fn ban_at(&self, now: u64) -> Option<&Ban> {
        self.ban.as_ref().filter(|ban| ban.holds(now))
    }

    /// Its chat ban, if it holds at `now` (Unix seconds).
    pub fn chat_ban_at(&self, now: u64) -> Option<&Ban> {
        self.chat_ban.as_ref().filter(|ban| ban.holds(now))
    }
}

/// How long a session may go unseen before it ends: the original login
/// server's `collect_no_ping_period` (`login_server/sources/entry_point.cpp`).
/// A signed-in client pings it every second (see the login server).
pub const SESSION_IDLE_LIMIT: Duration = Duration::from_secs(600);

/// A game unheard of this long is gone: no lobby or chat connection on its
/// session, and nothing else from it (a presence ping every 10 s, a match).
/// Its chat connection stays open through a match, and one dropped comes back
/// within seconds (the client retries every 3 s).
pub const GONE_AFTER: Duration = Duration::from_secs(30);

/// Why a session ends ([`SessionStore::end_session`]); its squad keeps a
/// member whose game may come back (`squads.md`, "States").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEnd {
    /// Its game signed out by its own word (its menu's exit or sign-out):
    /// it leaves its squad.
    SignedOut,
    /// An operator ended it (a kick, a ban): it leaves its squad.
    Kicked,
    /// A newer game of the account took its place.
    Replaced,
    /// Its game did not come back in time (the lobby's wait), or was turned
    /// away as too old for the server: it may come back.
    Lapsed,
}
/// A kept session's last sighting is written again at most this often: a
/// client pings every second, and that must not write every second.
pub const SESSION_SAVE_INTERVAL: Duration = Duration::from_secs(60);
/// A kept session last seen longer ago than this (wall clock) is not
/// restored at startup, and its row is deleted.
pub const SESSION_RESTORE_LIMIT: Duration = Duration::from_secs(3600);

/// One sign-in.
struct Session {
    account_id: u32,
    client_revision: u8,
    /// When the client last showed it was there: a presence ping, or a lobby,
    /// chat or match connection.
    last_seen: Instant,
    /// Lobby and chat connections open on it (see [`SessionHold`]).
    connections: u32,
    /// Its game was found gone ([`SessionStore::drop_gone_players`]); a new
    /// connection on it clears this.
    gone: bool,
    /// Signed out or idle too long, but still in a match or held by a
    /// connection: kept until neither, so a match result still reaches its
    /// account. No new connection can use it.
    ended: bool,
    /// The sockets of its connections, by hold: a kick shuts them.
    sockets: Vec<(u64, TcpStream)>,
}

/// A lobby or chat connection on a session: the session counts as seen while
/// it is open, and doesn't end for being idle. Dropping it counts as a last
/// sighting.
pub struct SessionHold<'a> {
    store: &'a SessionStore,
    session_id: u32,
    id: u64,
}

impl SessionHold<'_> {
    /// The connection's socket: kicking the session (a ban) shuts it, so
    /// its reads end at once.
    pub fn attach(&self, stream: &TcpStream) {
        let Ok(stream) = stream.try_clone() else {
            return;
        };
        if let Some(session) = self.store.sessions.locked().get_mut(&self.session_id) {
            if session.ended {
                let _ = stream.shutdown(Shutdown::Both);
            }
            session.sockets.push((self.id, stream));
        }
    }
}

impl Drop for SessionHold<'_> {
    fn drop(&mut self) {
        if let Some(session) = self.store.sessions.locked().get_mut(&self.session_id) {
            session.connections = session.connections.saturating_sub(1);
            session.last_seen = Instant::now();
            session.sockets.retain(|(id, _)| *id != self.id);
        }
        self.store.forget_if_done(self.session_id);
    }
}

/// Wrong passwords given in a row for one user name.
struct Failures {
    count: u32,
    /// When the last one came.
    last: Instant,
}

/// Where the accounts are kept, and which changed since.
struct Persistence {
    /// Held for a whole pass, so passes never overlap.
    writer: Mutex<Writer>,
    /// Accounts changed since the last pass.
    dirty: Mutex<HashSet<u32>>,
    /// Sessions made since the last pass: written on it.
    new_sessions: Mutex<HashSet<u32>>,
    /// Sessions ended whose rows are still to go, with their accounts: on
    /// the next pass, or with the account's password reset.
    ended_sessions: Mutex<HashMap<u32, u32>>,
    /// Wakes the saver before its interval is up.
    wake: Condvar,
}

struct Writer {
    repository: Box<dyn AccountRepository>,
    /// Each account as it was last written: one marked but unchanged is
    /// not written again.
    saved: HashMap<u32, AccountRecord>,
    /// When each kept session was last written (or restored): its last
    /// sighting is written again [`SESSION_SAVE_INTERVAL`] later at the
    /// soonest.
    sessions: HashMap<u32, Instant>,
}

/// A banned account in [`SessionStore::bans`]: id, user name, shown name,
/// ban, last address.
pub type BannedAccount = (u32, String, String, Ban, Option<IpAddr>);

/// Maps sign-ins to shared accounts. Cheap to clone behind an `Arc`.
///
/// Lock order: `sessions` is never held while the matchmaking is asked;
/// `logins` serializes registration, renaming and name snapshots; it comes
/// before the saver writer and `accounts`. No account lock is held while another is
/// taken, and none while a password is hashed or an account written. The
/// saver's writer comes before `sessions`, which is never held while a
/// session is written; the saver's sets of sessions are taken alone.
pub struct SessionStore {
    accounts: Mutex<HashMap<u32, Arc<Mutex<Account>>>>,
    /// Account ids by [`UserName::key`]; also the name-transaction lock.
    logins: Mutex<HashMap<String, u32>>,
    next_account_id: AtomicU32,
    failures: Mutex<HashMap<String, Failures>>,
    persistence: Option<Persistence>,
    sessions: Mutex<HashMap<u32, Session>>,
    matchmaking: Matchmaking,
    /// Match results not yet given to the lobby, by account.
    match_results: Mutex<HashMap<u32, Vec<MatchResult>>>,
    squads: Squads,
    /// Banned addresses and ranges.
    ip_bans: Mutex<Vec<IpBan>>,
    next_hold_id: AtomicU64,
    /// Sign-ins and registrations per address.
    limits: limits::Limits,
    /// When the maintenance starts (Unix seconds), if one is planned. Not
    /// kept: a restart is the maintenance.
    maintenance_at: Mutex<Option<u64>>,
    /// Whether a new user name may register. Existing accounts sign in
    /// either way.
    registrations_open: AtomicBool,
    /// Run once when the next sign-in reaches this point: a test's reset in
    /// between.
    #[cfg(test)]
    test_hook: Mutex<Option<(HookPoint, TestHook)>>,
    /// The rooms as the lobby last counted them, for the site.
    room_counts: Mutex<RoomCounts>,
}

/// What a test runs at a [`HookPoint`].
#[cfg(test)]
type TestHook = Box<dyn FnOnce() + Send>;

/// Where a test's hook runs ([`SessionStore::hook`]).
#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HookPoint {
    /// After a sign-in's password check, before it is taken.
    PasswordChecked,
    /// After a sign-in's session is in, before its epoch is checked.
    SessionInserted,
}

/// The rooms (the players' "servers") as the lobby counts them on each of
/// its ticks: what the site shows of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomCounts {
    /// Rooms that exist.
    pub rooms: usize,
    /// Players in a room.
    pub in_rooms: usize,
    /// Players in a full room's queue.
    pub queued: usize,
}

impl SessionStore {
    /// A store whose queue gathers players for the default window.
    pub fn new() -> Self {
        Self::with_gather_window(DEFAULT_GATHER_WINDOW)
    }

    /// A store whose queue gathers players for `gather` before a match
    /// starts with all of them. Its accounts are kept in memory only.
    pub fn with_gather_window(gather: Duration) -> Self {
        Self {
            accounts: Mutex::new(HashMap::new()),
            logins: Mutex::new(HashMap::new()),
            next_account_id: AtomicU32::new(1),
            failures: Mutex::new(HashMap::new()),
            persistence: None,
            sessions: Mutex::new(HashMap::new()),
            matchmaking: Matchmaking::new(gather),
            match_results: Mutex::new(HashMap::new()),
            squads: Squads::default(),
            ip_bans: Mutex::new(Vec::new()),
            next_hold_id: AtomicU64::new(1),
            limits: limits::Limits::default(),
            maintenance_at: Mutex::new(None),
            room_counts: Mutex::new(RoomCounts::default()),
            registrations_open: AtomicBool::new(true),
            #[cfg(test)]
            test_hook: Mutex::new(None),
        }
    }

    /// A store with every account `repository` keeps, which writes changed
    /// accounts back to it. Counters behind the ids in use are moved past
    /// them, and slots holding an item the inventory lacks are emptied.
    ///
    /// Then the sessions it keeps come back, but for those of an account it
    /// lacks or last seen more than [`SESSION_RESTORE_LIMIT`] ago, which are
    /// deleted. A restored session counts as seen now: the time srp was down
    /// doesn't count against it. New session ids follow the restored ones.
    pub fn with_repository(
        gather: Duration,
        mut repository: Box<dyn AccountRepository>,
    ) -> Result<Self, PersistError> {
        let loaded = repository.load_all()?;
        identity::unique_names(
            loaded.accounts.iter().map(|record| (record.id, record.name.as_str())),
        )?;
        let stored_sessions = repository.load_sessions()?;
        log::info!(
            "Loaded {} accounts from {}",
            loaded.accounts.len(),
            repository.describe()
        );
        let mut store = Self::with_gather_window(gather);
        let mut saved = HashMap::new();
        let mut dirty = HashSet::new();
        let mut next_account_id = loaded.next_account_id.max(1);
        {
            let mut accounts = store.accounts.locked();
            let mut logins = store.logins.locked();
            for mut record in loaded.accounts {
                if record.repair() {
                    log::warn!("Account {} was repaired on loading", record.id);
                    dirty.insert(record.id);
                } else {
                    saved.insert(record.id, record.clone());
                }
                next_account_id = next_account_id.max(record.id + 1);
                logins.insert(record.login.clone(), record.id);
                accounts.insert(record.id, Arc::new(Mutex::new(record.into_account())));
            }
        }
        store.next_account_id = AtomicU32::new(next_account_id);

        let now = Instant::now();
        let now_unix = unix_now();
        let mut written = HashMap::new();
        let mut dropped = Vec::new();
        {
            let accounts = store.accounts.locked();
            let mut sessions = store.sessions.locked();
            for stored in stored_sessions {
                let age = now_unix.saturating_sub(stored.last_seen_unix);
                if !accounts.contains_key(&stored.account_id)
                    || age > SESSION_RESTORE_LIMIT.as_secs()
                {
                    dropped.push((stored.session_id, stored.account_id));
                    continue;
                }
                sessions.insert(
                    stored.session_id,
                    Session {
                        account_id: stored.account_id,
                        client_revision: stored.client_revision,
                        last_seen: now,
                        connections: 0,
                        gone: false,
                        ended: false,
                        sockets: Vec::new(),
                    },
                );
                written.insert(stored.session_id, now);
            }
        }
        log::info!(
            "Restored {} sessions ({} too old or without an account dropped)",
            written.len(),
            dropped.len()
        );
        // A row that can't go now goes on the saver's first pass.
        let mut ended_sessions = HashMap::new();
        for (session_id, account_id) in dropped {
            if let Err(error) = repository.delete_session(session_id) {
                log::warn!("Session {session_id:#x} not deleted: {error}; retrying");
                ended_sessions.insert(session_id, account_id);
            }
        }

        let ip_bans = repository.load_ip_bans()?;
        if !ip_bans.is_empty() {
            log::info!("Loaded {} address bans", ip_bans.len());
        }
        *store.ip_bans.locked() = ip_bans;
        store.persistence = Some(Persistence {
            writer: Mutex::new(Writer {
                repository,
                saved,
                sessions: written,
            }),
            dirty: Mutex::new(dirty),
            new_sessions: Mutex::new(HashSet::new()),
            ended_sessions: Mutex::new(ended_sessions),
            wake: Condvar::new(),
        });
        Ok(store)
    }

    /// The store srp's environment asks for (see [`persist::open_from_env`]):
    /// accounts in `<SRP_DATA_DIR>/srp.db`, or in memory with `SRP_DB=off`.
    pub fn from_env(gather: Duration) -> Result<Self, PersistError> {
        let mut store = Self::open_from_env(gather)?;
        store.limits = limits::Limits::from_env();
        // `SRP_REGISTRATION=closed` starts with new accounts refused.
        if std::env::var("SRP_REGISTRATION")
            .is_ok_and(|value| value.trim().eq_ignore_ascii_case("closed"))
        {
            store.set_registrations_open(false);
        }
        Ok(store)
    }

    fn open_from_env(gather: Duration) -> Result<Self, PersistError> {
        match persist::open_from_env()? {
            Some(repository) => Self::with_repository(gather, Box::new(repository)),
            None => {
                log::warn!("SRP_DB is off: accounts are kept in memory only");
                Ok(Self::with_gather_window(gather))
            }
        }
    }

    /// Sign in as `user_name` with `password`, as the login server hears
    /// them. A user name not seen before is registered with this password:
    /// 0.21d has no separate sign-up, so the first sign-in is it. An account
    /// without a password (one whose password was cleared) takes this one.
    /// Returns the account id. Hashing takes a while: no lock is held then.
    /// For tests: `user_name` must be a [`UserName`].
    #[cfg(any(test, feature = "test-support"))]
    pub fn sign_in(&self, user_name: &str, password: &[u8]) -> Result<u32, SignInError> {
        self.sign_in_at(user_name, password, Instant::now())
    }

    /// [`Self::sign_in`] at `now`, for the wrong-password lockout.
    #[cfg(any(test, feature = "test-support"))]
    pub fn sign_in_at(
        &self,
        user_name: &str,
        password: &[u8],
        now: Instant,
    ) -> Result<u32, SignInError> {
        let user_name = user_name.parse().expect("a test's user name");
        self.authenticate(&user_name, password, None, Unset::Claim, now)
            .map(|signed_in| signed_in.account_id)
    }

    /// [`Self::sign_in`] from `ip`, as the login server hears it: the
    /// address may ask so often, and register so many accounts
    /// ([`limits`]), and wrong passwords lock the name out for that address
    /// only, so nobody can lock another player out. The login server makes
    /// its session with [`Self::create_signed_in_session`].
    pub fn sign_in_from(
        &self,
        user_name: &UserName,
        password: &[u8],
        ip: IpAddr,
        now: Instant,
    ) -> Result<SignedIn, SignInError> {
        self.authenticate(user_name, password, Some(ip), Unset::Claim, now)
    }

    /// [`Self::sign_in_from`] for the 0.26g client, which gives the SHA-1 of
    /// its password as 40 hex characters and, when the account is
    /// remembered, nothing else ([`password::is_sha1_digest`]). The digest
    /// is the account's secret: its argon2id hash is what is kept. Anything
    /// that is not such a digest is a wrong password, and counts as none.
    pub fn sign_in_with_digest_from(
        &self,
        user_name: &UserName,
        digest: &[u8],
        ip: IpAddr,
        now: Instant,
    ) -> Result<SignedIn, SignInError> {
        if !password::is_sha1_digest(digest) {
            return Err(SignInError::WrongPassword);
        }
        self.authenticate(user_name, digest, Some(ip), Unset::Claim, now)
    }

    /// [`Self::sign_in_with_digest_from`] for an offline server's sync (`login_server::offline_sync`): an
    /// account's own password, or a new name; an account with no password ([`Password::Unset`],
    /// [`Password::Unclaimed`]) is claimed by the game's own sign-in alone, and refused here.
    pub fn sign_in_to_sync_from(
        &self,
        user_name: &UserName,
        digest: &[u8],
        ip: IpAddr,
        now: Instant,
    ) -> Result<SignedIn, SignInError> {
        if !password::is_sha1_digest(digest) {
            return Err(SignInError::WrongPassword);
        }
        self.authenticate(user_name, digest, Some(ip), Unset::Refuse, now)
    }

    /// The id of the account signing in as `user_name`, if there is one.
    pub fn account_id_by_name(&self, user_name: &str) -> Option<u32> {
        self.account_id_of(&user_name.parse().ok()?)
    }

    /// The id of the account of `user_name`, if there is one.
    pub fn account_id_of(&self, user_name: &UserName) -> Option<u32> {
        self.logins.locked().get(&user_name.key()).copied()
    }

    fn authenticate(
        &self,
        user_name: &UserName,
        password: &[u8],
        ip: Option<IpAddr>,
        unset: Unset,
        now: Instant,
    ) -> Result<SignedIn, SignInError> {
        let key = user_name.key();
        // Wrong passwords count per name and address: a guesser locks out
        // only itself.
        let failure_key = match ip {
            Some(ip) => format!(
                "{key}
{}",
                ip.to_canonical()
            ),
            None => key.clone(),
        };
        if self.locked_out(&failure_key, now) {
            return Err(SignInError::TooManyAttempts);
        }
        // Every check costs a password hash: an address gets so many.
        if let Some(ip) = ip
            && !self.limits.attempt(ip, now)
        {
            return Err(SignInError::TooManyFromAddress);
        }
        let existing = self.logins.locked().get(&key).copied();
        let account_id = match existing {
            Some(account_id) => account_id,
            None => {
                if !self.registrations_open() {
                    return Err(SignInError::RegistrationsClosed);
                }
                if let Some(ip) = ip
                    && !self.limits.may_register(ip, now)
                {
                    return Err(SignInError::RegistrationLimit);
                }
                let hash = password::hash(password).ok_or(SignInError::WrongPassword)?;
                let (account_id, created) = self.find_or_create(user_name, Password::Hash(hash));
                if let Some(password_epoch) = created {
                    if let Some(ip) = ip {
                        self.limits.registered(ip, now);
                    }
                    log::info!("Registered new account {user_name}");
                    return Ok(SignedIn {
                        account_id,
                        password_epoch,
                    });
                }
                // Registered by another sign-in meanwhile: check against it.
                account_id
            }
        };
        let account = self.account(account_id).ok_or(SignInError::WrongPassword)?;
        // The password and which one it is, together: the check is made
        // with no lock held, and the admin may reset it meanwhile.
        let (stored, password_epoch) = {
            let account = account.locked();
            (account.password.clone(), account.password_epoch)
        };
        let checked = match stored {
            Password::Hash(stored) => password::verify(&stored, password),
            Password::Unclaimed { until } if unix_now() >= until => {
                return Err(SignInError::Expired);
            }
            Password::Unset | Password::Unclaimed { .. } => match unset {
                Unset::Claim => self.adopt_password(&account, password, password_epoch),
                // Not a wrong password: none is set.
                Unset::Refuse => return Err(SignInError::WrongPassword),
            },
        };
        #[cfg(test)]
        self.hook(HookPoint::PasswordChecked);
        // Reset while it was checked: the password checked is gone. Refused
        // without counting as a wrong one (it may well have been right, and
        // the reset forgot the failures).
        if account.locked().password_epoch != password_epoch {
            return Err(SignInError::WrongPassword);
        }
        if checked {
            self.failures.locked().remove(&failure_key);
            if account.locked().ban_at(unix_now()).is_some() {
                return Err(SignInError::Banned);
            }
            Ok(SignedIn {
                account_id,
                password_epoch,
            })
        } else {
            let mut failures = self.failures.locked();
            if failures.len() >= MAX_FAILURE_KEYS && !failures.contains_key(&failure_key) {
                failures.retain(|_, failure| {
                    now.saturating_duration_since(failure.last) < SIGN_IN_LOCKOUT
                });
                // All recent: this one is not counted (its address's
                // password checks still are, `limits`).
                if failures.len() >= MAX_FAILURE_KEYS {
                    return Err(SignInError::WrongPassword);
                }
            }
            let failure = failures.entry(failure_key).or_insert(Failures {
                count: 0,
                last: now,
            });
            failure.count += 1;
            failure.last = now;
            Err(SignInError::WrongPassword)
        }
    }

    /// An account without a password takes `password`; `false` if another
    /// sign-in set a different one meanwhile, the admin reset it again (its
    /// epoch is no longer `password_epoch`), or its deadline passed.
    fn adopt_password(
        &self,
        account: &Mutex<Account>,
        password: &[u8],
        password_epoch: u64,
    ) -> bool {
        let Some(new_hash) = password::hash(password) else {
            return false;
        };
        let mut locked = account.locked();
        if locked.password_epoch != password_epoch {
            return false;
        }
        match &locked.password {
            Password::Hash(stored) => {
                let stored = stored.clone();
                drop(locked);
                return password::verify(&stored, password);
            }
            Password::Unclaimed { until } if unix_now() >= *until => return false,
            Password::Unset | Password::Unclaimed { .. } => {}
        }
        locked.password = Password::Hash(new_hash);
        let (account_id, login) = (locked.id, locked.login.clone());
        drop(locked);
        log::info!("Account {login} takes the password it signed in with");
        // On disk before the sign-in goes on, as the account's creation: a
        // restart must not make it claimable again, nor expire it.
        match self.write_now(account_id, &[]) {
            ResetWrite::Written => {}
            ResetWrite::Pending => log::info!("Account {login}'s password is left to the saver"),
            ResetWrite::Failed(error) => {
                log::warn!("Account {login}'s password is not saved yet: {error}");
            }
        }
        true
    }

    /// Whether `key` gave too many wrong passwords too recently. Once the
    /// wait is over its count starts again.
    fn locked_out(&self, key: &str, now: Instant) -> bool {
        let mut failures = self.failures.locked();
        let Some(failure) = failures.get(key) else {
            return false;
        };
        if now.saturating_duration_since(failure.last) >= SIGN_IN_LOCKOUT {
            failures.remove(key);
            return false;
        }
        failure.count >= MAX_FAILED_SIGN_INS
    }

    /// Resolve the account for a client, creating a default one, with no
    /// password, if there is none. The account is found by its user name
    /// ([`UserName::key`]); one no account can have (an empty one) falls
    /// back to the address.
    #[cfg(any(test, feature = "test-support"))]
    pub fn get_or_create_account(&self, ip: IpAddr, user_name: &str) -> u32 {
        match user_name.parse::<UserName>() {
            Ok(user_name) => self.find_or_create(&user_name, Password::Unset).0,
            Err(_) => {
                self.find_or_create_by(&format!("ip:{ip}"), "", Password::Unset)
                    .0
            }
        }
    }

    /// The account of `user_name` ([`Self::find_or_create_by`] its key,
    /// shown by the part of it before an `@`).
    fn find_or_create(&self, user_name: &UserName, password: Password) -> (u32, Option<u64>) {
        self.find_or_create_by(&user_name.key(), user_name.shown(), password)
    }

    /// The account of `key`, made if there is none: its id, and the password
    /// epoch it was made with if it was made here (read from the account as
    /// built, before anyone else can reach it, so a reset right after it is
    /// not taken for the password it was made with). Ids are handed out in
    /// order; the display name is [`Self::default_name_locked`]'s.
    fn find_or_create_by(
        &self,
        key: &str,
        shown: &str,
        password: Password,
    ) -> (u32, Option<u64>) {
        let mut logins = self.logins.locked();
        if let Some(&account_id) = logins.get(key) {
            return (account_id, None);
        }
        let account_id = self.next_account_id.fetch_add(1, Ordering::Relaxed);
        let name = self.default_name_locked(&logins, shown, account_id);
        let password_epoch = self.insert_locked(&mut logins, account_id, key, name, password);
        drop(logins);
        self.mark_dirty(account_id);
        self.save_soon();
        (account_id, Some(password_epoch))
    }

    /// The display name a new account `account_id` gets: `shown`, what
    /// other players are first shown of its user name ([`UserName::shown`]);
    /// with nothing there, a name derived from the id. A name that is
    /// another account's gets the id after it ([`Self::sign_up_name_locked`]),
    /// under the lock every claim of a name holds.
    fn default_name_locked(
        &self,
        logins: &HashMap<String, u32>,
        shown: &str,
        account_id: u32,
    ) -> String {
        let name = if shown.is_empty() {
            format!("player_{account_id:08x}")
        } else {
            v021d::account::cap(shown)
        };
        self.sign_up_name_locked(logins, name, account_id)
    }

    /// The new account `account_id`, in the store: its password epoch.
    fn insert_locked(
        &self,
        logins: &mut HashMap<String, u32>,
        account_id: u32,
        key: &str,
        name: String,
        password: Password,
    ) -> u64 {
        let mut account = Account::new(account_id, name);
        account.login = key.to_owned();
        account.password = password;
        let password_epoch = account.password_epoch;
        self.accounts
            .locked()
            .insert(account_id, Arc::new(Mutex::new(account)));
        logins.insert(key.to_owned(), account_id);
        password_epoch
    }

    /// The admin makes an account signing in as `user_name`, whether new
    /// accounts are taken or not, shown as `name` or, without one, as a
    /// registration would show it. It has no password: its first sign-in
    /// sets it, as after a reset, if it comes within [`UNCLAIMED_LIMIT`];
    /// after that nobody signs in to it ([`Password::Unclaimed`]). It is
    /// written at once, as a reset is ([`ResetWrite`]).
    pub fn create_account(
        &self,
        user_name: &UserName,
        name: Option<&Nickname>,
    ) -> Result<NewAccount, CreateAccountError> {
        self.create_account_at(user_name, name, unix_now())
    }

    /// [`Self::create_account`] at `now` (Unix seconds).
    fn create_account_at(
        &self,
        user_name: &UserName,
        name: Option<&Nickname>,
        now: u64,
    ) -> Result<NewAccount, CreateAccountError> {
        let key = user_name.key();
        let mut logins = self.logins.locked();
        if logins.contains_key(&key) {
            return Err(CreateAccountError::UserNameTaken);
        }
        if let Some(name) = name
            && self.nickname_taken_locked(&logins, name.as_str(), None)
        {
            return Err(CreateAccountError::NameTaken);
        }
        let account_id = self.next_account_id.fetch_add(1, Ordering::Relaxed);
        let name = match name {
            Some(name) => name.as_str().to_owned(),
            None => self.default_name_locked(&logins, user_name.shown(), account_id),
        };
        let until = now.saturating_add(UNCLAIMED_LIMIT.as_secs());
        let password = Password::Unclaimed { until };
        self.insert_locked(&mut logins, account_id, &key, name.clone(), password);
        drop(logins);
        log::info!("Made account {key} ({account_id:#x}) for the admin, unclaimed until {until}");
        let written = self.write_now(account_id, &[]);
        Ok(NewAccount {
            id: account_id,
            login: key,
            name,
            until,
            written,
        })
    }

    /// The admin gives the account it has just made ([`Self::create_account`])
    /// its password: what the client sends for it
    /// ([`Self::sign_in_with_digest_from`]), so nobody else can claim it.
    /// Written at once. `false` if the account is unknown or has a password
    /// already.
    pub fn set_first_password(&self, account_id: u32, password: &[u8]) -> bool {
        let Some(account) = self.account(account_id) else {
            return false;
        };
        let (epoch, unclaimed) = {
            let account = account.locked();
            let unclaimed = matches!(account.password, Password::Unclaimed { .. });
            (account.password_epoch, unclaimed)
        };
        unclaimed && self.adopt_password(&account, password, epoch)
    }

    /// The accounts the admin made that nobody signed in to yet: id, user
    /// name, shown name and deadline, by id. Those past their deadline sign
    /// in no more.
    pub fn unclaimed_accounts(&self) -> Vec<(u32, String, String, u64)> {
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        let mut unclaimed: Vec<_> = accounts
            .iter()
            .filter_map(|account| {
                let account = account.locked();
                let Password::Unclaimed { until } = account.password else {
                    return None;
                };
                Some((account.id, account.login.clone(), account.name.clone(), until))
            })
            .collect();
        unclaimed.sort_by_key(|row| row.0);
        unclaimed
    }

    /// The account changed: the saver writes it on its next pass. Never
    /// waits on an account, so it may be called with one locked.
    pub fn mark_dirty(&self, account_id: u32) {
        if let Some(persistence) = &self.persistence {
            persistence.dirty.locked().insert(account_id);
        }
    }

    /// Whether the account is marked and not written yet.
    pub fn is_dirty(&self, account_id: u32) -> bool {
        self.persistence
            .as_ref()
            .is_some_and(|persistence| persistence.dirty.locked().contains(&account_id))
    }

    /// Wake the saver now rather than at its next interval.
    pub fn save_soon(&self) {
        if let Some(persistence) = &self.persistence {
            persistence.wake.notify_one();
        }
    }

    /// Write every account marked since the last pass, now: after a match's
    /// rewards, and before the process exits. Returns how many accounts were
    /// written. The sessions made, seen or ended since go with them. Call it
    /// with no account locked.
    pub fn flush(&self) -> usize {
        let saved = self.save_dirty();
        if saved > 0 {
            log::info!("Saved {saved} accounts");
        }
        saved
    }

    /// One pass at the present time ([`Self::save_dirty_at`]).
    fn save_dirty(&self) -> usize {
        self.save_dirty_at(Instant::now())
    }

    /// One pass: each marked account is copied out under its own lock, one
    /// at a time, and written with none held. An account equal to what was
    /// last written is skipped; one that fails stays marked for the next
    /// pass. Then the sessions ([`Self::save_sessions`]), as at `now`.
    /// Returns how many accounts were written.
    fn save_dirty_at(&self, now: Instant) -> usize {
        let Some(persistence) = &self.persistence else {
            return 0;
        };
        let names = self.logins.locked();
        let mut writer = persistence.writer.locked();
        let mut dirty: Vec<u32> = std::mem::take(&mut *persistence.dirty.locked())
            .into_iter()
            .collect();
        dirty.sort_unstable();
        let mut records = Vec::new();
        for account_id in dirty {
            let Some(account) = self.account(account_id) else {
                continue;
            };
            let record = AccountRecord::of(&account.locked());
            if writer.saved.get(&account_id) == Some(&record) {
                continue;
            }
            records.push(record);
        }
        // A coherent namespace snapshot: a rename cannot move a name
        // between accounts halfway through this batch. No account is locked
        // during I/O. The next rename is marked for the following pass.
        drop(names);
        let written = if records.is_empty() {
            0
        } else if let Err(error) = writer.repository.save_accounts(&records) {
            log::error!("Accounts not saved: {error}; retrying");
            persistence
                .dirty
                .locked()
                .extend(records.iter().map(|record| record.id));
            0
        } else {
            let written = records.len();
            writer
                .saved
                .extend(records.into_iter().map(|record| (record.id, record)));
            written
        };
        // After the accounts: a session's row needs its account's.
        let sessions = self.save_sessions(persistence, &mut writer, now);
        if sessions > 0 {
            log::debug!("Saved {sessions} sessions");
        }
        written
    }

    /// The sessions' part of a pass. A session made since the last pass is
    /// written; a kept one whose client was seen since it was written, at
    /// least [`SESSION_SAVE_INTERVAL`] ago, is written again with its last
    /// sighting (one held by a connection counts as seen at `now`). The
    /// sessions are copied out first, so none is written with `sessions`
    /// locked. Then the rows of the sessions ended since go. A write that
    /// fails is retried on the next pass. Returns how many were written.
    fn save_sessions(&self, persistence: &Persistence, writer: &mut Writer, now: Instant) -> usize {
        let made = std::mem::take(&mut *persistence.new_sessions.locked());
        let live: Vec<(u32, u32, Instant, u8)> = self
            .sessions
            .locked()
            .iter()
            .filter(|(_, session)| !session.ended)
            .map(|(&session_id, session)| {
                let seen = if session.connections > 0 {
                    now
                } else {
                    session.last_seen
                };
                (
                    session_id,
                    session.account_id,
                    seen,
                    session.client_revision,
                )
            })
            .collect();
        // The wall clock's now and the monotonic one, to convert sightings
        // (the pass's `now` may be a test's later time).
        let (now_unix, clock) = (unix_now(), Instant::now());
        let mut written = 0;
        for (session_id, account_id, last_seen, client_revision) in live {
            let due = made.contains(&session_id)
                || writer.sessions.get(&session_id).is_some_and(|&at| {
                    now.saturating_duration_since(at) >= SESSION_SAVE_INTERVAL && last_seen > at
                });
            // An account the store lacks has no row to point at.
            if !due || self.account(account_id).is_none() {
                continue;
            }
            let stored = StoredSession {
                session_id,
                account_id,
                client_revision,
                last_seen_unix: now_unix
                    .saturating_sub(clock.saturating_duration_since(last_seen).as_secs()),
            };
            match writer.repository.save_session(&stored) {
                Ok(()) => {
                    writer.sessions.insert(session_id, now);
                    written += 1;
                }
                Err(error) => {
                    log::error!("Session {session_id:#x} not saved: {error}; retrying");
                    persistence.new_sessions.locked().insert(session_id);
                }
            }
        }
        // Taken after the writes: a session that ended meanwhile loses the
        // row just written in this pass, not the next.
        let ended = std::mem::take(&mut *persistence.ended_sessions.locked());
        for (session_id, account_id) in ended {
            match writer.repository.delete_session(session_id) {
                Ok(()) => {
                    writer.sessions.remove(&session_id);
                }
                Err(error) => {
                    log::error!("Session {session_id:#x} not deleted: {error}; retrying");
                    persistence
                        .ended_sessions
                        .locked()
                        .insert(session_id, account_id);
                }
            }
        }
        written
    }

    /// The saver writes these sessions, made just now, soon.
    fn sessions_made(&self, session_ids: &[u32]) {
        if let Some(persistence) = &self.persistence {
            persistence.new_sessions.locked().extend(session_ids);
            persistence.wake.notify_one();
        }
    }

    /// The saver deletes the rows of these sessions, ended just now, soon.
    fn sessions_ended(&self, ended: &[(u32, u32)]) {
        if let Some(persistence) = &self.persistence
            && !ended.is_empty()
        {
            persistence
                .ended_sessions
                .locked()
                .extend(ended.iter().copied());
            persistence.wake.notify_one();
        }
    }

    /// Start the saver: every [`SAVE_INTERVAL`], or sooner when woken, it
    /// writes the accounts marked since, and the sessions made, seen or
    /// ended since. `None` for a store kept in memory.
    pub fn spawn_saver(self: &Arc<Self>) -> Option<std::thread::JoinHandle<()>> {
        self.persistence.as_ref()?;
        let store = self.clone();
        let saver = std::thread::Builder::new()
            .name("saver".to_owned())
            .spawn(move || {
                loop {
                    if let Some(persistence) = &store.persistence {
                        let dirty = persistence.dirty.locked();
                        let _ = persistence.wake.wait_timeout(dirty, SAVE_INTERVAL);
                    }
                    let saved = store.save_dirty();
                    if saved > 0 {
                        log::debug!("Saved {saved} accounts");
                    }
                }
            })
            .expect("failed to spawn the saver thread");
        Some(saver)
    }

    /// The account with this id, if there is one.
    pub fn account(&self, account_id: u32) -> Option<Arc<Mutex<Account>>> {
        self.accounts.locked().get(&account_id).cloned()
    }

    /// The accounts whose name contains `part`, ignoring ASCII case, by
    /// name: at most `limit`, `except` left out.
    pub fn find_accounts(&self, part: &[u8], except: u32, limit: usize) -> Vec<(u32, String)> {
        if part.is_empty() {
            return Vec::new();
        }
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        let mut found: Vec<(u32, String)> = accounts
            .iter()
            .filter_map(|account| {
                let account = account.locked();
                let name = account.name.as_bytes();
                let matches = name
                    .windows(part.len())
                    .any(|window| window.eq_ignore_ascii_case(part));
                (account.id != except && matches).then(|| (account.id, account.name.clone()))
            })
            .collect();
        found.sort_by(|lhs, rhs| lhs.1.cmp(&rhs.1).then(lhs.0.cmp(&rhs.0)));
        found.truncate(limit);
        found
    }

    /// A session bound to `account_id` without a sign-in: tests (and other
    /// crates' tests, with the `test-support` feature) only. A real
    /// sign-in's session is [`Self::create_signed_in_session`]. The saver
    /// keeps it soon.
    #[cfg(any(test, feature = "test-support"))]
    pub fn create_session(&self, account_id: u32) -> u32 {
        self.create_session_with_revision(account_id, 0)
    }

    /// [`Self::create_session`] with the advertised patch revision, kept
    /// with the session across restarts.
    #[cfg(any(test, feature = "test-support"))]
    pub fn create_session_with_revision(&self, account_id: u32, client_revision: u8) -> u32 {
        self.new_session(account_id, client_revision, || true)
            .expect("a session that is not checked always stands")
    }

    /// The session of a sign-in, with the patch revision it advertised
    /// (kept across restarts), unless the admin reset the password it was
    /// checked against since, or the account is now banned: then `None`,
    /// and nothing is left of it. The
    /// epoch is checked once the session is in: a reset moves the epoch on
    /// before it ends the account's sessions, so either the reset ends this
    /// one or this sees the new epoch. Bans use the same ordering: set the
    /// ban before ending sessions, and recheck it after insertion.
    pub fn create_signed_in_session(
        &self,
        signed_in: SignedIn,
        client_revision: u8,
    ) -> Option<u32> {
        self.new_session(signed_in.account_id, client_revision, || {
            self.account(signed_in.account_id).is_some_and(|account| {
                let account = account.locked();
                account.password_epoch == signed_in.password_epoch
                    && account.ban_at(unix_now()).is_none()
            })
        })
    }

    /// Put a session in, then keep it only if `stands`. One refused is
    /// taken out again before it touched anything else: it is not saved,
    /// and the account keeps its place in the queue. One kept is a new
    /// game: a place in the queue is the game before's, which quit or
    /// crashed without leaving it (Alt+F4 says nothing). Its squad stays,
    /// as its room and its seat in a match do: its game is back
    /// ([`SquadEvent::Back`]; the new game is sent the squad).
    fn new_session(
        &self,
        account_id: u32,
        client_revision: u8,
        stands: impl Fn() -> bool,
    ) -> Option<u32> {
        let session_id = {
            let mut sessions = self.sessions.locked();
            let session_id = loop {
                let session_id = random_session_id();
                if !sessions.contains_key(&session_id) {
                    break session_id;
                }
            };
            sessions.insert(
                session_id,
                Session {
                    account_id,
                    client_revision,
                    last_seen: Instant::now(),
                    connections: 0,
                    gone: false,
                    ended: false,
                    sockets: Vec::new(),
                },
            );
            session_id
        };
        #[cfg(test)]
        self.hook(HookPoint::SessionInserted);
        if !stands() {
            // Nobody was told its id. A reset may have ended it meanwhile;
            // its row (none was written) is deleted, which is no error.
            self.sessions.locked().remove(&session_id);
            return None;
        }
        let before: Vec<u32> = self
            .sessions
            .locked()
            .iter()
            .filter(|(other, session)| {
                **other != session_id && session.account_id == account_id && !session.ended
            })
            .map(|(other, _)| *other)
            .collect();
        for other in before {
            self.matchmaking.leave_queue(other);
        }
        self.sessions_made(&[session_id]);
        let _ = self.squad(SquadEvent::Back { account_id });
        Some(session_id)
    }

    /// Run the test's hook if it waits for `point`.
    #[cfg(test)]
    fn hook(&self, point: HookPoint) {
        let hook = {
            let mut hook = self.test_hook.locked();
            match hook.take() {
                Some((at, run)) if at == point => Some(run),
                other => {
                    *hook = other;
                    None
                }
            }
        };
        if let Some(run) = hook {
            run();
        }
    }

    /// Revision advertised at login; absent for unknown or ended sessions.
    pub fn client_revision(&self, session_id: u32) -> Option<u8> {
        self.sessions
            .locked()
            .get(&session_id)
            .filter(|session| !session.ended)
            .map(|session| session.client_revision)
    }

    /// The shared account a `session_id` resolves to, if the session is known
    /// and hasn't ended.
    pub fn account_for_session(&self, session_id: u32) -> Option<Arc<Mutex<Account>>> {
        let account_id = self.live_account_id(session_id)?;
        self.accounts.locked().get(&account_id).cloned()
    }

    /// The account of a session that hasn't ended.
    fn live_account_id(&self, session_id: u32) -> Option<u32> {
        let sessions = self.sessions.locked();
        let session = sessions.get(&session_id).filter(|session| !session.ended)?;
        Some(session.account_id)
    }

    /// The account of a session, ended or not: a match result still goes to
    /// the account of a session that ended during its match.
    fn any_account_id(&self, session_id: u32) -> Option<u32> {
        Some(self.sessions.locked().get(&session_id)?.account_id)
    }

    /// A presence ping: the session is still there. `false` for a session
    /// that is unknown or has ended.
    pub fn touch(&self, session_id: u32) -> bool {
        match self.sessions.locked().get_mut(&session_id) {
            Some(session) if !session.ended => {
                session.last_seen = Instant::now();
                true
            }
            _ => false,
        }
    }

    /// Hold a session for a lobby or chat connection. `None` for a session
    /// that is unknown or has ended: the connection must be refused.
    pub fn hold(&self, session_id: u32) -> Option<SessionHold<'_>> {
        let mut sessions = self.sessions.locked();
        let session = sessions
            .get_mut(&session_id)
            .filter(|session| !session.ended)?;
        session.connections += 1;
        session.last_seen = Instant::now();
        let back = std::mem::replace(&mut session.gone, false).then_some(session.account_id);
        drop(sessions);
        if let Some(account_id) = back {
            let _ = self.squad(SquadEvent::Back { account_id });
        }
        Some(SessionHold {
            store: self,
            session_id,
            id: self.next_hold_id.fetch_add(1, Ordering::Relaxed),
        })
    }

    /// End a session, for `why`. It leaves the queue, and no new connection
    /// can use it; its squad only when its game signed out or an operator
    /// ended it, and no other game of the account is there. A session in a
    /// match or held by a connection is kept, ended, until neither; then it
    /// is forgotten. Its kept row goes at once, so a restart doesn't bring
    /// it back.
    /// `false` if it was unknown or had ended already.
    pub fn end_session(&self, session_id: u32, why: SessionEnd) -> bool {
        let account_id = match self.sessions.locked().get_mut(&session_id) {
            Some(session) if !session.ended => {
                session.ended = true;
                session.account_id
            }
            _ => return false,
        };
        self.sessions_ended(&[(session_id, account_id)]);
        self.matchmaking.leave_queue(session_id);
        let leaves = matches!(why, SessionEnd::SignedOut | SessionEnd::Kicked);
        if leaves && !self.plays_on_elsewhere(account_id, session_id, Instant::now()) {
            let _ = self.squad(SquadEvent::SignedOut { account_id });
        }
        self.forget_if_done(session_id);
        true
    }

    /// Players whose game is gone ([`GONE_AFTER`] without a lobby or chat
    /// connection or any other sign of it). A game closed without signing
    /// out (Alt+F4, a crash, a lost connection) says nothing: its session
    /// kept its place in the queue until it ended for being idle (10 min).
    /// Each leaves the queue; unless the account plays on under another
    /// session, its squad has it gone ([`SquadEvent::Gone`], with the seat
    /// it keeps in a match being played): it stays in the squad, shown
    /// offline, until that match ends; with no seat its squad ends. Returns
    /// their session ids, each once.
    pub fn drop_gone_players(&self, now: Instant) -> Vec<u32> {
        let gone: Vec<(u32, u32)> = self
            .sessions
            .locked()
            .iter_mut()
            .filter(|(_, session)| {
                !session.ended
                    && !session.gone
                    && session.connections == 0
                    && now.saturating_duration_since(session.last_seen) > GONE_AFTER
            })
            .map(|(session_id, session)| {
                session.gone = true;
                (*session_id, session.account_id)
            })
            .collect();
        for &(session_id, account_id) in &gone {
            self.matchmaking.leave_queue(session_id);
            if !self.plays_on_elsewhere(account_id, session_id, now) {
                let seat = self.matchmaking.seated_match(account_id);
                let _ = self.squad(SquadEvent::Gone { account_id, seat });
            }
        }
        gone.into_iter().map(|(session_id, _)| session_id).collect()
    }

    /// Whether the account has a game other than `session_id` that is there.
    fn plays_on_elsewhere(&self, account_id: u32, session_id: u32, now: Instant) -> bool {
        self.sessions.locked().iter().any(|(other, session)| {
            *other != session_id
                && session.account_id == account_id
                && !session.ended
                && (session.connections > 0
                    || now.saturating_duration_since(session.last_seen) <= GONE_AFTER)
        })
    }

    /// A change of the squads, the one way they change
    /// ([`Squads::apply`]); a squad that ends goes to the log.
    pub fn squad(&self, event: SquadEvent) -> Result<(), SquadError> {
        let actions = self.squads.apply(event)?;
        for action in actions {
            if let SquadAction::Ended { squad, by } = action {
                let name = self.account(by).map_or_else(
                    || format!("account {by}"),
                    |account| account.locked().name.clone(),
                );
                log::info!("Squad {squad} ended by {name}: {event:?}");
            }
        }
        Ok(())
    }

    /// The match is over: its seats are free ([`Matchmaking::end_match`]),
    /// and a squad member gone from it leaves its squad
    /// ([`SquadEvent::MatchEnded`]).
    pub fn end_match(&self, match_id: u32) {
        self.matchmaking.end_match(match_id);
        let _ = self.squad(SquadEvent::MatchEnded { match_id });
    }

    /// The account's player left its match by its own word
    /// ([`Matchmaking::leave_match`]): its seat is given up, and it leaves
    /// its squad ([`SquadEvent::LeftMatch`]: a rejoin is a new place, maybe
    /// in other gear, the owner's of 2026-11-29). Returns the match.
    pub fn leave_match(&self, account_id: u32) -> Option<u32> {
        let match_id = self.matchmaking.leave_match(account_id)?;
        let _ = self.squad(SquadEvent::LeftMatch { account_id });
        Some(match_id)
    }

    /// End the sessions unseen for longer than `idle` at `now` which no
    /// connection holds and which aren't in a match or the queue (the
    /// original login server's collector, `query_processor.cpp`). Their kept
    /// rows go too. Returns their ids.
    pub fn end_idle_sessions(&self, now: Instant, idle: Duration) -> Vec<u32> {
        let mut ended = Vec::new();
        let busy = self.matchmaking.busy_sessions();
        let mut sessions = self.sessions.locked();
        for (session_id, session) in sessions.iter_mut() {
            if !session.ended
                && session.connections == 0
                && now.saturating_duration_since(session.last_seen) > idle
                && !busy.contains(session_id)
            {
                session.ended = true;
                ended.push((*session_id, session.account_id));
            }
        }
        // Not in a match and not held: nothing needs them any more.
        sessions.retain(|session_id, _| !ended.iter().any(|(id, _)| id == session_id));
        drop(sessions);
        self.sessions_ended(&ended);
        ended
            .into_iter()
            .map(|(session_id, _)| session_id)
            .collect()
    }

    /// The players online: accounts with a lobby or chat connection open on
    /// a session that hasn't ended.
    pub fn players_online(&self) -> usize {
        let accounts: std::collections::HashSet<u32> = self
            .sessions
            .locked()
            .values()
            .filter(|session| session.connections > 0 && !session.ended)
            .map(|session| session.account_id)
            .collect();
        accounts.len()
    }

    /// How many accounts are registered.
    pub fn registered_accounts(&self) -> usize {
        self.logins.locked().len()
    }

    /// The players on the server: those online (see [`Self::players_online`])
    /// and those playing a match, whose lobby connection is closed meanwhile.
    pub fn players_present(&self) -> usize {
        let busy = self.matchmaking.busy_sessions();
        let accounts: std::collections::HashSet<u32> = self
            .sessions
            .locked()
            .iter()
            .filter(|(session_id, session)| {
                !session.ended && (session.connections > 0 || busy.contains(session_id))
            })
            .map(|(_, session)| session.account_id)
            .collect();
        accounts.len()
    }

    /// The accounts on the server, as [`Self::players_present`] counts
    /// them, by id.
    pub fn present_accounts(&self) -> Vec<u32> {
        let busy = self.matchmaking.busy_sessions();
        let accounts: std::collections::BTreeSet<u32> = self
            .sessions
            .locked()
            .iter()
            .filter(|(session_id, session)| {
                !session.ended && (session.connections > 0 || busy.contains(session_id))
            })
            .map(|(_, session)| session.account_id)
            .collect();
        accounts.into_iter().collect()
    }

    /// The accounts whose last sign-in came from `ip`, by id: id and user
    /// name.
    pub fn accounts_last_from(&self, ip: IpAddr) -> Vec<(u32, String)> {
        let ip = ip.to_canonical();
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        let mut found: Vec<(u32, String)> = accounts
            .iter()
            .filter_map(|account| {
                let account = account.locked();
                (account.last_ip == Some(ip)).then(|| (account.id, account.login.clone()))
            })
            .collect();
        found.sort_unstable();
        found
    }

    /// Whether the account has a lobby or chat connection open.
    pub fn is_online(&self, account_id: u32) -> bool {
        self.sessions.locked().values().any(|session| {
            session.account_id == account_id && session.connections > 0 && !session.ended
        })
    }

    /// The queue and the matches being played.
    pub fn matchmaking(&self) -> &Matchmaking {
        &self.matchmaking
    }

    /// How many matches are being played.
    pub fn match_count(&self) -> usize {
        self.matchmaking.match_count()
    }

    /// The match server saw the session's client: it counts as a sighting.
    /// A session that ended meanwhile is forgotten once it is not seated.
    pub fn seen_in_match(&self, session_id: u32) {
        if let Some(session) = self.sessions.locked().get_mut(&session_id) {
            session.last_seen = Instant::now();
        }
        self.forget_if_done(session_id);
    }

    /// The account of a session, ended or not, for the match server.
    pub fn session_account(&self, session_id: u32) -> Option<Arc<Mutex<Account>>> {
        let account_id = self.any_account_id(session_id)?;
        self.account(account_id)
    }

    /// The squads, shared by the chat (invites) and the lobby.
    pub fn squads(&self) -> &Squads {
        &self.squads
    }

    /// How many sessions are kept, ended ones still in a match included.
    pub fn session_count(&self) -> usize {
        self.sessions.locked().len()
    }

    /// Forget an ended session nothing needs any more: no connection holds
    /// it and it isn't in a match.
    fn forget_if_done(&self, session_id: u32) {
        let busy = self.matchmaking.busy_sessions().contains(&session_id);
        let mut sessions = self.sessions.locked();
        let done = !busy
            && sessions
                .get(&session_id)
                .is_some_and(|session| session.ended && session.connections == 0);
        if done {
            sessions.remove(&session_id);
        }
    }

    /// The accounts an admin may mean by `text`: the one signing in with it
    /// as its user name, and each whose name other players see is it, in
    /// any case. The admin page picks among them (`Web::resolve_account`).
    pub fn accounts_named(&self, text: &str) -> Vec<u32> {
        let mut found: Vec<u32> = self.account_id_by_name(text).into_iter().collect();
        let key = text.trim().to_lowercase();
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        for account in accounts {
            let account = account.locked();
            if account.name.to_lowercase() == key && !found.contains(&account.id) {
                found.push(account.id);
            }
        }
        found
    }

    /// The account signed in from `ip`: banning its address bans that.
    pub fn signed_in_from(&self, account_id: u32, ip: IpAddr) {
        if let Some(account) = self.account(account_id) {
            let mut account = account.locked();
            account.last_sign_in = Some(unix_now());
            if account.last_ip == Some(ip.to_canonical()) {
                return;
            }
            account.last_ip = Some(ip.to_canonical());
        }
        self.mark_dirty(account_id);
    }

    /// The ban of an account, if one holds now: why a sign-in was refused
    /// with [`SignInError::Banned`].
    pub fn account_ban(&self, account_id: u32) -> Option<Ban> {
        let account = self.account(account_id)?;
        account.locked().ban_at(unix_now()).cloned()
    }

    /// The ban of `ip`, if one holds now.
    pub fn ip_ban(&self, ip: IpAddr) -> Option<IpBan> {
        let now = unix_now();
        self.ip_bans
            .locked()
            .iter()
            .find(|ban| ban.ban.holds(now) && ban.net.contains(ip))
            .cloned()
    }

    /// Ban an account: it can't sign in, and its sessions end now, their
    /// lobby and chat connections closed and its place in the queue given
    /// up. Returns how many sessions ended.
    pub fn ban_account(&self, account_id: u32, ban: Ban) -> usize {
        let Some(account) = self.account(account_id) else {
            return 0;
        };
        account.locked().ban = Some(ban);
        self.mark_dirty(account_id);
        self.flush();
        // What it won in a match it was playing is not paid out.
        self.match_results.locked().remove(&account_id);
        self.kick(|session| session.account_id == account_id).len()
    }

    /// Clear an account's password, as the admin's password reset does: its
    /// next sign-in, with any password, sets the new one
    /// ([`Self::adopt_password`]). In this order:
    ///
    /// 1. The password is cleared and its epoch moves on, under the
    ///    account's lock: a sign-in checked against the old password is
    ///    refused from now on, even one whose check was under way
    ///    ([`Self::create_signed_in_session`]).
    /// 2. Its wrong passwords are forgotten, and so are the password checks
    ///    of the address it last signed in from ([`limits`]), so the player
    ///    is neither locked out nor refused for asking too often. An
    ///    address can be given a fresh minute this way only by the admin.
    /// 3. Its sessions end now, as a ban ends them, so nobody signed in with
    ///    the old password plays on.
    /// 4. The account and the ended sessions' rows are written at once, on
    ///    this thread, and only they: a restart can't bring back the old
    ///    password or a session of it. If the saver is writing longer than
    ///    [`RESET_WRITE_WAIT`], the saver writes them instead ([`ResetWrite`]).
    ///
    /// `None` for an unknown account.
    pub fn reset_password(&self, account_id: u32) -> Option<PasswordReset> {
        let account = self.account(account_id)?;
        let (login, last_ip) = {
            let mut account = account.locked();
            account.password = Password::Unset;
            account.password_epoch += 1;
            (account.login.clone(), account.last_ip)
        };
        drop(account);
        self.mark_dirty(account_id);
        // A key is the user name, or the user name and an address
        // (`authenticate`).
        let with_address = format!("{login}\n");
        self.failures
            .locked()
            .retain(|key, _| *key != login && !key.starts_with(&with_address));
        if let Some(ip) = last_ip {
            self.limits.forget_attempts(ip);
        }
        let ended = self.kick(|session| session.account_id == account_id);
        let written = self.write_now(account_id, &ended);
        Some(PasswordReset {
            login,
            sessions_ended: ended.len(),
            written,
        })
    }

    /// Lift an account's ban. `false` if it had none.
    pub fn unban_account(&self, account_id: u32) -> bool {
        let Some(account) = self.account(account_id) else {
            return false;
        };
        let had = account.locked().ban.take().is_some();
        if had {
            self.mark_dirty(account_id);
            self.flush();
        }
        had
    }

    /// Mute an account's chat (`docs/notes/admin-chat-mute.md`), replacing
    /// a mute it had: its next line reaches nobody. `false` for an unknown
    /// account.
    pub fn mute_chat(&self, account_id: u32, ban: Ban) -> bool {
        let Some(account) = self.account(account_id) else {
            return false;
        };
        account.locked().chat_ban = Some(ban);
        self.mark_dirty(account_id);
        self.flush();
        true
    }

    /// Lift an account's chat mute. `false` if none held.
    pub fn unmute_chat(&self, account_id: u32) -> bool {
        let Some(account) = self.account(account_id) else {
            return false;
        };
        let Some(ban) = account.locked().chat_ban.take() else {
            return false;
        };
        self.mark_dirty(account_id);
        self.flush();
        ban.holds(unix_now())
    }

    /// The chat mute of an account, if one holds now: its lines reach
    /// nobody, and it is told [`Ban::chat_notice`].
    pub fn chat_ban(&self, account_id: u32) -> Option<Ban> {
        let account = self.account(account_id)?;
        account.locked().chat_ban_at(unix_now()).cloned()
    }

    /// The chat mutes in force: (id, user name, shown name, mute), by id.
    pub fn chat_bans(&self) -> Vec<(u32, String, String, Ban)> {
        let now = unix_now();
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        let mut muted: Vec<_> = accounts
            .iter()
            .filter_map(|account| {
                let account = account.locked();
                let ban = account.chat_ban_at(now)?.clone();
                Some((account.id, account.login.clone(), account.name.clone(), ban))
            })
            .collect();
        muted.sort_by_key(|row| row.0);
        muted
    }

    /// Ban an address or a range: nobody signs in or registers from it, and
    /// the sessions of the accounts last signed in from it end now. Returns
    /// how many sessions ended.
    pub fn ban_net(&self, net: Net, ban: Ban) -> usize {
        let ip_ban = IpBan { net, ban };
        if let Some(persistence) = &self.persistence
            && let Err(error) = persistence.writer.locked().repository.save_ip_ban(&ip_ban)
        {
            log::error!("The ban of {net} was not saved: {error}");
        }
        {
            let mut bans = self.ip_bans.locked();
            bans.retain(|kept| kept.net != net);
            bans.push(ip_ban);
        }
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        let covered: HashSet<u32> = accounts
            .iter()
            .filter_map(|account| {
                let account = account.locked();
                account
                    .last_ip
                    .is_some_and(|ip| net.contains(ip))
                    .then_some(account.id)
            })
            .collect();
        self.kick(|session| covered.contains(&session.account_id))
            .len()
    }

    /// Lift the ban of exactly this address or range. `false` if none.
    pub fn unban_net(&self, net: Net) -> bool {
        let had = {
            let mut bans = self.ip_bans.locked();
            let before = bans.len();
            bans.retain(|kept| kept.net != net);
            bans.len() != before
        };
        if had
            && let Some(persistence) = &self.persistence
            && let Err(error) = persistence.writer.locked().repository.delete_ip_ban(&net)
        {
            log::error!("The lifted ban of {net} was not deleted: {error}");
        }
        had
    }

    /// The bans in force: accounts (id, user name, shown name, ban, last
    /// address), then addresses. Ones that ran out are left out.
    pub fn bans(&self) -> (Vec<BannedAccount>, Vec<IpBan>) {
        let now = unix_now();
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        let mut banned: Vec<_> = accounts
            .iter()
            .filter_map(|account| {
                let account = account.locked();
                let ban = account.ban_at(now)?.clone();
                Some((
                    account.id,
                    account.login.clone(),
                    account.name.clone(),
                    ban,
                    account.last_ip,
                ))
            })
            .collect();
        banned.sort_by_key(|row| row.0);
        let mut nets: Vec<_> = self
            .ip_bans
            .locked()
            .iter()
            .filter(|ban| ban.ban.holds(now))
            .cloned()
            .collect();
        nets.sort_by_key(|ban| ban.net.to_string());
        (banned, nets)
    }

    /// End the sessions `which` picks and shut their connections. Returns
    /// those that ended now: not those that had ended before and are kept
    /// only for a match result.
    fn kick(&self, which: impl Fn(&Session) -> bool) -> Vec<u32> {
        let picked: Vec<u32> = self
            .sessions
            .locked()
            .iter()
            .filter(|(_, session)| which(session))
            .map(|(session_id, _)| *session_id)
            .collect();
        let mut ended = Vec::new();
        for session_id in picked {
            if self.end_session(session_id, SessionEnd::Kicked) {
                ended.push(session_id);
            }
            self.matchmaking.leave_queue(session_id);
            if let Some(session) = self.sessions.locked().get(&session_id) {
                for (_, socket) in &session.sockets {
                    let _ = socket.shutdown(Shutdown::Both);
                }
            }
        }
        ended
    }

    /// Write one account and delete the rows of `ended` sessions and of its
    /// other ended sessions whose rows are still to go, now, on
    /// the caller's thread (the admin's request): what the password reset
    /// must have on disk before it says so. That is one account's
    /// transaction and a few deletes, done in SQLite on this thread. The
    /// saver holds the writer for its whole pass, so the writer is waited
    /// for [`RESET_WRITE_WAIT`] at most; past that the write is left to the
    /// saver (the account is marked, the sessions are in `ended_sessions`)
    /// and woken. What fails stays for the saver to retry; the first error
    /// is returned.
    fn write_now(&self, account_id: u32, ended: &[u32]) -> ResetWrite {
        let Some(persistence) = &self.persistence else {
            return ResetWrite::Written;
        };
        let Some(account) = self.account(account_id) else {
            return ResetWrite::Written;
        };
        let deadline = Instant::now() + RESET_WRITE_WAIT;
        let mut writer = loop {
            match persistence.writer.try_lock() {
                Ok(writer) => break writer,
                Err(std::sync::TryLockError::Poisoned(poisoned)) => break poisoned.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(std::sync::TryLockError::WouldBlock) => {
                    persistence.dirty.locked().insert(account_id);
                    self.save_soon();
                    return ResetWrite::Pending;
                }
            }
        };
        let record = AccountRecord::of(&account.locked());
        let mut result = match writer.repository.save_account(&record) {
            Ok(()) => {
                writer.saved.insert(account_id, record);
                Ok(())
            }
            Err(error) => {
                persistence.dirty.locked().insert(account_id);
                Err(error)
            }
        };
        // Those ended now, and any of the account's that ended before and
        // whose rows are still to go: a restart must bring back none.
        let mut rows: Vec<u32> = persistence
            .ended_sessions
            .locked()
            .iter()
            .filter(|(_, owner)| **owner == account_id)
            .map(|(session_id, _)| *session_id)
            .collect();
        for session_id in ended {
            if !rows.contains(session_id) {
                rows.push(*session_id);
            }
        }
        for session_id in rows {
            match writer.repository.delete_session(session_id) {
                Ok(()) => {
                    writer.sessions.remove(&session_id);
                    persistence.ended_sessions.locked().remove(&session_id);
                }
                // Still in `ended_sessions`, where `end_session` put it.
                Err(error) => {
                    if result.is_ok() {
                        result = Err(error);
                    }
                }
            }
        }
        match result {
            Ok(()) => ResetWrite::Written,
            Err(error) => ResetWrite::Failed(error),
        }
    }

    /// Take new accounts, or stop taking them: those who have one sign in
    /// and play as before. Kept in memory: a restart goes back to
    /// `SRP_REGISTRATION`.
    pub fn set_registrations_open(&self, open: bool) {
        self.registrations_open.store(open, Ordering::Relaxed);
    }

    pub fn registrations_open(&self) -> bool {
        self.registrations_open.load(Ordering::Relaxed)
    }

    /// Plan the maintenance for `at` (Unix seconds), or cancel it with
    /// `None`. The clients show the minutes left from an hour on, lock Play
    /// at 30 and quit when the time comes.
    pub fn set_maintenance(&self, at: Option<u64>) {
        *self.maintenance_at.locked() = at;
    }

    /// When the maintenance starts, if one is planned.
    pub fn maintenance_at(&self) -> Option<u64> {
        *self.maintenance_at.locked()
    }

    /// The minutes left to it, rounded up, as the clients are told: `None`
    /// when none is planned, 0 once its time has come.
    /// The lobby's count of its rooms ([`RoomCounts`]).
    pub fn set_room_counts(&self, counts: RoomCounts) {
        *self.room_counts.locked() = counts;
    }

    pub fn room_counts(&self) -> RoomCounts {
        *self.room_counts.locked()
    }

    pub fn minutes_to_maintenance(&self) -> Option<u32> {
        let at = self.maintenance_at()?;
        let left = at.saturating_sub(unix_now());
        Some(left.div_ceil(60).min(u64::from(u32::MAX)) as u32)
    }

    /// Whether the session was kicked or has otherwise ended.
    pub fn has_ended(&self, session_id: u32) -> bool {
        self.live_account_id(session_id).is_none()
    }

    /// Keep what a session's player did in a match until the lobby takes it.
    pub fn record_match_result(&self, session_id: u32, result: MatchResult) {
        let Some(account_id) = self.any_account_id(session_id) else {
            return;
        };
        self.match_results
            .locked()
            .entry(account_id)
            .or_default()
            .push(result);
    }

    /// The match results of a session's account not taken yet, oldest first.
    pub fn take_match_results(&self, session_id: u32) -> Vec<MatchResult> {
        let Some(account_id) = self.live_account_id(session_id) else {
            return Vec::new();
        };
        self.match_results
            .locked()
            .remove(&account_id)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn ip(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(a, b, c, d))
    }

    fn user(text: &str) -> UserName {
        text.parse().unwrap()
    }

    #[test]
    fn a_switch_takes_on_and_off_and_keeps_its_default_otherwise() {
        assert!(switch_value("X", None, true) && switch_value("X", Some(" ON "), false));
        assert!(!switch_value("X", Some("off"), true) && switch_value("X", Some("maybe"), true));
        assert!(!switch_value("X", Some(""), false));
    }

    #[test]
    fn same_client_resolves_to_same_account() {
        let store = SessionStore::new();
        let first = store.get_or_create_account(ip(127, 0, 0, 1), "a@b.c");
        let again = store.get_or_create_account(ip(127, 0, 0, 1), "a@b.c");
        assert_eq!(first, again);
    }

    #[test]
    fn the_user_name_alone_finds_the_account_in_any_case_from_anywhere() {
        let store = SessionStore::new();
        let a = store.get_or_create_account(ip(127, 0, 0, 1), "a@b.c");
        let b = store.get_or_create_account(ip(127, 0, 0, 1), "other@b.c");
        let c = store.get_or_create_account(ip(10, 0, 0, 1), " A@B.c ");
        assert_ne!(a, b);
        assert_eq!(a, c);
        // Ids are handed out in order, from 1.
        assert_eq!((a, b), (1, 2));
        // Without a user name, the address tells clients apart.
        let first = store.get_or_create_account(ip(127, 0, 0, 1), "");
        let second = store.get_or_create_account(ip(10, 0, 0, 1), "");
        assert_ne!(first, second);
    }

    #[test]
    fn the_first_sign_in_registers_and_its_password_signs_in_again() {
        let store = SessionStore::new();
        let id = store.sign_in("stepan", b"test-password-1").unwrap();
        assert_eq!(store.sign_in("stepan", b"test-password-1"), Ok(id));
        assert_eq!(store.sign_in(" Stepan ", b"test-password-1"), Ok(id));
        assert_eq!(
            store.sign_in("STEPAN", b"test-password-2"),
            Err(SignInError::WrongPassword)
        );
        // The name keeps the casing it registered with.
        let account = store.account(id).unwrap();
        let account = account.locked();
        assert_eq!(
            (account.name.as_str(), account.login.as_str()),
            ("stepan", "stepan")
        );
        let hash = account.password.hash().unwrap().to_owned();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains("test-password-1"));
    }

    #[test]
    fn an_email_is_a_user_name_with_an_at() {
        let store = SessionStore::new();
        let id = store
            .sign_in("Ivan@Mail.example", b"test-password-1")
            .unwrap();
        assert_eq!(
            store.sign_in("ivan@mail.example", b"test-password-1"),
            Ok(id)
        );
        let other = store.sign_in("a@b", b"test-password-2").unwrap();
        assert_eq!(store.sign_in("A@B", b"test-password-2"), Ok(other));
        assert_ne!(id, other);
        assert_eq!(store.account(id).unwrap().locked().name, "Ivan");
    }

    #[test]
    fn the_longest_name_signs_in_and_one_no_account_can_have_finds_none() {
        let store = SessionStore::new();
        assert_eq!(store.account_id_by_name("a\nb"), None);
        let longest = "x".repeat(client_text::MAX_USER_NAME_LEN);
        assert!(store.sign_in(&longest, b"test-password-1").is_ok());
        assert_eq!(store.account(1).unwrap().locked().name.len(), 63);
    }

    #[test]
    fn an_account_without_a_password_takes_the_next_one() {
        let store = SessionStore::new();
        let id = store.get_or_create_account(ip(127, 0, 0, 1), "legacy");
        assert_eq!(store.sign_in("legacy", b"test-password-1"), Ok(id));
        assert_eq!(
            store.sign_in("legacy", b"test-password-2"),
            Err(SignInError::WrongPassword)
        );
    }

    #[test]
    fn five_wrong_passwords_lock_the_name_out_for_a_while() {
        let store = SessionStore::new();
        let start = Instant::now();
        let id = store
            .sign_in_at("guarded", b"test-password-1", start)
            .unwrap();
        for _ in 0..MAX_FAILED_SIGN_INS {
            assert_eq!(
                store.sign_in_at("guarded", b"wrong", start),
                Err(SignInError::WrongPassword)
            );
        }
        // Even the right one waits; another name doesn't.
        let soon = start + SIGN_IN_LOCKOUT / 2;
        assert_eq!(
            store.sign_in_at("Guarded", b"test-password-1", soon),
            Err(SignInError::TooManyAttempts)
        );
        assert!(store.sign_in_at("other", b"test-password-2", soon).is_ok());
        // After the wait it is let in, and a success forgets the failures.
        let after = start + SIGN_IN_LOCKOUT;
        assert_eq!(
            store.sign_in_at("guarded", b"test-password-1", after),
            Ok(id)
        );
        for _ in 0..MAX_FAILED_SIGN_INS - 1 {
            let _ = store.sign_in_at("guarded", b"wrong", after);
        }
        assert_eq!(
            store.sign_in_at("guarded", b"test-password-1", after),
            Ok(id)
        );
    }

    #[test]
    fn empty_email_is_accepted_with_fallback_name() {
        let store = SessionStore::new();
        let id = store.get_or_create_account(ip(127, 0, 0, 1), "");
        let session = store.create_session(id);
        let account = store.account_for_session(session).unwrap();
        assert_eq!(account.locked().name, format!("player_{id:08x}"));
    }

    #[test]
    fn sessions_are_random_distinct_and_resolve() {
        let store = SessionStore::new();
        let id = store.get_or_create_account(ip(127, 0, 0, 1), "a@b.c");
        let sessions: Vec<u32> = (0..200).map(|_| store.create_session(id)).collect();
        assert!(
            sessions
                .iter()
                .all(|session| (0x1_0000..0x8000_0000).contains(session))
        );
        assert_eq!(
            sessions.iter().collect::<HashSet<_>>().len(),
            sessions.len()
        );
        // Not one after the other: one's own id tells nothing of the others.
        let next = sessions.windows(2).filter(|pair| pair[1] == pair[0] + 1);
        assert!(next.count() < 3);

        let account = store.account_for_session(sessions[0]).unwrap();
        assert_eq!(account.locked().id, id);
        assert!(store.account_for_session(0xFFFF_FFFF).is_none());
    }

    fn forever() -> Ban {
        Ban {
            until: None,
            reason: "test".into(),
            told: None,
        }
    }

    #[test]
    fn a_banned_account_is_refused_only_with_its_right_password_until_lifted() {
        let store = SessionStore::new();
        let id = store.sign_in("cheater", b"pw").unwrap();
        let session = store.create_session(id);
        let held = store.hold(session).unwrap();
        assert_eq!(store.ban_account(id, forever()), 1);
        assert!(store.has_ended(session));
        assert!(store.hold(session).is_none());
        drop(held);
        assert_eq!(store.sign_in("cheater", b"pw"), Err(SignInError::Banned));
        assert_eq!(
            store.sign_in("cheater", b"wrong"),
            Err(SignInError::WrongPassword)
        );
        assert_eq!(store.bans().0.len(), 1);
        assert!(store.unban_account(id));
        assert_eq!(store.sign_in("cheater", b"pw"), Ok(id));
        assert!(store.bans().0.is_empty());

        // A ban that ran out holds no more.
        store.ban_account(
            id,
            Ban {
                until: Some(1),
                reason: String::new(),
                told: None,
            },
        );
        assert_eq!(store.sign_in("cheater", b"pw"), Ok(id));
    }

    #[test]
    fn a_reset_password_is_set_by_the_next_sign_in_and_ends_the_sessions() {
        let store = SessionStore::new();
        let from: IpAddr = "203.0.113.4".parse().unwrap();
        let start = Instant::now();
        let signed_in = store
            .sign_in_from(&user("Forgetful"), b"old-password", from, start)
            .unwrap();
        let id = signed_in.account_id;
        store.signed_in_from(id, from);
        assert!(store.account(id).unwrap().locked().last_sign_in.is_some());
        let session = store.create_signed_in_session(signed_in, 0).unwrap();
        let held = store.hold(session).unwrap();
        // Signed out earlier, kept while a connection holds it: the reset
        // does not count it as ended now.
        let earlier = store.create_session(id);
        let earlier_held = store.hold(earlier).unwrap();
        assert!(store.end_session(earlier, SessionEnd::SignedOut));
        let other = store.sign_in("bystander", b"pw").unwrap();
        let other_session = store.create_session(other);
        // The player tried the passwords they remembered and is locked out.
        for _ in 0..MAX_FAILED_SIGN_INS {
            let _ = store.sign_in_from(&user("forgetful"), b"guess", from, start);
        }
        assert_eq!(
            store.sign_in_from(&user("forgetful"), b"old-password", from, start),
            Err(SignInError::TooManyAttempts)
        );

        let reset = store.reset_password(id).unwrap();
        assert_eq!(reset.login, "forgetful");
        assert_eq!(reset.sessions_ended, 1);
        assert!(
            matches!(reset.written, crate::ResetWrite::Written),
            "{:?}",
            reset.written
        );
        assert_eq!(store.account(id).unwrap().locked().password, Password::Unset);
        assert!(store.has_ended(session));
        assert!(store.hold(session).is_none());
        assert!(!store.has_ended(other_session));
        drop((held, earlier_held));
        // Not locked out any more; any password is taken, then it alone.
        let again = store
            .sign_in_from(&user("FORGETFUL"), b"new-password", from, start)
            .unwrap();
        assert_eq!(again.account_id, id);
        assert!(store.create_signed_in_session(again, 0).is_some());
        assert_eq!(
            store.sign_in_from(&user("forgetful"), b"old-password", from, start),
            Err(SignInError::WrongPassword)
        );
        assert_eq!(store.sign_in("forgetful", b"new-password"), Ok(id));
        assert_eq!(store.sign_in("bystander", b"pw"), Ok(other));

        // An unknown account: nothing to reset.
        assert!(store.reset_password(id + 1000).is_none());
    }

    /// A player who asked too often from their address (the per-address
    /// limit, not the per-name lockout) is let in again by the reset.
    #[test]
    fn a_reset_forgets_the_password_checks_of_the_last_address() {
        let mut store = SessionStore::new();
        store.limits = limits::Limits::new(3, 3);
        let from: IpAddr = "203.0.113.4".parse().unwrap();
        let start = Instant::now();
        let id = store
            .sign_in_from(&user("forgetful"), b"old-password", from, start)
            .unwrap()
            .account_id;
        store.signed_in_from(id, from);
        // Another name from that address uses its other two checks.
        assert!(store.sign_in_from(&user("sibling"), b"pw", from, start).is_ok());
        assert!(
            store
                .sign_in_from(&user("sibling"), b"guess", from, start)
                .is_err()
        );
        assert_eq!(
            store.sign_in_from(&user("forgetful"), b"anything", from, start),
            Err(SignInError::TooManyFromAddress)
        );
        store.reset_password(id).unwrap();
        assert_eq!(
            store
                .sign_in_from(&user("forgetful"), b"new-password", from, start)
                .map(|signed_in| signed_in.account_id),
            Ok(id)
        );
    }

    /// The race of a sign-in with the old password and the reset, at each
    /// point where it matters, made to happen deterministically.
    #[test]
    fn a_sign_in_checked_against_the_old_password_makes_no_session_after_a_reset() {
        let store = Arc::new(SessionStore::new());
        let from: IpAddr = "203.0.113.4".parse().unwrap();
        let now = Instant::now();
        let id = store.sign_in("victim", b"old-password").unwrap();
        let hook = |point: HookPoint| {
            let resetter = store.clone();
            *store.test_hook.locked() = Some((
                point,
                Box::new(move || {
                    resetter.reset_password(id).unwrap();
                }),
            ));
        };

        // 1. The reset comes while the old password is being checked: the
        //    check passes on the old hash, and is refused after it, without
        //    counting as a wrong password.
        hook(HookPoint::PasswordChecked);
        assert_eq!(
            store.sign_in_from(&user("victim"), b"old-password", from, now),
            Err(SignInError::WrongPassword)
        );
        assert!(store.test_hook.locked().is_none(), "the hook ran");
        assert!(store.failures.locked().is_empty());
        // It did not take the cleared password either.
        assert_eq!(store.account(id).unwrap().locked().password, Password::Unset);

        // 2. The reset comes after the check, before the session: no
        //    session is made, and nothing is left of it.
        let stale = store
            .sign_in_from(&user("victim"), b"new-password", from, now)
            .unwrap();
        store.reset_password(id).unwrap();
        let sessions = store.session_count();
        assert_eq!(store.create_signed_in_session(stale, 0), None);
        assert_eq!(store.session_count(), sessions);

        // 3. The reset comes once the session is in, before its check: the
        //    session is taken out again.
        let racing = store
            .sign_in_from(&user("victim"), b"newer-password", from, now)
            .unwrap();
        hook(HookPoint::SessionInserted);
        assert_eq!(store.create_signed_in_session(racing, 0), None);
        assert!(store.test_hook.locked().is_none(), "the hook ran");
        assert_eq!(store.session_count(), sessions);

        // A refused session leaves the account's squad and queue alone: the
        // player who signed in after the reset keeps them.
        let stale = store
            .sign_in_from(&user("victim"), b"newest-password", from, now)
            .unwrap();
        store.reset_password(id).unwrap();
        let player = store
            .sign_in_from(&user("victim"), b"the-real-one", from, now)
            .unwrap();
        let session = store.create_signed_in_session(player, 0).unwrap();
        let mate = store.get_or_create_account(ip(127, 0, 0, 1), "mate");
        store.create_session(mate);
        pair(&store, id, mate);
        assert_eq!(store.create_signed_in_session(stale, 0), None);
        assert!(store.squads().of(id).is_some());
        assert!(!store.has_ended(session));

        // A new account reset before its first session: refused too.
        let newcomer = store.sign_in_from(&user("newcomer"), b"pw", from, now).unwrap();
        store.reset_password(newcomer.account_id).unwrap();
        assert_eq!(store.create_signed_in_session(newcomer, 0), None);
    }

    #[test]
    fn a_digest_registers_and_signs_in_as_a_password_does() {
        const DIGEST: &[u8] = b"da39a3ee5e6b4b0d3255bfef95601890afd80709";
        const OTHER: &[u8] = b"356a192b7913b04c54574d18c28d46e6395428ab";
        let store = SessionStore::new();
        let from = ip(127, 0, 0, 1);
        let now = Instant::now();
        let id = store
            .sign_in_with_digest_from(&user("stepan"), DIGEST, from, now)
            .unwrap()
            .account_id;
        assert_eq!(
            store
                .sign_in_with_digest_from(&user("Stepan"), DIGEST, from, now)
                .map(|signed_in| signed_in.account_id),
            Ok(id)
        );
        assert_eq!(
            store.sign_in_with_digest_from(&user("stepan"), OTHER, from, now),
            Err(SignInError::WrongPassword)
        );
        // Kept as an argon2id hash of the digest, never the digest itself.
        let hash = store
            .account(id)
            .unwrap()
            .locked()
            .password
            .hash()
            .unwrap()
            .to_owned();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains(std::str::from_utf8(DIGEST).unwrap()));
        assert!(password::verify(&hash, DIGEST));

        // Not a digest: refused, nothing registered, no wrong password counted.
        for _ in 0..=MAX_FAILED_SIGN_INS {
            assert_eq!(
                store.sign_in_with_digest_from(&user("newcomer"), b"test-password-1", from, now),
                Err(SignInError::WrongPassword)
            );
        }
        assert_eq!(store.account_id_by_name("newcomer"), None);
        assert!(
            store
                .sign_in_with_digest_from(&user("newcomer"), DIGEST, from, now)
                .is_ok()
        );
    }

    #[test]
    fn an_account_says_its_ban_while_it_holds() {
        let store = SessionStore::new();
        let id = store.sign_in("cheater", b"pw").unwrap();
        assert_eq!(store.account_ban(id), None);
        store.ban_account(id, forever());
        assert_eq!(store.account_ban(id), Some(forever()));
        store.ban_account(
            id,
            Ban {
                until: Some(1),
                reason: String::new(),
                told: None,
            },
        );
        assert_eq!(store.account_ban(id), None);
        assert_eq!(store.account_ban(0xBAD), None);
    }

    #[test]
    fn closed_registrations_refuse_new_names_only() {
        let store = SessionStore::new();
        let id = store.sign_in("old_hand", b"pw").unwrap();
        store.set_registrations_open(false);
        assert_eq!(
            store.sign_in("newcomer", b"pw"),
            Err(SignInError::RegistrationsClosed)
        );
        assert_eq!(store.account_id_by_name("newcomer"), None);
        assert_eq!(store.sign_in("old_hand", b"pw"), Ok(id));
        assert_eq!(
            store.sign_in("old_hand", b"wrong"),
            Err(SignInError::WrongPassword)
        );
        store.set_registrations_open(true);
        assert!(store.sign_in("newcomer", b"pw").is_ok());
    }

    #[test]
    fn the_admin_makes_an_account_whose_first_sign_in_sets_the_password() {
        let store = SessionStore::new();
        store.set_registrations_open(false);
        let made = store.create_account(&user(" Given@Mail.example "), None).unwrap();
        assert_eq!(made.login, "given@mail.example");
        assert_eq!(made.name, "Given");
        assert!(matches!(made.written, ResetWrite::Written));
        assert!(made.until >= unix_now() + UNCLAIMED_LIMIT.as_secs() - 5);
        assert_eq!(
            store.account(made.id).unwrap().locked().password,
            Password::Unclaimed { until: made.until }
        );
        assert_eq!(
            store.unclaimed_accounts(),
            [(made.id, made.login.clone(), made.name.clone(), made.until)]
        );
        // Sign-ups closed: only a new name is refused.
        assert_eq!(
            store.sign_in("other", b"pw"),
            Err(SignInError::RegistrationsClosed)
        );
        // The first sign-in sets the password; the next must give it.
        let from: IpAddr = "203.0.113.4".parse().unwrap();
        let signed_in = store
            .sign_in_from(&user("GIVEN@mail.example"), b"chosen", from, Instant::now())
            .unwrap();
        assert_eq!(signed_in.account_id(), made.id);
        assert!(store.create_signed_in_session(signed_in, 0).is_some());
        assert!(
            store.account(made.id).unwrap().locked().password.hash().is_some()
        );
        assert!(store.unclaimed_accounts().is_empty());
        assert_eq!(
            store.sign_in("given@mail.example", b"guess"),
            Err(SignInError::WrongPassword)
        );
        assert_eq!(store.sign_in("given@mail.example", b"chosen"), Ok(made.id));
    }

    #[test]
    fn an_unclaimed_account_expires_after_its_limit() {
        let store = SessionStore::new();
        let limit = UNCLAIMED_LIMIT.as_secs();
        // Made a minute short of the limit ago: still open.
        let open = store
            .create_account_at(&user("early"), None, unix_now() - limit + 60)
            .unwrap();
        assert_eq!(store.sign_in("early", b"pw"), Ok(open.id));
        // Made the limit ago: nobody signs in, with any password, and it
        // stays unclaimed, a wrong password not counted.
        let late = store
            .create_account_at(&user("late"), None, unix_now() - limit)
            .unwrap();
        for _ in 0..=MAX_FAILED_SIGN_INS {
            assert_eq!(store.sign_in("late", b"pw"), Err(SignInError::Expired));
        }
        assert_eq!(
            store.account(late.id).unwrap().locked().password,
            Password::Unclaimed { until: late.until }
        );
        assert_eq!(store.unclaimed_accounts().len(), 1);
    }

    #[test]
    fn the_admin_is_refused_a_taken_user_or_shown_name() {
        let store = SessionStore::new();
        let id = store.sign_in("Taken", b"pw").unwrap();
        assert_eq!(
            store.create_account(&user("TAKEN"), None).unwrap_err(),
            CreateAccountError::UserNameTaken
        );
        // A shown name of another account, or like it, is refused; without
        // one the account gets a name of its own, as a registration does.
        let taken = Nickname::parse("taken").unwrap();
        assert_eq!(
            store.create_account(&user("fresh"), Some(&taken)).unwrap_err(),
            CreateAccountError::NameTaken
        );
        let given = Nickname::parse("Newcomer").unwrap();
        let named = store.create_account(&user("fresh"), Some(&given)).unwrap();
        assert_eq!(named.name, "Newcomer");
        let unnamed = store.create_account(&user("taken@elsewhere"), None).unwrap();
        assert_ne!(unnamed.name.to_lowercase(), "taken");
        assert_eq!(store.account_id_by_name("taken"), Some(id));
    }

    #[test]
    fn maintenance_counts_minutes_up_and_ends_at_zero() {
        let store = SessionStore::new();
        assert_eq!(store.minutes_to_maintenance(), None);
        store.set_maintenance(Some(unix_now() + 61));
        assert_eq!(store.minutes_to_maintenance(), Some(2));
        store.set_maintenance(Some(unix_now() + 3600));
        assert_eq!(store.minutes_to_maintenance(), Some(60));
        store.set_maintenance(Some(unix_now().saturating_sub(5)));
        assert_eq!(store.minutes_to_maintenance(), Some(0));
        store.set_maintenance(None);
        assert_eq!(store.minutes_to_maintenance(), None);
    }

    #[test]
    fn an_address_registers_so_many_accounts_a_day() {
        let store = SessionStore::new();
        let now = Instant::now();
        let spammer = ip(203, 0, 113, 5);
        for n in 0..limits::DEFAULT_REGISTRATIONS {
            assert!(
                store
                    .sign_in_from(&user(&format!("bot{n}")), b"pw", spammer, now)
                    .is_ok()
            );
        }
        assert_eq!(
            store.sign_in_from(&user("bot_more"), b"pw", spammer, now),
            Err(SignInError::RegistrationLimit)
        );
        assert_eq!(store.account_id_by_name("bot_more"), None);
        // Its accounts still sign in; others still register.
        assert!(store.sign_in_from(&user("bot0"), b"pw", spammer, now).is_ok());
        assert!(
            store
                .sign_in_from(&user("friend"), b"pw", ip(203, 0, 113, 6), now)
                .is_ok()
        );
        assert!(
            store
                .sign_in_from(&user("local"), b"pw", ip(127, 0, 0, 1), now)
                .is_ok()
        );
    }

    #[test]
    fn a_guesser_locks_out_only_itself_and_an_address_asks_so_often() {
        let store = SessionStore::new();
        let now = Instant::now();
        let owner = ip(198, 51, 100, 7);
        let guesser = ip(203, 0, 113, 9);
        let id = store.sign_in_from(&user("victim"), b"right", owner, now).unwrap();
        for _ in 0..MAX_FAILED_SIGN_INS {
            assert_eq!(
                store.sign_in_from(&user("victim"), b"guess", guesser, now),
                Err(SignInError::WrongPassword)
            );
        }
        assert_eq!(
            store.sign_in_from(&user("victim"), b"right", guesser, now),
            Err(SignInError::TooManyAttempts)
        );
        assert_eq!(store.sign_in_from(&user("victim"), b"right", owner, now), Ok(id));
        // However many names it tries, an address gets so many checks.
        let mut refused = 0;
        for n in 0..limits::DEFAULT_ATTEMPTS + 5 {
            if store.sign_in_from(&user(&format!("victim{n}")), b"x", ip(192, 0, 2, 1), now)
                == Err(SignInError::TooManyFromAddress)
            {
                refused += 1;
            }
        }
        assert_eq!(refused, 5);
    }

    #[test]
    fn a_ban_shuts_the_connections_of_the_account() {
        use std::io::Read;
        use std::net::TcpListener;
        let store = SessionStore::new();
        let id = store.sign_in("kicked", b"pw").unwrap();
        let session = store.create_session(id);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let hold = store.hold(session).unwrap();
        hold.attach(&server);
        store.ban_account(id, forever());
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        // The server's end was shut: the client reads the end of the stream.
        assert_eq!(client.read(&mut [0; 8]).unwrap(), 0);
        drop(hold);
    }

    #[test]
    fn an_address_ban_covers_its_range_and_kicks_who_signed_in_from_it() {
        let store = SessionStore::new();
        let id = store.sign_in("from_home", b"pw").unwrap();
        store.signed_in_from(id, ip(10, 1, 2, 3));
        let session = store.create_session(id);
        let other = store.sign_in("elsewhere", b"pw").unwrap();
        store.signed_in_from(other, ip(10, 2, 0, 1));
        let other_session = store.create_session(other);
        let net = Net::parse("10.1.0.0/16").unwrap();
        assert_eq!(store.ban_net(net, forever()), 1);
        assert!(store.has_ended(session) && !store.has_ended(other_session));
        assert!(store.ip_ban(ip(10, 1, 200, 7)).is_some());
        assert!(store.ip_ban(ip(10, 2, 0, 1)).is_none());
        // The account itself is not banned: from elsewhere it signs in.
        assert_eq!(store.sign_in("from_home", b"pw"), Ok(id));
        assert!(!store.unban_net(Net::parse("10.1.2.3").unwrap()));
        assert!(store.unban_net(net));
        assert!(store.ip_ban(ip(10, 1, 2, 3)).is_none());
    }

    #[test]
    fn the_admin_finds_the_accounts_of_a_user_name_or_a_shown_name() {
        let store = SessionStore::new();
        let a = store.sign_in("Alpha@one.test", b"pw").unwrap();
        // Its shown name is its own (`alpha_2`): `alpha` stays one account's.
        store.sign_in("alpha@two.test", b"pw").unwrap();
        let b = store.sign_in("bravo@x.test", b"pw").unwrap();
        assert_eq!(store.accounts_named("ALPHA@one.test"), [a]);
        assert_eq!(store.accounts_named("Bravo"), [b]);
        assert_eq!(store.accounts_named("alpha"), [a]);
        assert!(store.accounts_named("nobody").is_empty());
    }

    #[test]
    fn a_name_shows_only_the_part_of_an_email_before_the_at() {
        let store = SessionStore::new();
        let name = |login: &str| {
            let id = store.get_or_create_account(ip(127, 0, 0, 1), login);
            let session = store.create_session(id);
            let account = store.account_for_session(session).unwrap();
            let name = account.locked().name.clone();
            (id, name)
        };
        assert_eq!(name("stepan@example.com").1, "stepan");
        assert_eq!(name("dummy0").1, "dummy0");
        let (id, fallback) = name("@example.com");
        assert_eq!(fallback, format!("player_{id:08x}"));
    }

    #[test]
    fn a_lock_poisoned_by_a_panic_still_opens() {
        let shared = Arc::new(Mutex::new(1));
        let holder = shared.clone();
        let _ = std::thread::spawn(move || {
            let _guard = holder.lock().unwrap();
            panic!("a server thread fails while holding the lock");
        })
        .join();
        assert!(shared.lock().is_err());
        assert_eq!(*shared.locked(), 1);
    }

    /// Queue a session alone and let its match form at once.
    fn seat(store: &SessionStore, session_id: u32) {
        let account_id = store.any_account_id(session_id).unwrap_or(session_id);
        let player = Player {
            session_id,
            account_id,
            profile_id: 1,
        };
        // A match needs a second player.
        let other = Player {
            session_id: session_id + 0x4000_0000,
            account_id: account_id + 0x4000_0000,
            profile_id: 1,
        };
        store
            .matchmaking()
            .queue(&[player, other], false, Instant::now());
        store.matchmaking().poll(session_id, later(3600));
    }

    #[test]
    fn match_results_wait_for_the_lobby_by_account() {
        let store = SessionStore::new();
        let id = store.get_or_create_account(ip(127, 0, 0, 1), "fighter");
        let session = store.create_session(id);
        let result = MatchResult {
            kills: 2,
            finished: true,
            ..MatchResult::default()
        };
        store.record_match_result(session, result.clone());
        store.record_match_result(0xFFFF_FFFF, result.clone());

        // Another sign-in of the same account gets them.
        let later = store.create_session(id);
        assert_eq!(store.take_match_results(later), [result]);
        assert!(store.take_match_results(session).is_empty());
    }

    fn signed_in(store: &SessionStore, email: &str) -> u32 {
        let account_id = store.get_or_create_account(ip(127, 0, 0, 1), email);
        store.create_session(account_id)
    }

    fn later(seconds: u64) -> Instant {
        Instant::now() + Duration::from_secs(seconds)
    }

    #[test]
    fn accounts_are_found_by_part_of_their_name() {
        let store = SessionStore::new();
        let ivan = store.get_or_create_account(ip(127, 0, 0, 1), "Ivanov@mail");
        let petr = store.get_or_create_account(ip(127, 0, 0, 1), "petrovich");
        let ivo = store.get_or_create_account(ip(127, 0, 0, 2), "ivo");
        assert_eq!(
            store.find_accounts(b"IV", 0, 10),
            [(ivan, "Ivanov".to_string()), (ivo, "ivo".to_string()),]
        );
        assert_eq!(
            store.find_accounts(b"iv", ivo, 1),
            [(ivan, "Ivanov".to_string())]
        );
        assert!(store.find_accounts(b"", 0, 10).is_empty());
        assert!(store.account(petr).is_some());
        assert!(store.account(0xBAD).is_none());
    }

    #[test]
    fn an_ended_session_is_refused_and_forgotten() {
        let store = SessionStore::new();
        let session = signed_in(&store, "leaver");
        assert!(store.touch(session));
        assert!(store.end_session(session, SessionEnd::SignedOut));
        assert!(!store.end_session(session, SessionEnd::SignedOut));
        assert!(!store.touch(session));
        assert!(store.hold(session).is_none());
        assert!(store.account_for_session(session).is_none());
        assert_eq!(store.session_count(), 0);
        assert!(!store.touch(0xFFFF_FFFF));
    }

    #[test]
    fn a_session_ends_after_the_idle_limit_and_not_before() {
        let store = SessionStore::new();
        let idle = signed_in(&store, "idle");
        let pinging = signed_in(&store, "pinging");
        assert!(
            store
                .end_idle_sessions(later(599), SESSION_IDLE_LIMIT)
                .is_empty()
        );

        // A ping counts from when it came.
        let limit = Duration::from_millis(50);
        std::thread::sleep(limit * 2);
        assert!(store.touch(pinging));
        assert_eq!(store.end_idle_sessions(Instant::now(), limit), [idle]);
        assert!(store.account_for_session(pinging).is_some());
        assert!(store.account_for_session(idle).is_none());
    }

    #[test]
    fn only_connected_players_are_online_each_once() {
        let store = SessionStore::new();
        let lobby = signed_in(&store, "lobby");
        let chat = store.create_session(store.account_for_session(lobby).unwrap().locked().id);
        let gone = signed_in(&store, "gone");
        assert_eq!(store.players_online(), 0);
        let _lobby = store.hold(lobby).unwrap();
        let _chat = store.hold(chat).unwrap();
        let gone_hold = store.hold(gone).unwrap();
        assert_eq!(store.players_online(), 2);
        // A client killed without signing out: its connections close.
        drop(gone_hold);
        assert_eq!(store.players_online(), 1);
        assert_eq!(store.session_count(), 3);
    }

    #[test]
    fn a_held_queued_or_playing_session_never_idles_out() {
        let store = SessionStore::new();
        let held = signed_in(&store, "lobby");
        let playing = signed_in(&store, "playing");
        let queued = signed_in(&store, "queued");
        let hold = store.hold(held).unwrap();
        seat(&store, playing);
        let player = Player {
            session_id: queued,
            account_id: 1,
            profile_id: 1,
        };
        store.matchmaking().queue(&[player], false, Instant::now());
        assert!(
            store
                .end_idle_sessions(later(3600), SESSION_IDLE_LIMIT)
                .is_empty()
        );

        // Its connection's end is its last sighting.
        drop(hold);
        assert!(
            store
                .end_idle_sessions(later(599), SESSION_IDLE_LIMIT)
                .is_empty()
        );
        assert_eq!(
            store.end_idle_sessions(later(601), SESSION_IDLE_LIMIT),
            [held]
        );
    }

    #[test]
    fn a_session_that_ends_in_a_match_still_gets_its_result() {
        let store = SessionStore::new();
        let session = signed_in(&store, "quitter");
        seat(&store, session);
        assert!(store.end_session(session, SessionEnd::SignedOut));
        assert!(store.account_for_session(session).is_none());
        assert!(store.session_account(session).is_some());
        assert_eq!(store.session_count(), 1);

        // The match server records it; the match ends and lets it go.
        store.record_match_result(session, MatchResult::default());
        let (match_id, _) = store.matchmaking().seat(session).unwrap();
        store.end_match(match_id);
        store.seen_in_match(session);
        assert_eq!(store.session_count(), 0);
        let again = signed_in(&store, "quitter");
        assert_eq!(store.take_match_results(again), [MatchResult::default()]);
    }

    #[test]
    fn ending_a_session_takes_it_out_of_the_queue() {
        let store = SessionStore::new();
        let first = signed_in(&store, "first");
        signed_in(&store, "second");
        let player = Player {
            session_id: first,
            account_id: 1,
            profile_id: 1,
        };
        store.matchmaking().queue(&[player], false, Instant::now());
        let _hold = store.hold(first).unwrap();
        assert!(store.end_session(first, SessionEnd::SignedOut));
        assert_eq!(store.matchmaking().poll(first, Instant::now()), None);
        // Still held by its connection, but no new one gets in.
        assert_eq!(store.session_count(), 2);
        assert!(store.hold(first).is_none());
    }

    /// `commander` and `member` make a squad, as the chat and the lobby do.
    fn pair(store: &SessionStore, commander: u32, member: u32) {
        let invite = SquadEvent::InviteAccepted {
            inviter: commander,
            invited: member,
        };
        store.squad(invite).unwrap();
        store.squad(SquadEvent::Add { commander, member }).unwrap();
    }

    /// Two accounts' sessions with a squad of them; the first commands.
    fn squad_of_two(store: &SessionStore) -> ((u32, u32), (u32, u32)) {
        let a = store.get_or_create_account(ip(127, 0, 0, 1), "alpha");
        let b = store.get_or_create_account(ip(127, 0, 0, 1), "bravo");
        let (sa, sb) = (store.create_session(a), store.create_session(b));
        pair(store, a, b);
        ((a, sa), (b, sb))
    }

    fn presence(store: &SessionStore, account_id: u32) -> Presence {
        let squad = store.squads().of(account_id).unwrap();
        [squad.commander, squad.soldier]
            .into_iter()
            .find(|member| member.account_id == account_id)
            .unwrap()
            .presence
    }

    fn player(session_id: u32, account_id: u32) -> Player {
        Player {
            session_id,
            account_id,
            profile_id: 1,
        }
    }

    /// A match of the two, as a squad (1), against a third.
    fn squad_match(store: &SessionStore, (a, sa): (u32, u32), (b, sb): (u32, u32)) -> u32 {
        let squad_of = |account_id: u32| u8::from(account_id == a || account_id == b);
        let pair = [player(sa, a), player(sb, b)];
        let other = [player(0x7000, 0x7000)];
        store
            .matchmaking()
            .seat_sides_in_pool(
                [&pair, &other],
                Instant::now(),
                QueuePool::GrowingRoster,
                &squad_of,
            )
            .unwrap()
    }

    fn after_gone() -> Instant {
        Instant::now() + GONE_AFTER + Duration::from_secs(1)
    }

    /// Its game's word or an operator's takes it out; a session that lapses
    /// or that a new game replaced does not.
    #[test]
    fn a_session_ending_leaves_the_squad_only_by_a_word() {
        for (why, leaves) in [
            (SessionEnd::SignedOut, true),
            (SessionEnd::Kicked, true),
            (SessionEnd::Replaced, false),
            (SessionEnd::Lapsed, false),
        ] {
            let store = SessionStore::new();
            let ((a, sa), (b, _)) = squad_of_two(&store);
            assert!(store.end_session(sa, why));
            assert_eq!(store.squads().of(a).is_none(), leaves, "{why:?}");
            assert_eq!(store.squads().of(b).is_none(), leaves, "{why:?}");
        }
    }

    /// The owner's of 2026-11-29: a game gone outside a match ends its
    /// squad; its mate is alone and free, and its game is told.
    #[test]
    fn a_game_gone_outside_a_match_ends_its_squad_and_leaves_the_queue() {
        let store = SessionStore::new();
        let ((a, sa), (b, sb)) = squad_of_two(&store);
        let players = [player(sa, a), player(sb, b)];
        store.matchmaking().queue(&players, true, Instant::now());
        store.squads().take_to_tell();
        // Bravo plays on; Alpha's game is closed.
        let _b = store.hold(sb).unwrap();
        let soon = Instant::now() + GONE_AFTER / 2;
        assert!(store.drop_gone_players(soon).is_empty());
        assert_eq!(store.drop_gone_players(after_gone()), [sa]);
        assert_eq!(store.squads().of(b), None);
        // Both games are told; the pair is out of the queue.
        assert_eq!(store.squads().take_to_tell(), HashSet::from([a, b]));
        assert_eq!(store.matchmaking().poll(sb, after_gone()), None);
        // Once.
        assert!(store.drop_gone_players(after_gone()).is_empty());
        // Back, it is in no squad.
        let _a = store.hold(sa).unwrap();
        assert_eq!(store.squads().of(a), None);
    }

    #[test]
    fn a_game_gone_from_its_match_leaves_its_squad_when_the_match_ends() {
        let store = SessionStore::new();
        let ((a, sa), (b, sb)) = squad_of_two(&store);
        let _bravo = store.hold(sb).unwrap();
        let match_id = squad_match(&store, (a, sa), (b, sb));
        assert_eq!(store.drop_gone_players(after_gone()), [sa]);
        assert_eq!(presence(&store, a), Presence::SeatHeld { match_id });
        store.squads().take_to_tell();
        store.end_match(match_id);
        assert_eq!(store.squads().of(b), None);
        assert_eq!(store.squads().take_to_tell(), HashSet::from([a, b]));
    }

    #[test]
    fn a_game_back_in_its_match_keeps_its_squad_after_it() {
        let store = SessionStore::new();
        let ((a, sa), (b, sb)) = squad_of_two(&store);
        let _bravo = store.hold(sb).unwrap();
        let match_id = squad_match(&store, (a, sa), (b, sb));
        store.drop_gone_players(after_gone());
        // Its game started anew, back in its seat.
        let sa2 = store.create_session(a);
        assert_eq!(presence(&store, a), Presence::Here);
        assert!(store.matchmaking().back_to_seat(player(sa2, a)));
        store.end_match(match_id);
        assert_eq!(store.squads().of(b).unwrap().members(), [a, b]);
    }

    /// The owner's of 2026-11-29: Alpha and Bravo play a match as a squad;
    /// Alpha's game drops, its new game leaves the squad, makes one with
    /// Charlie and goes back into the match.
    #[test]
    fn a_game_that_drops_makes_another_squad_and_goes_back_into_its_match() {
        let store = SessionStore::new();
        let ((a, sa), (b, sb)) = squad_of_two(&store);
        let c = store.get_or_create_account(ip(127, 0, 0, 1), "charlie");
        let sc = store.create_session(c);
        let (_bravo, _charlie) = (store.hold(sb).unwrap(), store.hold(sc).unwrap());
        let match_id = squad_match(&store, (a, sa), (b, sb));
        let squad_in_match = |account_id: u32| {
            let seats = store.matchmaking().formed_match(match_id).unwrap().seats;
            let seat = seats
                .iter()
                .rev()
                .find(|seat| seat.player.account_id == account_id);
            seat.unwrap().squad
        };
        assert_eq!(store.drop_gone_players(after_gone()), [sa]);
        assert_eq!(presence(&store, a), Presence::SeatHeld { match_id });
        // Its new game: back, in the squad still.
        let sa2 = store.create_session(a);
        let _alpha = store.hold(sa2).unwrap();
        assert_eq!(presence(&store, a), Presence::Here);
        store.squads().take_to_tell();
        // It leaves: the squad ends, for both games.
        store.squad(SquadEvent::Leave { account_id: a }).unwrap();
        assert_eq!(store.squads().of(b), None);
        assert_eq!(store.squads().take_to_tell(), HashSet::from([a, b]));
        pair(&store, a, c);
        assert_eq!(store.squads().take_to_tell(), HashSet::from([a, c]));
        // Back in its seat, in the squad the match gave it: Bravo's.
        assert!(store.matchmaking().back_to_seat(player(sa2, a)));
        assert_eq!(squad_in_match(a), squad_in_match(b));
        // Charlie, coming in beside it, has a squad of its own: Alpha's is
        // Bravo's too.
        let late = [(player(sc, c), 0)];
        assert!(
            store
                .matchmaking()
                .append_players(match_id, &late, Some(a), |_, _| true)
        );
        assert_ne!(squad_in_match(c), squad_in_match(a));
        assert_ne!(squad_in_match(c), 0);
        // The match ends: Alpha and Charlie are the squad, Bravo alone.
        store.end_match(match_id);
        assert_eq!(store.squads().of(c).unwrap().members(), [a, c]);
        assert_eq!(store.squads().of(b), None);
    }

    /// The owner's of 2026-11-29: leaving the match by its own word ends
    /// the squad; back in, it is a new place, in no squad or its new one.
    #[test]
    fn leaving_the_match_by_its_word_ends_the_squad() {
        let store = SessionStore::new();
        let ((a, sa), (b, sb)) = squad_of_two(&store);
        let c = store.get_or_create_account(ip(127, 0, 0, 1), "charlie");
        store.create_session(c);
        let match_id = squad_match(&store, (a, sa), (b, sb));
        let squad_in_match = |account_id: u32| {
            let seats = store.matchmaking().formed_match(match_id).unwrap().seats;
            let seat = seats
                .iter()
                .rev()
                .find(|seat| seat.player.account_id == account_id);
            seat.unwrap().squad
        };
        store.squads().take_to_tell();
        assert_eq!(store.leave_match(a), Some(match_id));
        assert_eq!(store.squads().of(b), None);
        assert_eq!(store.squads().take_to_tell(), HashSet::from([a, b]));
        // Back in alone, in no squad: none in the match.
        let late = [(player(sa, a), 0)];
        let mate = store.squads().mate_of(a);
        assert!(
            store
                .matchmaking()
                .append_players(match_id, &late, mate, |_, _| true)
        );
        assert_eq!(squad_in_match(a), 0);
        // Out again, in a squad with Charlie now: one of its own.
        assert_eq!(store.leave_match(a), Some(match_id));
        pair(&store, a, c);
        let mate = store.squads().mate_of(a);
        assert!(
            store
                .matchmaking()
                .append_players(match_id, &late, mate, |_, _| true)
        );
        assert_ne!(squad_in_match(a), 0);
        assert_ne!(squad_in_match(a), squad_in_match(b));
    }

    #[test]
    fn a_game_that_is_there_keeps_its_squad() {
        let store = SessionStore::new();
        let ((a, sa), (_, sb)) = squad_of_two(&store);
        // A lobby or chat connection, or a presence ping, says it is there.
        let _hold = store.hold(sa).unwrap();
        std::thread::sleep(Duration::from_millis(10));
        assert!(store.touch(sb));
        let later = Instant::now() + GONE_AFTER - Duration::from_secs(1);
        assert!(store.drop_gone_players(later).is_empty());
        assert_eq!(presence(&store, a), Presence::Here);
    }

    /// Live 2026-11-28: a game started anew in its match came back with no
    /// squad, and the next match put the two on two teams.
    #[test]
    fn a_game_started_anew_keeps_its_squad() {
        let store = SessionStore::new();
        let ((a, sa), (b, sb)) = squad_of_two(&store);
        let _bravo = store.hold(sb).unwrap();
        // Alpha's game closed without a word; it signs in again, and the
        // lobby signs the old one out (or finds it gone).
        let sa2 = store.create_session(a);
        let _hold = store.hold(sa2).unwrap();
        assert!(store.end_session(sa, SessionEnd::Replaced));
        assert!(store.drop_gone_players(after_gone()).is_empty());
        assert_eq!(store.squads().of(a).unwrap().members(), [a, b]);
        assert_eq!(presence(&store, a), Presence::Here);
    }

    #[test]
    fn being_seen_in_a_match_counts_as_a_sighting() {
        let store = SessionStore::new();
        let session = signed_in(&store, "back");
        std::thread::sleep(Duration::from_millis(20));
        let before_leaving = Instant::now();
        store.seen_in_match(session);
        let idle = Duration::from_millis(10);
        assert!(
            store
                .end_idle_sessions(before_leaving + idle, idle)
                .is_empty()
        );
    }
}

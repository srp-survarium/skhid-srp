//! Offline mode's sync (`docs/notes/offline-mode.md`): an offline server
//! (`srp_offline`) sends the real login server what its bot matches paid an
//! account, and gets the account back as it now is.
//!
//! ```text
//! offline -> real   REQUEST, VERSION, then the sign-in cipher's hellos
//!                   (sealed.rs; the real server's key)
//! sealed, offline   user name (u8 length), digest (40 bytes), its clock now (u64
//!                   Unix seconds), records (u16 count, then each: u8 length,
//!                   `offline::BotMatch` record, on that clock)
//! sealed, real      ANSWERED, verdicts (u16 count, a byte each:
//!                   `offline::Verdict::code`), the account's copy (u32
//!                   length, `offline::account_copy`); or one byte of
//!                   [`Refused`]; then the real server closes
//! ```
//!
//! The real server signs the name in as a sign-in would (a name no account
//! has is registered when sign-ups are open; an account with no password is
//! refused: the game's own sign-in claims it), reads the records on its own
//! clock (each shifted by how far the two clocks are apart), takes what passes its checks
//! (`session::v026g::offline::take`) and makes no session. An offline
//! server signs a game in through it first ([`Real::sign_in`]).

use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use session::v026g::offline::{self, BotMatch, Digest, Journal, Refusal, UnixTime, Verdict};
use session::v026g::{GameAccounts, known, names, quests, rewards};
use session::{LockExt, SessionStore, SignInError, SignedIn, UserName};
use survarium::v026g::drops::Rng;
use udp_transport::relay::Peer;

use super::sealed::{self, Sealed, ServerKey, ServerPublicKey};
use super::timed::Timed;

/// The request's first byte, where a game's sign-in has 1 and a route check
/// `udp_transport::relay::PROBE_PREFIX`'s.
pub const REQUEST: u8 = 0x10;
/// The request's second: its format's.
pub const VERSION: u8 = 1;
/// The most records one request carries; more wait for the next.
pub const MOST_RECORDS: usize = 500;

/// The answer's first byte when the name was signed in.
const ANSWERED: u8 = 0;

/// Why the real server signed nobody in: the answer's only byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The digest is not the account's (or the account was not claimed in
    /// time): an offline server refuses the sign-in.
    Password = 1,
    /// A name no account has, and sign-ups are closed: the records wait.
    SignUpsClosed = 2,
    /// The account or the address is banned.
    Banned = 3,
    /// Too many sign-ins from the address, or wrong passwords in a row.
    TooMany = 4,
}

impl Refused {
    fn of(error: SignInError) -> Self {
        match error {
            SignInError::WrongPassword | SignInError::Expired => Self::Password,
            SignInError::RegistrationsClosed => Self::SignUpsClosed,
            SignInError::Banned => Self::Banned,
            SignInError::TooManyAttempts
            | SignInError::TooManyFromAddress
            | SignInError::RegistrationLimit => Self::TooMany,
        }
    }

    fn of_code(code: u8) -> Option<Self> {
        [
            Self::Password,
            Self::SignUpsClosed,
            Self::Banned,
            Self::TooMany,
        ]
        .into_iter()
        .find(|refused| *refused as u8 == code)
    }
}

/// What the real server answered a signed-in name.
#[derive(Debug)]
pub struct Synced {
    /// One a record sent, in their order.
    pub verdicts: Vec<Verdict>,
    /// The account as it now is (`offline::read_account_copy`).
    pub copy: Vec<u8>,
}

#[derive(Debug)]
pub enum SyncError {
    /// No connection to the real server.
    Unreachable(io::Error),
    /// It refused the sign-in.
    Refused(Refused),
    /// The connection or the answer broke off, or no answer this code reads.
    Broken(String),
}

impl std::fmt::Display for SyncError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(error) => {
                write!(formatter, "the real server cannot be reached: {error}")
            }
            Self::Refused(refused) => write!(
                formatter,
                "the real server refused the sign-in: {refused:?}"
            ),
            Self::Broken(why) => write!(formatter, "the sync broke off: {why}"),
        }
    }
}

/// How long the offline server waits for a connection to the real server.
const CONNECT_TIME: Duration = Duration::from_secs(5);
/// And for each read and write after it.
const ANSWER_TIME: Duration = Duration::from_secs(30);

/// The offline server's side: sends `records` (at most [`MOST_RECORDS`],
/// each a `BotMatch::record`) for `user_name` and `digest` to the real
/// server at `real` (`host:port`), whose key is `key`.
pub fn sync(
    real: &str,
    key: ServerPublicKey,
    user_name: &UserName,
    digest: &Digest,
    now: UnixTime,
    records: &[&[u8]],
) -> Result<Synced, SyncError> {
    let broken = |why: String| SyncError::Broken(why);
    let mut stream = connect(real).map_err(SyncError::Unreachable)?;
    let count = u16::try_from(records.len())
        .ok()
        .filter(|&count| usize::from(count) <= MOST_RECORDS)
        .ok_or_else(|| broken(format!("{} records: {MOST_RECORDS} at most", records.len())))?;
    let name = user_name.as_str().as_bytes();
    let mut request = Vec::with_capacity(1 + name.len() + 40 + 2 + records.len() * 48);
    request
        .push(u8::try_from(name.len()).map_err(|_| broken("a user name over 255 bytes".into()))?);
    request.extend(name);
    request.extend(digest.as_bytes());
    request.extend(now.0.to_le_bytes());
    request.extend(count.to_le_bytes());
    for record in records {
        request.push(
            u8::try_from(record.len()).map_err(|_| broken("a record over 255 bytes".into()))?,
        );
        request.extend(*record);
    }
    stream
        .write_all(&[REQUEST, VERSION])
        .map_err(|error| broken(error.to_string()))?;
    let answer = sealed::ask(stream, key, &request).map_err(|error| broken(error.to_string()))?;
    read_answer(&answer, records.len()).map_err(|refusal| match refusal {
        Answer::Refused(refused) => SyncError::Refused(refused),
        Answer::Unreadable(why) => broken(why),
    })
}

fn connect(real: &str) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, format!("no address for {real}"));
    for address in real.to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, CONNECT_TIME) {
            Ok(stream) => {
                stream.set_read_timeout(Some(ANSWER_TIME))?;
                stream.set_write_timeout(Some(ANSWER_TIME))?;
                return Ok(stream);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

enum Answer {
    Refused(Refused),
    Unreadable(String),
}

fn read_answer(answer: &[u8], sent: usize) -> Result<Synced, Answer> {
    let unreadable =
        |why: &str| Answer::Unreadable(format!("an answer this server cannot read: {why}"));
    let (&first, rest) = answer.split_first().ok_or_else(|| unreadable("none"))?;
    if first != ANSWERED {
        return Err(
            Refused::of_code(first).map_or_else(|| unreadable("its first byte"), Answer::Refused)
        );
    }
    let (count, rest) = rest.split_at_checked(2).ok_or_else(|| unreadable("cut"))?;
    let count = usize::from(u16::from_le_bytes([count[0], count[1]]));
    if count != sent {
        return Err(unreadable("not a verdict a record"));
    }
    let (codes, rest) = rest
        .split_at_checked(count)
        .ok_or_else(|| unreadable("cut"))?;
    let verdicts = codes
        .iter()
        .map(|&code| Verdict::of_code(code).ok_or_else(|| unreadable("a verdict")))
        .collect::<Result<_, _>>()?;
    let (length, copy) = rest.split_at_checked(4).ok_or_else(|| unreadable("cut"))?;
    let length = u32::from_le_bytes([length[0], length[1], length[2], length[3]]);
    if usize::try_from(length).ok() != Some(copy.len()) {
        return Err(unreadable("the copy's length"));
    }
    Ok(Synced {
        verdicts,
        copy: copy.to_vec(),
    })
}

/// A request read: who signs in and what its matches paid, on the real server's clock.
struct Request {
    user_name: UserName,
    digest: Digest,
    records: Vec<Result<BotMatch, Refusal>>,
}

/// The request, its records shifted from the offline server's clock to `now`, the real server's.
fn read_request(sealed: &mut impl Read, now: UnixTime) -> io::Result<Request> {
    let invalid = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_owned());
    let mut byte = [0];
    sealed.read_exact(&mut byte)?;
    let mut name = vec![0; usize::from(byte[0])];
    sealed.read_exact(&mut name)?;
    let user_name = UserName::parse(&name).map_err(|_| invalid("a user name no account has"))?;
    let mut digest = [0; 40];
    sealed.read_exact(&mut digest)?;
    let digest = Digest::parse(&digest).ok_or_else(|| invalid("no digest"))?;
    let mut offline_now = [0; 8];
    sealed.read_exact(&mut offline_now)?;
    let shift = i64::try_from(now.0)
        .ok()
        .zip(i64::try_from(u64::from_le_bytes(offline_now)).ok())
        .map(|(real, offline)| real - offline)
        .ok_or_else(|| invalid("a clock past i64"))?;
    let mut count = [0; 2];
    sealed.read_exact(&mut count)?;
    let count = usize::from(u16::from_le_bytes(count));
    if count > MOST_RECORDS {
        return Err(invalid("too many records"));
    }
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        sealed.read_exact(&mut byte)?;
        let mut record = vec![0; usize::from(byte[0])];
        sealed.read_exact(&mut record)?;
        records.push(BotMatch::parse(&record).map(|played| played.shifted(shift)));
    }
    Ok(Request {
        user_name,
        digest,
        records,
    })
}

/// The real server's side, after the request's first byte.
pub(crate) fn handle(
    store: &SessionStore,
    accounts: &GameAccounts,
    key: &ServerKey,
    peer: Peer,
    mut stream: Timed,
) {
    let mut version = [0];
    if let Err(error) = stream.read_exact(&mut version) {
        log::info!("Offline sync from {peer}: closed before its version: {error}");
        return;
    }
    if version[0] != VERSION {
        log::warn!(
            "Offline sync from {peer}: version {}, not {VERSION}; dropped",
            version[0]
        );
        return;
    }
    stream.heard();
    let mut sealed = match Sealed::accept(key, stream) {
        Ok(sealed) => sealed,
        Err(error) => {
            log::warn!("Offline sync from {peer}: dropped at the hellos: {error}");
            return;
        }
    };
    let now = UnixTime(quests::now());
    let request = match read_request(&mut sealed, now) {
        Ok(request) => request,
        Err(error) => {
            log::warn!("Offline sync from {peer}: unreadable: {error}");
            return;
        }
    };
    let user_name = &request.user_name;
    let signed_in = match store.ip_ban(peer.ip()) {
        Some(_) => Err(SignInError::Banned),
        None => store.sign_in_to_sync_from(
            user_name,
            request.digest.as_bytes(),
            peer.ip(),
            Instant::now(),
        ),
    };
    let account_id = match signed_in {
        Ok(signed_in) => signed_in.account_id(),
        Err(error) => {
            log::info!("Offline sync of {user_name} from {peer} refused: {error:?}");
            let _ = sealed.write_all(&[Refused::of(error) as u8]);
            return;
        }
    };
    // Its 0.26g account as a first sign-in makes it.
    let (account, _) = store
        .sign_up_026g(accounts, account_id)
        .expect("the account just signed in");
    let terms = rewards::Terms::at(now.0);
    let (verdicts, copy) = {
        let mut account = account.locked();
        let verdicts = offline::take(
            &mut account,
            &request.records,
            &terms,
            &mut Rng::from_time(),
        );
        (verdicts, account.clone())
    };
    accounts.mark_dirty(account_id);
    // Written before it is answered: the cutoff with what it took.
    accounts.flush();
    log::info!(
        "Offline sync of {user_name} (account {account_id:#x}) from {peer}: {}",
        told(&verdicts)
    );
    for (record, verdict) in request.records.iter().zip(&verdicts) {
        if let Verdict::Refused(refusal) = verdict {
            log::info!("Offline sync of {user_name}: refused ({refusal:?}): {record:?}");
        }
    }
    let copy = offline::account_copy(&copy).expect("an account's copy");
    let mut answer = vec![ANSWERED];
    // At most MOST_RECORDS: a u16.
    answer.extend((verdicts.len() as u16).to_le_bytes());
    answer.extend(verdicts.iter().map(|verdict| verdict.code()));
    answer.extend((copy.len() as u32).to_le_bytes());
    answer.extend(copy);
    if let Err(error) = sealed.write_all(&answer) {
        log::warn!("Offline sync of {user_name}: the answer was not sent: {error}");
    }
}

/// `n taken, n before the cutoff, n refused`.
fn told(verdicts: &[Verdict]) -> String {
    let count =
        |kind: fn(&Verdict) -> bool| verdicts.iter().filter(|verdict| kind(verdict)).count();
    format!(
        "{} taken ({} without its drop), {} before the cutoff, {} refused",
        count(|verdict| matches!(verdict, Verdict::Taken | Verdict::TakenWithoutItsDrop)),
        count(|verdict| *verdict == Verdict::TakenWithoutItsDrop),
        count(|verdict| *verdict == Verdict::Before),
        count(|verdict| matches!(verdict, Verdict::Refused(_)))
    )
}

/// As which server the login server signs games in.
pub enum Profile {
    /// The real one: it takes the offline servers' syncs.
    Online,
    /// `srp_offline`.
    Offline(Offline),
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Online => formatter.write_str("Online"),
            Self::Offline(Offline { real: None, .. }) => formatter.write_str("Offline"),
            Self::Offline(Offline {
                real: Some(real), ..
            }) => {
                write!(formatter, "Offline(real server {})", real.address)
            }
        }
    }
}

/// An offline server: its journal of what waits for the real server, and
/// the real server, when it was given one.
pub struct Offline {
    pub journal: Arc<Journal>,
    pub real: Option<Real>,
}

/// The real server an offline server syncs with.
#[derive(Clone, Debug)]
pub struct Real {
    /// `host:port` of its login server.
    pub address: String,
    pub key: ServerPublicKey,
}

impl Offline {
    /// A game signs in offline. With a real server: the account's waiting
    /// records go to it, and its answer replaces the local copy; when it
    /// does not answer, or with none, the local account with that name if
    /// the digest is its, or a new one; when it refuses the digest, the
    /// sign-in is refused.
    pub(crate) fn sign_in(
        &self,
        store: &SessionStore,
        accounts: &GameAccounts,
        user_name: &UserName,
        digest: &[u8],
        ip: IpAddr,
    ) -> Result<SignedIn, SignInError> {
        let digest = Digest::parse(digest).ok_or(SignInError::WrongPassword)?;
        let local =
            || store.sign_in_with_digest_from(user_name, digest.as_bytes(), ip, Instant::now());
        let signed_in = match &self.real {
            None => local()?,
            Some(real) => match real.send(
                &self.journal,
                store.account_id_of(user_name),
                user_name,
                &digest,
            ) {
                Ok(copy) => {
                    let signed_in = vouched(store, user_name, &digest, ip)?;
                    install(store, accounts, signed_in.account_id(), &copy);
                    signed_in
                }
                Err(SyncError::Refused(Refused::Password)) => {
                    log::info!("Offline: the real server refused the password of {user_name}");
                    return Err(SignInError::WrongPassword);
                }
                Err(error) => {
                    log::info!("Offline: {user_name} plays on the local copy: {error}");
                    local()?
                }
            },
        };
        self.journal
            .signed_in(signed_in.account_id(), user_name, &digest)
            .expect("the journal keeps the sign-in");
        Ok(signed_in)
    }
}

/// What sending a journal came to ([`Real::send_journal`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    /// Accounts whose records the real server answered for.
    pub answered: usize,
    /// Accounts it refused, or whose sync broke off: their records wait.
    pub failed: usize,
}

impl Real {
    /// The local account `account_id`'s waiting records (none for an account
    /// not made yet) sent for `user_name` and `digest`; those answered for
    /// leave the journal. Returns the account's copy.
    fn send(
        &self,
        journal: &Journal,
        account_id: Option<u32>,
        user_name: &UserName,
        digest: &Digest,
    ) -> Result<Vec<u8>, SyncError> {
        let waiting = match account_id {
            Some(account_id) => journal.waiting(account_id).expect("the journal is read"),
            None => Vec::new(),
        };
        let waiting = &waiting[..waiting.len().min(MOST_RECORDS)];
        let records: Vec<&[u8]> = waiting
            .iter()
            .map(|waiting| waiting.record.as_slice())
            .collect();
        let synced = sync(
            &self.address,
            self.key,
            user_name,
            digest,
            UnixTime(quests::now()),
            &records,
        )?;
        log::info!(
            "Offline: {user_name} synced with the real server: {}",
            told(&synced.verdicts)
        );
        for (waiting, verdict) in waiting.iter().zip(&synced.verdicts) {
            if let Verdict::Refused(refusal) = verdict {
                log::info!(
                    "Offline: the real server refused a record of {user_name} ({refusal:?}): {:?}",
                    BotMatch::parse(&waiting.record)
                );
            }
        }
        let ids: Vec<_> = waiting.iter().map(|waiting| waiting.id).collect();
        journal
            .answered(&ids)
            .expect("the journal forgets what was answered");
        Ok(synced.copy)
    }

    /// `srp_offline sync`: every account's waiting records sent, account by
    /// account, as each last signed in. Stops at the first account the real
    /// server cannot be reached for (`Err`).
    pub fn send_journal(&self, journal: &Journal) -> Result<Sent, SyncError> {
        let logins = journal.logins().expect("the journal is read");
        let mut sent = Sent::default();
        for login in logins {
            if journal
                .waiting(login.account_id)
                .expect("the journal is read")
                .is_empty()
            {
                continue;
            }
            match self.send(
                journal,
                Some(login.account_id),
                &login.user_name,
                &login.digest,
            ) {
                Ok(_) => sent.answered += 1,
                Err(error @ SyncError::Unreachable(_)) => return Err(error),
                Err(error) => {
                    log::warn!("Offline: the records of {} wait: {error}", login.user_name);
                    sent.failed += 1;
                }
            }
        }
        Ok(sent)
    }
}
/// The local sign-in of a digest the real server took: a local account whose
/// password is another (changed online) takes this one.
fn vouched(
    store: &SessionStore,
    user_name: &UserName,
    digest: &Digest,
    ip: IpAddr,
) -> Result<SignedIn, SignInError> {
    let sign_in =
        || store.sign_in_with_digest_from(user_name, digest.as_bytes(), ip, Instant::now());
    match (sign_in(), store.account_id_of(user_name)) {
        (Err(SignInError::WrongPassword), Some(account_id)) => {
            log::info!(
                "Offline: {user_name}'s password changed on the real server; the local one follows"
            );
            store.reset_password(account_id);
            sign_in()
        }
        (signed_in, _) => signed_in,
    }
}

/// The real server's copy becomes the local account, named as it is there
/// when the name is free here. A copy this server cannot read, or whose
/// items its game data lacks, leaves the local copy as it was.
fn install(store: &SessionStore, accounts: &GameAccounts, account_id: u32, copy: &[u8]) {
    let account = match offline::read_account_copy(copy) {
        Ok(account) => account,
        Err(error) => {
            log::warn!(
                "Offline: the real server's copy of account {account_id:#x} is not read: {error}"
            );
            return;
        }
    };
    let mut lacking = known::Lacking::default();
    lacking.account(account_id, &account);
    if !lacking.is_empty() {
        log::warn!(
            "Offline: the real server's copy of account {account_id:#x} has what this game's data \
             lacks (update the game): {lacking}"
        );
        return;
    }
    let name = account.name.clone();
    accounts.replace(account_id, account);
    let renamed = names::Nickname::parse(&name)
        .map_err(|refusal| format!("{refusal:?}"))
        .and_then(|nickname| {
            store
                .admin_rename_026g(accounts, account_id, &nickname)
                .map_err(|refusal| format!("{refusal:?}"))
        });
    if let Err(why) = renamed {
        log::info!("Offline: account {account_id:#x} keeps its local name ({name}: {why})");
        store.restore_026g_names(accounts);
    }
    accounts.flush();
    log::info!("Offline: account {account_id:#x} is the real server's copy now");
}

//! The login server of the 0.26g client (build 2777, January 2015). What
//! differs from 0.21d's (`srp-021d`; `docs/notes/login_chat.md`
//! §4): the version, the password message (a SHA-1 digest, with the password
//! itself only when it was typed), the answer (the session and the lobby's
//! UDP address, no browser server) and the numbers of the refusals. The
//! client neither pings the login server nor signs out: a session ends when
//! its lobby connection does.

use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Instant;

use ban_reason::{BanEnd, BanReason, BanTold};
use session::client_text::Escaped;
use session::{DirectPaths, SESSION_IDLE_LIMIT, SessionStore, SignInError, UserName};
use vostok::config::{self, ServerConfig};

use super::admission::{AddressPlace, Admission, Admitted, Refusals, Slot};
use super::sealed::{self, Sealed, ServerKey};
use super::timed::{CONNECTION_TIME, Timed};
use udp_transport::relay::{Peer, Relays, Route};
use super::{COLLECT_INTERVAL, GONE_CHECK_INTERVAL, parse_sign_in, read_message, sign_in_length};

/// The stack of a connection's thread (not the default 2 MiB). A sign-in's
/// deepest is its handshake and the password hash under it, a route
/// check's its 16 KiB buffer: this module's tests, which take every path,
/// pass with 32 KiB built for release and 96 KiB unoptimized (not 64).
const HANDLER_STACK: usize = 256 << 10;

/// The version field of a 0.26g sign-in (`sign_in_on_connected` 0x3807D0
/// copies it from 0x9DAE98 into 12 zeroed bytes).
const VERSION: &str = "0.26g0";

/// `network_client::on_connected_to_login` 0x21A6C0 turns each into a login
/// screen status; the names are 0.21d's where the role is the same.
#[repr(u8)]
#[rustfmt::skip]
#[expect(non_camel_case_types)]
#[expect(dead_code)]
#[derive(Clone, Copy)]
enum login_server_message_types_enum {
    servers_connection_info_message_type           = 0x08, // + | signed in: connects to the lobby
    password_request_message_type                  = 0x09, // connection error
    invalid_user_name_or_password_message_type     = 0x0A, // +
    valid_user_name_message_type                   = 0x0B, // + | starts the TLS handshake
    sign_in_attempt_interval_violated_message_type = 0x0C, // +
    // 0x0D..0x11: connection error (0x11 was 0.21d's "user banned").
    ban_reason_bad_language                        = 0x12, // + | "user banned" and the reason
    ban_reason_insult                              = 0x13, // +
    ban_reason_faschism                            = 0x14, // +
    ban_reason_politics                            = 0x15, // +
    ban_reason_flood                               = 0x16, // +
    ban_reason_advertising                         = 0x17, // +
    ban_reason_discuss_admins                      = 0x18, // +
    ban_reason_reallife_treating                   = 0x19, // +
    ban_reason_account_trading                     = 0x1A, // +
    ban_reason_incorrect_info                      = 0x1B, // +
    ban_reason_administrator                       = 0x1C, // +
    ban_reason_nickname                            = 0x1D, // +
    ban_reason_cheating                            = 0x1E, // +
    ban_reason_teamkilling                         = 0x1F, // +
    user_restricted_by_access_level_message_type   = 0x20, // +
    sign_in_user_already_signed_in                 = 0x21, // +
    sign_in_invalid_version                        = 0x22, // +
    sign_in_user_unconfirmed_registration          = 0x23, // +
    sign_in_eula_check_failed                      = 0x24, // shows the EULA window
    sign_in_added_to_online_queue                  = 0x25, // "in online queue"; has a body
    // 0x26..0x2C: the client knows none of them.
    login_server_invalid_message_type              = 0x2D, // the client's own failure code
}

#[repr(u8)]
#[rustfmt::skip]
#[expect(non_camel_case_types)]
#[expect(dead_code)]
enum login_client_message_types_enum {
    sign_in_message_type    = 0x1,
    ping_queue_message_type = 0x3, // online-queue ping (UDP); srp queues nobody
}

/// The password message's kinds (`on_sign_in_handshaked` 0x380160).
#[repr(u8)]
#[rustfmt::skip]
#[expect(non_camel_case_types)]
enum password_message_kind_enum {
    remembered_account = 0x2, // the digest only
    typed_password     = 0x3, // the digest, then the password
}

const SIGN_IN: u8 = login_client_message_types_enum::sign_in_message_type as u8;
const REMEMBERED: u8 = password_message_kind_enum::remembered_account as u8;
const TYPED: u8 = password_message_kind_enum::typed_password as u8;

const CONNECTION_INFO: u8 =
    login_server_message_types_enum::servers_connection_info_message_type as u8;
const VALID_USER_NAME: u8 = login_server_message_types_enum::valid_user_name_message_type as u8;

/// A wrong password, a password message that can't be one, or a user name no
/// account can have: "Invalid user name or password".
const INVALID_USER_NAME_OR_PASSWORD: u8 =
    login_server_message_types_enum::invalid_user_name_or_password_message_type as u8;

/// "Sign-in attempt interval is violated": an address that asked too often,
/// or registered as many accounts as it may for now.
const TOO_MANY_ATTEMPTS: u8 =
    login_server_message_types_enum::sign_in_attempt_interval_violated_message_type as u8;

/// New accounts are not taken: the client's "access level restriction".
const REGISTRATION_CLOSED: u8 =
    login_server_message_types_enum::user_restricted_by_access_level_message_type as u8;

/// Not this server's client, or a Skhid game older than the server takes:
/// the game's "You're using an outdated version of the game.".
const INVALID_VERSION: u8 = login_server_message_types_enum::sign_in_invalid_version as u8;

/// Games older than a patch revision are not let in: srp's
/// `SRP_MIN_PATCH_REVISION`. They
/// are answered before the password, so they get no session and nothing of
/// the lobby, whose sign-in names items an older game may not have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevisionGate {
    /// The least patch revision let in; 0, the default, lets every game in.
    pub min: u8,
    /// The user names never refused: srp's test bots (`SRP_BOT_ACCOUNTS`),
    /// whose sign-in says no revision.
    pub exempt: Vec<String>,
}

impl RevisionGate {
    fn refuses(&self, revision: u8, user_name: &UserName) -> bool {
        revision < self.min
            && !self
                .exempt
                .iter()
                .any(|name| name.eq_ignore_ascii_case(user_name.as_str()))
    }
}

/// A ban with no reason the client has a text for: "Decision of the
/// administration." (stock 0.26g said "Pretending to be administrator of the
/// game"; its text in client-patches/localization/*.tsv is neutral).
const BANNED: u8 = login_server_message_types_enum::ban_reason_administrator as u8;

/// srp's ban reasons (crates/ban-reason), each with the words an admin's
/// reason (`Ban::reason`, free text) is taken for it by. The first row with a
/// word in the reason wins; none: [`BanReason::Administration`].
#[rustfmt::skip]
const BAN_WORDS: &[(BanReason, &[&str])] = &[
    (BanReason::FarmPressure,     &["farm"]),
    (BanReason::Cheating,         &["cheat", "hack", "aimbot", "wallhack", "exploit"]),
    (BanReason::Teamkilling,      &["teamkill", "team kill", "team-kill"]),
    (BanReason::AccountTrading,   &["trading", "account sale", "selling"]),
    (BanReason::Threats,          &["threat", "treating", "real life", "reallife"]),
    (BanReason::FalseInformation, &["incorrect", "false info", "misinform"]),
    (BanReason::Racism,           &["racism", "fascism", "faschism", "nazi"]),
    (BanReason::Politics,         &["politic"]),
    (BanReason::Advertising,      &["advert"]),
    (BanReason::Flood,            &["flood", "spam"]),
    (BanReason::Nickname,         &["nickname", "nick name", "user name", "username"]),
    (BanReason::Insults,          &["insult", "abus", "harass"]),
    (BanReason::BadLanguage,      &["language", "swear", "profan", "obscen"]),
];

/// The reason a ban made before the admin chose one tells its player: the
/// first whose word its note has.
fn ban_reason(reason: &str) -> BanReason {
    let reason = reason.to_lowercase();
    BAN_WORDS
        .iter()
        .find(|(_, words)| words.iter().any(|word| reason.contains(word)))
        .map_or(BanReason::Administration, |(told, _)| *told)
}

/// What a banned player is told: the reason the admin chose, or for a ban
/// from before the choice, the one its note's words name.
fn told(ban: &session::Ban) -> BanReason {
    ban.told.unwrap_or_else(|| ban_reason(&ban.reason))
}

/// The game's own reason closest to srp's: what a game without patch 116
/// shows.
fn ban_code(reason: BanReason) -> u8 {
    use login_server_message_types_enum as code;
    (match reason {
        BanReason::Administration | BanReason::FarmPressure => code::ban_reason_administrator,
        BanReason::Cheating => code::ban_reason_cheating,
        BanReason::Teamkilling => code::ban_reason_teamkilling,
        BanReason::Insults => code::ban_reason_insult,
        BanReason::BadLanguage => code::ban_reason_bad_language,
        BanReason::Flood => code::ban_reason_flood,
        BanReason::Advertising => code::ban_reason_advertising,
        BanReason::AccountTrading => code::ban_reason_account_trading,
        BanReason::Threats => code::ban_reason_reallife_treating,
        BanReason::Nickname => code::ban_reason_nickname,
        BanReason::Racism => code::ban_reason_faschism,
        BanReason::Politics => code::ban_reason_politics,
        BanReason::FalseInformation => code::ban_reason_incorrect_info,
    }) as u8
}

/// Where a signed-in client is sent: the lobby, which 0.26g reaches over UDP
/// at the address in the answer itself (there is no browser server).
#[derive(Clone, Copy)]
struct Lobby {
    login: &'static ServerConfig,
    lobby: &'static ServerConfig,
    /// The lobby's public host as an address: the answer has no room for a
    /// name. Looked up once, at start.
    public_ip: Ipv4Addr,
}

impl Lobby {
    /// Fails when the lobby's public host is neither an IPv4 address nor a
    /// name with one: no client could be told where the lobby is.
    fn new(login: &'static ServerConfig, lobby: &'static ServerConfig) -> io::Result<Self> {
        let public_ip = resolve_ipv4(&lobby.public_host, lobby.port).ok_or_else(|| {
            io::Error::other(format!(
                "the lobby's public host `{}` (SRP_LOBBY_PUBLIC_HOST or SRP_PUBLIC_HOST) is not \
                 an IPv4 address and no IPv4 address was found for it; the 0.26g client is told \
                 the lobby's address as 4 bytes",
                lobby.public_host
            ))
        })?;
        Ok(Self {
            login,
            lobby,
            public_ip,
        })
    }

    fn address_for_origin(&self, origin: Peer, reached: Option<IpAddr>) -> (Ipv4Addr, u16) {
        match origin.route() {
            Route::Direct => self.address_for(origin.ip(), reached),
            Route::Relay(relay) => (relay.public(), self.lobby.port),
        }
    }

    /// The lobby's address for a client at `peer` that reached the login
    /// server at `reached`: see `ServerConfig::host_for`.
    fn address_for(&self, peer: IpAddr, reached: Option<IpAddr>) -> (Ipv4Addr, u16) {
        let ip = reached
            .map(|reached| self.lobby.host_for(self.login, peer, reached))
            .and_then(|host| host.parse().ok())
            .unwrap_or(self.public_ip);
        (ip, self.lobby.port)
    }
}

/// `host` as an IPv4 address: itself, or the first one its name has.
fn resolve_ipv4(host: &str, port: u16) -> Option<Ipv4Addr> {
    host.parse().ok().or_else(|| {
        (host, port)
            .to_socket_addrs()
            .ok()?
            .find_map(|address| match address {
                SocketAddr::V4(address) => Some(*address.ip()),
                SocketAddr::V6(_) => None,
            })
    })
}

/// The 0.26g login server: sign-ins on the login server's TCP address, each
/// answered with a session and the lobby's UDP address.
pub fn run(store: Arc<SessionStore>) -> io::Result<()> {
    // Once, so a missing or bad key stops the server here rather than
    // failing every sign-in.
    let key = Arc::new(sealed::key_from_env().map_err(io::Error::other)?);
    sealed::log_key(&key);
    let config = config::get();
    let lobby = Lobby::new(&config.login_server, &config.lobby_server)?;
    let listener = TcpListener::bind(config.login_server.bind_addr())?;
    accept(
        &listener,
        store,
        key,
        lobby,
        RevisionGate::default(),
        Relays::from_env()?,
        DirectPaths::from_env(),
    )
}

/// Where a login server started with [`serve`] sends its clients, and the
/// key it reads their passwords with: what [`run`] takes from
/// `vostok::config` and the environment.
#[derive(Clone, Debug)]
pub struct Endpoint {
    /// The login server's own public host: a client on this machine's
    /// network is told the address it reached srp at for the lobby too
    /// when both have one public host (`ServerConfig::host_for`).
    pub public_host: String,
    /// The lobby's public host (an IPv4 address or a name with one) and
    /// UDP port.
    pub lobby_host: String,
    pub lobby_port: u16,
    pub local_peers: bool,
    /// The login server's key of the sign-in cipher.
    pub key: ServerKey,
    /// The games refused for their patch revision (the default: none).
    pub revision_gate: RevisionGate,
    /// The relays whose tunnel addresses may say a sign-in's own address
    /// (`SRP_RELAYS`, parsed once by the caller).
    pub relays: Relays,
    /// Whether a game that offers direct paths gets their secret
    /// (`SRP_DIRECT_PATHS`, [`DirectPaths`]).
    pub direct_paths: DirectPaths,
}

/// [`run`] on a listener already bound (a caller that picks the address
/// itself: `servers/srp`, and its tests on a free port).
pub fn serve(
    listener: &TcpListener,
    store: Arc<SessionStore>,
    endpoint: &Endpoint,
) -> io::Result<()> {
    let key = endpoint.key.clone();
    sealed::log_key(&key);
    let port = listener.local_addr()?.port();
    // The two addresses live as long as the process, as the configured
    // ones do: every connection's thread reads them.
    let server = |public_host: &str, port: u16| -> &'static ServerConfig {
        Box::leak(Box::new(ServerConfig {
            bind_host: String::new(),
            public_host: public_host.to_owned(),
            port,
            local_peers: endpoint.local_peers,
        }))
    };
    let lobby = Lobby::new(
        server(&endpoint.public_host, port),
        server(&endpoint.lobby_host, endpoint.lobby_port),
    )?;
    accept(
        listener,
        store,
        Arc::new(key),
        lobby,
        endpoint.revision_gate.clone(),
        endpoint.relays.clone(),
        endpoint.direct_paths,
    )
}

/// Every connection of `listener`, each on a thread of its own.
fn accept(
    listener: &TcpListener,
    store: Arc<SessionStore>,
    key: Arc<ServerKey>,
    lobby: Lobby,
    gate: RevisionGate,
    relays: Relays,
    direct_paths: DirectPaths,
) -> io::Result<()> {
    log::info!(
        "0.26g sign-ins on TCP {}; the lobby is at UDP {}:{}; direct paths: {}",
        listener.local_addr()?,
        lobby.public_ip,
        lobby.lobby.port,
        direct_paths.word()
    );
    if gate.min > 0 {
        log::info!(
            "Sign-ins of games older than patch revision {} are refused",
            gate.min
        );
    }
    let gate = Arc::new(gate);
    let relays = Arc::new(relays);
    let admission = Admission::new();
    let mut no_thread = Refusals::default();

    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            // A failed `accept` shouldn't take down the whole server.
            Err(error) => {
                log::error!("Failed to accept connection: {error}");
                continue;
            }
        };
        let accepted = Instant::now();
        let Ok(from) = stream.peer_addr() else {
            continue;
        };
        // Over a limit: closed as it is dropped, unread. A direct client's
        // address is known now, before its thread; a relay's client's once
        // the relay's header is read.
        let arrival = if relays.is_relay(from) {
            Arrival::Relayed
        } else {
            match admission.address(from.ip(), accepted) {
                Some(place) => Arrival::Direct(place),
                None => continue,
            }
        };
        let Some(slot) = admission.enter(&stream, accepted) else {
            continue;
        };
        let (store, key, gate) = (store.clone(), key.clone(), gate.clone());
        let (relays, admission) = (relays.clone(), admission.clone());
        let handler = move || {
            let handled = std::panic::catch_unwind(|| {
                let entry = Entry {
                    slot,
                    arrival,
                    accepted,
                };
                handle_client(
                    &store,
                    &key,
                    lobby,
                    &gate,
                    direct_paths,
                    &relays,
                    &admission,
                    entry,
                    stream,
                );
            });
            if handled.is_err() {
                log::error!("Connection handler panicked; dropped the connection");
            }
        };
        // Not spawned: the connection and its places go with the handler.
        if let Err(error) = std::thread::Builder::new()
            .name("login connection".to_owned())
            .stack_size(HANDLER_STACK)
            .spawn(handler)
            && let Some(failed) = no_thread.refuse(Instant::now())
        {
            log::error!(
                "No thread for a login connection: {error} ({failed} since this was last said, \
                 once a minute)"
            );
        }
    }
    Ok(())
}

/// Where a connection's address limits stand when its thread starts.
enum Arrival {
    /// A client's own: its place is taken.
    Direct(AddressPlace),
    /// A relay's: its client is told by the relay's header.
    Relayed,
}

/// A connection accepted at `accepted`, with its place among all.
struct Entry {
    slot: Slot,
    arrival: Arrival,
    accepted: Instant,
}

/// End the sessions nothing was seen of for too long, as 0.21d's
/// `run_presence` (`srp-021d`) does between its pings. The 0.26g client
/// sends the login server nothing once signed in, so a session is seen only
/// through its lobby and match connections (`SessionStore::hold`, `touch`,
/// `seen_in_match`); one whose client never reached the lobby ends here.
pub fn run_collector(store: Arc<SessionStore>) {
    let mut next_collect = Instant::now() + COLLECT_INTERVAL;
    loop {
        std::thread::sleep(GONE_CHECK_INTERVAL);
        let gone = store.drop_gone_players(Instant::now());
        if !gone.is_empty() {
            log::info!(
                "{} game(s) gone without signing out (nothing from them for {} s): {gone:#x?}",
                gone.len(),
                session::GONE_AFTER.as_secs()
            );
        }
        if Instant::now() >= next_collect {
            next_collect = Instant::now() + COLLECT_INTERVAL;
            let ended = store.end_idle_sessions(Instant::now(), SESSION_IDLE_LIMIT);
            if !ended.is_empty() {
                log::info!(
                    "Ended {} session(s) unseen for {} s: {ended:#x?}",
                    ended.len(),
                    SESSION_IDLE_LIMIT.as_secs()
                );
            }
        }
    }
}

/// One connection: it has [`crate::timed::FIRST_BYTES_TIME`] from its accept for what a
/// game sends at once, and ends [`CONNECTION_TIME`] after it at the latest.
#[expect(clippy::too_many_arguments)]
fn handle_client(
    store: &SessionStore,
    key: &ServerKey,
    lobby: Lobby,
    gate: &RevisionGate,
    direct_paths: DirectPaths,
    relays: &Relays,
    admission: &Admission,
    entry: Entry,
    mut stream: TcpStream,
) {
    // A relay's own header first (it waits 10 s at most): the client behind
    // it is the one its connection counts for. A direct client has none.
    let peer = match relays.accept(&mut stream) {
        Ok(peer) => peer,
        Err(error) => {
            log::warn!("Login relay header refused: {error}");
            return;
        }
    };
    let address = match entry.arrival {
        Arrival::Direct(place) => place,
        // Over its address's limits: closed unread.
        Arrival::Relayed => match admission.address(peer.ip(), Instant::now()) {
            Some(place) => place,
            None => return,
        },
    };
    let admitted = Admitted::new(entry.slot, address);
    let mut stream = Timed::new(stream, admitted, entry.accepted);
    let mut request_type = [0_u8];
    if let Err(error) = io::Read::read_exact(&mut stream, &mut request_type) {
        log::info!("Login connection closed before its request: {error}");
        return;
    }
    if request_type[0] == udp_transport::relay::PROBE_PREFIX[0] {
        let start = Instant::now();
        let probe = echo_probe(stream, request_type[0]);
        let seconds = start.elapsed().as_secs_f64();
        log::info!("Route check from {peer}: {seconds:.1} s, {probe}");
        return;
    }
    // The 0.26g client connects only to sign in: it signs out without a word
    // (`login_client_impl::sign_out` 0x385860 just closes).
    if request_type[0] == SIGN_IN {
        handle_sign_in(store, key, lobby, gate, direct_paths, peer, stream);
    } else {
        log::warn!(
            "Unknown login request type {} from {peer}; dropped the connection",
            request_type[0]
        );
    }
}

/// A route check's bytes echoed and how it ended.
struct Probe {
    echoed: u64,
    end: ProbeEnd,
}
enum ProbeEnd {
    /// All of `PROBE_BYTES`, the check's whole.
    Whole,
    /// The client closed before.
    Closed,
    /// Its first bytes are not the check's.
    NotAProbe,
    /// A read or write failed, or the connection's time ran out.
    Failed(io::Error),
}
impl std::fmt::Display for Probe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} bytes echoed, ", self.echoed)?;
        match &self.end {
            ProbeEnd::Whole => f.write_str("whole"),
            ProbeEnd::Closed => f.write_str("closed by the client before the whole"),
            ProbeEnd::NotAProbe => f.write_str("not a route check"),
            // The deadline, or a socket timeout set to the time left to it.
            ProbeEnd::Failed(error)
                if matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) =>
            {
                write!(f, "cut at {} s", CONNECTION_TIME.as_secs())
            }
            ProbeEnd::Failed(error) => write!(f, "{error}"),
        }
    }
}

/// The updater's route check: its bytes echoed as they come, so never more
/// than were sent, up to `PROBE_BYTES` and within the connection's time.
fn echo_probe(stream: Timed, first: u8) -> Probe {
    let mut echoed = 0;
    let end = match echo_probe_counted(stream, first, &mut echoed) {
        Ok(end) => end,
        Err(error) => ProbeEnd::Failed(error),
    };
    Probe { echoed, end }
}
fn echo_probe_counted(mut stream: Timed, first: u8, echoed: &mut u64) -> io::Result<ProbeEnd> {
    use udp_transport::relay::{PROBE_BYTES, PROBE_PREFIX};
    let mut buffer = [0; 16384];
    buffer[0] = first;
    io::Read::read_exact(&mut stream, &mut buffer[1..PROBE_PREFIX.len()])?;
    if &buffer[..PROBE_PREFIX.len()] != PROBE_PREFIX {
        return Ok(ProbeEnd::NotAProbe);
    }
    stream.heard();
    let mut length = PROBE_PREFIX.len();
    let mut left = PROBE_BYTES;
    loop {
        stream.write_all(&buffer[..length])?;
        left -= length as u64;
        *echoed += length as u64;
        if left == 0 {
            return Ok(ProbeEnd::Whole);
        }
        let want = buffer.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        length = io::Read::read(&mut stream, &mut buffer[..want])?;
        if length == 0 {
            return Ok(ProbeEnd::Closed);
        }
    }
}

/// The password message, after the hellos: its kind, the digest, and
/// behind kind 3 the password with its u8 length. A kind the client has not
/// is one byte long: `parse_password` refuses it.
fn password_length(buffer: &[u8]) -> Option<usize> {
    match *buffer.first()? {
        REMEMBERED => Some(1 + DIGEST_LEN),
        TYPED => Some(1 + DIGEST_LEN + 1 + usize::from(*buffer.get(1 + DIGEST_LEN)?)),
        _ => Some(1),
    }
}

/// The digest: SHA-1 as 40 hex characters (`session::password::is_sha1_digest`).
const DIGEST_LEN: usize = 40;
/// The longest password the client sends: its buffer is 48 bytes,
/// zero-terminated (`login_client_impl::sign_in` 0x3809DC).
const MAX_PASSWORD_LEN: usize = 47;

/// What is wrong with a password message.
#[derive(Debug, PartialEq)]
enum PasswordError {
    /// No kind the client sends.
    UnknownKind(u8),
    /// Not 40 lower-case hex characters.
    MalformedDigest,
    /// Longer than the client's buffer holds.
    PasswordTooLong,
    /// The digest is not the SHA-1 of the password sent with it.
    DigestMismatch,
}

/// The digest of a whole password message, as `password_length` measured it.
/// The digest is all the client has of a remembered account, so it alone is
/// the account's secret; a typed password comes with it, and must be the one
/// the digest is of (`login_client::sign_in` 0x376957: standard SHA-1 of the
/// password's bytes, the five words printed `%08x` by 0x3761F0).
fn parse_password(message: &[u8]) -> Result<&[u8], PasswordError> {
    let (&kind, rest) = message.split_first().unwrap_or((&0, &[]));
    if kind != REMEMBERED && kind != TYPED {
        return Err(PasswordError::UnknownKind(kind));
    }
    let (digest, rest) = rest
        .split_at_checked(DIGEST_LEN)
        .ok_or(PasswordError::MalformedDigest)?;
    if !session::password::is_sha1_digest(digest) {
        return Err(PasswordError::MalformedDigest);
    }
    if kind == TYPED {
        let password = rest.get(1..).unwrap_or_default();
        if password.len() > MAX_PASSWORD_LEN {
            return Err(PasswordError::PasswordTooLong);
        }
        if sha1_hex(password) != digest {
            return Err(PasswordError::DigestMismatch);
        }
    }
    Ok(digest)
}

/// SHA-1 as the client prints it: 40 lower-case hex characters.
fn sha1_hex(bytes: &[u8]) -> [u8; DIGEST_LEN] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = [0; DIGEST_LEN];
    for (pair, byte) in hex.chunks_mut(2).zip(openssl::sha::sha1(bytes)) {
        pair[0] = HEX[usize::from(byte >> 4)];
        pair[1] = HEX[usize::from(byte & 0xF)];
    }
    hex
}

/// The answer to a right password (`on_sign_in_answer_received` 0x37FD26):
/// the session, then where the lobby is, `[u32 ip][u16 port]`. The client
/// reads the IP as a number and passes it through `htonl` (WS2_32 ordinal 8,
/// the import at 0xAEFFF4) into the address, so on the wire it is the IP as
/// a little-endian number: 127.0.0.1 is `01 00 00 7F`. The port is used as
/// read.
fn connection_info(session_id: u32, ip: Ipv4Addr, port: u16) -> [u8; 11] {
    let mut reply = [CONNECTION_INFO; 11];
    reply[1..5].copy_from_slice(&session_id.to_le_bytes());
    reply[5..9].copy_from_slice(&u32::from(ip).to_le_bytes());
    reply[9..].copy_from_slice(&port.to_le_bytes());
    reply
}

/// What the client is told of a refused sign-in. A wrong password and a
/// name locked out for too many of them get the answer a name no account
/// can have gets, so a guesser learns nothing more.
fn refusal(store: &SessionStore, user_name: &UserName, error: SignInError) -> Vec<u8> {
    let code = match error {
        SignInError::WrongPassword | SignInError::TooManyAttempts | SignInError::Expired => {
            INVALID_USER_NAME_OR_PASSWORD
        }
        SignInError::TooManyFromAddress | SignInError::RegistrationLimit => TOO_MANY_ATTEMPTS,
        SignInError::RegistrationsClosed => REGISTRATION_CLOSED,
        // A ban lifted this very moment has no reason left to tell.
        SignInError::Banned => {
            return store
                .account_id_of(user_name)
                .and_then(|account_id| store.account_ban(account_id))
                .map_or_else(|| vec![BANNED], |ban| ban_answer(&ban, unix_now()));
        }
    };
    vec![code]
}

/// A banned account's answer: the game's closest reason's code, then srp's
/// reason and, for a ban that ends, the seconds it has left (at most
/// u32::MAX; crates/ban-reason). The game reads byte 0 alone; patch 116
/// shows srp's reason and the end instead of the game's reason.
fn ban_answer(ban: &session::Ban, now: u64) -> Vec<u8> {
    let reason = told(ban);
    let end = match ban.until {
        None => BanEnd::Never,
        Some(until) => BanEnd::In(u32::try_from(until.saturating_sub(now)).unwrap_or(u32::MAX)),
    };
    let (tail, len) = BanTold { reason, end }.encode();
    let mut answer = vec![ban_code(reason)];
    answer.extend_from_slice(&tail[..len]);
    answer
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn handle_sign_in(
    store: &SessionStore,
    key: &ServerKey,
    lobby: Lobby,
    gate: &RevisionGate,
    direct_paths: DirectPaths,
    peer: Peer,
    mut stream: Timed,
) {
    let mut buffer = [0; 1024];
    let reached = stream.local_addr().ok().map(|reached| reached.ip());
    let len = match read_message(&mut stream, &mut buffer, sign_in_length) {
        Ok(len) => len,
        Err(error) => {
            log::warn!("Unreadable sign-in from {peer}: {error}");
            return;
        }
    };
    stream.heard();
    let sign_in = parse_sign_in(&buffer[..len]);
    // A name no account can have is refused before the password, as the
    // original server answered an unknown user name.
    let user_name = match sign_in.user_name {
        Ok(user_name) => user_name,
        Err(error) => {
            log::info!("Sign-in from {peer} refused: user name {error}");
            let _ = stream.write_all(&[INVALID_USER_NAME_OR_PASSWORD]);
            return;
        }
    };
    log::info!("User name: {user_name}");
    log::info!(
        "Client version: {}, patch revision {}, cheat flags {:#04x} (from the EULA window: {}, \
         queue order: {:#x})",
        Escaped(&sign_in.version),
        sign_in.patch_revision,
        sign_in.cheat_flags,
        sign_in.from_eula_window,
        sign_in.queue_order_id
    );
    // The cheat check of client_patch.md section 3.25: revision 13 and later
    // report in byte 8 whether they saw a stale shell_32.dll in %TEMP%, a
    // file one known cheat drops and never removes. Only logged.
    if sign_in.cheat_flags & 0x01 != 0 {
        log::warn!("Cheat check: {user_name} from {peer} has a stale shell_32.dll in %TEMP%");
    }

    // Another build's client would misread everything after this.
    if sign_in.version != VERSION {
        log::warn!(
            "Sign-in of {user_name} from {peer} refused: client version {:?}, not {VERSION}",
            sign_in.version
        );
        let _ = stream.write_all(&[INVALID_VERSION]);
        return;
    }
    // A Skhid game older than the server takes. The player is sent back to
    // the login screen with the game's "outdated version", restarts through
    // the launcher, which updates the game, and signs in again.
    if gate.refuses(sign_in.patch_revision, &user_name) {
        log::info!(
            "Sign-in of {user_name} from {peer} refused: patch revision {}, the server takes {} \
             and later",
            sign_in.patch_revision,
            gate.min
        );
        let _ = stream.write_all(&[INVALID_VERSION]);
        return;
    }
    // Nobody signs in, or registers, from a banned address: the game's own
    // "user banned" answer, before the password.
    if let Some(ban) = store.ip_ban(peer.ip()) {
        log::warn!(
            "Sign-in of {user_name} from banned address {peer} ({}) refused",
            ban.net
        );
        let _ = stream.write_all(&[ban_code(told(&ban.ban))]);
        return;
    }
    if let Err(error) = stream.write_all(&[VALID_USER_NAME]) {
        log::warn!("Sign-in of {user_name} dropped: {error}");
        return;
    }

    // The sign-in cipher from here on (docs/notes/sign-in-cipher.md).
    let mut sealed = match Sealed::accept(key, stream) {
        Ok(sealed) => sealed,
        Err(error) => {
            log::warn!("Sign-in of {user_name} from {peer} dropped at the hellos: {error}");
            return;
        }
    };
    // Neither the password nor its digest is ever logged; only a hash of
    // the digest is kept.
    let mut buffer = [0; 1 + DIGEST_LEN + 1 + 255];
    let len = match read_message(&mut sealed, &mut buffer, password_length) {
        Ok(len) => len,
        Err(error) => {
            log::warn!("Sign-in of {user_name} dropped before the password: {error}");
            return;
        }
    };
    let digest = match parse_password(&buffer[..len]) {
        Ok(digest) => digest,
        Err(error) => {
            log::warn!("Sign-in of {user_name} from {peer} refused: {error:?}");
            let _ = sealed.write_all(&[INVALID_USER_NAME_OR_PASSWORD]);
            return;
        }
    };
    // The account (made here on a first sign-in) and the session come only
    // once the digest is right.
    let signed_in =
        match store.sign_in_with_digest_from(&user_name, digest, peer.ip(), Instant::now()) {
            Ok(signed_in) => signed_in,
            Err(error) => {
                match error {
                    SignInError::WrongPassword => log::info!("Wrong password for {user_name}"),
                    SignInError::TooManyAttempts => log::info!(
                        "Wrong password for {user_name}: too many in a row, refused for a while"
                    ),
                    SignInError::TooManyFromAddress | SignInError::RegistrationLimit => {
                        log::warn!("Sign-in of {user_name} from {peer} refused: {error:?}");
                    }
                    SignInError::RegistrationsClosed => log::info!(
                        "Sign-in of new user name {user_name} from {peer}: registration is closed"
                    ),
                    SignInError::Expired => log::info!(
                        "Sign-in of {user_name} from {peer} refused: the account was not claimed in time"
                    ),
                    SignInError::Banned => {
                        log::warn!("Sign-in of banned account {user_name} from {peer} refused");
                    }
                }
                let _ = sealed.write_all(&refusal(store, &user_name, error));
                return;
            }
        };
    let account_id = signed_in.account_id();
    // None: the admin reset the password while it was checked. Only a
    // sign-in that got its session is where the account last signed in.
    let Some(session_id) = store.create_signed_in_session(signed_in, sign_in.patch_revision) else {
        log::warn!("Sign-in of {user_name} refused: its password was reset meanwhile");
        let _ = sealed.write_all(&[INVALID_USER_NAME_OR_PASSWORD]);
        return;
    };
    store.signed_in_from(account_id, peer.ip());
    let (lobby_ip, lobby_port) = lobby.address_for_origin(peer, reached);
    log::info!(
        "Sign-in: account={account_id:#x} from {peer} session={session_id:#x}, \
         sent to the lobby at UDP {lobby_ip}:{lobby_port}"
    );

    // The client reads the reply with one read of at most 82 bytes.
    let mut reply = connection_info(session_id, lobby_ip, lobby_port).to_vec();
    // A game that offered direct paths gets their secret after it, in the
    // same encrypted record (47 bytes, within that read): only here, never
    // from the public session id. Any other game gets the 11 bytes.
    if direct_paths == DirectPaths::On
        && sign_in.prediction == Some(super::PredictionProtocol::InputsV1)
        && let Some(secret) = store.issue_prediction_credentials(session_id)
    {
        reply.extend_from_slice(b"SPK1");
        reply.extend_from_slice(&secret);
    }
    if let Err(error) = sealed.write_all(&reply) {
        log::warn!("Sign-in for session {session_id:#x} dropped before the reply: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// SHA-1 of `test-password-1`, and a digest of no password used here.
    const DIGEST_1: &[u8; 40] = b"f5358b98af5ac658c4a219f518bd0fa5ed2ffd65";
    const DIGEST_2: &[u8; 40] = b"0000000000000000000000000000000000000000";

    #[test]
    fn the_route_check_is_echoed_whole_and_then_ends() {
        use udp_transport::relay::{PROBE_BYTES, PROBE_PREFIX};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut sent = PROBE_PREFIX.to_vec();
        sent.extend((0..PROBE_BYTES - PROBE_PREFIX.len() as u64).map(|i| i as u8));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let (mut stream, from) = listener.accept().unwrap();
                let mut first = [0];
                stream.read_exact(&mut first).unwrap();
                let (admission, now) = (Admission::new(), Instant::now());
                let admitted = Admitted::new(
                    admission.enter(&stream, now).unwrap(),
                    admission.address(from.ip(), now).unwrap(),
                );
                let stream = Timed::new(stream, admitted, now);
                let probe = echo_probe(stream, first[0]);
                assert_eq!(probe.to_string(), "65536 bytes echoed, whole");
            });
            let mut stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let (mut writer, sent) = (stream.try_clone().unwrap(), &sent);
            let sending = scope.spawn(move || writer.write_all(sent));
            // The server ends the connection once it has echoed the check.
            let mut echo = Vec::new();
            stream.read_to_end(&mut echo).unwrap();
            sending.join().unwrap().unwrap();
            assert!(echo == *sent);
        });
    }

    /// A 0.26g sign-in after its type byte, as `sign_in_on_connected` writes it.
    fn sign_in_message(email: &[u8], version: &[u8], eula: u8, queue: u32) -> Vec<u8> {
        let mut sign_in = vec![email.len() as u8];
        sign_in.extend(email);
        let mut field = [0; 12];
        field[..version.len()].copy_from_slice(version);
        sign_in.extend(field);
        sign_in.push(eula);
        sign_in.extend(queue.to_le_bytes());
        sign_in
    }

    /// The password message of a remembered account.
    fn remembered(digest: &[u8]) -> Vec<u8> {
        let mut message = vec![0x02];
        message.extend(digest);
        message
    }

    /// The password message of a typed password, with the digest the client
    /// makes of it.
    fn typed(password: &[u8]) -> Vec<u8> {
        typed_with(&sha1_hex(password), password)
    }

    fn typed_with(digest: &[u8], password: &[u8]) -> Vec<u8> {
        let mut message = vec![0x03];
        message.extend(digest);
        message.push(password.len() as u8);
        message.extend(password);
        message
    }

    #[test]
    fn relay_sign_in_advertises_its_lobby_without_changing_the_client_ip() {
        let lobby = Lobby::new(server("203.0.113.67", 1234, false),
                               server("203.0.113.67", 1235, false)).unwrap();
        let address: std::net::SocketAddrV4 = "198.51.100.9:45000".parse().unwrap();
        let relay = Relays::parse("10.77.0.2=203.0.113.8").unwrap()
            .relay("10.77.0.2".parse().unwrap()).unwrap();
        let peer = Peer::relayed(address, relay);
        assert_eq!(lobby.address_for_origin(peer, Some("10.77.0.1".parse().unwrap())),
                   ("203.0.113.8".parse().unwrap(), 1235));
        assert_eq!(peer.address(), std::net::SocketAddr::V4(address));
        assert_eq!(lobby.address_for_origin(Peer::direct(std::net::SocketAddr::V4(address)), None),
                   ("203.0.113.67".parse().unwrap(), 1235));
    }

    fn server(public_host: &str, port: u16, local_peers: bool) -> &'static ServerConfig {
        Box::leak(Box::new(ServerConfig {
            bind_host: "127.0.0.1".into(),
            public_host: public_host.into(),
            port,
            local_peers,
        }))
    }

    /// The lobby of a default srp: on this machine, UDP 1235.
    fn local_lobby() -> Lobby {
        Lobby::new(
            server("127.0.0.1", 1234, true),
            server("127.0.0.1", 1235, true),
        )
        .unwrap()
    }

    /// A 0.26g login server on a free local port, serving `store`.
    fn start(store: Arc<SessionStore>, lobby: Lobby) -> SocketAddr {
        start_gated(store, lobby, RevisionGate::default())
    }

    /// [`start`], refusing the games `gate` refuses. The server's own
    /// accept: its threads and their stacks.
    fn start_gated(store: Arc<SessionStore>, lobby: Lobby, gate: RevisionGate) -> SocketAddr {
        start_with(store, lobby, gate, DirectPaths::Off)
    }

    /// [`start_gated`] with direct paths switched as `direct_paths` says.
    fn start_with(
        store: Arc<SessionStore>,
        lobby: Lobby,
        gate: RevisionGate,
        direct_paths: DirectPaths,
    ) -> SocketAddr {
        let key = Arc::new(sealed::test_key());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            accept(
                &listener,
                store,
                key,
                lobby,
                gate,
                Relays::default(),
                direct_paths,
            )
        });
        addr
    }

    /// Sign in the way the patched 0.26g client does; returns the plain
    /// answer and, past the hellos, the reply to the password message.
    fn sign_in_as(
        addr: SocketAddr,
        version: &[u8],
        user_name: &[u8],
        password_message: &[u8],
    ) -> (u8, Vec<u8>) {
        let mut stream = TcpStream::connect(addr).unwrap();
        let mut message = vec![0x01];
        message.extend(sign_in_message(user_name, version, 0, u32::MAX));
        stream.write_all(&message).unwrap();
        let mut answer = [0];
        stream.read_exact(&mut answer).unwrap();
        if answer[0] != 0x0B {
            // Nothing follows a refusal.
            let mut rest = Vec::new();
            let _ = stream.read_to_end(&mut rest);
            assert!(rest.is_empty());
            return (answer[0], Vec::new());
        }
        let reply = sealed::ask(stream, sealed::test_key().public(), password_message).unwrap();
        (answer[0], reply)
    }

    fn sign_in(addr: SocketAddr, user_name: &[u8], password_message: &[u8]) -> (u8, Vec<u8>) {
        sign_in_as(addr, b"0.26g0", user_name, password_message)
    }

    /// The whole answer to a right password: session `session`, the lobby at
    /// `ip` (as on the wire) and UDP 1235.
    fn connection_info_bytes(session: u32, ip: [u8; 4]) -> Vec<u8> {
        let mut reply = vec![0x08];
        reply.extend(session.to_le_bytes());
        reply.extend(ip);
        reply.extend([0xD3, 0x04]);
        reply
    }

    /// The session of a 0x08 answer.
    fn session_of(reply: &[u8]) -> u32 {
        assert_eq!(reply.len(), 11, "{reply:02X?}");
        assert_eq!(reply[0], 0x08);
        u32::from_le_bytes(reply[1..5].try_into().unwrap())
    }

    #[test]
    fn peer_credentials_are_sealed_only_and_explicitly_negotiated() {
        let store = Arc::new(SessionStore::new());
        let on = start_with(
            store.clone(),
            local_lobby(),
            RevisionGate::default(),
            DirectPaths::On,
        );
        let (_, reply) = sign_in_as(
            on,
            b"0.26g0\0\0\0\x01",
            b"peer-user",
            &typed(b"test-password-1"),
        );
        assert_eq!(reply.len(), 47);
        let session = session_of(&reply[..11]);
        assert_eq!(&reply[11..15], b"SPK1");
        assert_eq!(
            Some(reply[15..].try_into().unwrap()),
            store.prediction_key(session)
        );
        // A game that does not offer them, or offers an unknown protocol,
        // gets the 11 bytes and no secret.
        let (_, legacy) = sign_in(on, b"legacy-peer-user", &typed(b"test-password-1"));
        assert_eq!(store.prediction_key(session_of(&legacy)), None);
        let (_, unknown) = sign_in_as(
            on,
            b"0.26g0\0\0\0\x02",
            b"unknown-peer-user",
            &typed(b"test-password-1"),
        );
        assert_eq!(store.prediction_key(session_of(&unknown)), None);
    }

    #[test]
    fn direct_paths_switched_off_give_no_secret_to_a_game_that_offers_them() {
        let store = Arc::new(SessionStore::new());
        let off = start(store.clone(), local_lobby());
        let (_, reply) = sign_in_as(
            off,
            b"0.26g0\0\0\0\x01",
            b"peer-user",
            &typed(b"test-password-1"),
        );
        assert_eq!(store.prediction_key(session_of(&reply)), None);
    }

    #[test]
    fn late_join_revision_is_retained_for_the_lobby() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());
        let (_, reply) = sign_in_as(
            addr,
            b"0.26g0\0\x80",
            b"revision-user",
            &typed(b"test-password-1"),
        );
        assert_eq!(store.client_revision(session_of(&reply)), Some(0x80));
        let (_, reply) = sign_in(addr, b"stock-revision-user", &typed(b"test-password-1"));
        assert_eq!(store.client_revision(session_of(&reply)), Some(0));
    }

    #[test]
    fn the_message_numbers_are_the_0_26g_clients() {
        use login_server_message_types_enum as server;
        assert_eq!(server::ban_reason_bad_language as u8, 0x12);
        assert_eq!(server::ban_reason_administrator as u8, 0x1C);
        assert_eq!(server::ban_reason_teamkilling as u8, 0x1F);
        assert_eq!(
            [
                CONNECTION_INFO,
                INVALID_USER_NAME_OR_PASSWORD,
                VALID_USER_NAME,
                TOO_MANY_ATTEMPTS,
                BANNED,
                REGISTRATION_CLOSED,
                server::sign_in_user_already_signed_in as u8,
                INVALID_VERSION,
                server::sign_in_eula_check_failed as u8,
            ],
            [0x08, 0x0A, 0x0B, 0x0C, 0x1C, 0x20, 0x21, 0x22, 0x24]
        );
    }

    #[test]
    fn a_digest_is_the_sha1_of_the_password_in_lower_case_hex() {
        assert_eq!(&sha1_hex(b""), b"da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            &sha1_hex(b"abc"),
            b"a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(&sha1_hex(b"test-password-1"), DIGEST_1);
    }

    #[test]
    fn a_password_message_is_read_whole_and_checked() {
        // Kind 2 is 41 bytes, kind 3 says how long it is, anything else is
        // cut at its kind.
        assert_eq!(password_length(&[]), None);
        assert_eq!(password_length(&[0x02]), Some(41));
        assert_eq!(password_length(&typed(b"test-password-1")[..41]), None);
        assert_eq!(
            password_length(&typed(b"test-password-1")[..42]),
            Some(42 + 15)
        );
        assert_eq!(password_length(&[0x01, 0x02]), Some(1));

        assert_eq!(parse_password(&remembered(DIGEST_1)), Ok(&DIGEST_1[..]));
        assert_eq!(
            parse_password(&typed(b"test-password-1")),
            Ok(&DIGEST_1[..])
        );
        // The longest password the client sends, and one byte more.
        assert!(parse_password(&typed(&[b'a'; 47])).is_ok());
        assert_eq!(
            parse_password(&typed(&[b'a'; 48])),
            Err(PasswordError::PasswordTooLong)
        );
        assert_eq!(
            parse_password(&typed_with(DIGEST_1, b"test-password-2")),
            Err(PasswordError::DigestMismatch)
        );
        // 0.21d's message (a length, then the password) is no 0.26g one.
        assert_eq!(parse_password(&[4]), Err(PasswordError::UnknownKind(4)));
        for digest in [
            &b"F5358B98AF5AC658C4A219F518BD0FA5ED2FFD65"[..],
            b"f5358b98af5ac658c4a219f518bd0fa5ed2ffd6g",
            b"f5358b98af5ac658c4a219f518bd0fa5ed2ffd6\0",
        ] {
            assert_eq!(
                parse_password(&remembered(digest)),
                Err(PasswordError::MalformedDigest)
            );
        }
        assert_eq!(
            parse_password(&remembered(&DIGEST_1[..39])),
            Err(PasswordError::MalformedDigest)
        );
    }

    #[test]
    fn the_reply_says_the_session_and_where_the_lobby_is_as_the_client_reads_it() {
        assert_eq!(
            connection_info(0x1234_5678, Ipv4Addr::LOCALHOST, 1235),
            [
                0x08, 0x78, 0x56, 0x34, 0x12, 0x01, 0x00, 0x00, 0x7F, 0xD3, 0x04
            ]
        );
        assert_eq!(
            connection_info(0x7FFF_FFFF, Ipv4Addr::new(203, 0, 113, 67), 0xABCD),
            [0x08, 0xFF, 0xFF, 0xFF, 0x7F, 67, 113, 0, 203, 0xCD, 0xAB]
        );
    }

    #[test]
    fn the_lobby_address_is_the_one_the_client_can_reach() {
        let ip = |text: &str| text.parse::<IpAddr>().unwrap();
        let lobby = Lobby::new(
            server("203.0.113.67", 1234, true),
            server("203.0.113.67", 1235, true),
        )
        .unwrap();
        // srp's own machine and network: the address the client reached.
        assert_eq!(
            lobby.address_for(ip("127.0.0.1"), Some(ip("127.0.0.1"))),
            (Ipv4Addr::LOCALHOST, 1235)
        );
        assert_eq!(
            lobby.address_for(ip("192.168.50.20"), Some(ip("192.168.50.134"))),
            (Ipv4Addr::new(192, 168, 50, 134), 1235)
        );
        // Through the internet, or reached nobody knows where: the public one.
        let public = (Ipv4Addr::new(203, 0, 113, 67), 1235);
        assert_eq!(
            lobby.address_for(ip("198.51.100.47"), Some(ip("192.168.50.134"))),
            public
        );
        assert_eq!(lobby.address_for(ip("127.0.0.1"), None), public);

        // A name is looked up once, at start; one without an address stops
        // the server there.
        let named = Lobby::new(
            server("localhost", 1234, true),
            server("localhost", 1235, true),
        );
        assert_eq!(named.unwrap().public_ip, Ipv4Addr::LOCALHOST);
        let error = Lobby::new(
            server("127.0.0.1", 1234, true),
            server("no-such-host.invalid", 1235, true),
        )
        .err()
        .unwrap();
        assert!(
            error.to_string().contains("no-such-host.invalid"),
            "{error}"
        );
    }

    #[test]
    fn a_ban_reason_becomes_srps_and_the_clients_closest_one() {
        use BanReason::*;
        for (reason, told, code) in [
            ("", Administration, 0x1C),
            ("test", Administration, 0x1C),
            (
                "farm: teamkilled the players who did not",
                FarmPressure,
                0x1C,
            ),
            ("harassed non-farmers in chat", FarmPressure, 0x1C),
            ("harassed players in chat", Insults, 0x13),
            ("<aimbot>", Cheating, 0x1E),
            ("Cheating in ranked matches", Cheating, 0x1E),
            ("teamkilling", Teamkilling, 0x1F),
            ("bad language", BadLanguage, 0x12),
            ("insults in chat", Insults, 0x13),
            ("nazi symbols", Racism, 0x14),
            ("politics", Politics, 0x15),
            ("chat flood", Flood, 0x16),
            ("advertising", Advertising, 0x17),
            ("discussing the admins", Administration, 0x1C),
            ("real life threats", Threats, 0x19),
            ("account trading", AccountTrading, 0x1A),
            ("incorrect info", FalseInformation, 0x1B),
            ("offensive nickname", Nickname, 0x1D),
        ] {
            assert_eq!(ban_reason(reason), told, "{reason}");
            assert_eq!(ban_code(told), code, "{reason}");
        }
        // Every reason is one the client has a text for.
        for reason in BanReason::ALL {
            assert!((0x12..=0x1F).contains(&ban_code(reason)));
        }
    }

    #[test]
    fn each_refusal_gets_its_0_26g_number() {
        let store = SessionStore::new();
        let name = |text: &str| text.parse::<UserName>().unwrap();
        let code = |error| refusal(&store, &name("nobody"), error)[0];
        assert_eq!(code(SignInError::WrongPassword), 0x0A);
        assert_eq!(code(SignInError::TooManyAttempts), 0x0A);
        assert_eq!(code(SignInError::TooManyFromAddress), 0x0C);
        assert_eq!(code(SignInError::RegistrationLimit), 0x0C);
        assert_eq!(code(SignInError::RegistrationsClosed), 0x20);
        // No ban to read a reason from: the plain one.
        assert_eq!(code(SignInError::Banned), 0x1C);

        // An address that registered its fill (loopback never has: the limit
        // is asked as the login server asks it, from elsewhere).
        let from = "203.0.113.7".parse::<IpAddr>().unwrap();
        let now = Instant::now();
        let mut last = Err(SignInError::WrongPassword);
        for user in ["one", "two", "three", "four"] {
            last = store.sign_in_with_digest_from(&name(user), DIGEST_1, from, now);
        }
        assert_eq!(last, Err(SignInError::RegistrationLimit));
        assert_eq!(refusal(&store, &name("four"), last.unwrap_err()), [0x0C]);
    }

    #[test]
    fn a_first_sign_in_registers_and_either_kind_signs_in_again() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());

        // Registered by a typed password, then remembered: the digest alone.
        let (answer, reply) = sign_in(addr, b"e2e-user", &typed(b"test-password-1"));
        assert_eq!(answer, 0x0B);
        let first = session_of(&reply);
        assert_eq!(
            reply,
            connection_info_bytes(first, [0x01, 0x00, 0x00, 0x7F])
        );
        let account = store.account_id_by_name("e2e-user").unwrap();
        assert_eq!(
            store.account_for_session(first).unwrap().lock().unwrap().id,
            account
        );

        let (answer, reply) = sign_in(addr, b"E2E-User", &remembered(DIGEST_1));
        assert_eq!(answer, 0x0B);
        let second = session_of(&reply);
        assert_ne!(first, second);
        assert_eq!(
            reply,
            connection_info_bytes(second, [0x01, 0x00, 0x00, 0x7F])
        );
        assert_eq!(store.session_count(), 2);

        // Registered by a remembered account, then typed.
        let (_, reply) = sign_in(addr, b"other@e2e.invalid", &remembered(DIGEST_1));
        session_of(&reply);
        let (_, reply) = sign_in(addr, b"other@e2e.invalid", &typed(b"test-password-1"));
        session_of(&reply);
        assert_ne!(store.account_id_by_name("other@e2e.invalid"), Some(account));
        assert_eq!(store.session_count(), 4);

        // Only an argon2id hash of the digest is kept.
        let hash = store
            .account(account)
            .unwrap()
            .lock()
            .unwrap()
            .password
            .hash()
            .unwrap()
            .to_owned();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains(std::str::from_utf8(DIGEST_1).unwrap()));
    }

    #[test]
    fn a_wrong_password_or_a_bad_password_message_gets_no_session() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());
        let (_, reply) = sign_in(addr, b"e2e-user", &typed(b"test-password-1"));
        session_of(&reply);

        // A wrong password, typed or remembered.
        let (answer, reply) = sign_in(addr, b"e2e-user", &typed(b"test-password-2"));
        assert_eq!((answer, reply), (0x0B, vec![0x0A]));
        let (answer, reply) = sign_in(addr, b"e2e-user", &remembered(DIGEST_2));
        assert_eq!((answer, reply), (0x0B, vec![0x0A]));
        // The right digest with another password: not what the client sends.
        let message = typed_with(DIGEST_1, b"test-password-2");
        assert_eq!(sign_in(addr, b"e2e-user", &message), (0x0B, vec![0x0A]));
        // A digest that is none, for an account and for a new name; 0.21d's
        // password message.
        let upper = remembered(b"F5358B98AF5AC658C4A219F518BD0FA5ED2FFD65");
        assert_eq!(sign_in(addr, b"e2e-user", &upper), (0x0B, vec![0x0A]));
        let not_hex = remembered(&[b'z'; 40]);
        assert_eq!(sign_in(addr, b"newcomer", &not_hex), (0x0B, vec![0x0A]));
        let old = [&[15][..], b"test-password-1"].concat();
        assert_eq!(sign_in(addr, b"newcomer", &old), (0x0B, vec![0x0A]));
        assert_eq!(store.account_id_by_name("newcomer"), None);
        assert_eq!(store.session_count(), 1);

        // No user name, or one no account can have: refused before the
        // password.
        for name in [&b""[..], b"e2e-user\n", b"e2e\xe2\x80\xaeuser", b"e2e-\xffuser"] {
            let (answer, reply) = sign_in(addr, name, &remembered(DIGEST_1));
            assert_eq!((answer, reply), (0x0A, Vec::new()), "{name:?}");
        }
        assert_eq!(store.session_count(), 1);
    }

    #[test]
    fn a_client_that_says_a_patch_revision_signs_in_as_any_other() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());
        // Byte 7 of the version field, past the text's zero (client_patch.md §6).
        for (revision, user_name) in [(1, &b"e2e-user-1"[..]), (255, b"e2e-user-2")] {
            let (answer, reply) = sign_in_as(
                addr,
                &patched(revision),
                user_name,
                &typed(b"test-password-1"),
            );
            assert_eq!(answer, 0x0B, "revision {revision}");
            assert_eq!(
                reply,
                connection_info_bytes(session_of(&reply), [0x01, 0x00, 0x00, 0x7F])
            );
        }
        assert_eq!(store.session_count(), 2);
    }

    /// The version field of a game of patch `revision` (client_patch.md §6).
    fn patched(revision: u8) -> [u8; 8] {
        [b'0', b'.', b'2', b'6', b'g', b'0', 0, revision]
    }

    #[test]
    fn a_game_older_than_the_server_takes_is_told_its_version_is_outdated() {
        let store = Arc::new(SessionStore::new());
        let gate = RevisionGate {
            min: 11,
            exempt: vec!["bot-1".to_owned()],
        };
        let addr = start_gated(store.clone(), local_lobby(), gate);
        // Older ones, the unpatched exe (0) too: refused before the
        // password, with no account made and no session.
        for revision in [0, 4, 10] {
            let (answer, reply) = sign_in_as(
                addr,
                &patched(revision),
                b"old-game",
                &typed(b"test-password-1"),
            );
            assert_eq!((answer, reply), (0x22, Vec::new()), "revision {revision}");
        }
        assert_eq!(store.account_id_by_name("old-game"), None);
        assert_eq!(store.session_count(), 0);
        // The least revision and newer ones sign in.
        for (revision, user_name) in [(11, &b"current-game"[..]), (0x80, b"newer-game")] {
            let (answer, reply) = sign_in_as(
                addr,
                &patched(revision),
                user_name,
                &typed(b"test-password-1"),
            );
            assert_eq!(answer, 0x0B, "revision {revision}");
            assert_eq!(store.client_revision(session_of(&reply)), Some(revision));
        }
        // A test bot says no revision and is let in, whatever its case.
        let (answer, reply) = sign_in(addr, b"Bot-1", &typed(b"test-password-1"));
        assert_eq!(answer, 0x0B);
        assert_eq!(store.client_revision(session_of(&reply)), Some(0));
        assert_eq!(store.session_count(), 3);
    }

    #[test]
    fn another_builds_client_is_told_its_version_is_wrong() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());
        for version in [&b"0.21d"[..], b"0.26g", b"0.26g1", b"0.26g00", b""] {
            let (answer, reply) = sign_in_as(addr, version, b"e2e-user", &remembered(DIGEST_1));
            assert_eq!((answer, reply), (0x22, Vec::new()), "{version:?}");
        }
        // 0.100b's shorter sign-in is read whole too.
        let mut stream = TcpStream::connect(addr).unwrap();
        stream.write_all(b"\x01\x05a@b.c0.100b\0\0").unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        assert_eq!(answer, [0x22]);
        assert_eq!(store.account_id_by_name("e2e-user"), None);
        assert_eq!(store.session_count(), 0);
    }

    #[test]
    fn a_banned_account_and_a_banned_address_are_told_why() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());
        let (_, reply) = sign_in(addr, b"cheater", &remembered(DIGEST_1));
        let session = session_of(&reply);
        let id = store.account_id_by_name("cheater").unwrap();
        let ban = |reason: &str| session::Ban {
            until: None,
            reason: reason.into(),
            told: None,
        };
        store.ban_account(id, ban("<aimbot>"));
        assert!(store.has_ended(session));
        // Told only once the password is right, over TLS.
        let (answer, reply) = sign_in(addr, b"cheater", &remembered(DIGEST_1));
        assert_eq!(
            (answer, reply),
            (0x0B, vec![0x1E, BanReason::Cheating.id()])
        );
        let (_, reply) = sign_in(addr, b"cheater", &remembered(DIGEST_2));
        assert_eq!(reply, [0x0A]);
        // Each reason the client has, and none.
        for (reason, code, told) in [
            ("teamkilling", 0x1F, BanReason::Teamkilling),
            ("chat flood", 0x16, BanReason::Flood),
            ("", 0x1C, BanReason::Administration),
        ] {
            store.ban_account(id, ban(reason));
            let (_, reply) = sign_in(addr, b"cheater", &typed(b"test-password-1"));
            assert_eq!(reply, [code, told.id()], "{reason}");
        }
        // srp's reason after the code, and a ban that ends its seconds left.
        store.ban_account(id, ban("farm pressure"));
        let (_, reply) = sign_in(addr, b"cheater", &typed(b"test-password-1"));
        let told = |reply: &[u8]| BanTold::decode(&reply[1..]).unwrap();
        assert_eq!(
            told(&reply),
            BanTold {
                reason: BanReason::FarmPressure,
                end: BanEnd::Never
            }
        );
        store.ban_account(
            id,
            session::Ban {
                until: Some(unix_now() + 1800),
                reason: String::new(),
                told: None,
            },
        );
        let (_, reply) = sign_in(addr, b"cheater", &typed(b"test-password-1"));
        assert_eq!(reply[0], 0x1C);
        let BanEnd::In(left) = told(&reply).end else {
            panic!("{reply:?}")
        };
        assert!((1790..=1800).contains(&left), "{left}");
        assert_eq!(store.session_count(), 0);

        // A banned address: before the password, and nobody registers.
        store.ban_net(session::Net::parse("127.0.0.0/8").unwrap(), ban("insults"));
        let (answer, reply) = sign_in(addr, b"newcomer", &remembered(DIGEST_1));
        assert_eq!((answer, reply), (0x13, Vec::new()));
        assert_eq!(store.account_id_by_name("newcomer"), None);
    }

    #[test]
    fn closed_registration_refuses_new_names_only() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());
        let (_, reply) = sign_in(addr, b"veteran", &remembered(DIGEST_1));
        session_of(&reply);
        store.set_registrations_open(false);
        let (answer, reply) = sign_in(addr, b"newcomer", &typed(b"test-password-1"));
        assert_eq!((answer, reply), (0x0B, vec![0x20]));
        assert_eq!(store.account_id_by_name("newcomer"), None);
        let (_, reply) = sign_in(addr, b"veteran", &typed(b"test-password-1"));
        session_of(&reply);
        store.set_registrations_open(true);
        let (_, reply) = sign_in(addr, b"newcomer", &typed(b"test-password-1"));
        session_of(&reply);
    }

    #[test]
    fn five_wrong_passwords_lock_the_name_out_even_for_the_right_one() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store.clone(), local_lobby());
        let (_, reply) = sign_in(addr, b"guarded", &remembered(DIGEST_1));
        session_of(&reply);
        for _ in 0..session::MAX_FAILED_SIGN_INS {
            let (_, reply) = sign_in(addr, b"guarded", &remembered(DIGEST_2));
            assert_eq!(reply, [0x0A]);
        }
        // Locked out: the same answer as a wrong password, and no session.
        let (answer, reply) = sign_in(addr, b"Guarded", &remembered(DIGEST_1));
        assert_eq!((answer, reply), (0x0B, vec![0x0A]));
        assert_eq!(store.session_count(), 1);
        // Another name is not held back.
        let (_, reply) = sign_in(addr, b"other", &remembered(DIGEST_1));
        session_of(&reply);
    }

    #[test]
    fn a_client_from_elsewhere_is_sent_to_the_lobbys_public_address() {
        // `SRP_LOCAL_PEERS=off` with a public host: everyone gets that one.
        let lobby = Lobby::new(
            server("203.0.113.67", 1234, false),
            server("203.0.113.67", 1235, false),
        )
        .unwrap();
        let store = Arc::new(SessionStore::new());
        let addr = start(store, lobby);
        let (answer, reply) = sign_in(addr, b"e2e-user", &typed(b"test-password-1"));
        assert_eq!(answer, 0x0B);
        assert_eq!(
            reply,
            connection_info_bytes(session_of(&reply), [67, 113, 0, 203])
        );
    }

    #[test]
    fn only_a_sign_in_is_heard() {
        let store = Arc::new(SessionStore::new());
        let addr = start(store, local_lobby());
        // 0.21d's sign-out, and a cut sign-in: closed with no answer.
        for request in [&[0x02, 1, 2, 3, 4][..], &[0x01, 200, b'a']] {
            let mut stream = TcpStream::connect(addr).unwrap();
            stream.write_all(request).unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();
            let mut answer = Vec::new();
            let _ = stream.read_to_end(&mut answer);
            assert!(answer.is_empty());
        }
    }
}

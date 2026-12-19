//! The shooting range's online path, end to end, once: srp's servers (`srp::v026g::Stack`: login, lobby, match
//! server) and the web page beside them, in-process on free localhost ports, and a scripted 0.26g game.
//!
//! The game signs in, asks for the range as the lobby movie does (`SR1;...` through `find_players`), polls as the movie
//! does and gets `R1;prepare` and the link `range <token>` (`9E`). The test then plays the updater (a plain HTTP `GET`
//! of the setup, then `ready` with the port) and `srp_offline range` (`srp::range_host` in-process, fed exactly the
//! bytes the web page served). The game is sent to that host (`85`, `82`), joins it with the setup's match session,
//! plays a while against the eight targets, and leaves. Then the real server holds nothing of it: no match, no
//! result, no mark, and the account's stored rows as they were.
//!
//! The targets wear what Player vs Bots' bots would wear against the player's kit (its gear level's tier, each target
//! its role's first kit without pockets): checked on the static info the game gets, for the account's own gun in a
//! kit that holds only it and its round, and for a shop gun with parts picked to put the targets in another tier.
//!
//! The rule that the targets never attack is checked on everything the host relayed to the game for the whole run: a
//! target's input carries only `FORWARD`, `CROUCH` and a yaw turn (no fire, aim, melee, throw, reload, jump, use, no
//! pitch), and no target sends a profile input.
//!
//! The data: the test archive has no range map. Without `SRP_TEST_RANGE_GAME_DATA` the lobby is given a Team
//! Deathmatch map as its range map and the host's registry the 0.69d range's stations, as the lobby's and the host's
//! own tests do. With `SRP_TEST_RANGE_GAME_DATA=<server-game-data.db>` that data is this process's game data
//! (`game_data::init_from`, before anything reads a table), the lobby finds the range map itself
//! (`range::Config::from_env`, `maps::range_map`), the host plays the map's own stations, and the same steps run on
//! it. Each test prints which it ran on.
//!
//! What stands in for the game's world: the scripted client's simulation shows each target alive, standing at one
//! station each (posts first, then each loop's first corner), never moving; one crouched post's target is shown dead
//! and then alive in a new life. Where the real game puts a target (the map's respawn points) is the game's, not
//! the server's: it is not checked here.
//!
//! Every wait has a deadline; set `SRP_TEST_LOG` to see the servers' log.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lobby_server::v026g::range::{Config as RangeConfig, PREPARE_WAIT};
use lobby_server::v026g::test_client::{TestClient, request};
use login_server::sealed::test_key;
use match_server::v026g::drive::key;
use match_server::v026g::test_client::Client as MatchClient;
use match_server::v026g::{MatchEnd, static_id};
use session::LockExt;
use session::SessionStore;
use session::v026g::persist::GameRepository;
use session::v026g::range_setup::RangeSetup;
use session::v026g::{Account, GameAccounts, SqliteGameRepository};
use srp::range_host::{Failed, Host};
use srp::v026g::{Options, Stack};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::ClientState;
use survarium::v026g::lobby::client_model::Decoded;
use survarium::v026g::lobby::client_rules::{NO_STATIC_ID, connects_to_match};
use survarium::v026g::lobby::range::RANGE_START;
use survarium::v026g::maps::{self, MapId};
use survarium::v026g::match_msgs::ServerMessage;
use survarium::v026g::match_msgs::motion::Tail;
use survarium::v026g::match_msgs::players::PlayerState;
use survarium::v026g::loadouts::{BotRole, BotTier, POCKET_SLOTS};
use survarium::v026g::shooting_range::{
    MapStations, Stance, Stations, TARGETS, fixtures, target_equipment, target_profile, target_role,
};
use survarium::v026g::weapon_modules::{Fitted, Kind, Modules};
use survarium::v026g::{game_data, item_params, shop_offers};

/// The longest any one step may take.
const SOON: Duration = Duration::from_secs(10);
/// The real game data's file, for the run on the real range map.
const REAL_DATA_ENV: &str = "SRP_TEST_RANGE_GAME_DATA";
/// The stand-ins' range map: Team Deathmatch on level_01 (`maps_dict` id 117).
const STAND_IN_MAP: MapId = MapId::new(117);
/// Weapon 1's slot and weapon 2's.
const WEAPON_1: usize = 7;
const WEAPON_2: usize = 10;

// ------------------------------------------------------------------ the data

/// What the range is played on in this process.
enum Data {
    StandIns,
    Real(PathBuf),
}

/// The range's map and the stations its host plays.
struct Range {
    map: MapId,
    stations: &'static Stations,
}

/// The process's data, read once before anything else; the servers' log on stderr with `SRP_TEST_LOG`; the match
/// servers' snapshots out of the repository.
fn data() -> &'static Data {
    struct StderrLog;
    impl log::Log for StderrLog {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            eprintln!("[{}] {}", record.level(), record.args());
        }
        fn flush(&self) {}
    }
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        // SAFETY: every test of this file comes through here first, and nothing reads the environment yet.
        unsafe { std::env::set_var("SRP_SNAPSHOT_DIR", "off") };
        if std::env::var_os("SRP_TEST_LOG").is_some() && log::set_logger(&StderrLog).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
        match std::env::var_os(REAL_DATA_ENV).filter(|path| !path.is_empty()) {
            Some(path) => {
                let path = PathBuf::from(path);
                game_data::init_from(&path)
                    .unwrap_or_else(|error| panic!("{REAL_DATA_ENV}={}: {error}", path.display()));
                Data::Real(path)
            }
            None => Data::StandIns,
        }
    })
}

/// The range of this process's data.
fn range() -> &'static Range {
    static RANGE: OnceLock<Range> = OnceLock::new();
    RANGE.get_or_init(|| match data() {
        Data::StandIns => Range {
            map: STAND_IN_MAP,
            stations: Box::leak(Box::new(fixtures::donor_stations())),
        },
        Data::Real(_) => {
            let map = maps::range_map().expect("the real data has a range map").map();
            let MapStations::Read(stations) = map.shooting_range else {
                panic!("the range map's stations: {:?}", map.shooting_range)
            };
            Range { map: map.id, stations }
        }
    })
}

/// Says which data the test ran on.
fn announce(test: &str) {
    match data() {
        Data::StandIns => println!("{test}: on stand-ins (map {STAND_IN_MAP}, the 0.69d range's stations)"),
        Data::Real(path) => println!("{test}: on the real game data {} (range map {})", path.display(), range().map),
    }
}

// ------------------------------------------------------------- the servers

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "srp-range-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// srp's servers over a database in `dir`, the range's settings as `srp` reads them (the stand-ins' map named), and
/// the web page beside them: the stack and the page's address.
fn start(dir: &Path) -> (Stack, SocketAddr) {
    data();
    let store = SessionStore::with_repository(
        session::DEFAULT_GATHER_WINDOW,
        Box::new(session::persist::open_in(dir).expect("the database")),
    )
    .expect("the accounts");
    let accounts = GameAccounts::with_repository(Box::new(SqliteGameRepository::open_in(dir).expect("the 0.26g tables")))
        .expect("the 0.26g accounts");
    let mut options = Options::local();
    options.lobby.range = RangeConfig::from_env();
    if let Data::StandIns = data() {
        options.lobby.range.map = Some(STAND_IN_MAP);
    }
    assert!(options.lobby.range.enabled, "the range is on (SRP_SHOOTING_RANGE)");
    assert_eq!(options.lobby.range.map, Some(range().map), "the lobby's range map");
    let stack = Stack::start(Arc::new(store), Arc::new(accounts), options).expect("the servers");
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let web = listener.local_addr().unwrap();
    let (store, game) = (stack.store.clone(), stack.web_game());
    thread::spawn(move || {
        let admin = web_server::Admin {
            token: None,
            path: None,
            ips: Vec::new(),
            trust_proxy: false,
        };
        let _ = web_server::serve_on(&listener, store, admin, game);
    });
    (stack, web)
}

/// One `GET` as the updater sends it: the status line and the body.
fn get(web: SocketAddr, path: &str) -> (String, String, Vec<u8>) {
    let mut stream = TcpStream::connect(web).expect("the web page");
    stream.set_read_timeout(Some(SOON)).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").unwrap();
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let at = answer.windows(4).position(|window| window == b"\r\n\r\n").expect("an HTTP head");
    let head = String::from_utf8(answer[..at].to_vec()).expect("a text head");
    let status = head.lines().next().unwrap_or_default().to_owned();
    (status, head, answer[at + 4..].to_vec())
}

fn found(status: &str) -> bool {
    status.split(' ').nth(1) == Some("200")
}

fn not_found(status: &str) -> bool {
    status.split(' ').nth(1) == Some("404")
}

// ---------------------------------------------------------------- the game

/// The game's match link to the range's host.
struct MatchLink {
    server: SocketAddr,
    socket: UdpSocket,
    client: MatchClient,
    started: Instant,
}

/// One game: its lobby link, and its match link while it is at the range.
struct Game {
    name: &'static str,
    session: u32,
    revision: u8,
    lobby_addr: SocketAddr,
    socket: UdpSocket,
    lobby: TestClient,
    link: Option<MatchLink>,
    /// The `Match id` of the last static info it took.
    static_id: u32,
}

fn socket() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
    socket.set_nonblocking(true).unwrap();
    socket
}

impl Game {
    /// Signed in as a game of the newest patch (the late join's, above every released revision: a range game).
    fn signed_in(stack: &Stack, name: &'static str) -> Self {
        let revision = survarium::v026g::match_msgs::late_join::PATCH_REVISION;
        let reply = srp::bot::sign_in_with_revision(stack.login_addr, test_key().public(), name, "range-password-1", revision)
            .expect("the login server");
        assert_eq!(reply.answer, 0x0B, "the user name was not taken");
        let (session, lobby_addr) = reply.accepted().expect("a session and the lobby's address");
        assert_eq!(lobby_addr, stack.lobby_addr);
        let mut lobby = TestClient::new();
        lobby.sign_in(session, true);
        let mut game = Self {
            name,
            session,
            revision,
            lobby_addr,
            socket: socket(),
            lobby,
            link: None,
            static_id: NO_STATIC_ID,
        };
        game.until(SOON, "the sign-in pushes", |game| {
            let ids = &game.lobby.ids;
            ids.contains(&0x85) && ids.contains(&0xA1) && ids.iter().filter(|id| **id == 0xA3).count() == 2
        });
        assert!(game.lobby.model.is_signed_in());
        game
    }

    fn pump(&mut self) {
        let mut buffer = [0_u8; 2048];
        for datagram in self.lobby.poll(Instant::now()) {
            let _ = self.socket.send_to(&datagram, self.lobby_addr);
        }
        while let Ok((len, from)) = self.socket.recv_from(&mut buffer) {
            if from == self.lobby_addr {
                self.lobby.receive(&buffer[..len]);
            }
        }
        if let Some(link) = &mut self.link {
            for datagram in link.client.poll(link.started.elapsed().as_millis() as u64) {
                let _ = link.socket.send_to(&datagram, link.server);
            }
            while let Ok((len, from)) = link.socket.recv_from(&mut buffer) {
                if from == link.server {
                    link.client.receive(&buffer[..len]);
                }
            }
            if let Some(options) = &link.client.model.options {
                self.static_id = options.match_id;
            }
        }
    }

    /// Pumps until `done`, or fails with `what` after `limit`.
    fn until(&mut self, limit: Duration, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + limit;
        loop {
            self.pump();
            if done(self) {
                return;
            }
            if Instant::now() >= deadline {
                panic!(
                    "{}: timed out waiting for {what}; lobby faults {:?}, last lobby messages {:02X?}, match faults {:?}",
                    self.name,
                    self.lobby.faults,
                    self.lobby.ids.iter().rev().take(12).collect::<Vec<_>>(),
                    self.link.as_ref().map(|link| &link.client.faults)
                );
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn run_for(&mut self, time: Duration) {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.pump();
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn ask(&mut self, (id, body): (u8, Vec<u8>)) {
        self.lobby.send(id, &body);
    }

    /// What the lobby link took since the last call.
    fn take(&mut self) -> Vec<Decoded> {
        self.lobby.ids.clear();
        std::mem::take(&mut self.lobby.decoded)
    }

    fn client(&self) -> &MatchClient {
        &self.link.as_ref().expect("at the range").client
    }

    fn client_mut(&mut self) -> &mut MatchClient {
        &mut self.link.as_mut().expect("at the range").client
    }

    /// Nothing a real game would have dropped, misread or crashed on.
    fn assert_clean(&self) {
        assert_eq!(self.lobby.faults, Vec::<String>::new(), "{}", self.name);
        assert_eq!(self.lobby.waiting_in_order(), 0, "{}", self.name);
        assert_eq!(self.lobby.order_drops, 0, "{}", self.name);
        if let Some(link) = &self.link {
            assert_eq!(link.client.faults, Vec::<String>::new(), "{}", self.name);
        }
    }

    // ------------------------------------------------- the movie's requests

    /// The movie's ask: `4E 06 SR1;...`. It is never answered by itself: no search list, no row, no link, no match.
    fn ask_range(&mut self, text: &str) {
        self.take();
        self.ask(request::find_players(text));
        self.run_for(Duration::from_millis(800));
        let answered = self.take();
        assert!(
            answered.iter().all(|message| !matches!(
                message,
                Decoded::EloList(_) | Decoded::VideoLink { .. } | Decoded::Friendship(_) | Decoded::ConnectToMatch { .. }
            )),
            "an ask is answered by the polls alone: {answered:?}"
        );
    }

    /// The movie's poll (`3B 00 <RANGE_START> 1`): the `R1` row, the `9E` link before it if any, and everything the
    /// lobby link took meanwhile.
    fn poll(&mut self) -> Poll {
        self.take();
        self.ask(request::ranking(RANGE_START, 1));
        let is_answer = |message: &Decoded| {
            matches!(message, Decoded::EloList(rows) if rows.iter().any(|row| row.1 == RANGE_START))
        };
        self.until(SOON, "the poll's answer", |game| game.lobby.decoded.iter().any(is_answer));
        let decoded = self.take();
        let at = decoded.iter().position(is_answer).unwrap();
        let Decoded::EloList(rows) = &decoded[at] else { unreachable!() };
        let [(row, place, 0, 0)] = &rows[..] else {
            panic!("not one R1 row: {rows:?}");
        };
        assert_eq!(*place, RANGE_START);
        let mut links: Vec<String> = decoded[..at]
            .iter()
            .filter_map(|message| match message {
                Decoded::VideoLink { show, url } => {
                    assert!(!show, "the link is never shown");
                    Some(url.clone())
                }
                _ => None,
            })
            .collect();
        assert!(links.len() <= 1, "one link at most: {links:?}");
        assert!(
            decoded[at + 1..].iter().all(|message| !matches!(message, Decoded::VideoLink { .. })),
            "the link comes before the row"
        );
        Poll {
            link: links.pop(),
            row: row.clone(),
            decoded,
        }
    }
}

struct Poll {
    link: Option<String>,
    row: String,
    decoded: Vec<Decoded>,
}

/// The token of a link `range <32 lower-case hex digits>`.
fn token_of(link: &str) -> String {
    let token = link.strip_prefix("range ").unwrap_or_else(|| panic!("not a range link: {link:?}"));
    assert_eq!(token.len(), 32, "{link:?}");
    assert!(token.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')), "{link:?}");
    token.to_owned()
}

/// The `82` among `decoded`: `(host, port, match id, team, match session)`.
fn connect_of(decoded: &[Decoded]) -> Option<(String, u16, u32, u8, u32)> {
    decoded.iter().rev().find_map(|message| match message {
        Decoded::ConnectToMatch {
            host,
            port,
            match_id,
            team,
            match_session,
        } => Some((host.clone(), *port, *match_id, *team, *match_session)),
        _ => None,
    })
}

fn account(stack: &Stack, name: &str) -> (u32, Account) {
    let id = stack.store.account_id_by_name(name).expect("an account");
    let account = stack.accounts.get(id).expect("a 0.26g account").locked().clone();
    (id, account)
}

/// The account's row as the database file has it, everything held written first.
fn stored_row(stack: &Stack, dir: &Path, id: u32) -> Account {
    stack.accounts.flush();
    let mut repository = SqliteGameRepository::open_in(dir).expect("the 0.26g tables again");
    let rows = repository.load_all().expect("the rows");
    rows.into_iter().find(|(row, _)| *row == id).map(|(_, account)| account).expect("the account's row")
}

// ------------------------------------------------------------------ the host

/// The host's standard output: every write, as it comes.
struct Output(mpsc::Sender<Vec<u8>>);

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let _ = self.0.send(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// `srp_offline range` on `bytes` (the setup the updater fetched): the host's port, from its one line `ready <port>`,
/// and its thread.
fn host(bytes: &[u8]) -> (u16, JoinHandle<Result<MatchEnd, Failed>>) {
    let setup = RangeSetup::decode(bytes).expect("the host reads the setup");
    let bound = match data() {
        Data::StandIns => Host::bind_with(&setup, |registry| registry.with_range_stations(range().stations)),
        Data::Real(_) => Host::bind(&setup),
    }
    .expect("the range match");
    let port = bound.port();
    // The game that connects is of the data's newest patch, as `srp_offline range` takes it.
    let revision = lobby_server::v026g::newest_patch_revision(game_data::shared());
    let (output, written) = mpsc::channel();
    let hosting = thread::spawn(move || bound.serve(Output(output), revision, srp::range_host::NO_GAME));
    // The host drops its output once the line is written: this ends then, with everything it wrote.
    let line = String::from_utf8(written.iter().flatten().collect()).expect("text");
    assert_eq!(line, format!("ready {port}\n"), "the one line the host writes");
    (port, hosting)
}

// -------------------------------------------------------------- the targets

/// A target's alive head, of a profile of `items` items: made through the head's reader from the bytes of an empty
/// pickup record (version 8, the rest 0).
fn alive_head(items: usize) -> PlayerState {
    let mut bytes = vec![0_u8; PlayerState::head_len(items)];
    bytes[2] = 8;
    let mut head = PlayerState::read(&bytes, items).expect("a player state's head");
    head.items = vec![1; items];
    head.alive = true;
    head
}

/// The body of a target standing at `at` (the map's frame) in its life spawned at `life` ms.
fn standing_at(at: [f32; 3], life: u32) -> Tail {
    Tail {
        time_ms: 0,
        speed: 0.0,
        health: 1.0,
        inserted_time_ms: life,
        // The capsule's centre, in the physics' frame (z mirrored).
        physics_position: Some([at[0], at[1] + 0.9, -at[2]]),
        crouching: false,
        sprinting: false,
        recent_hits: Vec::new(),
        leg_damage_ends: [None, None],
        leg_last_hits: [0; 2],
    }
}

/// What a target at a station does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Standing,
    Crouched,
    Walker,
}

/// Each target's station, by place (1 to 8): the posts in order, then each loop's first corner.
fn stations_of(stations: &Stations) -> Vec<([f32; 3], Role)> {
    let posts = stations.posts().iter().map(|post| {
        let role = match post.stance {
            Stance::Standing => Role::Standing,
            Stance::Crouched => Role::Crouched,
        };
        (post.position, role)
    });
    let loops = stations.loops().iter().map(|lp| (lp.corners()[0], Role::Walker));
    posts.chain(loops).collect()
}

/// Every input the host relayed to the game, of every target place, for the whole run: only `FORWARD`, `CROUCH` and a
/// yaw turn, on the 50 ms grid; no profile input. The count of inputs checked.
fn assert_targets_only_move(client: &MatchClient) -> usize {
    let own = client.model.local_index.expect("its own place");
    let allowed = key::FORWARD | key::CROUCH;
    let mut checked = 0;
    let mut check = |player: u8, actions: u32, rotation: [u8; 4], what: &dyn std::fmt::Debug| {
        assert_ne!(player, own, "its own input relayed back: {what:?}");
        assert!((1..=TARGETS as u8).contains(&player), "an input of no target: {what:?}");
        assert_eq!(actions & !allowed, 0, "target {player} sent keys besides forward and crouch: {what:?}");
        assert_eq!(rotation[2..], [0, 0], "target {player} turned its pitch: {what:?}");
        checked += 1;
    };
    for message in &client.taken {
        match message {
            ServerMessage::InputRelay { player, input } => {
                assert_eq!(input.time.ms, None, "on the 50 ms grid: {message:?}");
                check(*player, input.actions, input.rotation, message);
            }
            ServerMessage::InputsRelay { inputs, .. } => {
                for input in inputs {
                    check(input.player, input.actions, input.rotation, message);
                }
            }
            ServerMessage::ProfileInputRelay { .. } => panic!("a target's profile input: {message:?}"),
            _ => {}
        }
    }
    checked
}

/// The actions of every input relayed for `place`, in order, each as it came (the batches' too).
fn actions_of(client: &MatchClient, place: u8) -> Vec<u32> {
    let mut actions = Vec::new();
    for message in &client.taken {
        match message {
            ServerMessage::InputRelay { player, input } if *player == place => actions.push(input.actions),
            ServerMessage::InputsRelay { inputs, .. } => {
                actions.extend(inputs.iter().filter(|input| input.player == place).map(|input| input.actions));
            }
            _ => {}
        }
    }
    actions
}

// ----------------------------------------------------------- one range, whole

/// The gun a range is asked with, and what the setup must carry of it.
enum Gun {
    /// The account's own item, as it is.
    Owned { dict: u16, item: u32 },
    /// A shop gun the account does not own, stock, with what the text fits: `part`, a visual part, or none.
    Sandbox { dict: u16, part: Option<u16> },
}

/// Steps 2 to 8 of one range asked with `text` (step 1, by the caller), from its first poll's answer `first`: the
/// polls, the updater's `GET`, the host, `ready`, the game sent to it and let in, play (with one death and return),
/// the leave. `busy_ask`: while at the range, the same ask again (step 9).
fn one_range(stack: &Stack, web: SocketAddr, game: &mut Game, text: &str, first: Poll, gun: &Gun, busy_ask: bool) -> BotTier {
    let range = range();
    // ---- 2. The polls: `prepare`, the link just before the first one, and only then.
    assert_eq!(first.row, "R1;prepare", "{text}");
    let token = token_of(&first.link.expect("the link (9E) before the first prepare"));
    let again = game.poll();
    assert_eq!((again.link, again.row.as_str()), (None, "R1;prepare"), "the link once");
    assert_eq!(stack.registry.match_count(), 0, "the real server makes no match");

    // ---- 3. The updater: the setup once, by its token, over HTTP.
    let (status, head, bytes) = get(web, &format!("/range/{token}"));
    assert!(found(&status), "{status}");
    assert!(head.to_ascii_lowercase().contains("content-type: application/octet-stream"), "{head}");
    assert!(!bytes.is_empty() && bytes.len() <= 65_536, "{} bytes", bytes.len());
    let (status, _, _) = get(web, &format!("/range/{token}"));
    assert!(not_found(&status), "a second GET of the setup: {status}");
    let setup = RangeSetup::decode(&bytes).expect("a setup");
    assert_eq!((setup.match_session, setup.map), (game.session, range.map), "the setup's session and map");
    assert!(setup.match_id != 0 && setup.match_id & 0x8000_0000 == 0, "{:#x}", setup.match_id);
    assert_ne!(static_id(setup.match_id), game.static_id, "a match id the game has not just played");
    let kit = &setup.profile.kits[0];
    let (gun_index, _) = kit.slots[WEAPON_1].expect("the tested gun as weapon 1");
    assert!(kit.slots[WEAPON_2].is_none(), "no weapon 2");
    let tested = &setup.profile.items[usize::from(gun_index)];
    match *gun {
        Gun::Owned { dict, item } => assert_eq!((tested.dict_id, tested.instance_id), (dict, item), "the owned gun"),
        Gun::Sandbox { dict, part } => {
            assert_eq!(tested.dict_id, dict, "the shop gun");
            // Stock: no rolled modification. A visual part goes to the game as its modification too
            // (`session::v026g::wire::part_modifications`), and that is all it carries.
            let parts: Vec<(u32, bool)> = part
                .map(|part| {
                    let set = Dictionary::shared().part_set(dict).expect("the gun's parts");
                    (set.fits[&part].modification, false)
                })
                .into_iter()
                .collect();
            assert_eq!(tested.modifications, parts, "a stock gun with its part");
        }
    }

    // ---- 4. `srp_offline range` on exactly those bytes: `ready <port>`.
    let (port, hosting) = host(&bytes);

    // ---- 5. The updater's `ready`: "match found", then `82` to the host, with the setup's match id and session.
    let (status, _, body) = get(web, &format!("/range/{token}/ready?port={port}"));
    assert!(found(&status) && body.is_empty(), "{status}");
    let mut seen = Vec::new();
    let starting = game.poll();
    assert_eq!((starting.link.as_deref(), starting.row.as_str()), (None, "R1;starting"));
    seen.extend(starting.decoded);
    game.until(SOON, "connect_to_match", |game| connect_of(&game.lobby.decoded).is_some());
    seen.extend(game.take());
    let connect = seen.iter().position(|message| matches!(message, Decoded::ConnectToMatch { .. })).unwrap();
    let order_id = seen[..connect]
        .iter()
        .find_map(|message| match message {
            Decoded::ClientState {
                state: ClientState::InQueue { place: 0, order_id, .. },
                ..
            } => Some(*order_id),
            _ => None,
        })
        .expect("\"match found\" (85, place 0) before the 82");
    assert_eq!(
        connect_of(&seen),
        Some(("127.0.0.1".to_owned(), port, setup.match_id, 0, game.session)),
        "the 82"
    );
    assert_eq!(seen.iter().filter(|message| matches!(message, Decoded::ConnectToMatch { .. })).count(), 1);
    let (status, _, _) = get(web, &format!("/range/{token}/ready?port={port}"));
    assert!(not_found(&status), "a second ready: {status}");
    assert_eq!(game.poll().row, "R1;starting");
    assert_eq!(stack.registry.match_count(), 0, "the real server makes no match");

    // ---- 6. The game acts on the 82 and joins the host with that session.
    assert!(
        connects_to_match(game.static_id, setup.match_id),
        "a game holding the static info {:#x} does nothing on an 82 for {:#x}",
        game.static_id,
        setup.match_id
    );
    assert!(survarium::v026g::match_msgs::late_join::spoken_by(game.revision));
    let mut client = MatchClient::growing(game.session, 1 + TARGETS, range.map);
    client.connect();
    game.link = Some(MatchLink {
        server: SocketAddr::from(([127, 0, 0, 1], port)),
        socket: socket(),
        client,
        started: Instant::now(),
    });
    game.until(SOON, "the static info", |game| game.client().model.options.is_some());
    let options = game.client().model.options.clone().unwrap();
    assert_eq!(options.match_id, static_id(setup.match_id), "the setup's match, as any match's static info has it");
    assert_eq!(options.map.map().id, range.map, "the range's map");
    if let Data::Real(_) = data() {
        assert_eq!(
            Some(options.map.map().id),
            maps::range_map().map(|map| map.map().id),
            "the data's range map"
        );
    }
    assert_eq!(game.client().model.local_index, Some(0), "the player's place");
    assert_eq!(options.players.len(), 1 + TARGETS);
    let player = &options.players[0];
    assert_eq!((player.name.as_str(), player.team), (game.name, 0));
    let held = |profile: &survarium::v026g::match_msgs::static_info::MatchProfile| {
        let (index, _) = profile.kits[0].slots[WEAPON_1].expect("weapon 1");
        profile.items[usize::from(index)].dict_id
    };
    assert_eq!(held(player), tested.dict_id, "the tested gun in the player's hands");
    assert!(player.kits[0].slots[WEAPON_2].is_none(), "no weapon 2");
    // The targets: Player vs Bots' outfit of the tier of the kit the setup carries, each its role's.
    let equipment = target_equipment(&setup.profile);
    let gear = survarium::v026g::bot_skills::profile_gear_level(&setup.profile);
    let artefact_power = survarium::v026g::skills::modifier_index("artefact_power").expect("a modifier");
    for (slot, held) in setup.profile.kits[0].slots.iter().enumerate() {
        let Some((index, count)) = held else { continue };
        let dict = setup.profile.items[usize::from(*index)].dict_id;
        let name = Dictionary::shared().item(dict).map_or("?", |item| item.name.as_str());
        let level = item_params::item_params(dict).map_or(0, |params| params.match_making_level);
        println!("{text}: the player's slot {slot}: {name} ({dict}) x{count}, match making level {level}");
    }
    assert_eq!(equipment.tier, BotTier::of_gear(gear), "the tier of gear level {gear}");
    println!("{text}: the player's gear level {gear}, the targets' tier {}", equipment.tier);
    let mut roles = Vec::new();
    for n in 1..=TARGETS {
        let (target, outfit) = (&options.players[n], target_profile(n, equipment));
        assert_eq!((target.name.as_str(), target.team, target.clan_tag.as_str()), (outfit.name.as_str(), 1, ""), "place {n}");
        let dicts = |profile: &survarium::v026g::match_msgs::static_info::MatchProfile| {
            profile.items.iter().map(|item| item.dict_id).collect::<Vec<_>>()
        };
        assert_eq!(dicts(target), dicts(&outfit), "target {n}'s items");
        assert_eq!(target.kits.len(), 1, "target {n}: one kit");
        assert_eq!(target.kits[0].slots, outfit.kits[0].slots, "target {n}'s kit");
        // Its skills: the outfit's, but the match's Keeper of the Artifacts draw, which the match writes into every
        // kit of every place (`keeper::give`, modifier 40 bits 9 to 11).
        let skills = |profile: &survarium::v026g::match_msgs::static_info::MatchProfile| {
            let mut modifiers = profile.kits[0].modifiers;
            modifiers[artefact_power] = (modifiers[artefact_power] as u32 & !(7 << 9)) as f32;
            modifiers
        };
        assert_eq!(skills(target), skills(&outfit), "target {n}'s skills");
        // Its role's gun of the tier, armour, nothing in a pocket.
        let role = target_role(n);
        roles.push(role);
        let weapon = Dictionary::shared().item(held(target)).map(|item| item.name.clone());
        assert_eq!(weapon.as_deref(), Some(equipment.tier.gear().of_kit(role, equipment.rusher).weapon), "target {n}'s gun");
        let kit = &target.kits[0];
        assert!((0..WEAPON_1).any(|slot| kit.slots[slot].is_some()), "target {n} wears armour");
        assert!(POCKET_SLOTS.iter().all(|&slot| kit.slots[usize::from(slot)].is_none()), "target {n}: nothing in a pocket");
    }
    assert!(BotRole::ALL.iter().all(|role| roles.contains(role)), "every role at the range: {roles:?}");

    // The game's world shows each target alive at one station each; then it loads, and all enter.
    let stations = stations_of(range.stations);
    assert_eq!(stations.len(), TARGETS, "one station a target: {} posts, {} loops", range.stations.posts().len(), range.stations.loops().len());
    {
        let sim = &mut game.client_mut().sim;
        for (place, &(at, _)) in (1..=TARGETS).zip(&stations) {
            sim.player_states[place] = Some(alive_head(options.players[place].items.len()));
            sim.player_tails[place] = Some(standing_at(at, 100));
        }
    }
    game.client_mut().ready();
    game.until(SOON, "the player and the eight targets in", |game| {
        let mut entered = game.client().entered();
        entered.sort_unstable();
        game.client().model.is_synced() && entered == (0..=TARGETS as u8).collect::<Vec<_>>()
    });

    // ---- 7. Play: each target plays its station's role, as the worlds the game uploads show it.
    game.until(Duration::from_secs(30), "every target at its station's role", |game| {
        (1..=TARGETS).zip(&stations).all(|(place, &(_, role))| {
            let actions = actions_of(game.client(), place as u8);
            match role {
                Role::Standing => true,
                Role::Crouched => actions.contains(&key::CROUCH),
                Role::Walker => actions.contains(&key::FORWARD),
            }
        })
    });
    for (place, &(_, role)) in (1..=TARGETS).zip(&stations) {
        let actions = actions_of(game.client(), place as u8);
        match role {
            Role::Standing => assert!(actions.iter().all(|&keys| keys == 0), "target {place} at a standing post: {actions:?}"),
            Role::Crouched => assert!(actions.iter().all(|&keys| keys == key::CROUCH), "target {place} at a crouched post: {actions:?}"),
            Role::Walker => assert!(actions.contains(&key::FORWARD), "target {place} on a loop: {actions:?}"),
        }
    }
    // A target's death and return: a crouched post's target is shown dead, lets its keys go, and crouches again in
    // its new life.
    if let Some(index) = stations.iter().position(|&(_, role)| role == Role::Crouched) {
        let place = index + 1;
        let before = actions_of(game.client(), place as u8).len();
        {
            let sim = &mut game.client_mut().sim;
            if let Some(head) = sim.player_states[place].as_mut() {
                head.alive = false;
            }
            sim.player_tails[place] = None;
        }
        game.until(Duration::from_secs(15), "the dead target's keys let go", |game| {
            actions_of(game.client(), place as u8)[before..].contains(&0)
        });
        let dead = actions_of(game.client(), place as u8).len();
        let life = game.client().clock() / 50 * 50;
        {
            let sim = &mut game.client_mut().sim;
            if let Some(head) = sim.player_states[place].as_mut() {
                head.alive = true;
            }
            sim.player_tails[place] = Some(standing_at(stations[index].0, life));
        }
        game.until(Duration::from_secs(15), "the target back at its post", |game| {
            actions_of(game.client(), place as u8)[dead..].contains(&key::CROUCH)
        });
    } else {
        println!("no crouched post: no death and return played");
    }
    game.run_for(Duration::from_secs(3));
    assert!(game.client().uploads >= 3, "the initial world and two more: {}", game.client().uploads);
    assert!(game.client().upload_requests >= 2, "{}", game.client().upload_requests);
    let checked = assert_targets_only_move(game.client());
    assert!(checked >= 3, "inputs checked: {checked}");
    assert!(!game.client().closed && !hosting.is_finished(), "the range plays on");
    assert_eq!(stack.registry.match_count(), 0, "the real server makes no match");
    game.assert_clean();

    // ---- 9 (busy). An ask while at the range: the mark stays, the answer is still `starting`, no new link, no 82.
    if busy_ask {
        game.ask_range(text);
        let busy = game.poll();
        assert_eq!((busy.link.as_deref(), busy.row.as_str()), (None, "R1;starting"), "an ask while at the range");
        game.run_for(Duration::from_millis(1500));
        let later = game.take();
        assert!(connect_of(&busy.decoded).is_none() && connect_of(&later).is_none(), "no second 82");
    }

    // ---- 8. Esc, Leave: the match link's leave, then `31` on the lobby link. The host is over.
    game.client_mut().leave();
    game.take();
    game.ask(request::leave(order_id, true));
    game.until(Duration::from_secs(30), "the host's end", |_| hosting.is_finished());
    assert_eq!(hosting.join().expect("no panic"), Ok(MatchEnd::Deserted), "the host's result");
    game.run_for(Duration::from_millis(1500));
    let back = game.take();
    assert!(
        back.iter().any(|message| matches!(message, Decoded::ClientState { state: ClientState::Lobby, .. })),
        "85 state 0 after the leave: {back:?}"
    );
    assert!(!back.iter().any(|message| matches!(message, Decoded::MatchStats { .. })), "no results screen");
    // The rule once more over everything the link took, to its end.
    let checked = assert_targets_only_move(game.client());
    println!("{text}: {checked} relayed target inputs checked, every one only forward, crouch and a yaw turn");
    game.assert_clean();
    game.link = None;
    let none = game.poll();
    assert_eq!((none.link, none.row.as_str()), (None, "R1;none"), "the mark is gone");
    assert_eq!(stack.registry.match_count(), 0);
    assert!(stack.results.find(setup.match_id).is_none(), "no result settled");
    game.assert_clean();
    equipment.tier
}

/// A shop gun the account does not own, with a visual part and, where one fits beside it, a scope: the movie's
/// sandbox asks, the guns of the highest `match_making_level` first when `highest`, else the lowest first. Data with no part sets: stock shop guns with nothing fitted.
fn sandbox_asks(account: &Account, highest: bool) -> Vec<(u16, Option<u16>, String)> {
    let dictionary = Dictionary::shared();
    let modules = Modules::shared();
    let level = |gun: u16| item_params::item_params(gun).map_or(0, |params| params.match_making_level);
    let mut seen = Vec::new();
    let mut asks = Vec::new();
    let mut bare = Vec::new();
    for price in shop_offers::price_list() {
        let gun = price.dict_id;
        if seen.contains(&gun)
            || account.inventory.iter().any(|item| item.dict_id == gun)
            || !dictionary.fits(gun, WEAPON_1 as u8)
            || !item_params::item_params(gun).is_some_and(|params| params.gun.is_some())
        {
            continue;
        }
        seen.push(gun);
        let Some(set) = dictionary.part_set(gun) else {
            bare.push((gun, None, format!("SR1;{gun};0;0;0;0;0;0;0;")));
            continue;
        };
        let fitting = set.fits.keys().copied().find(|&part| {
            dictionary.item(part).is_some() && modules.check_selection(set, &[part], Fitted::default()).is_ok()
        });
        let Some(part) = fitting else { continue };
        let scope = modules
            .fits(gun)
            .into_iter()
            .find(|&(module, kind)| {
                matches!(kind, Kind::Scope)
                    && dictionary.item(module).is_some()
                    && modules.check_selection(set, &[part], Fitted::default().with(Kind::Scope, Some(module))).is_ok()
            })
            .map_or(0, |(module, _)| module);
        asks.push((gun, Some(part), format!("SR1;{gun};0;{scope};0;0;0;0;0;{part}")));
    }
    // The highest guns first (`highest`), else the lowest: the targets' tier is then another than the owned gun's.
    let order = |gun: u16| if highest { std::cmp::Reverse((level(gun), gun)) } else { std::cmp::Reverse((u8::MAX - level(gun), gun)) };
    asks.sort_by_key(|&(gun, _, _)| order(gun));
    bare.sort_by_key(|&(gun, _, _)| order(gun));
    if asks.is_empty() {
        // The test archive has no part sets: a stock shop gun with nothing fitted. The real data has them
        // (asserted by the caller).
        println!("no shop gun with parts in this data: the sandbox ask is a stock shop gun with nothing fitted");
        return bare;
    }
    asks
}

// ------------------------------------------------------------------ tests

/// Steps 1 to 9 (busy): the account's own gun, then a shop gun with parts, and nothing of the account changed.
#[test]
fn a_range_online_from_the_ask_to_the_leave_with_an_owned_gun_then_a_sandbox_gun() {
    announce("the online range");
    let dir = temp_dir("online");
    let (stack, web) = start(&dir);
    let mut game = Game::signed_in(&stack, "RangeShooter");
    game.run_for(Duration::from_millis(1500));
    // The active kit holds only its gun and that gun's round (no armour, no pocket): the targets' tier is then the
    // gun's, and the sandbox gun below is picked to put them in another.
    {
        let (id, _) = account(&stack, game.name);
        let shared = stack.accounts.get(id).expect("the account");
        let mut account = shared.locked();
        let active = account.active().map(|kit| kit.id).expect("an active kit");
        let at = account.kit_index(active).expect("its kit");
        let kit = &mut account.kits[at];
        for (slot, held) in kit.slots.iter_mut().enumerate() {
            if slot != WEAPON_1 && slot != 8 {
                *held = None;
            }
        }
    }
    let (id, account) = account(&stack, game.name);
    let row = stored_row(&stack, &dir, id);

    // ---- 1. The account's own gun, as it is: the first kit's weapon 1.
    let item = account.kits[0].slots[WEAPON_1].expect("the starter's gun").item_id;
    let dict = account.item(item).expect("its item").dict_id;
    let text = format!("SR1;{dict};{item}");
    game.ask_range(&text);
    let first = game.poll();
    let owned_tier = one_range(&stack, web, &mut game, &text, first, &Gun::Owned { dict, item }, true);

    // ---- 1 again, and the second ask is taken: a shop gun with a part (and a scope where one fits), stock. The
    // candidates are picked by the game data's fitting rules; one the lobby refuses as no ask (2) is passed over.
    let asks = sandbox_asks(&account, owned_tier != BotTier::High);
    assert!(!asks.is_empty(), "a shop gun with parts");
    let mut played = None;
    for (gun, part, text) in asks.iter().take(8) {
        game.ask_range(text);
        let answer = game.poll();
        match answer.row.as_str() {
            "R1;prepare" => {
                played = Some((*gun, *part, text.clone(), answer));
                break;
            }
            "R1;no;2" => println!("{text}: refused as no ask (2); the next"),
            other => panic!("{text}: {other}"),
        }
    }
    let (gun, part, text, first) = played.expect("a sandbox ask the lobby takes");
    println!("the sandbox gun: {text}");
    if let Data::Real(_) = data() {
        assert!(part.is_some(), "on the real data the sandbox gun carries a part: {text}");
    }
    let sandbox_tier = one_range(&stack, web, &mut game, &text, first, &Gun::Sandbox { dict: gun, part }, false);
    assert_ne!(sandbox_tier, owned_tier, "the shop's highest gun puts the targets in another tier");

    // Nothing of the account was charged, worn, saved or settled.
    let (_, after) = self::account(&stack, game.name);
    assert_eq!(after, account, "the account in memory");
    assert_eq!(stored_row(&stack, &dir, id), row, "the account's stored row");
    game.assert_clean();
    stack.stop();
}

/// Step 9: the updater's `failed` (its host did not say ready) reaches the movie as `R1;no;5`; nothing is sent to a
/// match, the token is done, and the next ask is taken.
#[test]
fn a_host_that_did_not_start_is_code_5_and_the_next_ask_is_taken() {
    announce("the range's failed host");
    let dir = temp_dir("failed");
    let (stack, web) = start(&dir);
    let mut game = Game::signed_in(&stack, "RangeFailed");
    let (_, account) = account(&stack, game.name);
    let item = account.kits[0].slots[WEAPON_1].expect("the starter's gun").item_id;
    let text = format!("SR1;{};{item}", account.item(item).unwrap().dict_id);
    game.ask_range(&text);
    let token = token_of(&game.poll().link.expect("the link"));
    let (status, _, _) = get(web, &format!("/range/{token}"));
    assert!(found(&status), "{status}");
    let (status, _, _) = get(web, &format!("/range/{token}/failed?code=2"));
    assert!(found(&status), "{status}");
    let refused = game.poll();
    assert_eq!(refused.row, "R1;no;5");
    game.run_for(Duration::from_millis(1500));
    assert!(connect_of(&refused.decoded).is_none() && connect_of(&game.take()).is_none(), "no 82");
    let (status, _, _) = get(web, &format!("/range/{token}/ready?port=47000"));
    assert!(not_found(&status), "the token is done: {status}");
    game.ask_range(&text);
    let next = game.poll();
    assert_eq!(next.row, "R1;prepare");
    assert_ne!(token_of(&next.link.expect("a new link")), token);
    assert_eq!(stack.registry.match_count(), 0);
    game.assert_clean();
    stack.stop();
}

/// Step 9: a host that never reports ready: the lobby's own deadline (`PREPARE_WAIT`, 60 s, waited for in real time:
/// the stack runs on the real clock and the lobby has no other) ends it with `R1;no;7`, and the token is withdrawn.
#[test]
fn a_host_that_never_says_ready_is_code_7_at_the_lobbys_deadline() {
    announce("the range's silent host");
    let dir = temp_dir("silent");
    let (stack, web) = start(&dir);
    let mut game = Game::signed_in(&stack, "RangeSilent");
    let (_, account) = account(&stack, game.name);
    let item = account.kits[0].slots[WEAPON_1].expect("the starter's gun").item_id;
    let text = format!("SR1;{};{item}", account.item(item).unwrap().dict_id);
    game.ask_range(&text);
    let asked = Instant::now();
    let token = token_of(&game.poll().link.expect("the link"));
    // The updater fetches the setup and its host never says ready; the movie polls once a second.
    let (status, _, _) = get(web, &format!("/range/{token}"));
    assert!(found(&status), "{status}");
    let row = loop {
        let row = game.poll().row;
        if row != "R1;prepare" || asked.elapsed() > PREPARE_WAIT + Duration::from_secs(15) {
            break row;
        }
        game.run_for(Duration::from_secs(1));
    };
    assert_eq!(row, "R1;no;7", "after {:?}", asked.elapsed());
    assert!(asked.elapsed() >= PREPARE_WAIT - Duration::from_secs(1), "{:?}", asked.elapsed());
    let (status, _, _) = get(web, &format!("/range/{token}/ready?port=47001"));
    assert!(not_found(&status), "the token is withdrawn: {status}");
    assert!(connect_of(&game.take()).is_none());
    assert_eq!(stack.registry.match_count(), 0);
    game.assert_clean();
    stack.stop();
}

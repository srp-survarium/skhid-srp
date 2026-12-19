//! The shooting range's local host (`srp_offline range`, `srp::range_host`) in-process: a setup in, `ready <port>` out
//! and nothing else, the one game of the setup's session let in (the match server's scripted client over UDP), the
//! static info under the setup's match id, the targets in, and the host back when the game leaves; a game of another
//! session is turned away; nobody coming ends it.
//!
//! The test data has no range map: the host's registry is given the 0.69d range's stations
//! (`MatchRegistry::with_range_stations`), and the range is played on level_01's Team Deathmatch.

use std::io::{self, Write};
use std::net::{SocketAddr, UdpSocket};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use match_server::v026g::test_client::Client as MatchClient;
use match_server::v026g::{MatchEnd, static_id};
use session::v026g::range_setup::RangeSetup;
use srp::range_host::{Failed, Host};
use survarium::v026g::dictionary::{Dictionary, MapId};
use survarium::v026g::lobby::client_rules::{NO_STATIC_ID, connects_to_match};
use survarium::v026g::loadouts;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::shooting_range::{Stations, TARGETS, fixtures};
use survarium::v026g::skills::MODIFIERS;

/// Team Deathmatch on level_01 (`maps_dict` id 117).
const MAP: MapId = MapId::new(117);
/// The setup's match id and match session, as the real lobby drew them.
const MATCH_ID: u32 = 0x2468_ace1;
const SESSION: u32 = 0x5eed_0001;

fn stations() -> &'static Stations {
    Box::leak(Box::new(fixtures::donor_stations()))
}

/// A setup as the real server hands it over: its bytes, read back.
fn setup() -> RangeSetup {
    // The stock account's kit: its pistol and a clip of its round.
    let profile = MatchProfile::from_loadout("Shooter", 0, loadouts::starter(), [0.0; MODIFIERS], Dictionary::shared(), 1);
    let setup = RangeSetup {
        match_id: MATCH_ID,
        match_session: SESSION,
        map: MAP,
        profile,
    };
    RangeSetup::decode(&setup.encode()).expect("a setup")
}

fn bind(setup: &RangeSetup) -> Result<Host, String> {
    Host::bind_with(setup, |registry| registry.with_range_stations(stations()))
}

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

/// A game's match link: the scripted client on a socket of its own.
struct Game {
    client: MatchClient,
    socket: UdpSocket,
    server: SocketAddr,
    started: Instant,
}

impl Game {
    fn connect(session: u32, port: u16) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
        socket.set_nonblocking(true).unwrap();
        let mut client = MatchClient::growing(session, 1 + TARGETS, MAP);
        client.connect();
        Self {
            client,
            socket,
            server: SocketAddr::from(([127, 0, 0, 1], port)),
            started: Instant::now(),
        }
    }

    fn pump(&mut self) {
        let mut buffer = [0_u8; 2048];
        for datagram in self.client.poll(self.started.elapsed().as_millis() as u64) {
            let _ = self.socket.send_to(&datagram, self.server);
        }
        while let Ok((len, from)) = self.socket.recv_from(&mut buffer) {
            if from == self.server {
                self.client.receive(&buffer[..len]);
            }
        }
    }

    /// Pumps until `done`, for `limit` at most: whether it came.
    fn until(&mut self, limit: Duration, done: impl Fn(&Self) -> bool) -> bool {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline {
            self.pump();
            if done(self) {
                return true;
            }
            thread::sleep(Duration::from_millis(5));
        }
        false
    }
}

/// The ready line: `ready <port>\n`, the port with no leading zero, and nothing written after it.
fn ready_port(output: &mpsc::Receiver<Vec<u8>>) -> u16 {
    // The host drops its output once the line is written: this ends then, with everything it wrote.
    let written: Vec<u8> = output.iter().flatten().collect();
    let line = String::from_utf8(written).expect("text");
    let port: u16 = line
        .strip_prefix("ready ")
        .and_then(|rest| rest.strip_suffix('\n'))
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("not a ready line: {line:?}"));
    assert_eq!(line, format!("ready {port}\n"));
    assert!(line.len() <= 64);
    port
}

#[test]
fn a_range_is_hosted_for_its_one_game_and_is_over_when_the_game_leaves() {
    let setup = setup();
    let host = bind(&setup).expect("the range match");
    let port = host.port();
    let (output, written) = mpsc::channel();
    let hosting = thread::spawn(move || host.serve(Output(output), 0, Duration::from_secs(120)));
    assert_eq!(ready_port(&written), port);

    // A game of another session has no place here.
    let mut stranger = Game::connect(SESSION ^ 0x10, port);
    assert!(stranger.until(Duration::from_secs(5), |game| game.client.disconnected), "the stranger is turned away");
    assert!(stranger.client.model.options.is_none());

    // The setup's game: the static info of the setup's match, nine places.
    let mut game = Game::connect(SESSION, port);
    assert!(
        game.until(Duration::from_secs(5), |game| game.client.model.options.is_some()),
        "no static info"
    );
    let options = game.client.model.options.clone().expect("static info");
    assert_eq!(options.match_id, static_id(MATCH_ID), "the setup's match, as any match's static info has it");
    assert!(connects_to_match(NO_STATIC_ID, MATCH_ID), "a game fresh from the lobby takes the 82");
    assert!(
        connects_to_match(options.match_id, MATCH_ID),
        "a game whose link broke takes the 82 of its range again"
    );
    assert_eq!(options.players.len(), 1 + TARGETS);
    assert_eq!(options.players[0].name, "Shooter");
    assert_eq!(options.players[0].team, 0);
    assert!(options.players[1..].iter().all(|target| target.team == 1));

    // It loads: the player and the eight targets enter.
    game.client.ready();
    assert!(
        game.until(Duration::from_secs(10), |game| game.client.entered().len() == 1 + TARGETS),
        "entered: {:?}",
        game.client.entered()
    );
    assert!(!hosting.is_finished());

    // Esc, Leave: the match is over and the host returns.
    game.client.leave();
    assert!(game.until(Duration::from_secs(30), |_| hosting.is_finished()), "the host goes on after the leave");
    assert_eq!(hosting.join().expect("no panic"), Ok(MatchEnd::Deserted));
    assert_eq!(game.client.faults, Vec::<String>::new());
    assert_eq!(stranger.client.faults, Vec::<String>::new());
}

#[test]
fn a_range_no_game_reaches_is_over_at_the_time_limit() {
    let host = bind(&setup()).expect("the range match");
    let started = Instant::now();
    let (output, written) = mpsc::channel();
    let hosting = thread::spawn(move || host.serve(Output(output), 0, Duration::from_secs(2)));
    ready_port(&written);
    assert_eq!(hosting.join().expect("no panic"), Ok(MatchEnd::NoShow));
    let took = started.elapsed();
    assert!((Duration::from_secs(2)..Duration::from_secs(10)).contains(&took), "{took:?}");
}

#[test]
fn a_setup_whose_match_id_no_match_may_have_is_not_hosted() {
    for match_id in [0, static_id(MATCH_ID)] {
        let setup = RangeSetup { match_id, ..setup() };
        assert!(bind(&setup).is_err(), "{match_id:#x}");
    }
    // The ready line cannot be written: nothing is announced, the host says it did not start.
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let host = bind(&setup()).expect("the range match");
    assert!(matches!(host.serve(Closed, 0, Duration::from_secs(120)), Err(Failed::Start(_))));
}

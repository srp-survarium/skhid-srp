//! Direct paths between players (`SRP_DIRECT_PATHS`, `prediction`) through
//! the server's `receive` and `poll`: on, two live players of a match prove
//! their endpoints and are introduced to each other, each by its own address
//! and answered by the route it came (direct or through a relay,
//! `udp_transport::relay`); off, nothing is answered. Either way the match
//! plays on untouched.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;

use session::{DirectPaths, SessionStore};
use udp_transport::relay::{Peer, Relay, Relays, Route};

use super::{Bench, MAP_BATTERIES, direct_peer};
use crate::v026g::Settings;
use crate::v026g::prediction::wire;

/// How a player's datagrams reach the server.
#[derive(Clone, Copy)]
enum Way {
    Direct,
    Relayed,
}

/// The tests' relay: a private tunnel address, a documentation public one.
fn relay() -> Relay {
    Relays::parse("10.77.0.2=203.0.113.8")
        .unwrap()
        .relay("10.77.0.2".parse().unwrap())
        .unwrap()
}

/// The player's own address 127.0.0.1:`port`, as it reaches the server `way`.
fn peer(port: u16, way: Way) -> Peer {
    match way {
        Way::Direct => direct_peer(port),
        Way::Relayed => Peer::relayed(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port), relay()),
    }
}

/// The socket a player's game sends its hellos from (not its game's).
fn hello_socket(place: usize, way: Way) -> Peer {
    peer(50_000 + place as u16, way)
}

/// A match of two players whose sessions have their secrets, their games
/// reaching the server `ways`, not joined yet.
fn bench(direct_paths: DirectPaths, ways: [Way; 2]) -> (Bench, Vec<[u8; 32]>) {
    let store = Arc::new(SessionStore::new());
    let (sessions, keys): (Vec<u32>, Vec<[u8; 32]>) = ["alice-peer", "bob-peer"]
        .into_iter()
        .map(|name| {
            let account = store.get_or_create_account(Ipv4Addr::LOCALHOST.into(), name);
            let session = store.create_session(account);
            (
                session,
                store.issue_prediction_credentials(session).unwrap(),
            )
        })
        .unzip();
    let settings = Settings {
        direct_paths,
        ..Settings::default()
    };
    let mut bench = Bench::with_sessions(store, &sessions, MAP_BATTERIES, settings);
    for (place, way) in ways.into_iter().enumerate() {
        bench.addrs[place] = peer(bench.addrs[place].address().port(), way);
    }
    (bench, keys)
}

/// `datagram` from `from`: what the server sends to others than the players'
/// games (theirs are delivered).
fn exchange(bench: &mut Bench, from: Peer, datagram: &[u8]) -> Vec<(Peer, Vec<u8>)> {
    let now = bench.now();
    bench.server.receive(from, datagram, now);
    let mut others = Vec::new();
    for (to, bytes) in bench.server.poll(now) {
        match bench.addrs.iter().position(|addr| *addr == to) {
            Some(place) => bench.clients[place].receive(&bytes),
            None => others.push((to, bytes)),
        }
    }
    others
}

fn first_hello(bench: &Bench, place: usize, key: &[u8; 32]) -> Vec<u8> {
    let session = bench.clients[place].session;
    wire::hello(session, bench.match_id, place as u8 + 1, key, 0)
}

/// Both players, joined, send their hellos from `sockets` and answer their
/// challenges: each is introduced to the other at the other's own address,
/// by the route its hellos came. The proofs.
fn introduce(bench: &mut Bench, keys: &[[u8; 32]], sockets: [Peer; 2]) -> Vec<Vec<u8>> {
    let mut proofs = Vec::new();
    for place in 0..2 {
        let hello = first_hello(bench, place, &keys[place]);
        let challenge = exchange(bench, sockets[place], &hello);
        assert_eq!(challenge.len(), 1);
        assert_eq!(challenge[0].0, sockets[place]);
        proofs.push(wire::prove(&challenge[0].1, &keys[place]));
    }
    // Alone in the rendezvous: registered, nobody to introduce.
    assert!(exchange(bench, sockets[0], &proofs[0]).is_empty());
    let introductions = exchange(bench, sockets[1], &proofs[1]);
    assert_eq!(introductions.len(), 2);
    for (place, socket) in sockets.iter().enumerate() {
        let (_, bytes) = introductions.iter().find(|(to, _)| to == socket).unwrap();
        let plain = wire::decrypt(&keys[place], bytes);
        let other = 1 - place;
        assert_eq!(plain[..4], bench.match_id.to_le_bytes());
        assert_eq!(plain[4..6], [place as u8, other as u8]);
        // The other's own address, never its relay's.
        let SocketAddr::V4(own) = sockets[other].address() else {
            unreachable!()
        };
        assert_eq!(plain[8..12], own.ip().octets());
        assert_eq!(plain[12..14], own.port().to_be_bytes());
        assert_ne!(plain[8..12], relay().public().octets());
    }
    proofs
}

/// The match goes on: both play, and their inputs reach each other.
fn plays_on(bench: &mut Bench) {
    bench.run(1_000);
    assert_eq!(bench.stages(), "LL");
    let input = bench.clients[0].input(50, 0x21);
    bench.run(200);
    assert_eq!(bench.clients[1].relays_of(0), [input]);
    bench.assert_no_faults();
}

#[test]
fn switched_on_live_players_prove_their_endpoints_and_are_introduced() {
    let (mut bench, keys) = bench(DirectPaths::On, [Way::Direct; 2]);
    let sockets = [hello_socket(0, Way::Direct), hello_socket(1, Way::Direct)];
    // Not in the match yet: no answer.
    let hello = first_hello(&bench, 0, &keys[0]);
    assert!(exchange(&mut bench, sockets[0], &hello).is_empty());
    bench.join_all();
    bench.run(1_000);

    let proofs = introduce(&mut bench, &keys, sockets);
    // The proof again: a replay.
    bench.run(600);
    assert!(exchange(&mut bench, sockets[1], &proofs[1]).is_empty());
    // A rendezvous datagram from a game's own address never reaches its match.
    let games = [bench.addrs[0], bench.addrs[1]];
    for _ in 0..20 {
        assert!(exchange(&mut bench, games[0], b"SPH1junk").is_empty());
        assert!(exchange(&mut bench, games[1], b"SPP\x01junk").is_empty());
    }
    plays_on(&mut bench);
}

#[test]
fn two_players_behind_one_relay_are_introduced_at_their_own_addresses() {
    let (mut bench, keys) = bench(DirectPaths::On, [Way::Relayed; 2]);
    bench.join_all();
    bench.run(1_000);
    let sockets = [hello_socket(0, Way::Relayed), hello_socket(1, Way::Relayed)];
    assert!(
        sockets
            .iter()
            .all(|socket| socket.route() == Route::Relay(relay()))
    );
    introduce(&mut bench, &keys, sockets);
    plays_on(&mut bench);
}

#[test]
fn a_relayed_and_a_direct_player_are_introduced_to_each_other() {
    let (mut bench, keys) = bench(DirectPaths::On, [Way::Relayed, Way::Direct]);
    bench.join_all();
    bench.run(1_000);
    let sockets = [hello_socket(0, Way::Relayed), hello_socket(1, Way::Direct)];
    introduce(&mut bench, &keys, sockets);
    plays_on(&mut bench);
}

#[test]
fn a_hello_by_another_route_than_its_game_is_refused() {
    let (mut bench, keys) = bench(DirectPaths::On, [Way::Relayed, Way::Direct]);
    bench.join_all();
    bench.run(1_000);
    // Player 0's game comes through the relay, player 1's directly: a hello
    // of either by the other way is not answered, from any port.
    for (place, way) in [(0, Way::Direct), (1, Way::Relayed)] {
        let hello = first_hello(&bench, place, &keys[place]);
        assert!(exchange(&mut bench, hello_socket(place, way), &hello).is_empty());
        let game = peer(bench.addrs[place].address().port(), way);
        assert!(exchange(&mut bench, game, &hello).is_empty());
    }
    plays_on(&mut bench);
}

#[test]
fn switched_off_nothing_is_answered_and_the_match_plays_on() {
    let (mut bench, keys) = bench(DirectPaths::Off, [Way::Direct, Way::Relayed]);
    bench.join_all();
    bench.run(1_000);
    for (place, way) in [(0, Way::Direct), (1, Way::Relayed)] {
        let hello = first_hello(&bench, place, &keys[place]);
        assert!(exchange(&mut bench, hello_socket(place, way), &hello).is_empty());
        let game = bench.addrs[place];
        for _ in 0..20 {
            assert!(exchange(&mut bench, game, &hello).is_empty());
        }
    }
    plays_on(&mut bench);
}

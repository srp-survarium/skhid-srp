//! The edges of a link: its first bytes, its bounds, its sizes. What it does over a whole match and a
//! bad line is in `tests/link.rs`, against the server's own transport.

use super::*;
use std::vec::Vec;

/// A host that keeps what it is given.
#[derive(Default)]
struct Kept {
    datagrams: Vec<(u16, Vec<u8>)>,
    delivered: Vec<(u8, Vec<u8>)>,
    released: Vec<Slot>,
    greeted: u32,
    refused: Vec<u8>,
}

impl Host for Kept {
    fn datagram(&mut self, port: u16, bytes: &[u8]) {
        self.datagrams.push((port, bytes.to_vec()));
    }
    fn greeted(&mut self) {
        self.greeted += 1;
    }
    fn refused(&mut self, id: u8) {
        self.refused.push(id);
    }
    fn deliver(&mut self, id: u8, payload: &[u8]) {
        self.delivered.push((id, payload.to_vec()));
    }
    fn released(&mut self, slot: Slot) {
        self.released.push(slot);
    }
}

fn message(bytes: &[u8]) -> Outgoing<'_> {
    Outgoing {
        bytes,
        policy: Policy::of(bytes[0]).unwrap(),
        route: Route::Any,
        joins: true,
    }
}

/// A link connected at `now`, waiting for the greeting.
fn connected(now: u32) -> (Link, Kept) {
    let (mut link, mut host) = (Link::new(Config::MATCH), Kept::default());
    link.connect(Millis::new(now), 1236, 7, &mut host);
    (link, host)
}

/// A link connected at `now` and greeted, as if the server's ports had come without a datagram.
fn open(now: u32) -> (Link, Kept) {
    let (mut link, host) = connected(now);
    link.core.state = link.core.state.after(Event::Greeted);
    (link, host)
}

/// A datagram of the server's: `seq`, echoing ours up to `echo`, then `body`; no tail.
fn server(seq: u8, echo: u8, multi: bool, body: &[u8]) -> Vec<u8> {
    let mut datagram = Vec::from([seq, echo, u8::from(multi)]);
    datagram.extend(body);
    datagram
}

#[test]
fn the_hot_types_have_their_sizes() {
    use core::mem::size_of;
    assert_eq!(size_of::<Seq>(), 1);
    assert_eq!(size_of::<Slot>(), 1);
    assert_eq!(size_of::<Millis>(), 4);
    assert_eq!(size_of::<Option<Millis>>(), 8);
    assert_eq!(size_of::<State>(), 8);
    assert_eq!(size_of::<Route>(), 4);
    // What is parsed of a datagram: 252 messages of 16 bytes on the game's 32 bits, 24 on 64.
    assert_eq!(
        size_of::<MessageBuffer>(),
        252 * if size_of::<usize>() == 4 { 16 } else { 24 }
    );
    // The link itself, without its two blocks (128 KiB of rows out, 499 KiB of parts in).
    assert!(size_of::<Link>() <= 40 * 1024, "{}", size_of::<Link>());
}

#[test]
fn every_state_has_an_answer_to_every_event_and_a_closed_link_only_opens() {
    let states = [
        State::Closed(Closed::Never),
        State::Closed(Closed::Kicked),
        State::Greeting,
        State::Open,
        State::Leaving,
        State::Confirming {
            since: Millis::new(5),
        },
    ];
    let events = [
        Event::Connect,
        Event::Greeted,
        Event::Leave,
        Event::LeaveUnsendable,
        Event::ServerLeaves(Millis::new(9)),
        Event::ServerConfirms,
        Event::Kick,
        Event::Silence,
        Event::Unacked,
        Event::ConfirmOver,
    ];
    for state in states {
        for event in events {
            let next = state.after(event);
            match (state, event) {
                (_, Event::Connect) => assert_eq!(next, State::Greeting),
                (State::Greeting, Event::Greeted) => assert_eq!(next, State::Open),
                (_, Event::Greeted) => assert_eq!(next, state),
                (State::Closed(_), _) => assert_eq!(next, state),
                _ => {}
            }
        }
    }
    assert_eq!(State::Open.after(Event::Leave), State::Leaving);
    assert_eq!(
        State::Leaving.after(Event::ServerConfirms),
        State::Closed(Closed::Left)
    );
    assert_eq!(
        State::Open.after(Event::ServerLeaves(Millis::new(9))),
        State::Confirming {
            since: Millis::new(9)
        }
    );
    // A game that left is not turned round by the server's own leave.
    assert_eq!(
        State::Leaving.after(Event::ServerLeaves(Millis::new(9))),
        State::Leaving
    );
    assert_eq!(
        State::Leaving.after(Event::Kick),
        State::Closed(Closed::Kicked)
    );
}

#[test]
fn a_time_is_reached_across_the_wrap() {
    let late = Millis::new(u32::MAX - 10);
    assert!(late.after(20).reached(late));
    assert!(!late.reached(late.after(20)));
    assert!(late.reached(late));
    assert_eq!(late.after(20).get(), 9);
}

#[test]
fn the_first_datagram_is_the_connect_as_the_game_sends_it() {
    // transport.md §7: `00 FF 00 D8 <u32 session> 00`.
    let (mut link, mut host) = connected(1000);
    let connect = [0xD8, 0x78, 0x56, 0x34, 0x12, 0x00];
    link.send(message(&connect)).unwrap();
    link.flush(Millis::new(1000), &mut host);
    assert_eq!(
        host.datagrams,
        [(
            1236,
            Vec::from([0x00, 0xFF, 0x00, 0xD8, 0x78, 0x56, 0x34, 0x12, 0x00])
        )]
    );
    // Unacked, it goes again after its 500 ms and not before.
    link.flush(Millis::new(1499), &mut host);
    assert_eq!(host.datagrams.len(), 2, "a keep-alive after the idle time");
    assert_eq!(host.datagrams[1].1, [0x01, 0xFF, 0x00, 0xFC]);
    link.flush(Millis::new(1500), &mut host);
    assert_eq!(host.datagrams[2].1[3..], connect);
    // The server's ports (its seq 0, echoing our 2) ack it: its slot is free and it goes no more.
    let ports = server(0, 2, false, &[0xE3, 0xD4, 0x04, 0xD4, 0x04]);
    assert_eq!(
        link.receive(Millis::new(1510), &ports, &mut host),
        Received::Taken
    );
    assert_eq!(host.delivered, [(0xE3, Vec::from([0xD4, 0x04, 0xD4, 0x04]))]);
    assert_eq!((host.greeted, link.state()), (1, State::Open));
    assert_eq!((host.released.len(), link.backlog()), (1, 0));
    link.flush(Millis::new(2100), &mut host);
    // A keep-alive: our seq 3, the server's newest 0, no ACK bits to add.
    assert_eq!(host.datagrams.last().unwrap().1, [0x03, 0x00, 0x00, 0xFC]);
}

#[test]
fn messages_of_a_flush_share_a_datagram_and_one_that_may_not_goes_alone() {
    let (mut link, mut host) = open(0);
    let input = [0xDC, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    link.send(message(&input)).unwrap();
    link.send(message(&[0xDF, 1, 2, 3, 4, 5])).unwrap();
    let mut chunk = Vec::from([0xE0, 0x32, 0, 0, 0, 0, 0, 2, 0, 0xAA, 0xBB]);
    link.send(Outgoing {
        joins: false,
        ..message(&chunk)
    })
    .unwrap();
    link.send(message(&input)).unwrap();
    link.flush(Millis::new(0), &mut host);
    let sent: Vec<&[u8]> = host.datagrams.iter().map(|(_, bytes)| &bytes[..]).collect();
    let mut joined = Vec::from([0, 0xFF, 0x01]);
    joined.extend(input);
    joined.extend([0xDF, 1, 2, 3, 4, 5]);
    chunk.splice(0..0, [1, 0xFF, 0x00]);
    let mut last = Vec::from([2, 0xFF, 0x00]);
    last.extend(input);
    assert_eq!(sent, [&joined[..], &chunk[..], &last[..]]);
}

#[test]
fn a_send_once_message_is_released_when_it_went_and_a_short_one_when_its_time_is_over() {
    let (mut link, mut host) = open(0);
    link.send(message(&[0xDC, 1, 2, 3, 4, 5, 6, 7, 8, 9]))
        .unwrap();
    link.send(message(&[0xDB, 1, 2, 3, 4, 5, 6])).unwrap();
    link.flush(Millis::new(0), &mut host);
    assert_eq!((host.released.len(), link.backlog()), (1, 1));
    // The input goes again every 50 ms for 500 ms, then it is dropped.
    for now in (5..=600).step_by(5) {
        link.flush(Millis::new(now), &mut host);
    }
    let inputs = host
        .datagrams
        .iter()
        .filter(|(_, bytes)| bytes[3] == 0xDC)
        .count();
    assert_eq!((inputs, link.backlog(), host.released.len()), (10, 0, 2));
}

#[test]
fn datagrams_are_paced_and_none_goes_past_127_unacked_and_the_link_closes_at_256_messages() {
    let (mut link, mut host) = open(0);
    // Each alone in its datagram and kept until acked.
    let kept = |link: &mut Link| {
        link.send(Outgoing {
            joins: false,
            ..message(&[0xDE, 1, 2])
        })
    };
    for _ in 0..200 {
        kept(&mut link).unwrap();
    }
    // 48 at once, then one for each millisecond since, 48 at most.
    link.flush(Millis::new(0), &mut host);
    assert_eq!(host.datagrams.len(), 48);
    link.flush(Millis::new(10), &mut host);
    assert_eq!(host.datagrams.len(), 58);
    link.flush(Millis::new(100), &mut host);
    assert_eq!(host.datagrams.len(), 106);
    // The window: 127 past the newest acked (none yet). What went first goes again only after what
    // never went.
    link.flush(Millis::new(200), &mut host);
    assert_eq!(host.datagrams.len(), 127);
    assert_eq!(host.datagrams.last().unwrap().1[0], 126);
    link.flush(Millis::new(340), &mut host);
    assert_eq!(host.datagrams.len(), 127, "not even a keep-alive");
    for _ in 200..256 {
        kept(&mut link).unwrap();
    }
    assert_eq!(kept(&mut link), Err(SendError::Full));
    link.flush(Millis::new(345), &mut host);
    assert_eq!(link.state(), State::Closed(Closed::Lost));
    assert_eq!(host.released.len(), 256);
    assert_eq!(kept(&mut link), Err(SendError::NotOpen));
}

#[test]
fn a_datagram_that_comes_again_is_taken_once() {
    let (mut link, mut host) = open(0);
    let first = server(0, 0xFF, false, &[0xF3, 1, 2, 3]);
    let second = server(1, 0xFF, false, &[0xF3, 4, 5, 6]);
    assert!(matches!(link.receive(Millis::new(1), &first, &mut host), Received::Taken));
    assert!(matches!(link.receive(Millis::new(2), &second, &mut host), Received::Taken));
    // The first is not the newest any more: it is known by the window of what came.
    assert!(matches!(link.receive(Millis::new(3), &first, &mut host), Received::Duplicate));
    assert!(matches!(link.receive(Millis::new(4), &second, &mut host), Received::Duplicate));
    assert_eq!(host.delivered, [(0xF3, Vec::from([1, 2, 3])), (0xF3, Vec::from([4, 5, 6]))]);
}

#[test]
fn silence_closes_an_open_link_and_any_datagram_keeps_it() {
    let (mut link, mut host) = open(0);
    link.flush(Millis::new(4999), &mut host);
    assert!(link.is_connected());
    // Rubbish counts as heard (§2.3 step 1).
    assert!(matches!(
        link.receive(Millis::new(4999), &[1, 2], &mut host),
        Received::Malformed(_)
    ));
    link.flush(Millis::new(9998), &mut host);
    assert!(link.is_connected());
    link.flush(Millis::new(9999), &mut host);
    assert_eq!(link.state(), State::Closed(Closed::Timeout));
    assert_eq!(
        link.receive(Millis::new(9999), &server(0, 0xFF, false, &[0xFC]), &mut host),
        Received::NotOpen
    );
}

#[test]
fn the_servers_leave_is_confirmed_for_half_a_second_and_its_kick_closes_at_once() {
    let (mut link, mut host) = open(0);
    link.receive(Millis::new(10), &server(0, 0xFF, false, &[0xFA]), &mut host);
    assert_eq!(
        link.state(),
        State::Confirming {
            since: Millis::new(10)
        }
    );
    link.flush(Millis::new(10), &mut host);
    assert_eq!(host.datagrams[0].1, [0x00, 0x00, 0x00, 0xFB]);
    link.flush(Millis::new(50), &mut host);
    assert_eq!(host.datagrams.len(), 1);
    link.flush(Millis::new(110), &mut host);
    assert_eq!(host.datagrams[1].1[3], 0xFB);
    link.flush(Millis::new(510), &mut host);
    assert_eq!(link.state(), State::Closed(Closed::ByServer));

    let (mut link, mut host) = open(0);
    link.send(message(&[0xDE, 1, 2])).unwrap();
    // Messages after the kick in its datagram are not handed on.
    let kick = server(0, 0xFF, false, &[0xFD]);
    link.receive(Millis::new(10), &kick, &mut host);
    assert_eq!(link.state(), State::Closed(Closed::Kicked));
    assert_eq!(host.released.len(), 1);
}

#[test]
fn a_game_that_leaves_says_so_until_the_server_confirms() {
    let (mut link, mut host) = open(0);
    link.send(message(&[0xDE, 1, 2])).unwrap();
    link.flush(Millis::new(0), &mut host);
    link.leave(&mut host);
    assert_eq!((link.state(), link.backlog()), (State::Leaving, 0));
    // At once, as the game's own queues it in its disconnect; then at the idle pace.
    link.flush(Millis::new(20), &mut host);
    assert_eq!(host.datagrams.len(), 2);
    assert_eq!(host.datagrams[1].1[3], 0xFA);
    link.flush(Millis::new(100), &mut host);
    assert_eq!(host.datagrams.len(), 2, "within the idle time of the last send");
    link.flush(Millis::new(120), &mut host);
    link.flush(Millis::new(220), &mut host);
    assert_eq!(host.datagrams.len(), 4);
    assert_eq!(host.datagrams[2].1[3], 0xFA);
    assert_eq!(host.datagrams[3].1[3], 0xFA);
    link.receive(Millis::new(230), &server(0, 2, false, &[0xFB]), &mut host);
    assert_eq!(link.state(), State::Closed(Closed::Left));
    // A server that never confirms is given up five seconds after its last datagram.
    let (mut silent, mut other) = open(0);
    silent.leave(&mut other);
    silent.flush(Millis::new(4999), &mut other);
    assert_eq!(silent.state(), State::Leaving);
    silent.flush(Millis::new(5000), &mut other);
    assert_eq!(silent.state(), State::Closed(Closed::Left));
    // The next connection starts from the first number again.
    link.connect(Millis::new(300), 1240, 7, &mut host);
    link.send(message(&[0xDE, 1, 2])).unwrap();
    host.datagrams.clear();
    link.flush(Millis::new(300), &mut host);
    assert_eq!(host.datagrams, [(1240, Vec::from([0, 0xFF, 0, 0xDE, 1, 2]))]);
}

#[test]
fn a_split_message_comes_whole_once_in_any_order_of_its_parts() {
    let (mut link, mut host) = open(0);
    let parts: [&[u8]; 3] = [&[1; 500], &[2; 501], &[3; 40]];
    let part = |seq: u8, index: u8| {
        let mut body = Vec::from([0xFF, 0xF6, 9, index]);
        if index == 0 {
            body.push(3);
        }
        body.extend(parts[usize::from(index)]);
        server(seq, 0xFF, false, &body)
    };
    for (seq, index) in [(0, 2), (1, 0), (2, 2), (3, 1), (4, 1), (5, 0)] {
        assert_eq!(
            link.receive(Millis::new(1), &part(seq, index), &mut host),
            Received::Taken
        );
    }
    assert_eq!(host.delivered.len(), 1);
    assert_eq!(host.delivered[0].0, 0xF6);
    assert_eq!(host.delivered[0].1, parts.concat());
    assert_eq!(link.faults(), Faults::default());
    // A part past the count, and a second message's part under another id.
    let mut stray = Vec::from([0xFF, 0xF6, 10, 0, 2]);
    stray.extend([7; 10]);
    link.receive(Millis::new(1), &server(6, 0xFF, false, &stray), &mut host);
    let mut past = Vec::from([0xFF, 0xF6, 10, 2]);
    past.extend([7; 10]);
    link.receive(Millis::new(1), &server(7, 0xFF, false, &past), &mut host);
    let mut other = Vec::from([0xFF, 0xE4, 10, 1]);
    other.extend([7; 10]);
    link.receive(Millis::new(1), &server(8, 0xFF, false, &other), &mut host);
    assert_eq!(link.faults().parts_refused, 2);
    assert_eq!(host.delivered.len(), 1);
}

#[test]
fn a_fifth_split_message_under_way_drops_the_one_furthest_behind() {
    let (mut link, mut host) = open(0);
    let first = |seq: u8, unique: u8| {
        let mut body = Vec::from([0xFF, 0xF6, unique, 0, 2]);
        body.extend([unique; 8]);
        server(seq, 0xFF, false, &body)
    };
    let second = |seq: u8, unique: u8| server(seq, 0xFF, false, &[0xFF, 0xF6, unique, 1, 0xEE]);
    for unique in 0..5 {
        link.receive(Millis::new(1), &first(unique, unique), &mut host);
    }
    assert_eq!(link.faults().assemblies_dropped, 1);
    // Unique 0 was dropped: its second part starts it anew and it is not whole.
    link.receive(Millis::new(1), &second(5, 0), &mut host);
    assert!(host.delivered.is_empty());
    link.receive(Millis::new(1), &second(6, 4), &mut host);
    assert_eq!(host.delivered.len(), 1);
    assert_eq!(host.delivered[0].1, [4, 4, 4, 4, 4, 4, 4, 4, 0xEE]);
}

#[test]
fn the_acks_reach_back_to_what_the_server_has_not_been_told() {
    let (mut link, mut host) = open(0);
    // Nine datagrams of the server's (seqs 0..=8, one lost), none of ours acked yet.
    for seq in (0..9).filter(|seq| *seq != 3) {
        link.receive(Millis::new(1), &server(seq, 0xFF, false, &[0xFC]), &mut host);
    }
    link.flush(Millis::new(100), &mut host);
    // Eight before the newest: one tail byte. b(1)..b(7) in ack0, b(5) (the lost 3) missing; b(8) in the tail.
    assert_eq!(host.datagrams[0].1, [0, 8, 0x80 | 0b111_1011, 0xFC, 0b100_0000]);
    // The server acks that datagram (echo 0): it knows all up to its 8 now.
    link.receive(Millis::new(101), &server(9, 0, false, &[0xFC]), &mut host);
    link.flush(Millis::new(200), &mut host);
    // One new datagram since: no tail, and the six bits that always go (b(6) is the lost 3).
    assert_eq!(host.datagrams[1].1, [1, 9, 0b111_1100, 0xFC]);
}

#[test]
fn nothing_is_handed_on_before_the_greeting_and_the_greeting_opens_the_link() {
    let (mut link, mut host) = connected(0);
    // A relay and a unique message first: dropped, and the unique one stays taken.
    link.receive(Millis::new(1), &server(0, 0xFF, false, &[0xF3, 1, 2, 3]), &mut host);
    link.receive(Millis::new(1), &server(1, 0xFF, false, &[0xF6, 0, 9]), &mut host);
    assert_eq!((host.refused.clone(), host.delivered.len()), (Vec::from([0xF3, 0xF6]), 0));
    assert_eq!((link.state(), link.faults().refused), (State::Greeting, 2));
    let greeting = server(2, 0xFF, false, &[0xE3, 0xD4, 4, 0xD4, 4]);
    link.receive(Millis::new(2), &greeting, &mut host);
    assert_eq!((host.greeted, link.state()), (1, State::Open));
    // A copy of the greeting is a message like any other, and the unique one does not come again.
    link.receive(Millis::new(3), &server(3, 0xFF, false, &[0xE3, 0xD4, 4, 0xD4, 4]), &mut host);
    link.receive(Millis::new(3), &server(4, 0xFF, false, &[0xF6, 0, 9]), &mut host);
    assert_eq!((host.greeted, host.delivered.len()), (1, 2));
}

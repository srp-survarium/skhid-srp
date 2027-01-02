//! A game's link against the server's own transport (`udp-transport`), over a line that loses,
//! doubles and delays datagrams, with the model of the game's own reader (`udp_transport::client_model`)
//! reading every datagram beside it.
//!
//! What must hold whatever the line does:
//! - the link hands the game the same messages in the same order as the game's own reader would, and
//!   names the same datagrams in its ACKs;
//! - the server refuses no datagram of the link's, and none is over 508 bytes;
//! - every message sent to be kept arrives (a unique one once, a plain one at least once), and one
//!   sent once or for a time arrives at most as often as it went;
//! - every slot the link took is given back exactly once.
//!
//! The line's doings are a plan, made from a seed. A plan that fails is made smaller before it is
//! shown: each loss, double and delay is taken out while the failure stays.

use client_runtime::link::{
    Closed, Config, Host, Link, Millis, Outgoing, Policy, Ports, Received, Route, SLOTS, Slot, State,
};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use udp_transport::client_model::ClientModel;
use udp_transport::{Event, State as ServerState, Table, Transport};

/// xorshift64*.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, per_mille: u64) -> bool {
        self.below(1000) < per_mille
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

/// What the line does with one datagram. Delays are in steps of 5 ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Arrives,
    Lost,
    Late(u8),
    Twice(u8),
}

/// How bad a line is, in chances of a thousand.
#[derive(Clone, Copy)]
struct Line {
    loss: u64,
    twice: u64,
    late: u64,
    /// The longest delay in steps.
    delay: u64,
}

const CLEAN: Line = Line {
    loss: 0,
    twice: 0,
    late: 0,
    delay: 1,
};
const POOR: Line = Line {
    loss: 50,
    twice: 50,
    late: 300,
    delay: 8,
};
const BAD: Line = Line {
    loss: 200,
    twice: 100,
    late: 500,
    delay: 14,
};

/// The fate of each datagram, by the order they are sent in (both ways count together).
fn plan(seed: u64, line: Line, datagrams: usize) -> Vec<Fate> {
    let mut rng = Rng::new(seed ^ 0xA5A5);
    (0..datagrams)
        .map(|_| {
            if rng.chance(line.loss) {
                Fate::Lost
            } else if rng.chance(line.twice) {
                Fate::Twice(1 + rng.below(line.delay) as u8)
            } else if rng.chance(line.late) {
                Fate::Late(1 + rng.below(line.delay) as u8)
            } else {
                Fate::Arrives
            }
        })
        .collect()
}

/// The game's side of the link: what it was handed.
#[derive(Default)]
struct Game {
    out: Vec<Vec<u8>>,
    delivered: Vec<(u8, Vec<u8>)>,
    /// Slots taken and not given back.
    held: Vec<bool>,
    fault: Option<String>,
    last_seq: u8,
    greeted: u32,
}

impl Host for Game {
    fn datagram(&mut self, port: u16, bytes: &[u8]) {
        if port != 1236 {
            self.fault = Some(format!("a datagram to port {port}"));
        }
        self.last_seq = bytes[0];
        self.out.push(bytes.to_vec());
    }

    fn greeted(&mut self) {
        self.greeted += 1;
    }

    fn refused(&mut self, id: u8) {
        self.fault = Some(format!("{id:02X} came before the greeting"));
    }

    fn deliver(&mut self, id: u8, payload: &[u8]) {
        self.delivered.push((id, payload.to_vec()));
    }

    fn released(&mut self, slot: Slot) {
        if !std::mem::take(&mut self.held[slot.index()]) {
            self.fault = Some(format!("slot {} given back twice", slot.index()));
        }
    }
}

const STEP_MS: u64 = 5;

struct Run<'a> {
    link: Link,
    game: Game,
    model: ClientModel,
    server: Transport,
    start: Instant,
    step: u64,
    plan: &'a [Fate],
    /// Datagrams sent so far, both ways: the place in the plan.
    sent: usize,
    to_game: Vec<(u64, Vec<u8>)>,
    to_server: Vec<(u64, Vec<u8>)>,
    /// What the server's caller got.
    events: Vec<(u8, Vec<u8>)>,
    server_left: bool,
    /// Whether the line carries anything (a cut line is how a timeout is made).
    line_up: (bool, bool),
    /// How many of the delivered messages were compared already.
    compared: usize,
    /// Datagrams the line lost.
    lost: usize,
    /// Datagrams dropped for naming a number of ours not sent yet.
    from_ahead: usize,
}

impl<'a> Run<'a> {
    fn new(plan: &'a [Fate]) -> Self {
        let start = Instant::now();
        let mut run = Self {
            link: Link::new(Config::MATCH),
            game: Game {
                held: vec![false; SLOTS],
                last_seq: 0xFF,
                ..Game::default()
            },
            model: ClientModel::new(Table::Match),
            server: Transport::new(Table::Match, start),
            start,
            step: 0,
            plan,
            sent: 0,
            to_game: Vec::new(),
            to_server: Vec::new(),
            events: Vec::new(),
            server_left: false,
            line_up: (true, true),
            compared: 0,
            lost: 0,
            from_ahead: 0,
        };
        run.link.connect(Millis::new(0), 1236, 99, &mut run.game);
        run
    }

    fn ms(&self) -> Millis {
        // Near the wrap of the game's clock, so that a run crosses it.
        Millis::new((u32::MAX - 1500).wrapping_add((self.step * STEP_MS) as u32))
    }

    fn now(&self) -> Instant {
        self.start + Duration::from_millis(self.step * STEP_MS)
    }

    fn game_sends(&mut self, bytes: &[u8], joins: bool) -> Result<(), String> {
        let message = Outgoing {
            bytes,
            policy: Policy::of(bytes[0]).ok_or("no id of a game's")?,
            route: Route::Any,
            joins,
        };
        let slot = self.link.send(message).map_err(|error| format!("{error:?}"))?;
        if std::mem::replace(&mut self.game.held[slot.index()], true) {
            return Err(format!("slot {} handed out twice", slot.index()));
        }
        Ok(())
    }

    fn carry(&mut self, to_game: bool, datagram: Vec<u8>) {
        let fate = self.plan.get(self.sent).copied().unwrap_or(Fate::Arrives);
        self.sent += 1;
        let step = self.step;
        let queue = if to_game { &mut self.to_game } else { &mut self.to_server };
        match fate {
            Fate::Lost => self.lost += 1,
            Fate::Arrives => queue.push((step + 1, datagram)),
            Fate::Late(steps) => queue.push((step + 1 + u64::from(steps), datagram)),
            Fate::Twice(steps) => {
                queue.push((step + 1, datagram.clone()));
                queue.push((step + 1 + u64::from(steps), datagram));
            }
        }
    }

    /// One step of 5 ms: what is due arrives, then both ends send.
    fn step(&mut self) -> Result<(), String> {
        let (step, now, ms) = (self.step, self.now(), self.ms());
        let due = |queue: &mut Vec<(u64, Vec<u8>)>| -> Vec<Vec<u8>> {
            let (due, later): (Vec<_>, Vec<_>) =
                std::mem::take(queue).into_iter().partition(|(at, _)| *at <= step);
            *queue = later;
            due.into_iter().map(|(_, datagram)| datagram).collect()
        };
        for datagram in due(&mut self.to_game) {
            if !self.line_up.0 {
                continue;
            }
            // The model reads beside the link; it sends nothing, so it takes the link's last number.
            self.model.set_last_sent(self.game.last_seq);
            let open = matches!(self.link.state(), State::Greeting | State::Open | State::Confirming { .. });
            let received = self.link.receive(ms, &datagram, &mut self.game);
            let faults = self.model.faults.len();
            self.model.receive(&datagram, now);
            if let Received::Malformed(error) = received {
                return Err(format!("the link refused a datagram of the server's: {error:?}: {datagram:02X?}"));
            }
            // A datagram that was so long on its way that it names a number of ours from the round
            // before (more than 127 went since): the game's own reader drops it whole, and so does the
            // link. Its messages come again in another datagram, or were not to be kept.
            let from_ahead = self.model.faults.len() > faults && self.model.faults[faults].starts_with("rseq ");
            if from_ahead != (received == Received::FromAhead) {
                return Err(format!("a datagram naming {:02X}: the link says {received:?}, the game's own reader {:?}", datagram[1], self.model.faults.last()));
            }
            if from_ahead {
                self.model.faults.truncate(faults);
                self.from_ahead += 1;
            }
            let from = self.compared;
            let same = self.model.delivered.len() == self.game.delivered.len()
                && self.model.delivered[from..] == self.game.delivered[from..];
            self.compared = self.game.delivered.len();
            if open && !same {
                let at = (from..)
                    .find(|at| self.model.delivered.get(*at) != self.game.delivered.get(*at))
                    .unwrap_or(0);
                let brief = |message: Option<&(u8, Vec<u8>)>| {
                    message.map(|(id, payload)| format!("{id:02X} of {} bytes", payload.len()))
                };
                return Err(format!(
                    "message {at}: the game's own reader hands on {:?}, the link {:?}",
                    brief(self.model.delivered.get(at)),
                    brief(self.game.delivered.get(at))
                ));
            }
        }
        for datagram in due(&mut self.to_server) {
            if !self.line_up.1 {
                continue;
            }
            let rejected = self.server.rejected();
            for event in self.server.receive(&datagram, now) {
                match event {
                    Event::Message { id, payload } => self.events.push((id, payload)),
                    Event::Disconnected => self.server_left = true,
                }
            }
            if self.server.rejected() != rejected {
                return Err(format!("the server refused a datagram of the link's: {datagram:02X?}"));
            }
        }
        for datagram in self.server.poll(now) {
            self.carry(true, datagram);
        }
        self.link.flush(ms, &mut self.game);
        for datagram in std::mem::take(&mut self.game.out) {
            if datagram.len() > 508 {
                return Err(format!("a datagram of {} bytes", datagram.len()));
            }
            // The ACKs name what the game's own reader has: the same newest, the same ones before it
            // as far as the datagram reaches.
            let acks = udp_transport::ack::decode(&datagram).ok_or("the link's own header does not read")?;
            let (newest, bits) = self.model.received();
            let reach = u128::MAX << (128 - acks.count);
            if self.link.is_connected() && (datagram[1] != newest || acks.bits & reach != (bits | 1 << 127) & reach) {
                return Err(format!(
                    "ACKs of {:02X} {:032X} (the first {}), the game's own reader has {newest:02X} {bits:032X}",
                    datagram[1], acks.bits, acks.count
                ));
            }
            self.carry(false, datagram);
        }
        if let Some(fault) = self.game.fault.take() {
            return Err(fault);
        }
        if !self.model.faults.is_empty() {
            return Err(format!("the game's own reader: {:?}", self.model.faults));
        }
        self.step += 1;
        Ok(())
    }

    /// The server's ports: its greeting, alone until the game has it, as a match server sends it (the
    /// game hands nothing on that comes before).
    fn greet(&mut self) -> Result<(), String> {
        self.server.send(0xE3, &[0xD4, 4, 0xD4, 4]).map_err(|error| format!("{error:?}"))?;
        for _ in 0..2000 {
            if self.game.greeted == 1 && self.server.backlog() == 0 {
                return Ok(());
            }
            self.step()?;
        }
        Err(format!("not greeted: the link is {:?}", self.link.state()))
    }

    fn steps(&mut self, count: u64) -> Result<(), String> {
        (0..count).try_for_each(|_| self.step())
    }

    /// How often the server's caller got this message.
    fn at_server(&self, message: &[u8]) -> usize {
        self.events
            .iter()
            .filter(|(id, payload)| *id == message[0] && payload[..] == message[1..])
            .count()
    }

    fn at_game(&self, id: u8, payload: &[u8]) -> usize {
        self.game
            .delivered
            .iter()
            .filter(|(got, bytes)| *got == id && bytes == payload)
            .count()
    }
}

/// What a run counted, for the log.
#[derive(Debug, Default)]
struct Counts {
    steps: u64,
    datagrams: usize,
    to_game: usize,
    to_server: usize,
    resent_by_server: u32,
    from_ahead: usize,
}

/// A match in small: the connect, the ports, the options (a split message), relays and pings while
/// inputs go up, a world down, a world up in 128 chunks, and enough datagrams each way for every
/// number to wrap several times. Then the game leaves.
fn a_match(seed: u64, plan: &[Fate]) -> Result<Counts, String> {
    let mut rng = Rng::new(seed);
    let mut run = Run::new(plan);
    // What was sent and how: kept until acked (and unique or not), for a time, or once.
    let mut kept_up: Vec<Vec<u8>> = Vec::new();
    let mut short_up: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
    let mut kept_down: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut unique_down: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut loose_down: BTreeMap<(u8, Vec<u8>), usize> = BTreeMap::new();

    let connect = [0xD8, 1, 2, 3, 4, 0];
    run.game_sends(&connect, true)?;
    kept_up.push(connect.to_vec());
    // The connect goes again every 500 ms until the server has it.
    for _ in 0..2000 {
        if run.at_server(&connect) != 0 {
            break;
        }
        run.step()?;
    }
    if run.at_server(&connect) == 0 {
        return Err("the connect did not arrive in 10 s".into());
    }
    let send = |run: &mut Run<'_>, id: u8, payload: &[u8]| {
        run.server.send(id, payload).map(|_| ()).map_err(|error| format!("{id:02X}: {error:?}"))
    };
    run.greet()?;
    kept_down.push((0xE3, vec![0xD4, 4, 0xD4, 4]));
    // The options of 20 players in parts, the roster's size.
    let options = rng.bytes(9000);
    send(&mut run, 0xE4, &options)?;
    unique_down.push((0xE4, options));
    run.server.set_roster_size(20);
    run.link.set_mask_bytes(3);
    run.model.mask_bytes = 3;
    run.link.set_ports(Ports::one(1236));

    let mut tick = 0u8;
    for round in 0..2400u64 {
        // The game: an input a tick (every tenth step), now and then a precise one, a ping's answer,
        // a hash; on some steps one message a step, so that its numbers wrap fast.
        if round % 10 == 0 {
            tick = tick.wrapping_add(1);
            let mut input = vec![0xDC, tick];
            input.extend(rng.bytes(8));
            run.game_sends(&input, true)?;
            *short_up.entry(input).or_default() += 1;
        }
        if rng.chance(60) {
            let mut input = vec![0xDD, tick, rng.below(50) as u8];
            input.extend(rng.bytes(8));
            run.game_sends(&input, true)?;
            *short_up.entry(input).or_default() += 1;
        }
        if rng.chance(30) {
            let mut answer = vec![0xDB];
            answer.extend(rng.bytes(6));
            run.game_sends(&answer, true)?;
            *short_up.entry(answer).or_default() += 1;
        }
        if rng.chance(20) {
            let mut kept = vec![0xDE];
            kept.extend(rng.bytes(2));
            run.game_sends(&kept, true)?;
            kept_up.push(kept);
        }
        // A world goes up once: 128 chunks of 480 bytes, each alone in its datagram, 16 a step as
        // far as the slots allow (the game's own upload leaves 16 packets free).
        if (600..).contains(&round) && kept_up.iter().filter(|kept| kept[0] == 0xE0).count() < 128 {
            for _ in 0..16 {
                let chunks = kept_up.iter().filter(|kept| kept[0] == 0xE0).count();
                if chunks == 128 || run.link.backlog() + 16 >= SLOTS {
                    break;
                }
                let mut chunk = vec![0xE0, 0x32, 0, 0, 0];
                chunk.extend(((chunks * 480) as u16).to_le_bytes());
                chunk.extend(0xF000u16.to_le_bytes());
                chunk.extend(rng.bytes(480));
                run.game_sends(&chunk, false)?;
                kept_up.push(chunk);
            }
        }
        // The server: relays of a tick together, pings, a drop order, a world now and then.
        if round % 10 == 5 {
            for player in 0..rng.below(12) {
                let mut relay = vec![tick, player as u8];
                relay.extend(rng.bytes(8));
                send(&mut run, 0xEB, &relay)?;
                *loose_down.entry((0xEB, relay)).or_default() += 1;
            }
        }
        if rng.chance(25) {
            let ping = rng.bytes(7);
            send(&mut run, 0xE5, &ping)?;
            *loose_down.entry((0xE5, ping)).or_default() += 1;
        }
        if rng.chance(15) {
            let order = rng.bytes(3);
            send(&mut run, 0xF3, &order)?;
            kept_down.push((0xF3, order));
        }
        if rng.chance(10) {
            let len = 1 + rng.below(300) as usize;
            let small = rng.bytes(len);
            send(&mut run, 0xF6, &small)?;
            unique_down.push((0xF6, small));
        }
        if round == 300 || round == 1500 {
            // A world: lost when it is not whole within 1.75 s, so not counted on a bad line.
            let len = 20_000 + rng.below(30_000) as usize;
            let world = rng.bytes(len);
            send(&mut run, 0xE8, &world)?;
            *loose_down.entry((0xE8, world)).or_default() += 1;
        }
        run.step()?;
        if run.link.state() != State::Open {
            return Err(format!("the link is {:?} at round {round}", run.link.state()));
        }
    }
    // Everything kept gets through once the ends only wait (the plan's end is a clean line).
    for _ in 0..4000 {
        if run.link.backlog() == 0 && run.server.backlog() == 0 {
            break;
        }
        run.step()?;
    }
    if run.link.backlog() != 0 || run.server.backlog() != 0 {
        return Err(format!("left waiting: {} of the game's, {} of the server's", run.link.backlog(), run.server.backlog()));
    }
    for kept in &kept_up {
        if run.at_server(kept) == 0 {
            return Err(format!("a kept {:02X} of the game's never arrived", kept[0]));
        }
    }
    for (id, payload) in &run.events {
        let mut message = vec![*id];
        message.extend(payload);
        if !kept_up.contains(&message) && !short_up.contains_key(&message) {
            return Err(format!("the server got a {id:02X} nobody sent"));
        }
    }
    for (id, payload) in &kept_down {
        if run.at_game(*id, payload) == 0 {
            return Err(format!("a kept {id:02X} of the server's never arrived"));
        }
    }
    for (id, payload) in &unique_down {
        let times = run.at_game(*id, payload);
        if times != 1 {
            return Err(format!("a unique {id:02X} of {} bytes arrived {times} times", payload.len()));
        }
    }
    for (id, payload) in &run.game.delivered {
        let known = kept_down.iter().chain(&unique_down).any(|(kept, bytes)| kept == id && bytes == payload)
            || loose_down.contains_key(&(*id, payload.clone()));
        if !known {
            return Err(format!("the game got a {id:02X} of {} bytes nobody sent", payload.len()));
        }
    }
    for ((id, payload), sent) in &loose_down {
        let times = run.at_game(*id, payload);
        // A unique one at most once however often its datagram came.
        if matches!(*id, 0xE5 | 0xE8) && times > *sent {
            return Err(format!("a unique {id:02X} sent {sent} times arrived {times} times"));
        }
    }
    let counts = Counts {
        steps: run.step,
        datagrams: run.sent,
        to_game: run.game.delivered.len(),
        to_server: run.events.len(),
        resent_by_server: run.server.resent(),
        from_ahead: run.from_ahead,
    };
    // The game leaves: the server hears it, confirms, and the link is closed.
    run.link.leave(&mut run.game);
    for _ in 0..400 {
        run.step()?;
        if run.link.state() == State::Closed(Closed::Left) {
            break;
        }
    }
    if run.link.state() != State::Closed(Closed::Left) || !run.server_left {
        return Err(format!("after the leave: the link {:?}, the server heard it: {}", run.link.state(), run.server_left));
    }
    if let Some(slot) = run.game.held.iter().position(|held| *held) {
        return Err(format!("slot {slot} was never given back"));
    }
    Ok(counts)
}

/// Makes a failing plan smaller: every loss, double and delay that the failure does not need goes.
fn shrunk(seed: u64, plan: &[Fate], run: fn(u64, &[Fate]) -> Result<Counts, String>) -> (Vec<Fate>, String) {
    let mut plan = plan.to_vec();
    let mut error = run(seed, &plan).expect_err("a plan that fails");
    // First whole halves and quarters, then one at a time.
    let mut span = plan.len();
    while span >= 1 {
        let mut at = 0;
        while at < plan.len() {
            let end = (at + span).min(plan.len());
            if plan[at..end].iter().any(|fate| *fate != Fate::Arrives) {
                let kept = plan[at..end].to_vec();
                plan[at..end].fill(Fate::Arrives);
                match run(seed, &plan) {
                    Err(still) => error = still,
                    Ok(_) => plan[at..end].copy_from_slice(&kept),
                }
            }
            at = end;
        }
        span /= 2;
    }
    (plan, error)
}

fn check(seed: u64, line: Line, run: fn(u64, &[Fate]) -> Result<Counts, String>) -> Counts {
    // Some 6,000 datagrams go in a match; the plan ends before the match does, so its end (what is left
    // waiting, and the leave) has a clean line.
    let fates = plan(seed, line, 4_500);
    match run(seed, &fates) {
        Ok(counts) => counts,
        Err(_) => {
            let (small, error) = shrunk(seed, &fates, run);
            let doings: Vec<(usize, Fate)> =
                small.iter().copied().enumerate().filter(|(_, fate)| *fate != Fate::Arrives).collect();
            panic!("seed {seed}: {error}\nthe line's doings that it takes ({}): {doings:?}", doings.len());
        }
    }
}

#[test]
fn a_match_on_a_clean_line() {
    let counts = check(1, CLEAN, a_match);
    // The numbers wrapped. The server sends little twice: a relay goes again after 50 ms without its
    // ACK, and the game's ACKs ride on its own datagrams, an input a tick (as the game's own do).
    assert!(counts.resent_by_server < 60, "{counts:?}");
    assert_eq!(counts.from_ahead, 0, "{counts:?}");
    assert!(counts.datagrams > 4 * 256, "{counts:?}");
    assert!(counts.steps >= 2400 && counts.to_game > 1000 && counts.to_server > 500, "{counts:?}");
}

#[test]
fn matches_on_poor_lines() {
    for seed in 0..12 {
        check(seed, POOR, a_match);
    }
}

#[test]
fn matches_on_bad_lines() {
    for seed in 100..112 {
        check(seed, BAD, a_match);
    }
}

/// The proof can fail: a plan that makes the link and the game's own reader differ is found and made
/// small. Here the "link" is wrong on purpose: the run hands the model one datagram twice.
#[test]
fn a_planted_difference_is_found_and_made_small() {
    fn planted(seed: u64, plan: &[Fate]) -> Result<Counts, String> {
        let mut run = Run::new(plan);
        run.game_sends(&[0xD8, 1, 2, 3, 4, 0], true)?;
        run.greet()?;
        let (_, mut lost) = (seed, run.lost);
        for round in 0..200u8 {
            run.server.send(0xF3, &[round, 1, 2]).map_err(|error| format!("{error:?}"))?;
            run.step()?;
            // The fault: for each datagram the line lost, the reader is said to have handed on a
            // message the link did not.
            if run.lost != lost {
                lost = run.lost;
                run.model.delivered.push((0xF3, vec![round]));
            }
        }
        Ok(Counts::default())
    }
    let fates = plan(5, BAD, 600);
    assert!(planted(5, &fates).is_err());
    let (small, error) = shrunk(5, &fates, planted);
    let doings = small.iter().filter(|fate| **fate != Fate::Arrives).count();
    assert_eq!(doings, 1, "{error}");
    assert!(error.contains("the game's own reader hands on"), "{error}");
}

#[test]
fn the_server_leaves_kicks_or_falls_silent() {
    // Its leave: confirmed, and closed half a second later.
    let clean = plan(0, CLEAN, 0);
    let mut run = Run::new(&clean);
    run.game_sends(&[0xD8, 1, 2, 3, 4, 0], true).unwrap();
    run.steps(20).unwrap();
    run.server.disconnect(run.now());
    run.steps(10).unwrap();
    assert!(matches!(run.link.state(), State::Confirming { .. }));
    assert_eq!(run.server.state(), ServerState::Closed);
    run.steps(100).unwrap();
    assert_eq!(run.link.state(), State::Closed(Closed::ByServer));

    // Its kick.
    let mut run = Run::new(&clean);
    run.game_sends(&[0xD8, 1, 2, 3, 4, 0], true).unwrap();
    run.steps(20).unwrap();
    run.server.kick(run.now());
    run.steps(10).unwrap();
    assert_eq!(run.link.state(), State::Closed(Closed::Kicked));
    assert!(run.game.held.iter().all(|held| !held));

    // Nothing comes from it any more: five seconds, and the link is closed; the server gives the game
    // up after its own ten.
    let mut run = Run::new(&clean);
    run.game_sends(&[0xD8, 1, 2, 3, 4, 0], true).unwrap();
    run.steps(20).unwrap();
    run.line_up = (false, true);
    run.steps(900).unwrap();
    assert!(run.link.is_connected());
    run.steps(120).unwrap();
    assert_eq!(run.link.state(), State::Closed(Closed::Timeout));
    assert!(!run.server.is_gone(run.now()));
    run.steps(2100).unwrap();
    assert!(run.server.is_gone(run.now()));

    // The server takes nothing any more: the game's messages pile up to the pool's 256, and the link
    // is closed as lost (the server's datagrams still come, so it is not silence).
    let mut run = Run::new(&clean);
    run.game_sends(&[0xD8, 1, 2, 3, 4, 0], true).unwrap();
    run.steps(20).unwrap();
    run.line_up = (true, false);
    for round in 0..400u32 {
        if run.link.is_connected() && run.link.backlog() < SLOTS {
            run.game_sends(&[0xDE, round as u8, (round >> 8) as u8], true).unwrap();
        }
        run.step().unwrap();
    }
    assert_eq!(run.link.state(), State::Closed(Closed::Lost));
    assert!(run.game.held.iter().all(|held| !held));
}

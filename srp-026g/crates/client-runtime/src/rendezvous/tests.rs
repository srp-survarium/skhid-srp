use super::*;
use sha2::{Digest, Sha256};
use std::{
    cell::{Cell, RefCell},
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    vec::Vec,
};

// Test-only provider: HMAC is compared to OpenSSL. Decryption is a controlled
// boundary result, not substitute AES; the native/Wine crypto gates test CNG.
fn hmac(key: &[u8; 32], bytes: &[u8]) -> [u8; 32] {
    let mut inner = [0x36; 64];
    let mut outer = [0x5c; 64];
    for i in 0..32 {
        inner[i] ^= key[i];
        outer[i] ^= key[i];
    }
    let mut hash = Sha256::new();
    hash.update(inner);
    hash.update(bytes);
    let mut final_hash = Sha256::new();
    final_hash.update(outer);
    final_hash.update(hash.finalize());
    final_hash.finalize().into()
}
struct Crypto {
    calls: Cell<u32>,
    fail: Cell<u32>,
    plain: RefCell<[u8; 64]>,
    drops: Cell<u32>,
}
impl Default for Crypto {
    fn default() -> Self {
        Self {
            calls: Cell::new(0),
            fail: Cell::new(0),
            plain: RefCell::new([0; 64]),
            drops: Cell::new(0),
        }
    }
}
struct Key {
    bytes: [u8; 32],
    crypto: Rc<Crypto>,
}
impl Crypto {
    fn allowed(&self) -> bool {
        let n = self.calls.get() + 1;
        self.calls.set(n);
        n != self.fail.get()
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        self.bytes.fill(0);
        self.crypto.drops.set(self.crypto.drops.get() + 1);
    }
}
impl MacKey for Key {
    fn same_key(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
    fn sign(&self, message: &[u8]) -> Option<[u8; 32]> {
        self.crypto.allowed().then(|| hmac(&self.bytes, message))
    }
    fn verify(&self, message: &[u8], tag: &[u8; 32]) -> bool {
        self.sign(message).is_some_and(|value| value == *tag)
    }
}
impl ControlKey for Key {
    type PeerKey = Self;
    fn open(
        &self,
        _packet: &[u8; 112],
        id: MatchId,
        local: PlayerId,
    ) -> Option<Introduction<Self>> {
        if !self.crypto.allowed() {
            return None;
        }
        let mut plain = *self.crypto.plain.borrow();
        Introduction::parse(&mut plain, id, local, |source| {
            let bytes = *source;
            source.fill(0);
            Some(Self {
                bytes,
                crypto: self.crypto.clone(),
            })
        })
    }
}
fn wall(ms: u32) -> WallTime {
    WallTime::from_millis(ms)
}
fn game(ms: u32) -> GameTime {
    GameTime::from_millis(ms)
}
fn player(value: u8) -> PlayerId {
    net_protocol::input::Roster::new(20)
        .unwrap()
        .player(value)
        .unwrap()
}
fn server() -> Endpoint {
    Endpoint::new([127, 0, 0, 1], 1234).unwrap()
}
fn input(ms: u32) -> ConfirmedInput {
    ConfirmedInput {
        time: game(ms),
        value: net_protocol::input::Value {
            rotation: [0; 4],
            actions: 1,
        },
    }
}
fn plain() -> [u8; 64] {
    let mut p = [0; 64];
    p[..4].copy_from_slice(&7u32.to_le_bytes());
    p[4] = 2;
    p[5] = 1;
    p[8..12].copy_from_slice(&[192, 0, 2, 3]);
    p[12..14].copy_from_slice(&2345u16.to_be_bytes());
    p[16..32].fill(0xa1);
    p[32..].fill(0xb2);
    p
}
fn packet(sequence: u64) -> Vec<u8> {
    let mut p = std::vec![0;112];
    p[..4].copy_from_slice(b"SPC1");
    p[4..8].copy_from_slice(&9u32.to_le_bytes());
    p[8..16].copy_from_slice(&sequence.to_le_bytes());
    p[16..32].fill(0x5a);
    p
}
#[derive(Default)]
struct Trace {
    probe: Option<DispatchId>,
    machine: Rendezvous<Key>,
    crypto: Rc<Crypto>,
    mailbox: crate::login::Mailbox,
    commands: Vec<u8>,
    expected: Vec<u8>,
    offsets: Vec<usize>,
    sends: Vec<u8>,
}
impl Trace {
    fn begin(&mut self, op: u8) {
        self.offsets.push(self.expected.len());
        self.commands.push(op);
        self.sends.clear();
        self.crypto.calls.set(0);
        self.crypto.fail.set(0);
    }
    fn snapshot(&mut self) {
        self.expected.push(match self.machine.phase() {
            Phase::Off => 0,
            Phase::Connecting => 1,
            Phase::Running => 2,
        });
        self.expected.push(u8::from(self.machine.login.is_some()));
        if let Some(login) = &self.machine.login {
            self.expected
                .extend(login.credentials.session.0.to_le_bytes());
            self.expected.push(u8::from(login.next.is_some()));
            if let Some(next) = login.next {
                self.expected.extend(next.to_le_bytes());
            }
        }
        if let State::Running(run) = &self.machine.state {
            self.expected.extend(run.hello_at.0.to_le_bytes());
            self.expected.extend(run.controls_at.0.to_le_bytes());
            self.expected.extend(run.credit.to_le_bytes());
            self.expected.push(u8::from(run.hello.is_some()));
            if let Some(hello) = run.hello {
                self.expected.extend(hello);
            }
            self.expected.push(u8::from(run.control.is_some()));
            if let Some(sequence) = run.control {
                self.expected.extend(sequence.to_le_bytes());
            }
            for endpoint in &run.endpoints {
                self.expected.push(u8::from(endpoint.is_some()));
                if let Some(endpoint) = endpoint {
                    self.expected.extend(endpoint.endpoint.ip());
                    self.expected.extend(endpoint.endpoint.port().to_be_bytes());
                    self.expected.extend(endpoint.introduced.0.to_le_bytes());
                }
            }
        }
        self.expected.extend(self.crypto.calls.get().to_le_bytes());
        self.expected
            .extend((self.sends.len() as u32).to_le_bytes());
        self.expected.extend(&self.sends);
    }
    fn tls(&mut self, bytes: &[u8]) {
        self.begin(0);
        self.commands.extend((bytes.len() as u32).to_le_bytes());
        self.commands.extend(bytes);
        self.mailbox.publish(bytes);
        self.snapshot();
    }
    fn credentials(&mut self) {
        let mut p = [0; 47];
        p[0] = 8;
        p[1..5].copy_from_slice(&9u32.to_le_bytes());
        p[11..15].copy_from_slice(b"SPK1");
        p[15..].fill(0x31);
        self.tls(&p);
    }
    fn connect(&mut self, session: u32) {
        self.begin(1);
        self.commands.extend(session.to_le_bytes());
        self.commands.extend(7u32.to_le_bytes());
        let crypto = self.crypto.clone();
        let credentials = self.mailbox.take(|source| {
            let bytes = *source;
            source.fill(0);
            Key { bytes, crypto }
        });
        self.machine.transition(Event::Connect {
            credentials,
            session: SessionId(session),
            id: MatchId(7),
            server: server(),
        });
        self.snapshot();
    }
    fn ready(&mut self, ms: u32) {
        self.begin(2);
        self.commands.extend(ms.to_le_bytes());
        self.commands.push(2);
        self.commands.extend([0x5a; 16]);
        self.machine.transition(Event::Ready {
            local: player(2),
            instance: [0x5a; 16],
            wall: wall(ms),
        });
        self.snapshot();
    }
    fn reset(&mut self) {
        self.begin(3);
        self.machine.transition(Event::Reset);
        self.snapshot();
    }
    fn disconnect(&mut self) {
        self.begin(4);
        self.machine.transition(Event::Disconnect);
        self.snapshot();
    }
    fn seed(&mut self, sequence: u64) {
        self.begin(6);
        self.commands.extend(sequence.to_le_bytes());
        self.machine.login.as_mut().unwrap().next = Some(sequence);
        self.snapshot();
    }
    fn step(&mut self, ms: u32, fail: u32, plain: [u8; 64], packets: &[(Endpoint, Vec<u8>)]) {
        self.begin(5);
        self.commands.extend(ms.to_le_bytes());
        self.commands.extend(1000u32.to_le_bytes());
        self.commands.extend(fail.to_le_bytes());
        self.commands.extend(plain);
        self.commands.extend((packets.len() as u32).to_le_bytes());
        self.crypto.fail.set(fail);
        *self.crypto.plain.borrow_mut() = plain;
        if let Effect::Pump { hello, probe } = self.machine.transition(Event::BeginPump(wall(ms))) {
            self.probe = probe;
            if let Some(hello) = hello {
                self.sends.extend(hello);
            }
        }
        for (source, bytes) in packets {
            self.commands.extend(source.ip());
            self.commands.extend(source.port().to_be_bytes());
            self.commands.extend((bytes.len() as u32).to_le_bytes());
            self.commands.extend(bytes);
            if let Effect::Reply(hello) = self.machine.transition(Event::Datagram {
                source: Some(*source),
                bytes,
                game: game(1000),
            }) {
                self.sends.extend(hello);
            }
        }
        self.snapshot();
    }
    fn fresh(&mut self, ms: u32) {
        self.credentials();
        self.connect(9);
        self.ready(ms);
    }
    fn challenge(&self) -> Vec<u8> {
        let State::Running(run) = &self.machine.state else {
            panic!()
        };
        let mut challenge = run.hello.unwrap();
        challenge[..4].copy_from_slice(b"SPQ1");
        challenge[36..56].fill(0xcc);
        let tag = hmac(&[0x31; 32], &challenge[..56]);
        challenge[56..].copy_from_slice(&tag);
        challenge.to_vec()
    }
    fn compare(self) {
        let temp = Temp::new();
        let source =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/rendezvous_baseline/oracle.c");
        let binary = temp.0.join("oracle");
        let compiled = Command::new("cc")
            .args([
                "-std=c11",
                "-O2",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wno-attributes",
                "-Wno-int-to-pointer-cast",
            ])
            .arg(source)
            .args(["-lcrypto", "-o"])
            .arg(&binary)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            std::string::String::from_utf8_lossy(&compiled.stderr)
        );
        let input = temp.0.join("commands");
        fs::write(&input, &self.commands).unwrap();
        let result = Command::new(binary)
            .stdin(Stdio::from(fs::File::open(input).unwrap()))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            std::string::String::from_utf8_lossy(&result.stderr)
        );
        if result.stdout != self.expected {
            let at = result
                .stdout
                .iter()
                .zip(&self.expected)
                .position(|(a, b)| a != b)
                .unwrap_or(result.stdout.len().min(self.expected.len()));
            let event = self.offsets.partition_point(|&start| start <= at) - 1;
            panic!(
                "rendezvous C mismatch event {event}, byte {at}, actual {:?}, expected {:?}; lengths {}/{}",
                result.stdout.get(at),
                self.expected.get(at),
                result.stdout.len(),
                self.expected.len()
            );
        }
        std::println!(
            "rendezvous C/OpenSSL: {} events, {} bytes",
            self.offsets.len(),
            self.expected.len()
        );
    }
}
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(std::format!("srp-control-{}-{stamp}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn frozen_c_rendezvous_state_and_wire_equivalence() {
    let mut t = Trace::default();
    t.connect(9);
    t.ready(0);
    t.reset();
    t.step(0, 0, plain(), &[]);
    // Actual frozen C consumes mailbox on connect, not TLS callback or reset.
    t.credentials();
    t.connect(8);
    t.connect(9);
    t.ready(1000);
    t.step(1000, 0, plain(), &[]);
    t.tls(&[]);
    t.reset();
    t.ready(2000);
    t.step(2000, 0, plain(), &[]);
    t.connect(9);
    for size in 0..=80 {
        let mut bytes = std::vec![0;size];
        if size > 0 {
            bytes[0] = 8;
        }
        t.tls(&bytes);
        t.connect(9);
    }
    for ms in [0, 1, 999, 1000, 0xffff_fff0] {
        for fail in 0..=3 {
            t.fresh(ms);
            t.step(ms, fail, plain(), &[]);
            let challenge = t.challenge();
            t.step(
                ms.wrapping_add(1),
                fail,
                plain(),
                &[(server(), challenge.clone())],
            );
            t.step(
                ms.wrapping_add(999),
                0,
                plain(),
                &[(server(), challenge.clone())],
            );
            t.step(ms.wrapping_add(1000), 0, plain(), &[(server(), challenge)]);
            t.reset();
            t.ready(ms);
            t.step(ms, 0, plain(), &[]);
            t.disconnect();
        }
    }
    // Every challenge bit: fixed header/context rejection or OpenSSL MAC check.
    for byte in 0..88 {
        for bit in 0..8 {
            t.fresh(1000);
            t.step(1000, 0, plain(), &[]);
            let mut challenge = t.challenge();
            challenge[byte] ^= 1 << bit;
            t.step(1001, 0, plain(), &[(server(), challenge)]);
        }
    }
    // Header admission, authenticated plaintext validation, retries and replay.
    for byte in 0..112 {
        for bit in 0..8 {
            t.fresh(1000);
            let mut bad = packet(0);
            bad[byte] ^= 1 << bit;
            t.step(1000, 0, plain(), &[(server(), bad), (server(), packet(0))]);
        }
    }
    for byte in 0..64 {
        for value in [0, 1, 2, 19, 20, 127, 223, 224, 255] {
            t.fresh(1000);
            let mut p = plain();
            p[byte] = value;
            t.step(1000, 0, p, &[(server(), packet(0)), (server(), packet(0))]);
        }
    }
    for sequence in [0, 1, u64::MAX - 1, u64::MAX] {
        for fail in 0..=3 {
            t.fresh(1000);
            t.step(
                1000,
                fail,
                plain(),
                &[(server(), packet(sequence)), (server(), packet(sequence))],
            );
            let mut p = plain();
            p[11] = 7;
            t.step(
                1016,
                0,
                p,
                &[
                    (server(), packet(sequence)),
                    (server(), packet(sequence.saturating_add(1))),
                ],
            );
        }
    }
    // Exhaustion is per-login; resets/reconnects do not revive request numbers.
    t.fresh(0xffff_fff0);
    t.seed(u64::MAX - 1);
    for ms in [0xffff_fff0, 984, 1984, 2984] {
        t.step(ms, 0, plain(), &[]);
    }
    t.reset();
    t.ready(0);
    t.step(0, 0, plain(), &[]);
    t.connect(9);
    t.ready(0);
    t.step(0, 0, plain(), &[]);
    // Frame and wall-time credit limits include malformed controls and source
    // filtering. More than 32 received datagrams never reach control crypto.
    let other = Endpoint::new([127, 0, 0, 2], 1234).unwrap();
    t.fresh(1000);
    for step in 0..50 {
        let packets = (0..40)
            .map(|i| {
                (
                    if i % 3 == 0 { other } else { server() },
                    if i % 2 == 0 {
                        packet(step * 40 + i)
                    } else {
                        std::vec![]
                    },
                )
            })
            .collect::<Vec<_>>();
        t.step(1000, 0, plain(), &packets);
    }
    for ms in [1001, 1015, 1016, 1499, 1500, 0x8000_0000, 0] {
        t.step(ms, 0, plain(), &[(server(), packet(u64::from(ms)))])
    }
    t.compare();
}

#[test]
fn ownership_expiry_quarantine_and_context_admission() {
    let mut t = Trace::default();
    t.fresh(1000);
    t.step(1000, 0, plain(), &[(server(), packet(0))]);
    let remote = player(1);
    let endpoint = Endpoint::new([192, 0, 2, 3], 2345).unwrap();
    assert_eq!(t.machine.endpoint(remote, wall(10999)), Some(endpoint));
    assert_eq!(t.machine.endpoint(remote, wall(11000)), None);
    assert_eq!(t.machine.endpoint(remote, wall(999)), None);
    let Effect::SendPeer { bytes, .. } = t.machine.transition(Event::Probe {
        dispatch: t.probe.unwrap(),
        player: remote,
        wall: wall(1001),
    }) else {
        panic!()
    };
    assert_eq!(&bytes[24..32], &0u64.to_le_bytes());
    t.step(2000, 0, plain(), &[(server(), packet(1))]);
    let Effect::SendPeer { bytes, .. } = t.machine.transition(Event::Probe {
        dispatch: t.probe.unwrap(),
        player: remote,
        wall: wall(2000),
    }) else {
        panic!()
    };
    assert_eq!(&bytes[24..32], &1u64.to_le_bytes());
    let before = t.crypto.drops.get();
    t.reset();
    assert_eq!(t.crypto.drops.get(), before + 1);
    t.ready(1002);
    assert_eq!(t.machine.endpoint(remote, wall(1002)), None);
    assert_eq!(t.machine.peer_status(remote, wall(1002)), Status::Closed);
    t.tls(&[]);
    assert_eq!(t.crypto.drops.get(), before + 1); // mailbox not consumed yet
    t.connect(9);
    assert_eq!(t.crypto.drops.get(), before + 2);
    assert_eq!(t.machine.phase(), Phase::Off);
    for byte in [0, 4, 5, 6, 7, 8, 12, 13, 14, 15] {
        let mut p = plain();
        p[byte] = 255;
        let calls = Cell::new(0);
        let result = Introduction::<Key>::parse(&mut p, MatchId(7), player(2), |_| {
            calls.set(calls.get() + 1);
            None
        });
        assert!(result.is_none());
        if ![12, 13].contains(&byte) {
            assert_eq!(calls.get(), 0);
        }
    }
}

#[test]
fn publication_limits_and_wraparound() {
    let mut t = Trace::default();
    t.fresh(0);
    let publish = |ms, at, precise, local| Event::Publish {
        input: input(at),
        player: player(local),
        precise,
        wall: wall(ms),
    };
    assert_eq!(t.machine.transition(publish(24, 0, false, 2)), Effect::None);
    assert!(matches!(
        t.machine.transition(publish(25, 0, false, 2)),
        Effect::Publish(_)
    ));
    for event in [
        publish(50, 0, false, 2),
        publish(50, 50, true, 2),
        publish(50, 50, false, 1),
        publish(50, 51, false, 2),
    ] {
        assert_eq!(t.machine.transition(event), Effect::None);
    }
    assert!(matches!(
        t.machine.transition(publish(50, 50, false, 2)),
        Effect::Publish(_)
    ));
    t.reset();
    t.ready(u32::MAX - 30);
    assert!(matches!(
        t.machine
            .transition(publish(u32::MAX - 30, u32::MAX - 45, false, 2)),
        Effect::Publish(_)
    ));
    assert!(matches!(
        t.machine.transition(publish(10, 0, false, 2)),
        Effect::Publish(_)
    ));
}

#[test]
fn endpoint_binding_quarantine_refresh_and_packet_budget() {
    let mut t = Trace::default();
    t.fresh(1000);
    t.step(1000, 0, plain(), &[(server(), packet(0))]);
    let endpoint = Endpoint::new([192, 0, 2, 3], 2345).unwrap();
    let remote = player(1);
    let identity = Identity::new(
        Pair::new(1, 2).unwrap(),
        [0xa1; 16],
        Key {
            bytes: [0xb2; 32],
            crypto: t.crypto.clone(),
        },
    );
    let hint = crate::peer::Hint::new(game(1050), input(1050).value).unwrap();
    let bytes = identity.encode(0, hint).unwrap();
    let receive = |source| Event::Datagram {
        source,
        bytes: &bytes,
        game: game(1000),
    };
    // Wrong endpoint cannot select the peer using its authenticated player byte.
    t.machine.transition(receive(Some(server())));
    assert_eq!(
        t.machine.transition(Event::Frame {
            player: remote,
            floor: game(850),
            now: game(1000)
        }),
        Effect::Frame(Frame::default())
    );
    t.machine.transition(receive(Some(endpoint)));
    let Effect::Frame(frame) = t.machine.transition(Event::Frame {
        player: remote,
        floor: game(850),
        now: game(1000),
    }) else {
        panic!()
    };
    assert_eq!(frame.iter().count(), 1);
    let mut contradicted = input(1050);
    contradicted.value.actions = 2;
    assert_eq!(
        t.machine.transition(Event::Confirm {
            player: remote,
            input: contradicted
        }),
        Effect::Confirmed(Outcome::Contradiction)
    );
    assert_eq!(
        t.machine.peer_status(remote, wall(1000)),
        Status::Quarantined
    );
    // Refresh endpoint while preserving quarantine; new identity opens it.
    let mut refresh = plain();
    refresh[11] = 8;
    t.step(1001, 0, refresh, &[(server(), packet(1))]);
    assert_eq!(
        t.machine.peer_status(remote, wall(1001)),
        Status::Quarantined
    );
    assert_eq!(
        t.machine.endpoint(remote, wall(1001)).unwrap().ip(),
        [192, 0, 2, 8]
    );
    refresh[16] ^= 1;
    t.step(1002, 0, refresh, &[(server(), packet(2))]);
    assert_eq!(t.machine.peer_status(remote, wall(1002)), Status::Open);
    assert_eq!(t.machine.peer_status(remote, wall(11002)), Status::Closed);
    // Invalid source addresses still consume the bounded packet work allowance.
    t.machine.transition(Event::BeginPump(wall(2000)));
    for _ in 0..32 {
        t.machine.transition(receive(None));
    }
    let calls = t.crypto.calls.get();
    t.machine.transition(Event::Datagram {
        source: Some(server()),
        bytes: &packet(3),
        game: game(1000),
    });
    assert_eq!(t.crypto.calls.get(), calls);
}

fn publish(t: &mut Trace, at: u32, ms: u32) -> DispatchId {
    let Effect::Publish(id) = t.machine.transition(Event::Publish {
        input: input(at),
        player: player(2),
        precise: false,
        wall: wall(ms),
    }) else {
        panic!("publication refused")
    };
    id
}
#[test]
fn send_tickets_bind_the_admitted_input_and_allow_one_attempt_per_peer() {
    let mut t = Trace::default();
    t.fresh(1000);
    t.step(1000, 0, plain(), &[(server(), packet(0))]);
    let probe = t.probe.unwrap();
    let first = publish(&mut t, 1000, 1000);
    assert_ne!(probe, first);
    let encode = |dispatch| Event::Encode {
        dispatch,
        player: player(1),
        wall: wall(1000),
    };
    assert_eq!(t.machine.transition(encode(probe)), Effect::None);
    let Effect::SendPeer { bytes, .. } = t.machine.transition(encode(first)) else {
        panic!()
    };
    assert_eq!(&bytes[32..36], &1000u32.to_le_bytes());
    assert_eq!(&bytes[24..32], &0u64.to_le_bytes());
    assert_eq!(t.machine.transition(encode(first)), Effect::None);
    let second = publish(&mut t, 1050, 1025);
    assert_eq!(t.machine.transition(encode(first)), Effect::None);
    let Effect::SendPeer { bytes, .. } = t.machine.transition(encode(second)) else {
        panic!()
    };
    assert_eq!(&bytes[32..36], &1050u32.to_le_bytes());
    assert_eq!(&bytes[24..32], &1u64.to_le_bytes());
    let probe_event = |dispatch| Event::Probe {
        dispatch,
        player: player(1),
        wall: wall(1000),
    };
    assert_eq!(t.machine.transition(probe_event(second)), Effect::None);
    assert!(matches!(
        t.machine.transition(probe_event(probe)),
        Effect::SendPeer { .. }
    ));
    assert_eq!(t.machine.transition(probe_event(probe)), Effect::None);
    // A subsequent pump invalidates an unfinished probe batch, even if no new
    // one is due. A refused publication does not replace the admitted batch.
    t.machine.transition(Event::BeginPump(wall(1026)));
    assert_eq!(t.machine.transition(probe_event(probe)), Effect::None);
    assert_eq!(
        t.machine.transition(Event::Publish {
            input: input(1050),
            player: player(2),
            precise: false,
            wall: wall(1026)
        }),
        Effect::None
    );
}

#[test]
fn failed_signing_consumes_dispatch_once_and_ticket_exhaustion_never_wraps() {
    let mut t = Trace::default();
    t.fresh(1000);
    t.step(1000, 0, plain(), &[(server(), packet(0))]);
    let first = publish(&mut t, 1000, 1000);
    t.crypto.calls.set(0);
    t.crypto.fail.set(1);
    let encode = |dispatch| Event::Encode {
        dispatch,
        player: player(1),
        wall: wall(1000),
    };
    assert_eq!(t.machine.transition(encode(first)), Effect::None);
    t.crypto.fail.set(0);
    assert_eq!(t.machine.transition(encode(first)), Effect::None);
    let second = publish(&mut t, 1050, 1025);
    let Effect::SendPeer { bytes, .. } = t.machine.transition(encode(second)) else {
        panic!()
    };
    assert_eq!(&bytes[24..32], &1u64.to_le_bytes());
    let State::Running(round) = &mut t.machine.state else {
        panic!()
    };
    round.next_dispatch = Some(u64::MAX);
    let last = publish(&mut t, 1100, 1050);
    assert_eq!(last.raw(), u64::MAX);
    assert!(matches!(
        t.machine.transition(encode(last)),
        Effect::SendPeer { .. }
    ));
    assert_eq!(
        t.machine.transition(Event::Publish {
            input: input(1150),
            player: player(2),
            precise: false,
            wall: wall(1075)
        }),
        Effect::None
    );
    let Effect::Pump { probe, hello } = t.machine.transition(Event::BeginPump(wall(2000))) else {
        panic!()
    };
    assert!(probe.is_none());
    assert!(hello.is_some()); // login counter is independent
}

#[test]
fn replacing_only_the_match_scope_keeps_login_and_rejects_its_old_effect() {
    use crate::owner::{AccessError, Owner};
    let crypto = Rc::new(Crypto::default());
    *crypto.plain.borrow_mut() = plain();
    let mut login = Login::new(Credentials::new(
        SessionId(9),
        Key {
            bytes: [0x31; 32],
            crypto: crypto.clone(),
        },
    ));
    let round = || {
        Round::new(
            SessionId(9),
            MatchId(7),
            server(),
            player(2),
            [0x5a; 16],
            wall(1000),
        )
    };
    let owner = Owner::new();
    let handle = owner.attach(round()).ok().unwrap();
    assert!(
        handle
            .run(|state, _| {
                state.transition(RoundEvent::BeginPump {
                    login: &mut login,
                    wall: wall(1000),
                });
                state.transition(RoundEvent::Datagram {
                    login: &mut login,
                    source: Some(server()),
                    bytes: &packet(0),
                    game: game(1000),
                })
            })
            .is_ok()
    );
    assert_eq!(crypto.drops.get(), 0);
    let stale = handle.run(|state, effects| {
        let effect = state.transition(RoundEvent::BeginPump {
            login: &mut login,
            wall: wall(2000),
        });
        assert_eq!(
            effects.run(|| {
                owner.replace(round()).ok().unwrap();
            }),
            Err(AccessError::Stale)
        );
        assert_eq!(crypto.drops.get(), 0); // old key is still borrowed by this lease
        effect
    });
    assert!(matches!(stale, Err(AccessError::Stale)));
    assert_eq!(crypto.drops.get(), 1); // only the old peer key retired
    let effect = owner
        .current()
        .unwrap()
        .run(|state, _| {
            state.transition(RoundEvent::BeginPump {
                login: &mut login,
                wall: wall(1000),
            })
        })
        .unwrap();
    let Effect::Pump {
        hello: Some(hello), ..
    } = effect
    else {
        panic!()
    };
    assert_eq!(&hello[28..36], &2u64.to_le_bytes()); // rejected effect still consumed 1
    drop(owner);
    assert_eq!(crypto.drops.get(), 1);
    drop(login);
    assert_eq!(crypto.drops.get(), 2);
}

#[test]
fn wrong_login_cannot_start_or_spend_a_round_control_budget() {
    let crypto = Rc::new(Crypto::default());
    let mut login = Login::new(Credentials::new(
        SessionId(8),
        Key {
            bytes: [0x31; 32],
            crypto: crypto.clone(),
        },
    ));
    let mut round = Round::new(
        SessionId(9),
        MatchId(7),
        server(),
        player(2),
        [0x5a; 16],
        wall(1000),
    );
    assert_eq!(
        round.transition(RoundEvent::BeginPump {
            login: &mut login,
            wall: wall(1000)
        }),
        Effect::None
    );
    assert_eq!(
        round.transition(RoundEvent::Datagram {
            login: &mut login,
            source: Some(server()),
            bytes: &packet(0),
            game: game(1000)
        }),
        Effect::None
    );
    assert!(round.pump.is_none());
    assert_eq!(round.credit, 32000);
    assert_eq!(login.next, Some(0));
    assert_eq!(crypto.calls.get(), 0);
}

/// The login mailbox (crate::login) against the frozen C's `pp_tls_reply` and
/// `pp_connect`: which reply becomes the login, when, and what its request
/// sequence does, compared event by event with the C state and its hellos.
#[test]
fn frozen_c_login_mailbox_equivalence() {
    let mut t = Trace::default();
    let full = |session: u32, fill: u8| {
        let mut p = std::vec![0u8; 47];
        p[0] = 8;
        p[1..5].copy_from_slice(&session.to_le_bytes());
        p[11..15].copy_from_slice(b"SPK1");
        p[15..].fill(fill);
        p
    };
    // A complete reply becomes the login at the next connect, not before.
    t.tls(&full(9, 0x31));
    t.step(0, 0, plain(), &[]);
    t.connect(9);
    t.ready(1000);
    t.step(1000, 0, plain(), &[]);
    // The stock 11-byte reply of a game that did not advertise the protocol,
    // and every shorter or longer one: the login is forgotten at the connect.
    let legacy = &full(9, 0x31)[..11];
    t.tls(legacy);
    t.step(2000, 0, plain(), &[]); // still the old login until the connect
    t.connect(9);
    t.step(3000, 0, plain(), &[]);
    for size in [0, 1, 11, 15, 46, 48] {
        t.tls(&full(9, 0x31));
        t.connect(9);
        let mut bytes = full(9, 0x31);
        bytes.resize(size, 0x31);
        t.tls(&bytes);
        t.connect(9);
    }
    // A wrong first byte or tag is no credential either.
    for (at, value) in [(0usize, 9u8), (11, b'X'), (14, b'2')] {
        let mut bytes = full(9, 0x31);
        bytes[at] = value;
        t.tls(&full(9, 0x31));
        t.connect(9);
        t.tls(&bytes);
        t.connect(9);
    }
    // A new login while a match runs on the old one: the old key and its
    // requests go on until the next connect, which starts the new one at 0.
    t.tls(&full(9, 0x31));
    t.connect(9);
    t.ready(4000);
    t.step(4000, 0, plain(), &[]);
    t.tls(&full(9, 0x42));
    t.step(5000, 0, plain(), &[]);
    t.tls(&full(10, 0x53)); // replaces the waiting one, never the running login
    t.step(6000, 0, plain(), &[]);
    t.connect(9); // session 10 now: no match for session 9
    t.connect(10);
    t.ready(7000);
    t.step(7000, 0, plain(), &[]);
    // Two connects with nothing new keep the login and its sequence.
    t.connect(10);
    t.ready(8000);
    t.step(8000, 0, plain(), &[]);
    // The request sequence ends at u64::MAX and never wraps, across resets,
    // reconnects and further steps; only a new login starts it again.
    t.seed(u64::MAX - 1);
    for ms in [9000, 10000, 11000, 12000] {
        t.step(ms, 0, plain(), &[]);
    }
    t.reset();
    t.ready(13000);
    t.step(13000, 0, plain(), &[]);
    t.connect(10);
    t.ready(14000);
    t.step(14000, 0, plain(), &[]);
    t.tls(&full(10, 0x64));
    t.connect(10);
    t.ready(15000);
    t.step(15000, 0, plain(), &[]);
    assert!(t.mailbox.is_wiped(), "the mailbox keeps no secret once taken");
    t.compare();
}

/// Each login key is dropped (and so erased) when it is replaced or cleared.
#[test]
fn replaced_and_cleared_logins_drop_their_keys() {
    let mut t = Trace::default();
    t.credentials();
    t.connect(9);
    let drops = t.crypto.drops.get();
    t.credentials();
    t.connect(9);
    assert_eq!(t.crypto.drops.get(), drops + 1, "the replaced key is dropped");
    t.tls(&[8; 11]);
    t.connect(9);
    assert_eq!(t.crypto.drops.get(), drops + 2, "the cleared key is dropped");
    assert!(t.mailbox.is_wiped());
}

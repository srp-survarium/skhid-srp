use super::*;
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    fs,
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    vec,
    vec::Vec,
};

// Test-only HMAC construction, compared byte-for-byte with OpenSSL in the C
// oracle. Production receives its provider through MacKey; it never uses this.
fn hmac(key: &[u8; 32], bytes: &[u8]) -> [u8; 32] {
    let mut inner_pad = [0x36; 64];
    let mut outer_pad = [0x5c; 64];
    for i in 0..32 {
        inner_pad[i] ^= key[i];
        outer_pad[i] ^= key[i];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(bytes);
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner.finalize());
    outer.finalize().into()
}
#[derive(Default)]
struct Crypto {
    calls: Cell<u8>,
    fail: Cell<u8>,
    drops: Cell<usize>,
}
struct TestKey {
    bytes: [u8; 32],
    crypto: Rc<Crypto>,
}
impl MacKey for TestKey {
    fn same_key(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
    fn sign(&self, message: &[u8]) -> Option<[u8; 32]> {
        let call = self.crypto.calls.get() + 1;
        self.crypto.calls.set(call);
        (call != self.crypto.fail.get()).then(|| hmac(&self.bytes, message))
    }
    fn verify(&self, message: &[u8], tag: &[u8; 32]) -> bool {
        self.sign(message).is_some_and(|actual| actual == *tag)
    }
}
impl Drop for TestKey {
    fn drop(&mut self) {
        self.crypto.drops.set(self.crypto.drops.get() + 1);
        self.bytes.fill(0); // Test storage only; no erasure guarantee is claimed.
    }
}
fn time(ms: u32) -> GameTime {
    GameTime::from_millis(ms)
}
fn input(ms: u32, actions: u32) -> ConfirmedInput {
    ConfirmedInput {
        time: time(ms),
        value: Value {
            rotation: [0, 0x30, 0, 0xb0],
            actions,
        },
    }
}
fn id_bytes() -> [u8; 50] {
    let mut id = [0; 50];
    for (i, b) in id[..16].iter_mut().enumerate() {
        *b = 100 + i as u8;
    }
    id[16] = 1;
    id[17] = 2;
    for (i, b) in id[18..].iter_mut().enumerate() {
        *b = 1 + i as u8;
    }
    id
}
fn identity(bytes: &[u8; 50], crypto: &Rc<Crypto>) -> Option<Identity<TestKey>> {
    Some(Identity::new(
        Pair::new(bytes[16], bytes[17])?,
        bytes[..16].try_into().unwrap(),
        TestKey {
            bytes: bytes[18..].try_into().unwrap(),
            crypto: crypto.clone(),
        },
    ))
}
fn put_input(out: &mut Vec<u8>, input: ConfirmedInput) {
    out.extend(input.time.millis().to_le_bytes());
    out.extend(input.value.encode());
}
fn put_identity(out: &mut Vec<u8>, identity: &Identity<TestKey>) {
    out.extend(identity.epoch);
    out.push(identity.pair.sender);
    out.push(identity.pair.recipient);
    out.extend(identity.key.bytes);
}
fn authenticate(packet: &mut [u8], id: &[u8; 50]) {
    let tag = hmac(id[18..].try_into().unwrap(), &packet[..44]);
    packet[44..76].copy_from_slice(&tag);
}
fn packet(sequence: u64, value: ConfirmedInput, id: &[u8; 50]) -> Vec<u8> {
    let mut bytes = vec![b'S', b'P', b'P', 1, 1, id[16], id[17], 0];
    bytes.extend(&id[..16]);
    bytes.extend(sequence.to_le_bytes());
    put_input(&mut bytes, value);
    bytes.extend([0; 32]);
    authenticate(&mut bytes, id);
    bytes
}
fn result_code(outcome: Outcome) -> u8 {
    match outcome {
        Outcome::Ignored => 0,
        Outcome::Changed => 1,
        Outcome::Rejected => 2,
        Outcome::Contradiction => 3,
    }
}

#[derive(Default)]
struct Trace {
    link: Link<TestKey>,
    crypto: Rc<Crypto>,
    commands: Vec<u8>,
    expected: Vec<u8>,
    offsets: Vec<usize>,
}
impl Trace {
    fn begin(&mut self, command: u8, fail: u8) {
        self.offsets.push(self.expected.len());
        self.commands.extend([command, fail]);
        self.crypto.calls.set(0);
        self.crypto.fail.set(fail);
    }
    fn snapshot(&mut self, result: u8) {
        let out = &mut self.expected;
        out.extend([
            result,
            self.crypto.calls.get(),
            match self.link.status() {
                Status::Closed => 0,
                Status::Open => 1,
                Status::Quarantined => 2,
            },
        ]);
        match &self.link.state {
            State::Closed => out.extend([0; 50]),
            State::Open(open) => put_identity(out, &open.identity),
            State::Quarantined(id) => put_identity(out, id),
        }
        if let State::Open(open) = &self.link.state {
            out.extend(open.floor.millis().to_le_bytes());
            out.extend(open.rate_time.millis().to_le_bytes());
            out.extend(open.credits.to_le_bytes());
            out.push(u8::from(open.sequence.is_some()));
            out.extend(open.sequence.unwrap_or(0).to_le_bytes());
            out.push(open.frame.iter().count() as u8);
            for hint in open.frame.hints {
                if let Some(hint) = hint {
                    put_input(
                        out,
                        ConfirmedInput {
                            time: hint.time,
                            value: hint.value,
                        },
                    );
                } else {
                    out.extend([0; 12]);
                }
            }
        } else {
            out.extend([0; 118]);
        }
    }
    fn event(&mut self, event: Event<'_, TestKey>) -> Outcome {
        let outcome = self.link.transition(event);
        self.snapshot(result_code(outcome));
        outcome
    }
    fn reset(&mut self) {
        self.begin(0, 0);
        self.event(Event::Reset);
    }
    fn introduce(&mut self, id: &[u8; 50], floor: u32, now: u32) -> Outcome {
        self.begin(1, 0);
        self.commands.extend(id);
        self.commands.extend(floor.to_le_bytes());
        self.commands.extend(now.to_le_bytes());
        if let Some(identity) = identity(id, &self.crypto) {
            self.event(Event::Introduce {
                identity,
                floor: time(floor),
                now: time(now),
            })
        } else {
            self.snapshot(2);
            Outcome::Rejected
        }
    }
    fn open(&mut self, floor: u32, now: u32) {
        self.reset();
        assert_eq!(self.introduce(&id_bytes(), floor, now), Outcome::Changed);
    }
    fn receive(&mut self, bytes: &[u8], now: u32, fail: u8) -> Outcome {
        self.begin(2, fail);
        self.commands.extend(now.to_le_bytes());
        self.commands.extend((bytes.len() as u32).to_le_bytes());
        self.commands.extend(bytes);
        self.event(Event::Receive {
            bytes,
            now: time(now),
        })
    }
    fn confirm(&mut self, input: ConfirmedInput) -> Outcome {
        self.begin(3, 0);
        put_input(&mut self.commands, input);
        self.event(Event::Confirm(input))
    }
    fn advance(&mut self, floor: u32, now: u32) -> Outcome {
        self.begin(4, 0);
        self.commands.extend(floor.to_le_bytes());
        self.commands.extend(now.to_le_bytes());
        self.event(Event::Advance {
            floor: time(floor),
            now: time(now),
        })
    }
    fn frame(&mut self, floor: u32, now: u32) -> Frame {
        self.begin(5, 0);
        self.commands.extend(floor.to_le_bytes());
        self.commands.extend(now.to_le_bytes());
        let frame = self.link.frame(time(floor), time(now));
        self.snapshot(4);
        frame
    }
    fn encode(&mut self, id: &[u8; 50], sequence: u64, input: Option<ConfirmedInput>, fail: u8) {
        self.begin(if input.is_some() { 6 } else { 7 }, fail);
        self.commands.extend(id);
        self.commands.extend(sequence.to_le_bytes());
        if let Some(input) = input {
            put_input(&mut self.commands, input);
        }
        let encoded = identity(id, &self.crypto).and_then(|id| match input {
            Some(input) => id.encode(sequence, Hint::new(input.time, input.value)?),
            None => id.encode_probe(sequence),
        });
        self.expected
            .extend([u8::from(encoded.is_some()), self.crypto.calls.get()]);
        self.expected.extend(encoded.unwrap_or([0; WIRE_SIZE]));
    }
    fn compare(self) {
        let directory = Temp::new();
        let baseline = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/peer_baseline");
        let exe = directory.0.join("oracle");
        let compile = Command::new("cc")
            .args(["-std=c11", "-O2", "-Wall", "-Wextra", "-Werror"])
            .arg(baseline.join("peer_prediction_026g.c"))
            .arg(baseline.join("oracle.c"))
            .args(["-lcrypto", "-o"])
            .arg(&exe)
            .output()
            .expect("C compiler in nix develop");
        assert!(
            compile.status.success(),
            "{}",
            std::string::String::from_utf8_lossy(&compile.stderr)
        );
        let stdin = directory.0.join("commands.bin");
        fs::write(&stdin, &self.commands).unwrap();
        let output = Command::new(exe)
            .stdin(Stdio::from(fs::File::open(stdin).unwrap()))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "C oracle failed: {}",
            std::string::String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.stdout.len(), self.expected.len(), "trace length");
        if let Some(at) = output
            .stdout
            .iter()
            .zip(&self.expected)
            .position(|(a, b)| a != b)
        {
            let event = self.offsets.partition_point(|offset| *offset <= at) - 1;
            panic!(
                "C/Rust mismatch at event {event}, byte {}: C={} Rust={}",
                at - self.offsets[event],
                output.stdout[at],
                self.expected[at]
            );
        }
        std::println!(
            "peer baseline: {} events, {} output bytes match OpenSSL/C",
            self.offsets.len(),
            self.expected.len()
        );
    }
}
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(std::format!("srp-peer-{}-{nonce}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn sample(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

#[test]
fn c_equivalence_stateful_adversarial_and_provider_failures() {
    let mut t = Trace::default();
    let id = id_bytes();
    let good = packet(0, input(1050, 1), &id);
    // Every wire bit, every short/overlong allocation, all provider outcomes.
    for byte in 0..WIRE_SIZE {
        for bit in 0..8 {
            t.open(900, 1000);
            let mut bad = good.clone();
            bad[byte] ^= 1 << bit;
            assert_eq!(t.receive(&bad, 1000, 0), Outcome::Rejected);
            assert_eq!(t.receive(&good, 1000, 0), Outcome::Changed);
        }
    }
    for size in 0..=256 {
        t.open(900, 1000);
        let mut wire = good.clone();
        wire.resize(size, 0);
        t.receive(&wire, 1000, 0);
        t.frame(900, 1000);
    }
    for fail in 0..=2 {
        for seq in [0, 1, u64::MAX] {
            t.encode(&id, seq, Some(input(1050, 1)), fail);
            t.encode(&id, seq, None, fail);
        }
    }
    t.open(900, 1000);
    assert_eq!(t.receive(&good, 1000, 1), Outcome::Rejected);
    assert_eq!(t.receive(&good, 1000, 0), Outcome::Changed);
    assert_eq!(t.receive(&good, 1000, 0), Outcome::Rejected);
    // Invalid identities rejected at construction, without resetting live state.
    for sender in 0..=255 {
        for recipient in [0, 1, 2, 19, 20, 255] {
            let mut other = id;
            other[16] = sender;
            other[17] = recipient;
            t.introduce(&other, 0, 1000);
            t.encode(&other, 0, Some(input(0, 1)), 0);
        }
    }
    // Admission preserves signed half bits. Invalid actions/rotations can also
    // arrive with valid authentication and must consume credit before rejection.
    for half in 0..=u16::MAX {
        let value = Value {
            rotation: [half as u8, (half >> 8) as u8, 0, 0],
            actions: 1,
        };
        assert_eq!(
            Hint::new(time(1000), value).is_some(),
            half & 0x7c00 < 25 << 10
        );
    }
    for bit in 0..32 {
        t.open(900, 1000);
        let value = input(1050, 1 << bit);
        t.encode(&id, 0, Some(value), 0);
        t.receive(&packet(0, value, &id), 1000, 0);
    }
    for exponent in 25..32 {
        for sign in 0..2 {
            t.open(900, 1000);
            let mut value = input(1050, 1);
            value.value.rotation[..2]
                .copy_from_slice(&((sign << 15 | exponent << 10 | 1) as u16).to_le_bytes());
            t.receive(&packet(0, value, &id), 1000, 0);
            t.encode(&id, 0, Some(value), 0);
        }
    }
    // Sorted hints, repeated input, confirmed pruning, quarantine and refresh.
    t.open(900, 1000);
    assert_eq!(
        t.receive(&packet(1, input(1050, 1), &id), 1000, 0),
        Outcome::Changed
    );
    assert_eq!(
        t.receive(&packet(2, input(1000, 2), &id), 1000, 0),
        Outcome::Changed
    );
    assert_eq!(
        t.receive(&packet(3, input(1000, 2), &id), 1000, 0),
        Outcome::Ignored
    );
    assert_eq!(t.introduce(&id, 0, 1000), Outcome::Ignored);
    assert_eq!(
        t.receive(&packet(3, input(1000, 2), &id), 1000, 0),
        Outcome::Rejected
    );
    let frame = t.frame(900, 1000);
    assert_eq!(
        frame.iter().map(Hint::time).collect::<Vec<_>>(),
        [time(1000), time(1050)]
    );
    assert_eq!(t.confirm(input(1000, 2)), Outcome::Changed);
    assert_eq!(t.confirm(input(1050, 1 << 26)), Outcome::Contradiction);
    assert_eq!(t.introduce(&id, 0, 1000), Outcome::Rejected);
    t.receive(&good, 1000, 0);
    t.confirm(input(1100, 0));
    t.frame(0, 1000);
    let mut fresh = id;
    fresh[0] ^= 1;
    assert_eq!(t.introduce(&fresh, 900, 1000), Outcome::Changed);
    t.receive(&good, 1000, 0);
    t.open(900, 1000);
    t.receive(&good, 1000, 0);
    assert_eq!(
        t.receive(&packet(1, input(1050, 2), &id), 1000, 0),
        Outcome::Contradiction
    );
    fresh = id;
    fresh[18] ^= 1;
    assert_eq!(t.introduce(&fresh, 900, 1000), Outcome::Changed);
    // Capacity, burst credit, exact refill, backwards/ambiguous clocks and wrap.
    for now in [1000u32, 0xffff_fff0] {
        t.open(now.wrapping_sub(200), now);
        for seq in 0..8 {
            assert_eq!(
                t.receive(
                    &packet(seq, input(now.wrapping_add(seq as u32), 1), &id),
                    now,
                    0
                ),
                Outcome::Changed
            );
        }
        let ninth = packet(8, input(now.wrapping_add(50), 1), &id);
        for delta in [0, 24, 25, 49, 50, 75, 200, 199, 0x8000_00c8] {
            t.receive(&ninth, now.wrapping_add(delta), 0);
        }
        t.frame(now.wrapping_add(7), now.wrapping_add(200));
        t.receive(&ninth, now.wrapping_add(225), 0);
        t.advance(now.wrapping_add(50), now.wrapping_add(225));
        t.confirm(input(now.wrapping_sub(200), 1));
    }
    for delta in [
        0u32,
        1,
        100,
        101,
        u32::MAX - 149,
        u32::MAX - 150,
        0x8000_0000,
    ] {
        t.open(800, 1000);
        t.receive(
            &packet(0, input(1000u32.wrapping_add(delta), 1), &id),
            1000,
            0,
        );
    }
    t.open(0xffff_ff00, 0xffff_fff0);
    t.receive(&packet(1, input(10, 1), &id), 0xffff_fff0, 0);
    t.advance(0xffff_ff00, 160);
    t.advance(0xffff_ff00, 161);
    // Probes update sequence, never hint history; nonzero probe payload rejects
    // without burning the sequence. Sequence exhaustion never wraps.
    t.open(900, 1000);
    let mut probe = packet(
        0,
        ConfirmedInput {
            time: time(0),
            value: Value {
                rotation: [0; 4],
                actions: 0,
            },
        },
        &id,
    );
    probe[4] = 2;
    authenticate(&mut probe, &id);
    assert_eq!(t.receive(&probe, 1000, 0), Outcome::Ignored);
    t.receive(&probe, 1000, 0);
    probe[24] = 1;
    probe[32] = 1;
    authenticate(&mut probe, &id);
    assert_eq!(t.receive(&probe, 1000, 0), Outcome::Rejected);
    probe[32] = 0;
    authenticate(&mut probe, &id);
    assert_eq!(t.receive(&probe, 1000, 0), Outcome::Ignored);
    probe[24..32].copy_from_slice(&u64::MAX.to_le_bytes());
    authenticate(&mut probe, &id);
    t.receive(&probe, 1000, 0);
    t.receive(&good, 1000, 0);
    t.frame(900, 1000);
    // Original C adversarial distribution, followed by persistent mixed events.
    let mut seed = 0x734b_e129;
    for iteration in 0..65_536 {
        let now = sample(&mut seed);
        t.open(now.wrapping_sub(151), now);
        let mut wire = packet(iteration, input(now, 1), &id);
        match iteration % 4 {
            0 => {
                for byte in &mut wire {
                    *byte = sample(&mut seed) as u8;
                }
            }
            1 => {
                for byte in &mut wire[24..44] {
                    *byte = sample(&mut seed) as u8;
                }
                authenticate(&mut wire, &id);
            }
            2 => {
                for byte in &mut wire[36..44] {
                    *byte = sample(&mut seed) as u8;
                }
                authenticate(&mut wire, &id);
            }
            _ => (),
        }
        t.receive(&wire, now, 0);
        t.frame(now.wrapping_sub(151), now);
    }
    for run in 0..128 {
        let mut now = sample(&mut seed);
        t.open(now.wrapping_sub(151), now);
        for seq in 0..256 {
            let choose = sample(&mut seed);
            now = now.wrapping_add(choose % 40);
            let at = now.wrapping_add((choose >> 8) % 300).wrapping_sub(150);
            match choose % 12 {
                0 => {
                    t.confirm(input(at, 1 << (choose % 32)));
                }
                1 => {
                    t.advance(at, now);
                }
                2 => {
                    t.frame(at, now);
                }
                3 => {
                    t.introduce(&id, now.wrapping_sub(151), now);
                }
                4 => {
                    t.reset();
                }
                _ => {
                    t.receive(
                        &packet(seq + run * 256, input(at, 1), &id),
                        now,
                        u8::from(choose.is_multiple_of(31)),
                    );
                }
            }
        }
    }
    t.compare();
}

#[test]
fn secret_ownership_quarantine_replacement_reset_and_drop() {
    let crypto = Rc::new(Crypto::default());
    let id = id_bytes();
    let mut link = Link::new();
    let introduce = |id: &[u8; 50]| Event::Introduce {
        identity: identity(id, &crypto).unwrap(),
        floor: time(900),
        now: time(1000),
    };
    link.transition(introduce(&id));
    assert_eq!(crypto.drops.get(), 0);
    link.transition(introduce(&id));
    assert_eq!(crypto.drops.get(), 1);
    link.transition(Event::Receive {
        bytes: &packet(0, input(1050, 1), &id),
        now: time(1000),
    });
    link.transition(Event::Confirm(input(1050, 2)));
    assert_eq!(link.status(), Status::Quarantined);
    assert_eq!(crypto.drops.get(), 1);
    link.transition(introduce(&id));
    assert_eq!(crypto.drops.get(), 2);
    let mut new = id;
    new[0] ^= 1;
    link.transition(introduce(&new));
    assert_eq!(crypto.drops.get(), 3);
    link.transition(Event::Reset);
    assert_eq!(crypto.drops.get(), 4);
    link.transition(introduce(&id));
    drop(link);
    assert_eq!(crypto.drops.get(), 5);
}

#[test]
fn bank_owns_both_directions_and_refresh_preserves_sequences_and_quarantine() {
    use crate::peer_bank::{Bank, Introduction};
    use net_protocol::input::Roster;
    let crypto = Rc::new(Crypto::default());
    let id = id_bytes();
    let player = Roster::new(20).unwrap().player(id[16]).unwrap();
    let mut bank = Bank::new();
    assert_eq!(
        bank.introduce(identity(&id, &crypto).unwrap(), time(900), time(1000)),
        Introduction::Replaced
    );
    let mut reverse = id;
    reverse.swap(16, 17);
    let remote = identity(&reverse, &crypto).unwrap();
    assert_eq!(
        bank.encode(player, Some(input(1000, 1))),
        remote.encode(0, Hint::new(time(1000), input(1000, 1).value).unwrap())
    );
    assert_eq!(
        bank.introduce(identity(&id, &crypto).unwrap(), time(0), time(0)),
        Introduction::Refreshed
    );
    assert_eq!(bank.encode(player, None), remote.encode_probe(1));
    // Invalid hints and failed authentication still burn a reserved sequence.
    assert_eq!(bank.encode(player, Some(input(1000, 1 << 26))), None);
    crypto.fail.set(crypto.calls.get() + 1);
    assert_eq!(bank.encode(player, None), None);
    crypto.fail.set(0);
    assert_eq!(bank.encode(player, None), remote.encode_probe(4));
    let incoming = identity(&id, &crypto).unwrap();
    let bytes = incoming
        .encode(0, Hint::new(time(1000), input(1000, 1).value).unwrap())
        .unwrap();
    assert_eq!(bank.receive(player, &bytes, time(1000)), Outcome::Changed);
    assert_eq!(bank.receive(player, &bytes, time(1000)), Outcome::Rejected);
    assert_eq!(bank.confirm(player, input(1000, 2)), Outcome::Contradiction);
    assert_eq!(
        bank.introduce(identity(&id, &crypto).unwrap(), time(900), time(1000)),
        Introduction::Refreshed
    );
    assert_eq!(bank.status(player), Status::Quarantined);
    assert_eq!(bank.encode(player, None), None);
    assert_eq!(bank.frame(player, time(900), time(1000)).iter().count(), 0);
    let mut rotated = id;
    rotated[0] ^= 1;
    assert_eq!(
        bank.introduce(identity(&rotated, &crypto).unwrap(), time(900), time(1000)),
        Introduction::Replaced
    );
    assert_eq!(bank.status(player), Status::Open);
    assert_eq!(
        &bank.encode(player, None).unwrap()[24..32],
        &0u64.to_le_bytes()
    );
    drop(bank);
    drop(remote);
    drop(incoming);
    assert_eq!(crypto.drops.get(), 6); // both refresh keys, replaced key, three live identities
}

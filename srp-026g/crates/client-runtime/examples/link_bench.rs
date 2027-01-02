//! What the link costs the thread that runs it, in instructions: a full match's traffic through
//! `client_runtime::link`, a frame at a time as the exe's host drives it (take what came, hand it on,
//! send the queue), against the server's own transport.
//!
//!     cargo run --release -p client-runtime --example link_bench [-- --trace <folder>]
//!
//! With `--trace` nothing is counted: each load's traffic is written to `<folder>/<load>.txt`, for
//! the count of the same traffic in the exe (`client-patches/count_match_link_026g.py`). A line is
//! `F <frame> <ms>` (a frame begins), `Q <joins> <lifetime> <resend ms> <hex>` (the game queues a
//! message: lifetime 0 is once, 4294967295 until acked, else milliseconds), `D <hex>` (a datagram
//! of the server's arrives). What is queued before the first frame is the connect's message.
//!
//! Two loads: the server as it is, which lets a relay wait 15 ms for others to share its datagram
//! (some 70 datagrams a second to a game of a full match), and a server that sends every message at
//! once, asked 220 times a second (the most seen before it gathered). 400 relays a second either way
//! (20 players, 20 ticks, each player's at its own moment of the tick, as their inputs come), a ping
//! a second, a world of 40 KB in parts after ten seconds; up go an input a tick, a ping's answer and
//! a world's hash a second, and once a world in 128 chunks. 60 frames a second, 20 seconds.
//!
//! Instructions, not time: a count does not move with what else the machine does. The program runs
//! itself as a traced child and the parent steps it through each counted stretch one instruction at a
//! time (the processor's own counter is not open to a user on every machine). A count sees no cache
//! miss, no mispredicted branch and no system call's cost: the socket's calls, which a host pays
//! beside this, are not in it, and what a frame costs in time is measured in a game.

use client_runtime::link::{
    Config, Host, Letter, Life, Link, Mail, Millis, Outgoing, Policy, Ports, Received, Route, SLOTS, Slot,
};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use udp_transport::{Config as ServerConfig, Table, Transport};

/// No address, no data: ptrace's last two arguments where a request takes none.
const NONE: *mut libc::c_void = core::ptr::null_mut();

/// The count of the stretch that just ended: the parent writes it here.
static COUNT: AtomicU64 = AtomicU64::new(0);

/// The start or the end of a counted stretch: a breakpoint the tracing parent stops at.
#[inline(always)]
fn mark() {
    // SAFETY: one `int3`; the tracing parent takes the trap and lets the program go on.
    unsafe { core::arch::asm!("int3", options(nomem, nostack)) };
}

/// Whether the run is counted (a traced child) or only written down (`--trace`).
static COUNTING: AtomicBool = AtomicBool::new(true);

/// Runs `f` and gives how many instructions it took.
#[inline(always)]
fn counted<R>(f: impl FnOnce() -> R) -> (R, u64) {
    if !COUNTING.load(Relaxed) {
        return (f(), 0);
    }
    mark();
    let out = f();
    mark();
    (out, COUNT.load(Relaxed))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The parent: lets the child run, and between two breakpoints steps it an instruction at a time,
/// counting, and writes the count into the child's `COUNT`.
fn trace(child: libc::pid_t) {
    let mut status = 0;
    // SAFETY: ptrace and waitpid on our own child, which asked to be traced; `info` and `status` are ours.
    unsafe {
        libc::waitpid(child, &mut status, 0);
        libc::ptrace(libc::PTRACE_CONT, child, NONE, NONE);
        loop {
            libc::waitpid(child, &mut status, 0);
            if libc::WIFEXITED(status) || libc::WIFSIGNALED(status) {
                assert!(libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0, "the counted run failed");
                return;
            }
            if libc::WSTOPSIG(status) != libc::SIGTRAP {
                libc::ptrace(libc::PTRACE_CONT, child, NONE, libc::WSTOPSIG(status) as libc::c_long);
                continue;
            }
            let mut count = 0u64;
            loop {
                libc::ptrace(libc::PTRACE_SINGLESTEP, child, NONE, NONE);
                libc::waitpid(child, &mut status, 0);
                assert!(libc::WIFSTOPPED(status), "the counted run ended inside a stretch");
                let mut info: libc::siginfo_t = core::mem::zeroed();
                libc::ptrace(libc::PTRACE_GETSIGINFO, child, NONE, &raw mut info);
                // A step's trap; anything else is the breakpoint that ends the stretch.
                if libc::WSTOPSIG(status) == libc::SIGTRAP && info.si_code == libc::TRAP_TRACE {
                    count += 1;
                } else {
                    break;
                }
            }
            libc::ptrace(libc::PTRACE_POKEDATA, child, COUNT.as_ptr(), count as libc::c_long);
            libc::ptrace(libc::PTRACE_CONT, child, NONE, NONE);
        }
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

/// The exe's host in small: datagrams out into one block (where the exe's calls the socket),
/// messages into the mail.
struct Game {
    out: Vec<u8>,
    out_ends: Vec<usize>,
    mail: Mail,
    held: usize,
}

impl Host for Game {
    fn datagram(&mut self, _: u16, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
        self.out_ends.push(self.out.len());
    }
    fn greeted(&mut self) {
        assert!(self.mail.push(Letter::Greeted));
    }
    fn refused(&mut self, id: u8) {
        assert!(self.mail.push(Letter::Refused(id)));
    }
    fn deliver(&mut self, id: u8, payload: &[u8]) {
        assert!(self.mail.push(Letter::Message { id, payload }));
    }
    fn released(&mut self, _: Slot) {
        self.held -= 1;
    }
}

/// One frame: its instructions, and what it did.
#[derive(Clone, Copy, Default)]
struct Frame {
    taking: u64,
    handing: u64,
    sending: u64,
    datagrams_in: u32,
    bytes_in: u32,
    messages: u32,
    datagrams_out: u32,
}

impl Frame {
    fn whole(&self) -> u64 {
        self.taking + self.handing + self.sending
    }
}

/// What the server makes of its messages.
#[derive(Clone, Copy)]
struct Load {
    name: &'static str,
    /// How long a relay waits for others to share its datagram.
    gather: Duration,
    /// How often the server is asked for its datagrams, in a second.
    polls: u32,
    /// The trace's file.
    file: &'static str,
}

const LOADS: [Load; 2] = [
    Load { name: "the server as it is (a relay waits 15 ms for others)", gather: Duration::from_millis(15), polls: 1000, file: "gathered.txt" },
    Load { name: "every message at once, 220 times a second", gather: Duration::ZERO, polls: 220, file: "at-once.txt" },
];

/// One run: every frame, the instructions of each message the game queued, and the traffic's lines.
fn run(load: Load, frames: usize) -> (Vec<Frame>, Vec<u64>, Vec<String>) {
    let start = Instant::now();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let config = ServerConfig { gather: load.gather, ..ServerConfig::for_table(Table::Match) };
    let mut server = Transport::with_config(Table::Match, config, start);
    let mut link = Link::new(Config::MATCH);
    let mut game =
        Game { out: Vec::with_capacity(1 << 17), out_ends: Vec::with_capacity(512), mail: Mail::new(), held: 0 };
    let mut queued = Vec::new();
    let mut trace = Vec::new();
    link.connect(Millis::new(0), 1236, 1, &mut game);
    let mut send = |link: &mut Link, game: &mut Game, trace: &mut Vec<String>, bytes: &[u8], joins: bool| {
        let policy = Policy::of(bytes[0]).unwrap();
        let life = match policy.life {
            Life::Once => 0,
            Life::Forever => u32::MAX,
            Life::For(ms) => ms,
        };
        trace.push(format!("Q {} {life} {} {}", u8::from(joins), policy.resend_ms, hex(bytes)));
        let message = Outgoing { bytes, policy, route: Route::Any, joins };
        let (sent, count) = counted(|| link.send(message));
        sent.unwrap();
        queued.push(count);
        game.held += 1;
    };
    send(&mut link, &mut game, &mut trace, &[0xD8, 1, 2, 3, 4, 0], true);
    server.send(0xE3, &[0xD4, 4, 0xD4, 4]).unwrap();
    server.set_roster_size(20);
    link.set_mask_bytes(3);
    link.set_ports(Ports::one(1236));

    let mut done = Vec::with_capacity(frames);
    // What is on its way: a datagram takes 20 ms each way.
    let mut to_game: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut to_server: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut checksum = 0u64;
    let mut server_ms = 0u64;
    // The server is asked for its datagrams as often as the load says.
    let spacing = 1000.0 / f64::from(load.polls);
    let mut next_poll = 0.0f64;
    for frame in 0..frames {
        let ms = frame as u64 * 1000 / 60;
        // The server's side up to this frame, not counted.
        while server_ms <= ms {
            let now = start + Duration::from_millis(server_ms);
            let (due, later): (Vec<_>, Vec<_>) =
                std::mem::take(&mut to_server).into_iter().partition(|(at, _)| *at <= server_ms);
            to_server = later;
            for (_, datagram) in due {
                server.receive(&datagram, now);
            }
            for player in 0..20u8 {
                if server_ms % 50 == u64::from(player) * 5 / 2 {
                    let mut relay = vec![(server_ms / 50) as u8, player];
                    relay.extend(rng.bytes(8));
                    server.send(0xEB, &relay).unwrap();
                }
            }
            if server_ms % 1000 == 500 {
                server.send(0xE5, &rng.bytes(7)).unwrap();
            }
            if server_ms == 10_000 {
                server.send(0xE8, &rng.bytes(40_000)).unwrap();
            }
            if server_ms as f64 >= next_poll {
                next_poll += spacing;
                for datagram in server.poll(now) {
                    to_game.push((server_ms + 20, datagram));
                }
            }
            server_ms += 1;
        }
        // The game's messages of the frame: each one's queueing is counted by itself.
        let now = Millis::new(ms as u32);
        trace.push(format!("F {frame} {ms}"));
        if frame % 3 == 0 {
            let mut input = vec![0xDC, (ms / 50) as u8];
            input.extend(rng.bytes(8));
            send(&mut link, &mut game, &mut trace, &input, true);
        }
        if frame % 60 == 30 {
            let mut answer = vec![0xDB];
            answer.extend(rng.bytes(6));
            send(&mut link, &mut game, &mut trace, &answer, true);
            let mut hash = vec![0xDF];
            hash.extend(rng.bytes(5));
            send(&mut link, &mut game, &mut trace, &hash, true);
        }
        if frame == frames / 4 {
            for chunk in 0..128u16 {
                if game.held + 16 >= SLOTS {
                    break;
                }
                let mut bytes = vec![0xE0, 0x32, 0, 0, 0];
                bytes.extend((chunk * 480).to_le_bytes());
                bytes.extend(0xF000u16.to_le_bytes());
                bytes.extend(rng.bytes(480));
                send(&mut link, &mut game, &mut trace, &bytes, false);
            }
        }
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut to_game).into_iter().partition(|(at, _)| *at <= ms);
        to_game = later;
        let mut did = Frame { datagrams_in: due.len() as u32, ..Frame::default() };
        did.bytes_in = due.iter().map(|(_, datagram)| datagram.len() as u32).sum();
        trace.extend(due.iter().map(|(_, datagram)| format!("D {}", hex(datagram))));

        // The frame: what came is taken, handed on, and the queue is sent.
        ((), did.taking) = counted(|| {
            for (_, datagram) in &due {
                let received = link.receive(now, datagram, &mut game);
                assert!(matches!(received, Received::Taken | Received::Duplicate));
            }
        });
        (did.messages, did.handing) = counted(|| {
            let mut messages = 0;
            for letter in game.mail.letters() {
                if let Letter::Message { id, payload } = letter {
                    messages += 1;
                    checksum = checksum
                        .wrapping_add(u64::from(id) + payload.len() as u64 + u64::from(payload.first().copied().unwrap_or(0)));
                }
            }
            game.mail.clear();
            messages
        });
        ((), did.sending) = counted(|| link.flush(now, &mut game));

        did.datagrams_out = game.out_ends.len() as u32;
        let mut from = 0;
        for end in game.out_ends.drain(..) {
            to_server.push((ms + 20, game.out[from..end].to_vec()));
            from = end;
        }
        game.out.clear();
        done.push(did);
    }
    std::hint::black_box(checksum);
    (done, queued, trace)
}

fn line(name: &str, counts: &[u64]) -> usize {
    let mut sorted = counts.to_vec();
    sorted.sort_unstable();
    let mean = sorted.iter().sum::<u64>() / sorted.len() as u64;
    let worst = (0..counts.len()).max_by_key(|at| counts[*at]).unwrap();
    println!(
        "  {name:<32} mean {mean:>8}   99% {:>8}   worst {:>9}",
        sorted[sorted.len() * 99 / 100],
        counts[worst]
    );
    worst
}

fn report() {
    let frames = 60 * 20;
    println!("instructions (this build: {}-bit)", usize::BITS);
    for load in LOADS {
        let (done, queued, _) = run(load, frames);
        let datagrams: u32 = done.iter().map(|frame| frame.datagrams_in).sum();
        let messages: u32 = done.iter().map(|frame| frame.messages).sum();
        println!(
            "{}: {frames} frames, {:.0} datagrams a second in ({} bytes each), {:.0} messages a second",
            load.name,
            f64::from(datagrams) * 60.0 / frames as f64,
            done.iter().map(|frame| frame.bytes_in).sum::<u32>() / datagrams.max(1),
            f64::from(messages) * 60.0 / frames as f64
        );
        let worst = line("a frame, all of it", &done.iter().map(Frame::whole).collect::<Vec<_>>());
        line("  taking what came", &done.iter().map(|frame| frame.taking).collect::<Vec<_>>());
        line("  handing it on (the mail)", &done.iter().map(|frame| frame.handing).collect::<Vec<_>>());
        line("  sending the queue", &done.iter().map(|frame| frame.sending).collect::<Vec<_>>());
        let did = done[worst];
        println!(
            "  the worst frame ({worst}): {} datagrams in ({} bytes), {} messages handed on, {} datagrams out",
            did.datagrams_in, did.bytes_in, did.messages, did.datagrams_out
        );
        let taken: u64 = done.iter().map(|frame| frame.taking).sum();
        println!(
            "  a datagram taken (parse, ACKs, its messages into the mail): {} on average, {} a message",
            taken / u64::from(datagrams.max(1)),
            taken / u64::from(messages.max(1))
        );
        line("a message queued (send)", &queued);
        let quiet: Vec<u64> =
            done.iter().filter(|frame| frame.datagrams_in == 0).map(|frame| frame.sending).collect();
        if !quiet.is_empty() {
            line("sending, a frame nothing came in", &quiet);
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if let [_, flag, folder] = arguments.as_slice()
        && flag == "--trace"
    {
        COUNTING.store(false, Relaxed);
        for load in LOADS {
            let (_, _, trace) = run(load, 60 * 20);
            let path = std::path::Path::new(folder).join(load.file);
            std::fs::write(&path, trace.join("\n") + "\n").unwrap();
            println!("{}: {} lines", path.display(), trace.len());
        }
        return;
    }
    // SAFETY: fork before any thread is made; the child asks to be traced and stops for its parent.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "no child");
    if child == 0 {
        // SAFETY: as above.
        unsafe {
            libc::ptrace(libc::PTRACE_TRACEME, 0, NONE, NONE);
            libc::raise(libc::SIGSTOP);
        }
        report();
        return;
    }
    trace(child);
}

//! Every recorded world, read into a [`World`] and written back: the same bytes. And a world
//! kept and restored: the same world.
//!
//! The worlds are the uploads of the match recordings of the world corpus
//! (`docs/notes/packet-validation.md`, "The world corpus"), each read with its own match's
//! context as the match server builds it. `SKHID_WORLD_CORPUS` names the corpus and
//! `SKHID_GAME_DATA` the server game data its matches are read with; without them the test
//! says so and checks nothing (`tools/checks/worlds.sh state` sets both).
//!
//! `MATCH_STATE_PARTS=1` also compares part by part (each player's head, items, rest and tree,
//! each section) and prints where the parts differ: for work on one part while others are not
//! written yet.
//!
//! `MATCH_STATE_COST=1` counts what each of a world's nine parts costs here, in instructions
//! (the processor's own count of this thread's, which no load of the machine changes), for
//! every recorded world of a full server ([`FULL`] places and more): a keep and a restore (the
//! copies of a save and of a load), the part written as a world's bytes and their CRC (its
//! share of a hash and of an upload), and the part read of another game's bytes. Build with
//! `--release`: an unoptimized build's counts say nothing. They are this crate's on the host;
//! the game's own build of it is counted in the game.

use std::collections::BTreeMap;
use std::io::Read;
use std::mem::MaybeUninit;
use std::path::{Path, PathBuf};
use std::time::Instant;

use engine_math::GameTime;
use match_server::v026g::{world_check, world_number, world_validation};
use match_state::error::EncodeError;
use match_state::id::Place;
use match_state::ring::{Kept, Ring, Room};
use match_state::world::Part;
use match_state::{World, wire};
use srp_validate::world::{self, Context, PlayerState};
use world_frame::Section;

/// The places of a full server: the worlds whose parts' costs are counted.
const FULL: usize = 16;

/// This thread's user-mode instructions so far, as the processor counts them (Linux's
/// `perf_event_open`): the same on a busy machine as on a quiet one.
struct Instructions {
    counter: std::fs::File,
    /// What two readings with nothing between them differ by.
    idle: u64,
}

impl Instructions {
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    fn open() -> Option<Instructions> {
        None
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn open() -> Option<Instructions> {
        use std::os::fd::FromRawFd;
        // perf_event_attr: a hardware counter (type 0) of instructions (config 1), of user mode
        // alone (the flags' exclude_kernel and exclude_hv), 128 bytes of it.
        let mut attr = [0u64; 16];
        attr[0] = 128 << 32;
        attr[1] = 1;
        attr[5] = 1 << 5 | 1 << 6;
        let opened: i64;
        // SAFETY: perf_event_open(attr, this thread, any cpu, no group, no flags) reads `attr`,
        // which outlives the call, and answers a descriptor or an error.
        unsafe {
            core::arch::asm!(
                "syscall",
                inlateout("rax") 298i64 => opened,
                in("rdi") attr.as_ptr(),
                in("rsi") 0i64,
                in("rdx") -1i64,
                in("r10") -1i64,
                in("r8") 0i64,
                lateout("rcx") _,
                lateout("r11") _,
                options(nostack),
            );
        }
        let descriptor = i32::try_from(opened).ok().filter(|descriptor| *descriptor >= 0)?;
        // SAFETY: a descriptor opened just now, which nothing else holds.
        let mut counter = Instructions { counter: unsafe { std::fs::File::from_raw_fd(descriptor) }, idle: 0 };
        counter.idle = (0..16).map(|_| counter.count(|| ())).min()?;
        Some(counter)
    }

    fn now(&mut self) -> u64 {
        let mut word = [0u8; 8];
        self.counter.read_exact(&mut word).expect("the counter reads");
        u64::from_le_bytes(word)
    }

    /// The instructions `work` took.
    fn count(&mut self, work: impl FnOnce()) -> u64 {
        let before = self.now();
        work();
        (self.now() - before).saturating_sub(self.idle)
    }
}

/// What a part of a full server's worlds costs, all such worlds together and the dearest.
#[derive(Default, Clone, Copy)]
struct Cost {
    live_bytes: usize,
    wire_bytes: usize,
    /// By [`COSTS`].
    sum: [u64; 6],
    most: [u64; 6],
}

const COSTS: [&str; 6] = ["keep", "restore", "bytes", "crc", "read", "rows' number"];

/// How many of a world's bits are turned, one at a time, to see that another world has another number.
const TURNS: u32 = 4;

/// What happened to the corpus's worlds.
#[derive(Default)]
struct Tally {
    recordings: usize,
    /// Recordings whose match options did not read: their worlds have no context.
    without_roster: usize,
    worlds: usize,
    /// Refused by the format's check, by reason.
    refused: BTreeMap<String, usize>,
    /// Not read into a world, by reason.
    not_decoded: BTreeMap<String, usize>,
    /// Not written, by reason.
    not_encoded: BTreeMap<String, usize>,
    round_tripped: usize,
    differing: usize,
    /// Kept and restored into another world: not the same.
    not_restored: usize,
    /// Uploads whose game reported a hash for their tick (0xDF): the CRC of the body is the
    /// one reported, or another; and those with no report.
    hash_same: usize,
    hash_other: usize,
    hash_unreported: usize,
    /// Worlds read whose hash, made of the state, is the CRC of their bytes.
    hashed: usize,
    /// Worlds read and kept.
    kept: usize,
    /// The time the keeps and the restores took, all together.
    keep_ns: u128,
    restore_ns: u128,
    /// The most a recorded tree or world has of what the format gives no bound for.
    most_lexemes: usize,
    most_operands: usize,
    most_bullets: usize,
    /// The world with the most places, and of those the longest: its places, its bytes on the
    /// wire and the bytes a keep of it copies.
    fullest: (usize, usize, usize),
    wire_bytes: usize,
    live_bytes: usize,
    largest_wire: usize,
    largest_live: usize,
    /// By part: (the same, differing, not written), and where the first ones differ.
    parts: BTreeMap<&'static str, (usize, usize, usize)>,
    examples: Vec<String>,
    /// The worlds of a full server whose parts were counted, and each part's cost, by its
    /// place in `Part::ALL`.
    full: usize,
    cost: [Cost; 9],
    /// Of those worlds: what a whole hash takes (the world written and its CRC), all together.
    hash_cost: u64,
    /// And what the number over the rows takes.
    number_cost: u64,
    /// And what the format's check of the world's bytes takes (`srp_validate::world::validate`).
    check_cost: u64,
    /// The number over its rows and the CRC of its bytes, of each world that was written back the same.
    numbers: Vec<(u32, u32)>,
    /// Worlds whose bytes, read again into a world that held another, have another number over the rows.
    number_reread: usize,
    /// Kept and restored into another world: another number.
    number_restored: usize,
    /// Worlds of one recording of the same bytes and another number.
    number_of_same_bytes: usize,
    /// A bit of a world turned: how many were tried, how many are worlds the writer writes, and how many of those have
    /// the number of the world they were made of.
    turned: [usize; 3],
    /// Each weighed world: its places, its rows' bytes and those packed, its bytes of today and those packed.
    sizes: Vec<[usize; 5]>,
    /// Parts whose rows' bytes hash to another number than the rows; worlds that unpack to other bytes.
    number_of_bytes_other: usize,
    unpacked_other: usize,
    /// Worlds whose number, every value fed by itself, is another than with the rows that are their bytes fed whole.
    number_slowly_other: usize,
    /// Uploads whose numbers as the server takes them are not the CRC of the bytes and the number of the rows read here.
    server_other: usize,
    /// Worlds that are worlds of a later context of their match too: how many such readings, and how many of them
    /// with another number over the rows.
    contexts: [usize; 2],
}

impl Tally {
    fn add(&mut self, other: Tally) {
        self.recordings += other.recordings;
        self.without_roster += other.without_roster;
        self.worlds += other.worlds;
        for (into, from) in [
            (&mut self.refused, other.refused),
            (&mut self.not_decoded, other.not_decoded),
            (&mut self.not_encoded, other.not_encoded),
        ] {
            for (reason, count) in from {
                *into.entry(reason).or_default() += count;
            }
        }
        self.round_tripped += other.round_tripped;
        self.differing += other.differing;
        self.not_restored += other.not_restored;
        self.hash_same += other.hash_same;
        self.hash_other += other.hash_other;
        self.hash_unreported += other.hash_unreported;
        self.hashed += other.hashed;
        self.kept += other.kept;
        self.keep_ns += other.keep_ns;
        self.restore_ns += other.restore_ns;
        self.most_lexemes = self.most_lexemes.max(other.most_lexemes);
        self.most_operands = self.most_operands.max(other.most_operands);
        self.most_bullets = self.most_bullets.max(other.most_bullets);
        self.fullest = self.fullest.max(other.fullest);
        self.wire_bytes += other.wire_bytes;
        self.live_bytes += other.live_bytes;
        self.largest_wire = self.largest_wire.max(other.largest_wire);
        self.largest_live = self.largest_live.max(other.largest_live);
        for (part, (same, differ, unwritten)) in other.parts {
            let entry = self.parts.entry(part).or_default();
            entry.0 += same;
            entry.1 += differ;
            entry.2 += unwritten;
        }
        self.examples.extend(other.examples);
        self.examples.truncate(40);
        self.full += other.full;
        self.hash_cost += other.hash_cost;
        self.number_cost += other.number_cost;
        self.check_cost += other.check_cost;
        self.numbers.extend(other.numbers);
        self.number_reread += other.number_reread;
        self.number_restored += other.number_restored;
        self.number_of_same_bytes += other.number_of_same_bytes;
        for (into, from) in self.turned.iter_mut().zip(other.turned) {
            *into += from;
        }
        self.sizes.extend(other.sizes);
        self.number_of_bytes_other += other.number_of_bytes_other;
        self.unpacked_other += other.unpacked_other;
        self.number_slowly_other += other.number_slowly_other;
        self.server_other += other.server_other;
        for (into, from) in self.contexts.iter_mut().zip(other.contexts) {
            *into += from;
        }
        for (into, from) in self.cost.iter_mut().zip(other.cost) {
            into.live_bytes += from.live_bytes;
            into.wire_bytes += from.wire_bytes;
            for op in 0..COSTS.len() {
                into.sum[op] += from.sum[op];
                into.most[op] = into.most[op].max(from.most[op]);
            }
        }
    }

    fn part(&mut self, part: &'static str, expected: &[u8], written: Result<&[u8], EncodeError>, at: &str) {
        let entry = self.parts.entry(part).or_default();
        match written {
            Ok(written) if written == expected => entry.0 += 1,
            Ok(written) => {
                entry.1 += 1;
                if self.examples.len() < 40 {
                    let first = expected.iter().zip(written).position(|(a, b)| a != b);
                    self.examples.push(format!(
                        "{part} of {at}: {} bytes for {}, first other byte at {first:?}",
                        written.len(),
                        expected.len()
                    ));
                }
            }
            Err(error) => {
                entry.2 += 1;
                if self.examples.len() < 40 && !format!("{error:?}").contains("not written yet") {
                    self.examples.push(format!("{part} of {at}: {error:?}"));
                }
            }
        }
    }
}

fn recordings(dir: &Path, into: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => recordings(&path, into),
            Ok(kind) if kind.is_file() && path.extension().is_some_and(|ext| ext == "srprec") => into.push(path),
            _ => {}
        }
    }
}

fn boxed_world() -> Box<World> {
    let mut room = Box::<World>::new_uninit();
    World::place(&mut room);
    // SAFETY: `World::place` wrote it.
    unsafe { room.assume_init() }
}

/// Writes a part of a world as a world's bytes has it, every place's of a player's part: how
/// many bytes.
fn part_bytes(world: &World, part: Part, room: &mut [u8]) -> usize {
    let state = |of: wire::StatePart, room: &mut [u8]| {
        let mut at = 0;
        for place in Place::all().filter(|place| world.places.get().has(*place)) {
            at += wire::encode_state_part(world, place, of, &mut room[at..]).expect("a read world's state is written");
        }
        at
    };
    let section = |of: Section, room: &mut [u8]| wire::encode_section(world, of, room).expect("a read world's section is written");
    match part {
        Part::Heads => state(wire::StatePart::Head, room),
        Part::Items => state(wire::StatePart::Items, room),
        Part::Rest => state(wire::StatePart::Rest, room),
        Part::Trees => {
            let mut at = 0;
            for place in Place::all().filter(|place| world.places.get().has(*place)) {
                at += wire::encode_tree(world, place, &mut room[at..]).expect("a read world's tree is written").unwrap_or(0);
            }
            at
        }
        Part::Bullets => section(Section::Bullets, room),
        Part::Statistics => section(Section::Statistics, room),
        Part::Objects => section(Section::Objects, room),
        Part::Rules => section(Section::Rules, room),
        Part::Effects => section(Section::Effects, room),
    }
}

/// Counts what each part of a full server's world costs (`MATCH_STATE_COST`).
#[allow(clippy::too_many_arguments)]
fn count_parts(
    body: &[u8],
    frame: &world::Frame<'_>,
    context: &Context<'_>,
    world: &mut World,
    other: &mut World,
    ring: &mut Ring<'_>,
    room: &mut [u8],
    counter: &mut Instructions,
    tally: &mut Tally,
) {
    let time = GameTime(context.time);
    let kept_in = Room::new(0).expect("a ring has rooms");
    tally.full += 1;
    tally.hash_cost += counter.count(|| {
        std::hint::black_box(match_state::hash(world, room).map(|hashed| hashed.crc).ok());
    });
    tally.number_cost += counter.count(|| {
        std::hint::black_box(world.number());
    });
    tally.check_cost += counter.count(|| {
        std::hint::black_box(world::validate(body, context).is_ok());
    });
    for (part, cost) in Part::ALL.into_iter().zip(tally.cost.iter_mut()) {
        let mut wire_bytes = 0;
        let counted = [
            counter.count(|| ring.keep_part(kept_in, part, time, world)),
            counter.count(|| {
                std::hint::black_box(ring.restore_part(kept_in, part, other).ok());
            }),
            counter.count(|| wire_bytes = part_bytes(world, part, room)),
            counter.count(|| {
                std::hint::black_box(match_state::crc32(&room[..wire_bytes]));
            }),
            counter.count(|| {
                std::hint::black_box(match_state::decode_part(frame, context, part, other).ok());
            }),
            counter.count(|| {
                std::hint::black_box(world.part_number(part));
            }),
        ];
        cost.live_bytes += world.part_bytes(part);
        cost.wire_bytes += wire_bytes;
        for (op, count) in counted.into_iter().enumerate() {
            cost.sum[op] += count;
            cost.most[op] = cost.most[op].max(count);
        }
    }
}

/// One world of a recording: decoded, encoded, compared; kept and restored.
#[allow(clippy::too_many_arguments)]
fn one_world(
    name: &str,
    body: &[u8],
    context: &Context<'_>,
    world: &mut World,
    other: &mut World,
    ring: &mut Ring<'_>,
    room: &mut [u8],
    parts: bool,
    counter: Option<&mut Instructions>,
    tally: &mut Tally,
) {
    let Ok(frame) = world::frame(body, context.places) else {
        *tally.not_decoded.entry("the frame".into()).or_default() += 1;
        return;
    };
    if let Err(error) = match_state::decode(&frame, context, world) {
        *tally.not_decoded.entry(format!("{:?}", error.fault)).or_default() += 1;
        if tally.examples.len() < 40 {
            tally.examples.push(format!("{name}: not decoded: {error:?}"));
        }
        if !parts {
            return;
        }
    }
    if parts {
        for block in frame.blocks() {
            let Some(place) = Place::of_wire(block.place) else { continue };
            let at = format!("{name} place {}", block.place);
            // Where the views say the state's three parts end.
            let ends = context
                .profiles
                .and_then(|profiles| profiles.get(usize::from(block.place)))
                .and_then(|profile| PlayerState::read(block.state, profile.items, context.artefacts).ok())
                .and_then(|state| {
                    let rest = state.items_and_rest(block.place, context).ok()??;
                    let items_at = state.items_at();
                    let rest_at = rest.items().map(|item| item.at() + item.bytes().len()).max().unwrap_or(items_at);
                    Some((items_at, rest_at))
                });
            let Some((items_at, rest_at)) = ends else { continue };
            let expected = [&block.state[..items_at], &block.state[items_at..rest_at], &block.state[rest_at..]];
            let written = wire::encode_state_part(world, place, wire::StatePart::Head, room);
            tally.part("head", expected[0], written.map(|len| &room[..len]), &at);
            let written = wire::encode_state_part(world, place, wire::StatePart::Items, room);
            tally.part("items", expected[1], written.map(|len| &room[..len]), &at);
            let written = wire::encode_state_part(world, place, wire::StatePart::Rest, room);
            tally.part("rest", expected[2], written.map(|len| &room[..len]), &at);
            let expected = wire::tree_bytes(&frame, &block)
                .map(|bytes| &bytes[..world_frame::animation_len(bytes).unwrap_or(0)]);
            match (expected, wire::encode_tree(world, place, room)) {
                (None, Ok(None)) => {}
                (Some(expected), Ok(Some(len))) => tally.part("tree", expected, Ok(&room[..len]), &at),
                (expected, Ok(written)) => {
                    tally.part("tree", expected.unwrap_or_default(), Ok(&room[..written.unwrap_or(0)]), &at);
                }
                (expected, Err(error)) => tally.part("tree", expected.unwrap_or_default(), Err(error), &at),
            }
        }
        for (section, part) in [
            (Section::Bullets, "bullets"),
            (Section::Statistics, "statistics"),
            (Section::Objects, "objects"),
            (Section::Rules, "rules"),
            (Section::Effects, "effects"),
        ] {
            let written = wire::encode_section(world, section, room);
            tally.part(part, frame.native().section(section).bytes, written.map(|len| &room[..len]), name);
        }
    }
    let number = world.number();
    match match_state::encode(world, room) {
        Ok(len) if &room[..len] == body => {
            tally.round_tripped += 1;
            if match_state::hash(world, room).map(|hashed| hashed.crc)
                == Ok(match_state::crc32(body))
            {
                tally.hashed += 1;
            }
            tally.numbers.push((number, match_state::crc32(body)));
            if world.number_slowly() != number {
                tally.number_slowly_other += 1;
            }
            if counter.is_some() {
                weigh(world, body, tally);
            }
            turned_bits(name, body, context, number, other, room, tally);
            // `other` holds another world now (the last bit turned, or the world before this one): the same bytes read
            // over it are the same rows, whatever lay there.
            if match_state::decode(&frame, context, other).is_err() || other.number() != number {
                tally.number_reread += 1;
                if tally.examples.len() < 40 {
                    tally.examples.push(format!("{name}: read over another world, its rows have another number"));
                }
            }
        }
        Ok(len) => {
            tally.differing += 1;
            if tally.examples.len() < 40 {
                let first = body.iter().zip(&room[..len]).position(|(a, b)| a != b);
                tally.examples.push(format!(
                    "{name}: {len} bytes for {}, first other byte at {first:?}",
                    body.len()
                ));
            }
        }
        Err(error) => {
            let reason = match error {
                EncodeError::Part { part, fault } => format!("{:?}: {fault:?}", part_kind(part)),
                other => format!("{other:?}"),
            };
            *tally.not_encoded.entry(reason).or_default() += 1;
        }
    }
    tally.kept += 1;
    let live = Ring::keep_bytes(world);
    tally.wire_bytes += body.len();
    tally.live_bytes += live;
    tally.largest_wire = tally.largest_wire.max(body.len());
    tally.largest_live = tally.largest_live.max(live);
    tally.fullest = tally.fullest.max((world.places.get().count(), body.len(), live));
    for place in Place::all() {
        let lexemes = &world.trees.of[place].lexemes;
        tally.most_lexemes = tally.most_lexemes.max(lexemes.len());
        let operands = lexemes.ids().map(|id| usize::from(lexemes.operands[id].count)).sum();
        tally.most_operands = tally.most_operands.max(operands);
    }
    tally.most_bullets = tally.most_bullets.max(world.bullets.bullets.len());
    let time = GameTime(context.time);
    let started = Instant::now();
    ring.keep(world);
    tally.keep_ns += started.elapsed().as_nanos();
    let started = Instant::now();
    let restored = ring.restore(time, other);
    tally.restore_ns += started.elapsed().as_nanos();
    if restored.is_err() || *other != *world {
        tally.not_restored += 1;
    }
    if other.number() != number {
        tally.number_restored += 1;
    }
    if let Some(counter) = counter.filter(|_| world.places.get().count() >= FULL) {
        count_parts(body, &frame, context, world, other, ring, room, counter, tally);
    }
}

/// A part without its place, to count by.
fn part_kind(part: match_state::error::Part) -> &'static str {
    use match_state::error::Part;
    match part {
        Part::Frame => "frame",
        Part::Head(_) => "head",
        Part::Items(_) => "items",
        Part::Rest(_) => "rest",
        Part::Tree(_) => "tree",
        Part::Bullets => "bullets",
        Part::Statistics => "statistics",
        Part::Objects => "objects",
        Part::Physics => "physics",
        Part::Rules => "rules",
        Part::Effects => "effects",
    }
}

/// What takes a world's values as bytes: the world as its rows would lie on a wire.
struct Bytes(Vec<u8>);

impl match_state::told::Sink for Bytes {
    fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// Packs bytes as one LZ4 block (greedy, a table of 16,384 places): to see what a world weighs packed.
fn pack(from: &[u8]) -> Vec<u8> {
    fn more(out: &mut Vec<u8>, mut count: usize) {
        while count >= 255 {
            out.push(255);
            count -= 255;
        }
        out.push(count as u8);
    }
    fn sequence(out: &mut Vec<u8>, literals: &[u8], matched: Option<(usize, usize)>) {
        let longer = matched.map_or(0, |(_, len)| len - 4);
        out.push(((literals.len().min(15) as u8) << 4) | longer.min(15) as u8);
        if literals.len() >= 15 {
            more(out, literals.len() - 15);
        }
        out.extend_from_slice(literals);
        if let Some((back, _)) = matched {
            out.extend_from_slice(&(back as u16).to_le_bytes());
            if longer >= 15 {
                more(out, longer - 15);
            }
        }
    }
    let mut out = Vec::with_capacity(from.len() / 2 + 16);
    let mut seen = vec![0u32; 1 << 14];
    let (mut at, mut told) = (0usize, 0usize);
    let end = from.len();
    // The format's own rule: no match begins in the last 12 bytes, and the last 5 are literals.
    while at + 12 < end {
        let word = u32::from_le_bytes([from[at], from[at + 1], from[at + 2], from[at + 3]]);
        let slot = (word.wrapping_mul(2_654_435_761) >> 18) as usize;
        let before = seen[slot] as usize;
        seen[slot] = (at + 1) as u32;
        if before != 0 && at + 1 - before <= 0xFFFF && from[before - 1..before + 3] == from[at..at + 4] {
            let back = at + 1 - before;
            let mut len = 4;
            while at + len < end - 5 && from[at + len - back] == from[at + len] {
                len += 1;
            }
            sequence(&mut out, &from[told..at], Some((back, len)));
            at += len;
            told = at;
        } else {
            at += 1;
        }
    }
    sequence(&mut out, &from[told..], None);
    out
}

/// Unpacks an LZ4 block into at most `bound` bytes; None for a block that is none or unpacks past the bound.
fn unpack(from: &[u8], bound: usize) -> Option<Vec<u8>> {
    fn count(from: &[u8], at: &mut usize, first: u8) -> Option<usize> {
        let mut count = usize::from(first);
        if first == 15 {
            loop {
                let next = *from.get(*at)?;
                *at += 1;
                count += usize::from(next);
                if next != 255 {
                    break;
                }
            }
        }
        Some(count)
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < from.len() {
        let token = from[at];
        at += 1;
        let literals = count(from, &mut at, token >> 4)?;
        if out.len() + literals > bound {
            return None;
        }
        out.extend_from_slice(from.get(at..at + literals)?);
        at += literals;
        if at == from.len() {
            break;
        }
        let back = usize::from(u16::from_le_bytes([*from.get(at)?, *from.get(at + 1)?]));
        at += 2;
        let len = count(from, &mut at, token & 15)? + 4;
        if back == 0 || back > out.len() || out.len() + len > bound {
            return None;
        }
        for _ in 0..len {
            out.push(out[out.len() - back]);
        }
    }
    Some(out)
}

/// What a world weighs as its rows and packed, beside its bytes of today and those packed (`MATCH_STATE_COST`).
fn weigh(world: &World, body: &[u8], tally: &mut Tally) {
    let mut rows = Bytes(Vec::with_capacity(1 << 17));
    for part in Part::ALL {
        let from = rows.0.len();
        world.tell_part(part, &mut rows);
        // The number of a part's rows is the number of these bytes: a game's hash of its rows is the server's of an upload.
        if match_state::told::of_bytes(&rows.0[from..]) != world.part_number(part) {
            tally.number_of_bytes_other += 1;
        }
    }
    let packed = pack(&rows.0);
    let old_packed = pack(body);
    if unpack(&packed, rows.0.len()).as_deref() != Some(&rows.0[..]) || unpack(&old_packed, body.len()).as_deref() != Some(body)
    {
        tally.unpacked_other += 1;
    }
    tally.sizes.push([world.places.get().count(), rows.0.len(), packed.len(), body.len(), old_packed.len()]);
}

/// Turns single bits of a world's bytes. What is still a world of the format, and one the writer writes (read and written
/// back it is those bytes), is another world: its rows must have another number.
fn turned_bits(
    name: &str,
    body: &[u8],
    context: &Context<'_>,
    number: u32,
    other: &mut World,
    room: &mut [u8],
    tally: &mut Tally,
) {
    let mut changed = body.to_vec();
    // Which bits: by the world's own bytes, so a run is the run before it.
    let mut chance = match_state::crc32(body) | 1;
    for _ in 0..TURNS {
        chance ^= chance << 13;
        chance ^= chance >> 17;
        chance ^= chance << 5;
        let bit = chance as usize % (8 * changed.len());
        changed[bit / 8] ^= 1 << (bit % 8);
        tally.turned[0] += 1;
        let is_a_world = world::validate(&changed, context).is_ok()
            && world::frame(&changed, context.places).is_ok_and(|frame| {
                match_state::decode(&frame, context, other).is_ok()
                    && match_state::encode(other, room).is_ok_and(|len| room[..len] == changed[..])
            });
        if is_a_world {
            tally.turned[1] += 1;
            if other.number() == number {
                tally.turned[2] += 1;
                if tally.examples.len() < 40 {
                    tally.examples.push(format!("{name}: bit {bit} turned is another world of the same number"));
                }
            }
        }
        changed[bit / 8] ^= 1 << (bit % 8);
    }
}

fn one_recording(path: &Path, parts: bool, cost: bool) -> Tally {
    let mut tally = Tally { recordings: 1, ..Tally::default() };
    let Ok(recording) = world_check::read_recording(path) else {
        tally.without_roster += 1;
        return tally;
    };
    let Some(roster) = recording.roster() else {
        tally.without_roster += 1;
        return tally;
    };
    let mut world = boxed_world();
    let mut other = boxed_world();
    let mut rooms: Box<[MaybeUninit<Kept>]> = Box::new_uninit_slice(match_state::bounds::KEPT);
    let mut ring = Ring::place(&mut rooms).expect("a room for each kept world");
    let mut room = vec![0u8; 2 * world_frame::MAX_BODY];
    let mut counter = cost.then(Instructions::open).flatten();
    assert!(!cost || counter.is_some(), "MATCH_STATE_COST: this machine gives no count of instructions");
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    for upload in &recording.uploads {
        tally.worlds += 1;
        let name = format!("{file} t{} p{}", upload.time, upload.place);
        match upload.reported {
            None => tally.hash_unreported += 1,
            Some(crc) if crc == match_state::crc32(&upload.body) => tally.hash_same += 1,
            Some(crc) => {
                tally.hash_other += 1;
                if tally.examples.len() < 40 {
                    tally.examples.push(format!(
                        "{name}: reported {crc:08X}, its bytes have {:08X}",
                        match_state::crc32(&upload.body)
                    ));
                }
            }
        }
        let number = world_validation::with_contexts(upload.time, recording.places(), roster, |contexts| {
            let mut first = None;
            for (nth, context) in contexts.iter().enumerate() {
                match world::validate(&upload.body, context) {
                    Ok(()) => {
                        one_world(
                            &name, &upload.body, context, &mut world, &mut other, &mut ring, &mut room, parts,
                            counter.as_mut(), &mut tally,
                        );
                        let number = world.number();
                        // The server does not know which of the match's contexts the uploading game has: another one
                        // the bytes are a world of must read the same number.
                        for later in &contexts[nth + 1..] {
                            if world::validate(&upload.body, later).is_ok() {
                                tally.contexts[0] += 1;
                                let same = world::frame(&upload.body, later.places).is_ok_and(|frame| {
                                    match_state::decode(&frame, later, &mut other).is_ok() && other.number() == number
                                });
                                if !same {
                                    tally.contexts[1] += 1;
                                    if tally.examples.len() < 40 {
                                        tally.examples.push(format!("{name}: another context reads another number"));
                                    }
                                }
                            }
                        }
                        return Some(number);
                    }
                    Err(refusal) => {
                        first.get_or_insert(refusal);
                    }
                }
            }
            let reason = first.map_or("no context".to_string(), |refusal| format!("{:?}", refusal.reason));
            // A reason without its numbers, to count by.
            let kind = reason.split([' ', '(', '{']).next().unwrap_or_default().to_string();
            *tally.refused.entry(kind).or_default() += 1;
            None
        });
        // The server's numbers of the upload are the CRC of its bytes and the number of the rows read here; of bytes
        // that are no world of the match it has no number of rows.
        let server = world_number::numbers(&upload.body, upload.time, recording.places(), roster);
        if server.rows != number || server.bytes != match_state::crc32(&upload.body) {
            tally.server_other += 1;
            if tally.examples.len() < 40 {
                tally.examples.push(format!("{name}: the server's numbers {server:08X?}, the rows' here {number:08X?}"));
            }
        }
    }
    // One match's worlds of the same bytes are the same rows.
    let mut by_bytes = tally.numbers.clone();
    by_bytes.sort_unstable_by_key(|&(number, crc)| (crc, number));
    tally.number_of_same_bytes = by_bytes.windows(2).filter(|pair| pair[0].1 == pair[1].1 && pair[0].0 != pair[1].0).count();
    tally
}

#[test]
fn every_recorded_world_reads_and_writes_back_the_same() {
    let (Ok(corpus), Ok(data)) = (std::env::var("SKHID_WORLD_CORPUS"), std::env::var("SKHID_GAME_DATA")) else {
        eprintln!("SKHID_WORLD_CORPUS and SKHID_GAME_DATA are not set: no recorded world was read");
        return;
    };
    let parts = std::env::var("MATCH_STATE_PARTS").is_ok_and(|value| value == "1");
    let cost = std::env::var("MATCH_STATE_COST").is_ok_and(|value| value == "1");
    survarium::v026g::game_data::init_from(Path::new(&data)).expect("the server game data reads");
    let mut files = Vec::new();
    for folder in ["live", "local"] {
        recordings(&Path::new(&corpus).join(folder), &mut files);
    }
    files.sort();
    assert!(!files.is_empty(), "{corpus}: no recording in live/ or local/");
    let started = Instant::now();
    let jobs = std::env::var("MATCH_STATE_JOBS").ok().and_then(|jobs| jobs.parse().ok()).unwrap_or(4usize);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut tally = Tally::default();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..jobs)
            .map(|_| {
                scope.spawn(|| {
                    let mut tally = Tally::default();
                    while let Some(path) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        tally.add(one_recording(path, parts, cost));
                    }
                    tally
                })
            })
            .collect();
        for worker in workers {
            tally.add(worker.join().expect("a worker reads its recordings"));
        }
    });
    eprintln!(
        "{} recordings ({} without a roster), {} worlds in {:.1?}",
        tally.recordings,
        tally.without_roster,
        tally.worlds,
        started.elapsed()
    );
    eprintln!("  refused by the format's check: {:?}", tally.refused);
    eprintln!("  not decoded: {:?}", tally.not_decoded);
    eprintln!("  not encoded: {:?}", tally.not_encoded);
    eprintln!(
        "  round-tripped: {}, differing: {}, not the same after keep and restore: {}",
        tally.round_tripped, tally.differing, tally.not_restored
    );
    eprintln!(
        "  hashes: of the uploads whose game reported its tick's (0xDF), {} have the reported CRC and {} another; {} had no report; {} worlds hash from the state as their bytes do",
        tally.hash_same, tally.hash_other, tally.hash_unreported, tally.hashed
    );
    let read = tally.kept.max(1);
    eprintln!(
        "  bytes: wire {} a world (largest {}), kept {} a world (largest {}), a world's room {}",
        tally.wire_bytes / read,
        tally.largest_wire,
        tally.live_bytes / read,
        tally.largest_live,
        World::BYTES
    );
    eprintln!(
        "  a keep {} ns, a restore {} ns (a world's mean, this build's); the most: {} lexemes and {} operands a tree, {} bullets",
        tally.keep_ns / read as u128,
        tally.restore_ns / read as u128,
        tally.most_lexemes,
        tally.most_operands,
        tally.most_bullets
    );
    eprintln!(
        "  the fullest world: {} places, {} bytes on the wire, {} kept",
        tally.fullest.0, tally.fullest.1, tally.fullest.2
    );
    for (part, (same, differ, unwritten)) in &tally.parts {
        eprintln!("  {part}: {same} the same, {differ} differing, {unwritten} not written");
    }
    if cost && tally.full > 0 {
        let full = tally.full as u64;
        eprintln!(
            "  instructions a world of {FULL} places and more ({} of them; the mean, and the dearest world's): a whole hash {}",
            tally.full,
            tally.hash_cost / full
        );
        eprintln!("  {:<11} {:>7} {:>6} {}", "part", "kept B", "wire B", COSTS.map(|op| format!("{op:>16}")).join(""));
        let mut all = Cost::default();
        for (part, cost) in Part::ALL.into_iter().zip(&tally.cost) {
            let counts = (0..COSTS.len()).map(|op| format!("{:>8} {:>7}", cost.sum[op] / full, cost.most[op]));
            eprintln!(
                "  {:<11} {:>7} {:>6} {}",
                part.name(),
                cost.live_bytes / tally.full,
                cost.wire_bytes / tally.full,
                counts.collect::<String>()
            );
            all.live_bytes += cost.live_bytes;
            all.wire_bytes += cost.wire_bytes;
            for op in 0..COSTS.len() {
                all.sum[op] += cost.sum[op];
            }
        }
        eprintln!(
            "  {:<11} {:>7} {:>6} {}",
            "all nine",
            all.live_bytes / tally.full,
            all.wire_bytes / tally.full,
            all.sum.map(|sum| format!("{:>8} {:>7}", sum / full, "")).join("")
        );
    }
    // Two worlds of other bytes and one number: among n worlds about n * n / 2 / 2^32 pairs are expected by chance.
    tally.numbers.sort_unstable();
    tally.numbers.dedup();
    let distinct = tally.numbers.len();
    let collisions = tally.numbers.windows(2).filter(|pair| pair[0].0 == pair[1].0).count();
    let by_chance = (distinct as f64).powi(2) / 2.0 / 4_294_967_296.0;
    eprintln!(
        "  the number over the rows: {distinct} worlds of different bytes, {collisions} pairs of them with one number ({by_chance:.4} expected by chance); read over another world {} differ; kept and restored {} differ; one match's same bytes with another number {}",
        tally.number_reread, tally.number_restored, tally.number_of_same_bytes
    );
    eprintln!(
        "  a bit turned: {} tried, {} still worlds the writer writes, {} of those with the number of the world they were made of",
        tally.turned[0], tally.turned[1], tally.turned[2]
    );
    eprintln!(
        "  fed value by value, {} worlds have another number than fed fast; the server's numbers of an upload: {} are not the bytes' CRC and these rows' number; read with a later context of its match too: {} readings, {} with another number",
        tally.number_slowly_other, tally.server_other, tally.contexts[0], tally.contexts[1]
    );
    if tally.full > 0 {
        eprintln!(
            "  instructions a world of {FULL} places and more: the number over the rows {}, the format's check of the bytes {}",
            tally.number_cost / tally.full as u64,
            tally.check_cost / tally.full as u64
        );
    }
    // What a world weighs, by its places: the median and the largest.
    for places in [0, 16, 20] {
        let mut of: Vec<[usize; 5]> = tally.sizes.iter().copied().filter(|size| places == 0 || size[0] == places).collect();
        if of.is_empty() {
            continue;
        }
        let mut line = format!("  weighed, {} worlds of {}:", of.len(), if places == 0 { "any places".to_string() } else { format!("{places} places") });
        for (what, column) in [("rows", 1), ("rows packed", 2), ("today's bytes", 3), ("today's packed", 4)] {
            of.sort_unstable_by_key(|size| size[column]);
            line += &format!(" {what} {} (largest {});", of[of.len() / 2][column], of[of.len() - 1][column]);
        }
        eprintln!("{line}");
    }
    eprintln!(
        "  parts whose rows' bytes hash to another number than the rows: {}; worlds that unpack to other bytes: {}",
        tally.number_of_bytes_other, tally.unpacked_other
    );
    for example in &tally.examples {
        eprintln!("  {example}");
    }
    // A world the format's check refuses is no world of the format: the corpus's local
    // recordings hold those of test builds whose content never reached this tree (`world-check`
    // counts the same ones). They are counted above and not read.
    assert!(tally.round_tripped > 0, "no world was read");
    assert!(
        tally.not_decoded.is_empty() && tally.not_encoded.is_empty(),
        "a world was not read or not written"
    );
    assert_eq!(
        tally.differing, 0,
        "a world was written back as other bytes"
    );
    assert_eq!(
        tally.not_restored, 0,
        "a kept world was restored as another"
    );
    assert_eq!(
        tally.hashed, tally.round_tripped,
        "a world's hash is not the CRC of its bytes"
    );
    assert_eq!(
        (tally.number_reread, tally.number_restored, tally.number_of_same_bytes),
        (0, 0, 0),
        "the same world has two numbers over its rows"
    );
    assert_eq!(tally.number_of_bytes_other, 0, "a part's rows and the bytes they are fed as have two numbers");
    assert_eq!(tally.unpacked_other, 0, "a packed world unpacks to other bytes");
    assert_eq!(tally.number_slowly_other, 0, "rows fed as their bytes come to another number than their values fed one by one");
    assert_eq!(tally.server_other, 0, "the server takes another number of an upload than its rows have");
    assert_eq!(tally.contexts[1], 0, "a world's number over its rows hangs on which of its match's contexts reads it");
    assert_eq!(tally.turned[2], 0, "another world has the same number over its rows");
    assert!(tally.turned[1] > 0, "no turned bit left a world: the numbers of different worlds were not compared");
    assert!(
        collisions as f64 <= 2.0 + 10.0 * by_chance,
        "recorded worlds share a number over their rows far more often than 32 bits do by chance"
    );
    // A game reports the CRC of the world it later uploads. A few uploads are of other bytes
    // than their game hashed for that tick (5 of 6,809 on 2026-12-30: each is printed above);
    // a CRC of another make would agree with none.
    assert!(
        tally.hash_same > 0,
        "no recorded upload had its game's hash report"
    );
    assert!(
        tally.hash_other * 100 <= tally.hash_same,
        "the CRC is not the one the games report"
    );
}

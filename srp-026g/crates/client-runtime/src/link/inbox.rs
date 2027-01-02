//! What a link takes: which of the server's datagrams and unique messages it has had, and the parts of
//! split messages until each is whole.

use super::Seq;
use alloc::boxed::Box;
use alloc::vec;
use core::num::NonZeroU8;

/// The most bytes of one part: what a datagram holds after its header and a part's own (§5).
const PART: usize = 501;
/// The most parts of a message: the count is a byte, and the indexes are below it.
const PARTS: usize = 255;
/// The most bytes of a split message.
const WHOLE: usize = PARTS * PART;
/// How many split messages can be under way at once. A match has one at a time (its options at the
/// start, a world at a resync); at the bound the one furthest behind is dropped, which its sender has
/// to send again whole.
const ASSEMBLIES: usize = 4;

/// The newest number taken and which of the 127 before it were: the game's tracker (0x3F3950,
/// 0x3F3AA0), with its own reading of a number exactly 128 away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tracker {
    newest: Seq,
    /// Bit 127 is the newest, bit `127 - k` the one `k` before it. Nothing is set before the first.
    bits: u128,
}

impl Tracker {
    pub(super) const fn new() -> Self {
        Self {
            newest: Seq::BEFORE_FIRST,
            bits: 0,
        }
    }

    pub(super) fn newest(&self) -> Seq {
        self.newest
    }

    pub(super) fn bits(&self) -> u128 {
        self.bits
    }

    /// Whether `value` is in the window and marked. One newer than the newest, or 128 behind it, is not.
    pub(super) fn contains(&self, value: Seq) -> bool {
        let back = u32::from(self.newest.past(value));
        back < 128 && self.bits >> (127 - back) & 1 != 0
    }

    /// Marks `value`. 1 to 127 ahead, it is the new newest and the window moves by as much. Exactly
    /// 128 away it is the new newest alone when it is the lower number, and nothing when the higher.
    pub(super) fn record(&mut self, value: Seq) {
        let ahead = u32::from(value.past(self.newest));
        if value.is_newer_than(self.newest) {
            self.bits = self.bits >> ahead | 1 << 127;
            self.newest = value;
        } else if ahead == 128 {
            if value.get() < self.newest.get() {
                self.bits = 1 << 127;
                self.newest = value;
            }
        } else {
            // Not ahead: the newest again, or 1 to 127 before it.
            self.bits |= 1 << (127 - u32::from(self.newest.past(value)));
        }
    }
}

/// The game's compare of two numbers of one byte (0x210000): whether `b` is newer than `a`, a number
/// 128 away counting as newer only when it is the lower one.
fn newer_by_the_games_compare(a: Seq, b: Seq) -> bool {
    let (a, b) = (u32::from(a.get()), u32::from(b.get()));
    if a < b { b - a < 128 } else { a - b >= 128 }
}

/// A part of a split message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// The first, which says how many there are.
    First { count: u8 },
    Following { index: NonZeroU8 },
}

/// What became of a part.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Taken<'a> {
    /// Kept, or one already there, or of a message already whole.
    Waiting,
    /// The last one missing: the whole message.
    Whole(&'a [u8]),
    /// It does not fit its message.
    Refused,
}

/// A split message under way.
#[derive(Clone, Copy, Debug)]
struct Assembly {
    unique: Seq,
    id: u8,
    /// How many parts there are, once the first came.
    count: Option<u8>,
    /// How many came.
    have: u8,
    /// Which came: a bit an index.
    came: [u64; 4],
}

pub(super) struct Inbox {
    /// The server's datagrams.
    pub(super) received: Tracker,
    /// Its unique messages.
    pub(super) unique: Tracker,
    /// The newest unique number a part came with.
    newest_part: Seq,
    assemblies: [Option<Assembly>; ASSEMBLIES],
    /// Each part's length, by assembly and index.
    lens: [[u16; PARTS]; ASSEMBLIES],
    /// `ASSEMBLIES` blocks of `WHOLE` bytes; part `i` lies at `i * PART` until its message is whole.
    data: Box<[u8]>,
    dropped: u32,
}

impl Inbox {
    pub(super) fn new() -> Self {
        Self {
            received: Tracker::new(),
            unique: Tracker::new(),
            newest_part: Seq::new(0),
            assemblies: [None; ASSEMBLIES],
            lens: [[0; PARTS]; ASSEMBLIES],
            data: vec![0; ASSEMBLIES * WHOLE].into_boxed_slice(),
            dropped: 0,
        }
    }

    pub(super) fn restart(&mut self) {
        self.received = Tracker::new();
        self.unique = Tracker::new();
        self.newest_part = Seq::new(0);
        self.assemblies = [None; ASSEMBLIES];
    }

    /// How many unfinished messages were dropped since this was last asked.
    pub(super) fn take_dropped(&mut self) -> u32 {
        core::mem::take(&mut self.dropped)
    }

    /// Takes a part of the message `unique` (the game's `process_multipacket_unique_message`,
    /// 0x3F4DA0). The parts may come in any order; the message is whole when as many came as the first
    /// one counts.
    pub(super) fn part(&mut self, unique: Seq, id: u8, part: Part, data: &[u8]) -> Taken<'_> {
        if self.unique.contains(unique) {
            return Taken::Waiting;
        }
        if unique.is_newer_than(self.newest_part) {
            self.newest_part = unique;
            // What is now 128 or more behind will never be whole: its number is another message's.
            for assembly in &mut self.assemblies {
                if assembly.is_some_and(|held| newer_by_the_games_compare(unique, held.unique)) {
                    *assembly = None;
                    self.dropped += 1;
                }
            }
        }
        let place = self.place(unique, id);
        let Some(mut assembly) = self.assemblies[place] else {
            return Taken::Refused;
        };
        let index = match part {
            Part::First { .. } => 0,
            Part::Following { index } => index.get(),
        };
        if assembly.came[usize::from(index >> 6)] >> (index & 63) & 1 != 0 {
            return Taken::Waiting;
        }
        let count = match part {
            Part::First { count } => Some(count),
            Part::Following { .. } => assembly.count,
        };
        // The first part's count has to hold every part that came before it, and this one.
        let highest = (0..4u8)
            .rev()
            .find_map(|word| {
                let bits = assembly.came[usize::from(word)];
                (bits != 0).then(|| word << 6 | (63 - bits.leading_zeros() as u8))
            })
            .map_or(index, |highest| highest.max(index));
        if assembly.id != id
            || data.len() > PART
            || usize::from(index) >= PARTS
            || count.is_some_and(|count| highest >= count)
        {
            return Taken::Refused;
        }
        assembly.count = count;
        assembly.came[usize::from(index >> 6)] |= 1 << (index & 63);
        assembly.have += 1;
        let block = place * WHOLE;
        let at = block + usize::from(index) * PART;
        self.data[at..at + data.len()].copy_from_slice(data);
        self.lens[place][usize::from(index)] = data.len() as u16;
        if count != Some(assembly.have) {
            self.assemblies[place] = Some(assembly);
            return Taken::Waiting;
        }
        // Whole: the parts move up against each other, the first stays.
        self.assemblies[place] = None;
        self.unique.record(unique);
        let mut end = usize::from(self.lens[place][0]);
        for index in 1..usize::from(assembly.have) {
            let len = usize::from(self.lens[place][index]);
            let from = block + index * PART;
            self.data.copy_within(from..from + len, block + end);
            end += len;
        }
        Taken::Whole(&self.data[block..block + end])
    }

    /// The assembly of `unique`: the one under way, a free one, or the one furthest behind, which is
    /// dropped for it.
    fn place(&mut self, unique: Seq, id: u8) -> usize {
        if let Some(place) = self
            .assemblies
            .iter()
            .position(|held| held.is_some_and(|held| held.unique == unique))
        {
            return place;
        }
        let place = self.assemblies.iter().position(Option::is_none).unwrap_or_else(|| {
            self.dropped += 1;
            let newest = self.newest_part;
            let behind = |held: &Option<Assembly>| held.map_or(0, |held| newest.past(held.unique));
            (0..ASSEMBLIES).max_by_key(|place| behind(&self.assemblies[*place])).unwrap_or(0)
        });
        self.assemblies[place] = Some(Assembly {
            unique,
            id,
            count: None,
            have: 0,
            came: [0; 4],
        });
        place
    }
}

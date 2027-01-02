//! The number a game reports of a world, taken over what the world's rows say (docs/PLAN-RUST-ENGINE.md, "The hash of a
//! world is to be taken over its rows"): the function, and the stream a part's values are fed to it through.
//!
//! The function is XXH32 (Yann Collet's xxHash, 32 bits, seed 0): four lanes of a word each over stripes of 16 bytes,
//! then the rest a word and a byte at a time, then its avalanche. It is a word-wise function made to tell inputs apart,
//! whose published values hold this version to it (the tests). 32 bits are what a game reports, as the CRC was. Telling
//! two different worlds apart is its only task here: the match server makes the number itself of the bytes of every
//! world it hands on, so no game can pass a world off by choosing a number, and nothing is gained by finding two
//! worlds with one.
//!
//! Why 32 bits are enough. The number has one reader, the server, and one question: is this game's world of a tick the
//! world the other games have? A wrong yes needs two worlds that differ and have one number: one in 4.3 thousand
//! million for a given pair, and a game that has gone another way is asked again at the next tick, 20 times a second,
//! with a world that differs in more each time; its chance to stay unseen for a second is that number to the 20th
//! power. A world handed on to another game is taken only when the server's own number of its bytes is the one most
//! games reported, so a wrong world would need the same luck against the server. The corpus test counts how often two
//! different recorded worlds have one number.
//!
//! What is fed: values, never memory as it happens to lie. An integer or a float is its bits, least byte first; a row
//! whose every byte is said by its value is its bytes; a state whose variants carry data says its variant and that
//! variant's values. A table says how many rows it has before them. So two games, and a game and the server, that
//! hold the same world feed the same bytes.

use engine_math::{GameTime, Vec3};

mod others;

/// The word of whoever made it that a `T` as it lies in memory is what it says: every one of its bytes is written by its
/// value, the least byte of a number first, and none is left over between or behind its fields. Rows of such a type are
/// fed as their bytes, all at once.
pub struct Plain<T>(core::marker::PhantomData<T>);

impl<T> Clone for Plain<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Plain<T> {}

impl<T> Plain<T> {
    /// # Safety
    /// Every byte of a `T` is written by its value: it has no padding, no variant smaller than another, and nothing in
    /// it that is not a number kept least byte first (this crate is built for such machines alone, below).
    pub const unsafe fn said() -> Plain<T> {
        Plain(core::marker::PhantomData)
    }

    /// So many of them side by side are as plain: an array has nothing between its members.
    pub const fn each<const N: usize>(self) -> Plain<[T; N]> {
        Plain(core::marker::PhantomData)
    }
}

/// What a value says of a world, for the world's number. Every type a world's rows are made of has it: a `row!` row from
/// its fields (the macro), a table from its columns, an enum whose variants carry data from the variant and its values.
pub trait Tells: Sized {
    /// That the type is its bytes, where it is: a number, a yes or no, an id, an array or a `row!` row of such.
    const BYTES: Option<Plain<Self>> = None;
    /// The same of an `Option` of the type, whose none is nought in every byte: of an id, which is never nought.
    const OPTION_BYTES: Option<Plain<Option<Self>>> = None;

    fn tell<S: Sink>(&self, to: &mut S);
}

/// Feeds rows: their bytes at once where a row is its bytes, else each row's values.
pub fn rows<T: Tells, S: Sink>(rows: &[T], to: &mut S) {
    if T::BYTES.is_some() && to.takes_rows_whole() {
        // SAFETY: a `Plain<T>` is there, made only by the word that every byte of a `T` is written by its value: the rows
        // are that many bytes, all of them written.
        to.bytes(unsafe { core::slice::from_raw_parts(rows.as_ptr().cast::<u8>(), size_of_val(rows)) });
    } else {
        rows.iter().for_each(|row| row.tell(to));
    }
}

// A number's bytes are its value least byte first only where the machine keeps them so.
const _: () = assert!(cfg!(target_endian = "little"), "a row's bytes are fed as they lie: least byte first");

macro_rules! numbers {
    ($($number:ty),+) => {$(
        impl Tells for $number {
            // SAFETY: a number is its bytes.
            const BYTES: Option<Plain<Self>> = Some(unsafe { Plain::said() });

            fn tell<S: Sink>(&self, to: &mut S) {
                to.bytes(&self.to_le_bytes());
            }
        }
    )+};
}

numbers!(u8, u16, u32, i8, i16, i32, f32);

impl Tells for bool {
    // SAFETY: a yes or no is one byte, 1 or 0.
    const BYTES: Option<Plain<Self>> = Some(unsafe { Plain::said() });

    fn tell<S: Sink>(&self, to: &mut S) {
        to.byte(u8::from(*self));
    }
}

impl<T: Tells, const N: usize> Tells for [T; N] {
    const BYTES: Option<Plain<Self>> = match T::BYTES {
        Some(plain) => Some(plain.each()),
        None => None,
    };

    fn tell<S: Sink>(&self, to: &mut S) {
        rows(self, to);
    }
}

impl<T: Tells> Tells for Option<T> {
    const BYTES: Option<Plain<Self>> = T::OPTION_BYTES;

    fn tell<S: Sink>(&self, to: &mut S) {
        if T::OPTION_BYTES.is_some() {
            match self {
                _ if to.takes_rows_whole() => rows(core::slice::from_ref(self), to),
                // None of such a type is nought in every byte of it (`OPTION_BYTES`).
                None => (0..size_of::<Self>()).for_each(|_| to.byte(0)),
                Some(value) => value.tell(to),
            }
            return;
        }
        match self {
            None => to.byte(0),
            Some(value) => {
                to.byte(1);
                value.tell(to);
            }
        }
    }
}

// A point's three numbers lie in their order with nothing between, and a time is its number.
const _: () = {
    assert!(size_of::<Vec3>() == 12);
    assert!(core::mem::offset_of!(Vec3, x) == 0 && core::mem::offset_of!(Vec3, y) == 4 && core::mem::offset_of!(Vec3, z) == 8);
    assert!(size_of::<GameTime>() == 4);
};

impl Tells for Vec3 {
    // SAFETY: three floats of four bytes in twelve (above): nothing between them.
    const BYTES: Option<Plain<Self>> = Some(unsafe { Plain::said() });

    fn tell<S: Sink>(&self, to: &mut S) {
        self.to_array().tell(to);
    }
}

impl Tells for GameTime {
    // SAFETY: one number of four bytes in four (above).
    const BYTES: Option<Plain<Self>> = Some(unsafe { Plain::said() });

    fn tell<S: Sink>(&self, to: &mut S) {
        to.word(self.0);
    }
}

macro_rules! nonzero {
    ($($number:ty),+) => {$(
        impl Tells for $number {
            // SAFETY: a number that is never nought is its bytes.
            const BYTES: Option<Plain<Self>> = Some(unsafe { Plain::said() });
            // SAFETY: none of one is nought: all its bytes.
            const OPTION_BYTES: Option<Plain<Option<Self>>> = Some(unsafe { Plain::said() });

            fn tell<S: Sink>(&self, to: &mut S) {
                self.get().tell(to);
            }
        }
    )+};
}

nonzero!(core::num::NonZeroU8, core::num::NonZeroU16, core::num::NonZeroU32);

/// A type that is one number and nothing else (`Name(Number)`) is that number's bytes; with `or none`, none of it is
/// nought in every byte, as none of its number is.
macro_rules! one_number {
    ($name:ident($number:ty)) => {
        const _: () = assert!(size_of::<$name>() == size_of::<$number>());

        impl $crate::told::Tells for $name {
            const BYTES: Option<$crate::told::Plain<Self>> = match <$number as $crate::told::Tells>::BYTES {
                // SAFETY: its one field is the number, which is its bytes (the number's word, just asked), and the
                // type is no larger than it (above): nothing of it but the number.
                Some(_) => Some(unsafe { $crate::told::Plain::said() }),
                None => None,
            };

            fn tell<S: $crate::told::Sink>(&self, to: &mut S) {
                let number: &$number = &self.0;
                $crate::told::Tells::tell(number, to);
            }
        }
    };
    ($name:ident($number:ty), or none) => {
        const _: () = {
            assert!(size_of::<$name>() == size_of::<$number>());
            assert!(size_of::<Option<$name>>() == size_of::<$number>());
        };

        impl $crate::told::Tells for $name {
            const BYTES: Option<$crate::told::Plain<Self>> = match <$number as $crate::told::Tells>::BYTES {
                // SAFETY: as above.
                Some(_) => Some(unsafe { $crate::told::Plain::said() }),
                None => None,
            };
            const OPTION_BYTES: Option<$crate::told::Plain<Option<Self>>> =
                match <$number as $crate::told::Tells>::OPTION_BYTES {
                    // SAFETY: the type is the number and nothing else, and an `Option` of it is no larger (above): none
                    // of it is the one value the number never is, which for such a number is nought in every byte
                    // (the number's word, just asked).
                    Some(_) => Some(unsafe { $crate::told::Plain::said() }),
                    None => None,
                };

            fn tell<S: $crate::told::Sink>(&self, to: &mut S) {
                let number: &$number = &self.0;
                $crate::told::Tells::tell(number, to);
            }
        }
    };
}
pub(crate) use one_number;

/// A closed set without data, kept as one byte, is that byte: its member's number.
macro_rules! a_set {
    ($($set:ty),+ $(,)?) => {$(
        const _: () = assert!(size_of::<$set>() == 1);

        impl $crate::told::Tells for $set {
            // SAFETY: only a set without data is cast to a number (below), and such a set of one byte is its member's
            // number and nothing else: a byte that is always written.
            const BYTES: Option<$crate::told::Plain<Self>> = Some(unsafe { $crate::told::Plain::said() });

            fn tell<S: $crate::told::Sink>(&self, to: &mut S) {
                to.byte(*self as u8);
            }
        }
    )+};
}
pub(crate) use a_set;

/// A value kept in a row beside a world's own that is no byte of a world (what a pass works out of the match's setup
/// and keeps where it is read): it says nothing, and the row says its other fields one by one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(transparent)]
pub struct Unsaid<T>(pub T);

impl<T> Tells for Unsaid<T> {
    fn tell<S: Sink>(&self, _: &mut S) {}
}

/// What a world's values are fed to: the hash's stream, or whatever takes the same bytes (a copy of them is the world
/// as its rows lie on a wire).
pub trait Sink {
    /// Takes bytes as they are.
    fn bytes(&mut self, bytes: &[u8]);

    /// Whether rows that are their bytes are fed as their bytes.
    fn takes_rows_whole(&self) -> bool {
        true
    }

    /// A number of 32 bits, least byte first.
    fn word(&mut self, word: u32) {
        self.bytes(&word.to_le_bytes());
    }

    fn half(&mut self, half: u16) {
        self.bytes(&half.to_le_bytes());
    }

    fn byte(&mut self, byte: u8) {
        self.bytes(&[byte]);
    }
}

impl Sink for Stream {
    fn bytes(&mut self, bytes: &[u8]) {
        Stream::bytes(self, bytes);
    }

    fn takes_rows_whole(&self) -> bool {
        Stream::takes_rows_whole(self)
    }

    fn word(&mut self, word: u32) {
        Stream::word(self, word);
    }

    fn half(&mut self, half: u16) {
        Stream::half(self, half);
    }

    fn byte(&mut self, byte: u8) {
        Stream::byte(self, byte);
    }
}

/// The function's five numbers.
const PRIMES: [u32; 5] = [0x9E37_79B1, 0x85EB_CA77, 0xC2B2_AE3D, 0x27D4_EB2F, 0x1656_67B1];

/// One lane takes a word.
#[inline(always)]
fn round(lane: u32, word: u32) -> u32 {
    lane.wrapping_add(word.wrapping_mul(PRIMES[1])).rotate_left(13).wrapping_mul(PRIMES[0])
}

/// The four lanes take a stripe: the loop over them is the same work on four numbers side by side.
#[inline(always)]
fn stripe(lanes: &mut [u32; 4], stripe: &[u8; 16]) {
    let mut words = [0u32; 4];
    for (word, bytes) in words.iter_mut().zip(stripe.chunks_exact(4)) {
        *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    for (lane, word) in lanes.iter_mut().zip(words) {
        *lane = round(*lane, word);
    }
}

/// What a part's values are fed to: the function's state, with the bytes that do not fill a stripe yet.
#[derive(Clone, Copy, Debug)]
pub struct Stream {
    lanes: [u32; 4],
    /// The bytes fed so far, as the function counts them (its 32 bits wrap, as the function's own do).
    fed: u32,
    /// Whether a whole stripe was taken: the lanes count only then.
    striped: bool,
    held: [u8; 16],
    holds: u8,
    /// Every value is fed by itself, no row as its bytes: the plain way, which the fast one is held to.
    slowly: bool,
}

impl Stream {
    pub const fn new() -> Stream {
        Stream {
            lanes: [PRIMES[0].wrapping_add(PRIMES[1]), PRIMES[1], 0, 0u32.wrapping_sub(PRIMES[0])],
            fed: 0,
            striped: false,
            held: [0; 16],
            holds: 0,
            slowly: false,
        }
    }

    /// A stream that takes every value by itself, field by field: it comes to the number [`Stream::new`]'s does, and
    /// the tests hold the two to each other over every recorded world.
    pub const fn slowly() -> Stream {
        Stream { slowly: true, ..Stream::new() }
    }

    /// Whether rows that are their bytes are fed as their bytes.
    pub const fn takes_rows_whole(&self) -> bool {
        !self.slowly
    }

    /// Feeds bytes as they are.
    pub fn bytes(&mut self, mut bytes: &[u8]) {
        self.fed = self.fed.wrapping_add(bytes.len() as u32);
        let holds = usize::from(self.holds);
        if holds != 0 {
            let takes = (16 - holds).min(bytes.len());
            self.held[holds..holds + takes].copy_from_slice(&bytes[..takes]);
            bytes = &bytes[takes..];
            self.holds = (holds + takes) as u8;
            if self.holds < 16 {
                return;
            }
            let held = self.held;
            stripe(&mut self.lanes, &held);
            self.striped = true;
            self.holds = 0;
        }
        let mut stripes = bytes.chunks_exact(16);
        for each in &mut stripes {
            let mut whole = [0u8; 16];
            whole.copy_from_slice(each);
            stripe(&mut self.lanes, &whole);
            self.striped = true;
        }
        let rest = stripes.remainder();
        self.held[..rest.len()].copy_from_slice(rest);
        self.holds = rest.len() as u8;
    }

    /// Takes the held stripe, which is full.
    fn stripe_held(&mut self) {
        let held = self.held;
        stripe(&mut self.lanes, &held);
        self.striped = true;
        self.holds = 0;
    }

    /// Feeds a number of 32 bits, least byte first. A small value goes straight into the held stripe where it fits:
    /// most of a world that is not a whole column is fed one value at a time.
    pub fn word(&mut self, word: u32) {
        let holds = usize::from(self.holds);
        let Some(room) = self.held.get_mut(holds..holds + 4) else { return self.bytes(&word.to_le_bytes()) };
        room.copy_from_slice(&word.to_le_bytes());
        self.fed = self.fed.wrapping_add(4);
        self.holds += 4;
        if self.holds == 16 {
            self.stripe_held();
        }
    }

    pub fn half(&mut self, half: u16) {
        let holds = usize::from(self.holds);
        let Some(room) = self.held.get_mut(holds..holds + 2) else { return self.bytes(&half.to_le_bytes()) };
        room.copy_from_slice(&half.to_le_bytes());
        self.fed = self.fed.wrapping_add(2);
        self.holds += 2;
        if self.holds == 16 {
            self.stripe_held();
        }
    }

    pub fn byte(&mut self, byte: u8) {
        // Fewer than 16 are held: there is room for one more.
        self.held[usize::from(self.holds) & 15] = byte;
        self.fed = self.fed.wrapping_add(1);
        self.holds += 1;
        if self.holds == 16 {
            self.stripe_held();
        }
    }

    /// The number of all that was fed.
    pub fn finish(&self) -> u32 {
        let [first, second, third, fourth] = self.lanes;
        let mut hash = match self.striped {
            true => first
                .rotate_left(1)
                .wrapping_add(second.rotate_left(7))
                .wrapping_add(third.rotate_left(12))
                .wrapping_add(fourth.rotate_left(18)),
            false => PRIMES[4],
        };
        hash = hash.wrapping_add(self.fed);
        let held = &self.held[..usize::from(self.holds)];
        let mut words = held.chunks_exact(4);
        for word in &mut words {
            let word = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
            hash = hash.wrapping_add(word.wrapping_mul(PRIMES[2])).rotate_left(17).wrapping_mul(PRIMES[3]);
        }
        for byte in words.remainder() {
            hash = hash.wrapping_add(u32::from(*byte).wrapping_mul(PRIMES[4])).rotate_left(11).wrapping_mul(PRIMES[0]);
        }
        hash ^= hash >> 15;
        hash = hash.wrapping_mul(PRIMES[1]);
        hash ^= hash >> 13;
        hash = hash.wrapping_mul(PRIMES[2]);
        hash ^ hash >> 16
    }
}

impl Default for Stream {
    fn default() -> Self {
        Stream::new()
    }
}

/// The function of bytes that are all there.
pub fn of_bytes(bytes: &[u8]) -> u32 {
    let mut stream = Stream::new();
    stream.bytes(bytes);
    stream.finish()
}

#[cfg(test)]
mod tests {
    use std::vec::Vec;

    use super::*;

    /// The function by its description, a byte at a time and nothing kept between: the slow one the stream is held to.
    fn plain(bytes: &[u8]) -> u32 {
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let mut at = 0;
        let mut hash = if bytes.len() >= 16 {
            let mut lanes = [PRIMES[0].wrapping_add(PRIMES[1]), PRIMES[1], 0, 0u32.wrapping_sub(PRIMES[0])];
            while at + 16 <= bytes.len() {
                for (lane, nth) in lanes.iter_mut().zip(0..) {
                    *lane = lane.wrapping_add(word(at + 4 * nth).wrapping_mul(PRIMES[1])).rotate_left(13).wrapping_mul(PRIMES[0]);
                }
                at += 16;
            }
            lanes[0]
                .rotate_left(1)
                .wrapping_add(lanes[1].rotate_left(7))
                .wrapping_add(lanes[2].rotate_left(12))
                .wrapping_add(lanes[3].rotate_left(18))
        } else {
            PRIMES[4]
        };
        hash = hash.wrapping_add(bytes.len() as u32);
        while at + 4 <= bytes.len() {
            hash = hash.wrapping_add(word(at).wrapping_mul(PRIMES[2])).rotate_left(17).wrapping_mul(PRIMES[3]);
            at += 4;
        }
        while at < bytes.len() {
            hash = hash.wrapping_add(u32::from(bytes[at]).wrapping_mul(PRIMES[4])).rotate_left(11).wrapping_mul(PRIMES[0]);
            at += 1;
        }
        hash ^= hash >> 15;
        hash = hash.wrapping_mul(PRIMES[1]);
        hash ^= hash >> 13;
        hash = hash.wrapping_mul(PRIMES[2]);
        hash ^ hash >> 16
    }

    /// The function's published values (xxHash's own, seed 0).
    #[test]
    fn the_published_values() {
        assert_eq!(of_bytes(b""), 0x02CC_5D05);
        assert_eq!(of_bytes(b"a"), 0x550D_7456);
        assert_eq!(of_bytes(b"abc"), 0x32D1_53FF);
        assert_eq!(of_bytes(b"Nobody inspects the spammish repetition"), 0xE229_3B2F);
        assert_eq!(plain(b"Nobody inspects the spammish repetition"), 0xE229_3B2F);
    }

    /// Generated: bytes of every length to 300 and beyond, fed whole and in pieces of any lengths, against the slow one.
    #[test]
    fn fed_in_any_pieces_it_is_the_slow_ones_number() {
        let mut seed = 0x2545_F491u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for round in 0..4000 {
            let length = if round < 300 { round } else { next() as usize % 5000 };
            let bytes: Vec<u8> = (0..length).map(|_| next() as u8).collect();
            let expected = plain(&bytes);
            assert_eq!(of_bytes(&bytes), expected, "{length} bytes whole");
            let mut stream = Stream::new();
            let mut at = 0;
            while at < length {
                let piece = (1 + next() as usize % 40).min(length - at);
                match piece {
                    4 => stream.word(u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])),
                    2 => stream.half(u16::from_le_bytes([bytes[at], bytes[at + 1]])),
                    1 => stream.byte(bytes[at]),
                    _ => stream.bytes(&bytes[at..at + piece]),
                }
                at += piece;
            }
            assert_eq!(stream.finish(), expected, "{length} bytes in pieces");
        }
    }
}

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
//! What is fed: values, never memory as it happens to lie. An integer or a float is its bits, least byte first; a row
//! whose every byte is said by its value is its bytes; a state whose variants carry data says its variant and that
//! variant's values. A table says how many rows it has before them. So two games, and a game and the server, that
//! hold the same world feed the same bytes.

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
}

impl Stream {
    pub const fn new() -> Stream {
        Stream {
            lanes: [PRIMES[0].wrapping_add(PRIMES[1]), PRIMES[1], 0, 0u32.wrapping_sub(PRIMES[0])],
            fed: 0,
            striped: false,
            held: [0; 16],
            holds: 0,
        }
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

    /// Feeds a number of 32 bits, least byte first.
    pub fn word(&mut self, word: u32) {
        self.bytes(&word.to_le_bytes());
    }

    pub fn half(&mut self, half: u16) {
        self.bytes(&half.to_le_bytes());
    }

    pub fn byte(&mut self, byte: u8) {
        self.bytes(&[byte]);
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

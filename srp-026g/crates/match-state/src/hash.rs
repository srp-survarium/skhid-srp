//! The hash of a world: the CRC-32 a game reports for the world of its event horizon.
//!
//! `game_state_history_item::hash` (0x325150) writes the item's body, the bytes
//! [`encode`](crate::encode) makes (from the places' mask to the end of the effects, without
//! the world's time), and takes boost's `crc_32_type` of them: the common CRC-32, polynomial
//! 04C11DB7h reflected (EDB88320h), begun with all ones and ended with all ones xored in. Its
//! check value, the CRC of the nine bytes `123456789`, is CBF43926h.
//!
//! The same number every game of a match must come to, so nothing here hangs on the processor:
//! no CRC instruction (SSE 4.2's `crc32` has another polynomial, 1EDC6F41h, and a carry-less
//! multiply is not on every processor the game runs on), no word read as the machine has it.
//! Eight tables of 256, made when the crate is built, take eight bytes a step (slicing by
//! eight): a world of 16,585 bytes, the recorded mean, is some 2,073 steps.

use crate::error::EncodeError;
use crate::world::World;

/// The polynomial 04C11DB7h, reflected.
const POLYNOMIAL: u32 = 0xEDB8_8320;

/// `TABLES[0]` is the byte-at-a-time table; `TABLES[n][b]` is the CRC of byte `b` followed by
/// `n` bytes of zero.
static TABLES: [[u32; 256]; 8] = {
    let mut tables = [[0u32; 256]; 8];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ POLYNOMIAL
            } else {
                crc >> 1
            };
            bit += 1;
        }
        tables[0][byte] = crc;
        byte += 1;
    }
    let mut table = 1;
    while table < 8 {
        let mut byte = 0;
        while byte < 256 {
            let before = tables[table - 1][byte];
            tables[table][byte] = (before >> 8) ^ tables[0][(before & 0xFF) as usize];
            byte += 1;
        }
        table += 1;
    }
    tables
};

/// A CRC-32 on its way: bytes are given in any pieces, and the CRC is that of them all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crc32(u32);

impl Crc32 {
    /// Of no byte yet.
    pub const NEW: Crc32 = Crc32(!0);

    /// Goes over `bytes`.
    #[must_use]
    pub fn over(self, bytes: &[u8]) -> Crc32 {
        let mut crc = self.0;
        let mut eights = bytes.chunks_exact(8);
        for eight in &mut eights {
            let low = crc ^ u32::from_le_bytes([eight[0], eight[1], eight[2], eight[3]]);
            crc = TABLES[7][(low & 0xFF) as usize]
                ^ TABLES[6][(low >> 8 & 0xFF) as usize]
                ^ TABLES[5][(low >> 16 & 0xFF) as usize]
                ^ TABLES[4][(low >> 24) as usize]
                ^ TABLES[3][usize::from(eight[4])]
                ^ TABLES[2][usize::from(eight[5])]
                ^ TABLES[1][usize::from(eight[6])]
                ^ TABLES[0][usize::from(eight[7])];
        }
        for byte in eights.remainder() {
            crc = (crc >> 8) ^ TABLES[0][usize::from(crc as u8 ^ byte)];
        }
        Crc32(crc)
    }

    /// The CRC of what it went over.
    pub const fn get(self) -> u32 {
        !self.0
    }
}

/// The CRC-32 of `bytes`: of a world's body, what its game reports (0xDF).
pub fn crc32(bytes: &[u8]) -> u32 {
    Crc32::NEW.over(bytes).get()
}

/// A world written and hashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hashed {
    /// The bytes [`encode`](crate::encode) wrote at the start of the room: the upload's too.
    pub len: usize,
    /// What a game reports for the world.
    pub crc: u32,
}

/// Writes `world` into `room` as a game writes it and takes the hash of those bytes: once a
/// tick, for the world that reached the event horizon.
pub fn hash(world: &World, room: &mut [u8]) -> Result<Hashed, EncodeError> {
    let len = crate::wire::encode(world, room)?;
    Ok(Hashed {
        len,
        crc: crc32(room.get(..len).unwrap_or_default()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slow model: a bit at a time.
    fn bitwise(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ POLYNOMIAL
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[test]
    fn the_check_value_and_every_length_and_cut_against_the_bitwise_one() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        let mut seed = 0x2545_F491u32;
        let bytes: std::vec::Vec<u8> = (0..300)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect();
        for len in 0..bytes.len() {
            let expected = bitwise(&bytes[..len]);
            assert_eq!(crc32(&bytes[..len]), expected, "{len} bytes");
            // In two pieces, cut anywhere: the same.
            let cut = len / 3;
            assert_eq!(
                Crc32::NEW.over(&bytes[..cut]).over(&bytes[cut..len]).get(),
                expected,
                "{len} bytes cut at {cut}"
            );
        }
    }
}

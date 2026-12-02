//! The state's bytes in a world: the rules blob, between the respawn rule
//! (with Free for all's spawn history) and the kd stats. Little-endian:
//!
//! | size | field | domain |
//! |---|---|---|
//! | u8 | `m_batteries`: in play | 0 before the start, then 1 to the map's `victory_items_count` |
//! | u32 x `m_batteries` | `m_touched[i]`: the last step battery i was carried or placed | a time |
//! | u32 x 20 | `m_held[place]`: held ms | at most `seconds_to_win` x 1000 |
//! | u16 | `items_mask`: bit i, battery i lies (in play, no user, in the world) | no bit at or past `m_batteries` |
//! | | each masked battery's own record (`victory_item_core::serialize` 0x301470), in order | the game's |
//! | u16 | `m_size`: the bytes before it of this rule | |
//!
//! The battery records are the game's, read by srp-validate; `m_size` says
//! where the rule starts, read from the end ([`Rule::read_back`]), as the
//! rules after it are.

use core::ffi::CStr;

use crate::params::Limits;
use crate::rule::Rule;
use crate::time::{HeldMs, Time};
use crate::{MAX_BATTERIES, PLACES};

/// A field's value as the game's writers take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    U8(u8),
    U16(u16),
    U32(u32),
}

/// A field of the state in the wire's order: its name for the game's
/// hash-mismatch dump, and its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: &'static CStr,
    pub value: Value,
}

/// Why bytes are no state of the map's rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    Short,
    /// More batteries in play than the map has.
    Batteries,
    /// A held time past the goal.
    Held,
    /// A lying battery that is not in play.
    Mask,
    /// Lying batteries without records, or records without any.
    Records,
    /// `m_size` is not a rule's.
    Size,
}

const TOUCHED: [&CStr; MAX_BATTERIES] = [c"m_touched[0]", c"m_touched[1]", c"m_touched[2]"];
const HELD: [&CStr; PLACES] = [
    c"m_held[0]",
    c"m_held[1]",
    c"m_held[2]",
    c"m_held[3]",
    c"m_held[4]",
    c"m_held[5]",
    c"m_held[6]",
    c"m_held[7]",
    c"m_held[8]",
    c"m_held[9]",
    c"m_held[10]",
    c"m_held[11]",
    c"m_held[12]",
    c"m_held[13]",
    c"m_held[14]",
    c"m_held[15]",
    c"m_held[16]",
    c"m_held[17]",
    c"m_held[18]",
    c"m_held[19]",
];

/// The rule read back from the end of the bytes before the kd stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadBack<'a> {
    /// Where the rule starts in the bytes.
    pub at: usize,
    pub rule: Rule,
    /// The lying batteries (bit i: battery i).
    pub mask: u16,
    /// The lying batteries' records, in order.
    pub records: &'a [u8],
}

/// Little-endian reads over a slice.
struct Bytes<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], WireError> {
        let end = self.at.checked_add(N).ok_or(WireError::Short)?;
        let bytes = self.bytes.get(self.at..end).and_then(|b| b.first_chunk::<N>()).ok_or(WireError::Short)?;
        self.at = end;
        Ok(*bytes)
    }
    fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.take::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16, WireError> {
        Ok(u16::from_le_bytes(self.take()?))
    }
    fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(self.take()?))
    }
}

impl Rule {
    /// The head's bytes with `batteries` in play: the count, the clocks,
    /// the held times, the mask.
    pub const fn head_len(batteries: u8) -> usize {
        1 + 4 * batteries as usize + 4 * PLACES + 2
    }

    /// The fields before the battery records, in order, `mask` the lying
    /// batteries' (the game's to say: whose records follow).
    pub fn fields(&self, mask: u16, field: &mut impl FnMut(Field)) {
        field(Field { name: c"m_batteries", value: Value::U8(self.batteries) });
        for battery in 0..usize::from(self.batteries) {
            field(Field { name: TOUCHED[battery], value: Value::U32(self.touched[battery].ms()) });
        }
        for place in 0..PLACES {
            field(Field { name: HELD[place], value: Value::U32(self.held[place].ms()) });
        }
        field(Field { name: c"items_mask", value: Value::U16(mask) });
    }

    /// The last field: the rule's bytes before it.
    pub fn size_field(size: u16) -> Field {
        Field { name: c"m_size", value: Value::U16(size) }
    }

    /// The head from the start of `bytes`: the state, the mask, the bytes it
    /// took. The records follow it.
    pub fn read_head(limits: Limits, bytes: &[u8]) -> Result<(Rule, u16, usize), WireError> {
        let mut reader = Bytes { bytes, at: 0 };
        let batteries = reader.u8()?;
        if batteries > limits.batteries() {
            return Err(WireError::Batteries);
        }
        let mut rule = Rule::NEW;
        rule.batteries = batteries;
        for battery in 0..usize::from(batteries) {
            rule.touched[battery] = Time::from_ms(reader.u32()?);
        }
        for place in 0..PLACES {
            rule.held[place] = HeldMs::at_most(reader.u32()?, limits.target()).ok_or(WireError::Held)?;
        }
        let mask = reader.u16()?;
        if u32::from(mask) >> batteries != 0 {
            return Err(WireError::Mask);
        }
        Ok((rule, mask, reader.at))
    }

    /// The rule that ends `bytes` (the rules section's bytes before the kd
    /// stats), by its last field.
    pub fn read_back(limits: Limits, bytes: &[u8]) -> Result<ReadBack<'_>, WireError> {
        let trailer = bytes.len().checked_sub(2).ok_or(WireError::Short)?;
        let size = bytes.get(trailer..).and_then(|b| b.first_chunk::<2>()).ok_or(WireError::Short)?;
        let size = usize::from(u16::from_le_bytes(*size));
        let at = trailer.checked_sub(size).ok_or(WireError::Size)?;
        let own = bytes.get(at..trailer).ok_or(WireError::Size)?;
        let (rule, mask, head) = Rule::read_head(limits, own)?;
        let records = own.get(head..).ok_or(WireError::Size)?;
        if (mask == 0) != records.is_empty() {
            return Err(WireError::Records);
        }
        Ok(ReadBack { at, rule, mask, records })
    }
}

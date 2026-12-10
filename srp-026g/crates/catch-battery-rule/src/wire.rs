//! The state's bytes in a world: the rules blob, between the respawn rule (with Free for all's
//! spawn history) and the kd stats. Little-endian:
//!
//! | size | field | domain |
//! |---|---|---|
//! | u8 | `m_count`: artefacts in play | 0 before the start, then 1 to the map's `victory_items_count` |
//! | | each artefact in play, in order: | |
//! | u8 | `m_kind[i]` | 0 lying, 1 carried |
//! | i32 x 3, u32 | lying: `m_x[i]`, `m_y[i]`, `m_z[i]` (mm), `m_since[i]` (the return's clock) | each coordinate within 100 km; a time |
//! | u8 | carried: `m_by[i]`, the carrier's place | 0 to 19, no place twice |
//! | u32 x 20 | `m_held[place]`: held ms | at most `seconds_to_win` x 1000 |
//! | u16 | `m_size`: the bytes before it of this rule | |
//!
//! `m_size` says where the rule starts, read from the end ([`Rule::read_back`]), as the rules
//! after it are.

use core::ffi::CStr;

use crate::geometry::Position;
use crate::roster::Place;

use crate::params::Limits;
use crate::rule::{Artefact, Rule};
use crate::time::{HeldMs, Time};
use crate::{MAX_ARTEFACTS, PLACES};

/// A field's value as the game's writers take it (a coordinate's i32 as its u32 bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    U8(u8),
    U16(u16),
    U32(u32),
}

/// A field of the state in the wire's order: its name for the game's hash-mismatch dump, and its
/// value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: &'static CStr,
    pub value: Value,
}

/// Why bytes are no state of the map's rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    Short,
    /// More artefacts in play than the map has.
    Artefacts,
    /// An artefact's kind neither lying nor carried.
    Kind,
    /// A lying artefact's coordinate past 100 km.
    Position,
    /// A carrier past the places, or one place carrying two.
    Carrier,
    /// A held time past the goal.
    Held,
    /// `m_size` is not a rule's.
    Size,
}

const LYING: u8 = 0;
const CARRIED: u8 = 1;

const KIND: [&CStr; MAX_ARTEFACTS] = [c"m_kind[0]", c"m_kind[1]", c"m_kind[2]"];
const AXES: [[&CStr; 3]; MAX_ARTEFACTS] = [
    [c"m_x[0]", c"m_y[0]", c"m_z[0]"],
    [c"m_x[1]", c"m_y[1]", c"m_z[1]"],
    [c"m_x[2]", c"m_y[2]", c"m_z[2]"],
];
const SINCE: [&CStr; MAX_ARTEFACTS] = [c"m_since[0]", c"m_since[1]", c"m_since[2]"];
const BY: [&CStr; MAX_ARTEFACTS] = [c"m_by[0]", c"m_by[1]", c"m_by[2]"];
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
pub struct ReadBack {
    /// Where the rule starts in the bytes.
    pub at: usize,
    pub rule: Rule,
}

/// Little-endian reads over a slice.
struct Bytes<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], WireError> {
        let end = self.at.checked_add(N).ok_or(WireError::Short)?;
        let bytes = self.bytes.get(self.at..end).and_then(|b| b.first_chunk::<N>()).ok_or(WireError::Short)?;
        self.at = end;
        Ok(*bytes)
    }
    fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.take::<1>()?[0])
    }
    fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    fn i32(&mut self) -> Result<i32, WireError> {
        Ok(i32::from_le_bytes(self.take()?))
    }
}

impl Rule {
    /// The fields before `m_size`, in order.
    pub fn fields(&self, field: &mut impl FnMut(Field)) {
        field(Field { name: c"m_count", value: Value::U8(self.count) });
        for (number, artefact) in self.artefacts().iter().enumerate() {
            match *artefact {
                Artefact::Lying { at, since } => {
                    field(Field { name: KIND[number], value: Value::U8(LYING) });
                    for (name, mm) in AXES[number].iter().zip(at.mm()) {
                        field(Field { name, value: Value::U32(mm as u32) });
                    }
                    field(Field { name: SINCE[number], value: Value::U32(since.ms()) });
                }
                Artefact::Carried { by } => {
                    field(Field { name: KIND[number], value: Value::U8(CARRIED) });
                    field(Field { name: BY[number], value: Value::U8(by.get()) });
                }
            }
        }
        for place in 0..PLACES {
            field(Field { name: HELD[place], value: Value::U32(self.held[place].ms()) });
        }
    }

    /// The last field: the rule's bytes before it.
    pub fn size_field(size: u16) -> Field {
        Field { name: c"m_size", value: Value::U16(size) }
    }

    /// The state from the start of `bytes` (before `m_size`): the state and the bytes it took.
    pub fn read_head(limits: Limits, bytes: &[u8]) -> Result<(Rule, usize), WireError> {
        let mut reader = Bytes { bytes, at: 0 };
        let count = reader.u8()?;
        if count > limits.artefacts() {
            return Err(WireError::Artefacts);
        }
        let mut rule = Rule::NEW;
        rule.count = count;
        for number in 0..usize::from(count) {
            rule.artefacts[number] = match reader.u8()? {
                LYING => {
                    let mm = [reader.i32()?, reader.i32()?, reader.i32()?];
                    let at = Position::from_mm(mm).ok_or(WireError::Position)?;
                    Artefact::Lying { at, since: Time::from_ms(reader.u32()?) }
                }
                CARRIED => {
                    let by = Place::new(reader.u8()?).ok_or(WireError::Carrier)?;
                    if rule.carried_by(by).is_some() {
                        return Err(WireError::Carrier);
                    }
                    Artefact::Carried { by }
                }
                _ => return Err(WireError::Kind),
            };
        }
        for place in 0..PLACES {
            rule.held[place] = HeldMs::at_most(reader.u32()?, limits.target()).ok_or(WireError::Held)?;
        }
        Ok((rule, reader.at))
    }

    /// The rule that ends `bytes` (the rules section's bytes before the kd stats), by its last
    /// field.
    pub fn read_back(limits: Limits, bytes: &[u8]) -> Result<ReadBack, WireError> {
        let trailer = bytes.len().checked_sub(2).ok_or(WireError::Short)?;
        let size = bytes.get(trailer..).and_then(|b| b.first_chunk::<2>()).ok_or(WireError::Short)?;
        let size = usize::from(u16::from_le_bytes(*size));
        let at = trailer.checked_sub(size).ok_or(WireError::Size)?;
        let own = bytes.get(at..trailer).ok_or(WireError::Size)?;
        let (rule, used) = Rule::read_head(limits, own)?;
        if used != own.len() {
            return Err(WireError::Size);
        }
        Ok(ReadBack { at, rule })
    }
}

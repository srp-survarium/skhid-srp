// Frozen pre-extraction implementation for the T3 differential gate.
// Source: 35201781f6 (main, 2026-12-30), udp-transport/src/wire.rs.
//! The datagram and message formats (transport.md §2.1, §3.1, §3.2), and a
//! parser that follows the client's `try_parse_single_message` (0x3FA240)
//! rule for rule. The server parses client datagrams with it, and the packet
//! log decodes both directions with it.
//!
//! ```text
//! datagram:   seq rseq ack0 <messages> [tail ack bytes]
//! normal:     id [x] [len] payload
//! multipart:  FF id x part [count] [len] data        (count only in part 0)
//! low-level:  id (0xFA..=0xFE), nothing after it
//! ```
//!
//! - `x` is one byte: the order id of an ordered id, else the unique id of a
//!   unique id; plain ids have none.
//! - `len` exists only for a variable-length id in a multi datagram: `u8`
//!   up to 254, else `FF u16`. It counts the payload only. A fixed-length id
//!   never has one, and in a single datagram it must fill the message area
//!   exactly.
//! - A single datagram holds one message; a multi one up to 252.

use super::baseline_ack::{self as ack, Acks};
use udp_transport::table::{Class, Direction, Length, Lookup, Table, player_inputs_len};

/// The client's receive buffer (`start_receiving`, 0x3F25D9): header,
/// messages and tail ack bytes together.
pub const MAX_DATAGRAM: usize = 0x1FC;
/// `seq rseq ack0`.
pub const HEADER: usize = 3;
/// The client parses into a `fixed_vector<message_data, 252>`; one more is a
/// fatal assert.
pub const MAX_MESSAGES: usize = 252;
/// The largest world a snapshot upload carries: the client hashes and
/// uploads it from a buffer of 0xF000 bytes (patch 98; 0x8000 in the
/// original exe), `survarium::v026g::match_msgs::upload::MAX_TOTAL`.
pub const MAX_SNAPSHOT_TOTAL: usize = 0xF000;
/// The id byte that starts a part of a split message.
pub const MULTIPART: u8 = 0xFF;

/// The match's client→server leave, which a patched client also sends with
/// a payload: a chunk of its world (client_patch.md §3.4).
pub const UPLOAD_CARRIER: u8 = 0xE0;

/// The low-level ids (transport.md §3.4): one byte, last in the datagram.
pub mod low_level {
    /// "I am leaving": the peer answers `CONFIRM` and is gone 500 ms later.
    pub const INITIATE_DISCONNECTION: u8 = 0xFA;
    /// The answer to `INITIATE`.
    pub const CONFIRM_DISCONNECTION: u8 = 0xFB;
    /// The keep-alive and pure ack.
    pub const CONTINUOUS_FLOW: u8 = 0xFC;
    /// The peer disconnects at once, in any state.
    pub const INSTANT_DISCONNECT: u8 = 0xFD;
    /// The client's jump table entry is garbage: never send it.
    pub const FORBIDDEN: u8 = 0xFE;
}

/// Where a part belongs in its split message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub index: u8,
    /// The number of parts; only part 0 carries it.
    pub count: Option<u8>,
}

/// One message of a datagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message<'a> {
    pub id: u8,
    /// One of the ids 0xFA..=0xFE; the other fields are then empty.
    pub low_level: bool,
    pub class: Class,
    /// The unique id or order id, by `class`.
    pub x: Option<u8>,
    pub part: Option<Part>,
    pub payload: &'a [u8],
    /// Where the payload starts in the datagram.
    pub offset: usize,
}

/// A parsed datagram.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datagram<'a> {
    /// The sender's seq of this datagram.
    pub seq: u8,
    /// The newest seq the sender has received.
    pub rseq: u8,
    pub acks: Acks,
    pub messages: Vec<Message<'a>>,
}

/// Why the client's parser (and so this one) refuses a datagram. The whole
/// datagram is then dropped: no acks are processed and its seq is not acked
/// (transport.md §2.3 steps 2 and 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Shorter than 3 bytes, or a broken ack tail.
    Header,
    /// No message at all: a header-only datagram.
    EmptyMessageArea,
    /// A message runs past the end.
    Truncated,
    /// An id outside the table's range ("invalid message type").
    InvalidId(u8),
    /// An id whose table entry is null: the client jumps to address 0.
    NullId(u8),
    /// A low-level id that is not the last byte ("non-empty low level
    /// packet").
    LowLevelNotLast,
    /// A fixed-length id in a single datagram whose payload has another
    /// size ("single message packet, but extra space is found").
    FixedMismatch { id: u8, expected: usize, got: usize },
    /// The length getter reported an error (too short for the id).
    BadLength(u8),
    /// `FF u16` used for a length below 255.
    LongPrefixForShort,
    /// More than 252 messages.
    TooManyMessages,
    /// A part of a plain id: the sender writes an x byte the reader does
    /// not read, so it cannot be parsed.
    PlainMultipart(u8),
}

/// The size of the length prefix of a variable payload in a multi datagram.
pub fn prefix_len(payload: usize) -> usize {
    if payload <= 0xFE { 1 } else { 3 }
}

/// Append the length prefix of a variable payload.
pub fn push_prefix(buffer: &mut Vec<u8>, payload: usize) {
    if payload <= 0xFE {
        buffer.push(payload as u8);
    } else {
        buffer.push(0xFF);
        buffer.extend((payload as u16).to_le_bytes());
    }
}

/// Parse a whole datagram sent in `direction` on a `table` connection.
/// `mask_bytes` is the ED/EE player mask size (0 when unknown or not a
/// match).
pub fn parse(
    table: Table,
    direction: Direction,
    datagram: &[u8],
    mask_bytes: usize,
) -> Result<Datagram<'_>, ParseError> {
    let acks = ack::decode(datagram).ok_or(ParseError::Header)?;
    let end = datagram.len() - acks.tail;
    if end <= HEADER {
        return Err(ParseError::EmptyMessageArea);
    }
    let mut messages = Vec::new();
    let mut at = HEADER;
    loop {
        if messages.len() == MAX_MESSAGES {
            return Err(ParseError::TooManyMessages);
        }
        let (message, next) = parse_message(
            table,
            direction,
            &datagram[..end],
            at,
            acks.multi,
            mask_bytes,
        )?;
        messages.push(message);
        at = next;
        if at == end {
            break;
        }
        // A single datagram's message always takes the whole area.
        debug_assert!(acks.multi);
    }
    Ok(Datagram {
        seq: datagram[0],
        rseq: datagram[1],
        acks,
        messages,
    })
}

/// One message starting at `at`; `area` ends where the messages end.
fn parse_message(
    table: Table,
    direction: Direction,
    area: &[u8],
    mut at: usize,
    multi: bool,
    mask_bytes: usize,
) -> Result<(Message<'_>, usize), ParseError> {
    let end = area.len();
    let take = |at: &mut usize| -> Result<u8, ParseError> {
        let byte = *area.get(*at).ok_or(ParseError::Truncated)?;
        *at += 1;
        Ok(byte)
    };
    let mut id = take(&mut at)?;
    let multipart = id == MULTIPART;
    if multipart {
        if end - at < 2 {
            return Err(ParseError::Truncated);
        }
        id = take(&mut at)?;
    } else if (low_level::INITIATE_DISCONNECTION..=low_level::FORBIDDEN).contains(&id) {
        if at != end {
            return Err(ParseError::LowLevelNotLast);
        }
        let message = Message {
            id,
            low_level: true,
            class: Class::Plain,
            x: None,
            part: None,
            payload: &area[at..at],
            offset: at,
        };
        return Ok((message, at));
    }
    let info = match table.lookup(direction, id) {
        Lookup::Info(info) => info,
        Lookup::OutOfRange => return Err(ParseError::InvalidId(id)),
        Lookup::Null => return Err(ParseError::NullId(id)),
    };
    let x = match info.class {
        Class::Plain => None,
        Class::Unique | Class::Ordered => Some(take(&mut at)?),
    };
    let part = if multipart {
        if info.class == Class::Plain {
            return Err(ParseError::PlainMultipart(id));
        }
        let index = take(&mut at)?;
        let count = if index == 0 {
            Some(take(&mut at)?)
        } else {
            None
        };
        Some(Part { index, count })
    } else {
        None
    };
    let first = part.is_none_or(|part| part.index == 0);
    let remaining = end - at;
    let fixed = |len: usize| {
        if multi {
            if len > remaining {
                return Err(ParseError::Truncated);
            }
        } else if len != remaining {
            return Err(ParseError::FixedMismatch {
                id,
                expected: len,
                got: remaining,
            });
        }
        Ok(len)
    };
    // Patched clients use E0 for snapshots, resource ACKs, world receipts and client reports. Single messages
    // consume the whole area; multi messages need the extension's own length.
    // An E0 without a recognized extension prefix remains an empty leave.
    let carrier = table == Table::Match
        && direction == Direction::ToServer
        && id == UPLOAD_CARRIER
        && !multipart;
    let joined_chunk = if carrier && multi {
        carrier_len(&area[at..end])
    } else {
        None
    };
    let chunk = carrier && !multi;
    let len = match info.length {
        Length::Fixed(_) if chunk => remaining,
        Length::Fixed(_) if joined_chunk.is_some() => joined_chunk.unwrap_or(0),
        Length::Fixed(len) => fixed(len)?,
        Length::PlayerInputs { head } => {
            let len = player_inputs_len(head, mask_bytes, &area[at..])
                .ok_or(ParseError::BadLength(id))?;
            fixed(len)?
        }
        Length::Variable {
            first_min,
            part_min,
        } => {
            if remaining < if first { first_min } else { part_min } {
                return Err(ParseError::BadLength(id));
            }
            if multi {
                let mut len = usize::from(take(&mut at)?);
                if len == 0xFF {
                    len = usize::from(take(&mut at)?);
                    len |= usize::from(take(&mut at)?) << 8;
                    if len <= 0xFE {
                        return Err(ParseError::LongPrefixForShort);
                    }
                }
                if len > end - at {
                    return Err(ParseError::Truncated);
                }
                len
            } else {
                remaining
            }
        }
    };
    let message = Message {
        id,
        low_level: false,
        class: info.class,
        x,
        part,
        payload: &area[at..at + len],
        offset: at,
    };
    Ok((message, at + len))
}

/// Length of a resource ACK, world receipt, client report (its codec's own,
/// `srp_validate::report::carrier_len`) or whole snapshot chunk. Snapshot header:
/// `u32 item_time` (a tick), `u16 offset` (a
/// multiple of 480), `u16 total` (over the offset, at most
/// [`MAX_SNAPSHOT_TOTAL`]), then
/// `min(480, total - offset)` bytes (client_patch.md §3.4).
fn carrier_len(bytes: &[u8]) -> Option<usize> {
    let head = bytes.get(..8)?;
    // Resource ACKs and world receipts have distinct impossible snapshot prefixes.
    // Native datagrams can retain the multi flag even with joining disabled.
    if matches!(head, [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0 | 1, 0]) {
        return (bytes.len() >= 20).then_some(20);
    }
    if let Some(len) = srp_validate::executable::carrier_len(bytes) { return Some(len); }
    if let Some(len) = srp_validate::report::carrier_len(bytes) {
        return Some(len);
    }
    let time = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let offset = usize::from(u16::from_le_bytes([head[4], head[5]]));
    let total = usize::from(u16::from_le_bytes([head[6], head[7]]));
    let len = 8 + (total.checked_sub(offset)?).min(480);
    (time.is_multiple_of(50)
        && offset.is_multiple_of(480)
        && offset < total
        && total <= MAX_SNAPSHOT_TOTAL
        && bytes.len() >= len)
        .then_some(len)
}

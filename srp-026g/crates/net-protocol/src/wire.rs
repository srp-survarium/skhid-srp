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

use crate::ack::{self, Acks};
use crate::table::{Class, Direction, Length, Lookup, Table, player_inputs_len};

/// The client's receive buffer (`start_receiving`, 0x3F25D9): header,
/// messages and tail ack bytes together.
pub const MAX_DATAGRAM: usize = 0x1FC;
/// `seq rseq ack0`.
pub const HEADER: usize = 3;
/// The client parses into a `fixed_vector<message_data, 252>`; one more is a
/// fatal assert.
pub const MAX_MESSAGES: usize = 252;
/// The id byte that starts a part of a split message.
pub const MULTIPART: u8 = 0xFF;

/// The match's client→server leave, which a patched client also sends with
/// a payload: a chunk of its world (client_patch.md §3.4).
pub const UPLOAD_CARRIER: u8 = 0xE0;
/// The largest world a snapshot upload carries: the client hashes and
/// uploads it from a buffer of 0xF000 bytes (patch 98; 0x8000 in the
/// original exe), `survarium::v026g::match_msgs::upload::MAX_TOTAL`.
pub const MAX_SNAPSHOT_TOTAL: usize = 0xF000;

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

/// Fragment framing; a later part cannot carry a count or use index zero.
/// The wire permits count zero; reassembly decides whether to accept it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fragment {
    Whole,
    First { count: u8 },
    Following { index: core::num::NonZeroU8 },
}

/// Delivery metadata. Plain messages have neither a sequence nor fragments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Plain,
    Unique { sequence: u8, fragment: Fragment },
    Ordered { sequence: u8, fragment: Fragment },
}

/// Framing has already been checked. Low-level messages have no payload or
/// application delivery metadata. The forbidden native ID FE is preserved by
/// this codec; the connection state machine must not dispatch it to native code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message<'a> {
    LowLevel {
        id: u8,
        offset: usize,
    },
    Application {
        id: u8,
        delivery: Delivery,
        payload: &'a [u8],
        offset: usize,
    },
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    LowLevel { id: u8 },
    Application { id: u8, delivery: Delivery },
}

#[derive(Clone, Copy, Debug)]
struct Descriptor {
    kind: Kind,
    start: usize,
    end: usize,
}

/// Reusable caller-owned parsing storage. Contains offsets, never references to
/// an old receive buffer. The client adapter should allocate this with its
/// bounded runtime storage, not once per message on the engine callback stack.
/// No partial parse can be read: only a successful Datagram borrows these slots.
///
/// A receive callback cannot overwrite the storage while a parsed view is live:
/// ```compile_fail
/// use net_protocol::{wire::{MessageBuffer, parse_into}, table::{Table, Direction}};
/// let mut buffer = MessageBuffer::new();
/// let first = parse_into(Table::Match, Direction::ToServer, &[0, 0, 0, 0xFC], 0, &mut buffer).unwrap();
/// let second = parse_into(Table::Match, Direction::ToServer, &[1, 0, 0, 0xFC], 0, &mut buffer);
/// assert_eq!(first.messages().len(), 1);
/// ```
#[derive(Debug)]
pub struct MessageBuffer {
    slots: [Option<Descriptor>; MAX_MESSAGES],
}

impl MessageBuffer {
    pub const fn new() -> Self {
        Self {
            slots: [None; MAX_MESSAGES],
        }
    }
}

impl Default for MessageBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// A complete parsed datagram borrowing both the input and caller's storage.
/// ACKs and messages are exposed only after every message has been parsed.
#[derive(Debug)]
pub struct Datagram<'data, 'buffer> {
    pub seq: u8,
    pub rseq: u8,
    pub acks: Acks,
    data: &'data [u8],
    messages: &'buffer [Option<Descriptor>],
}

impl<'data> Datagram<'data, '_> {
    pub fn messages(
        &self,
    ) -> impl ExactSizeIterator<Item = Message<'data>> + DoubleEndedIterator + '_ {
        self.messages.iter().map(|slot| {
            let descriptor = slot.expect("successful parse initializes every descriptor");
            match descriptor.kind {
                Kind::LowLevel { id } => Message::LowLevel {
                    id,
                    offset: descriptor.start,
                },
                Kind::Application { id, delivery } => Message::Application {
                    id,
                    delivery,
                    payload: &self.data[descriptor.start..descriptor.end],
                    offset: descriptor.start,
                },
            }
        })
    }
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

/// A bounded variable-payload length prefix. A u16 argument makes truncation
/// unrepresentable; the original server adapter keeps its historical cast.
pub fn encode_prefix(payload: u16) -> LengthPrefix {
    let [lo, hi] = payload.to_le_bytes();
    LengthPrefix(if payload <= 0xFE {
        PrefixBytes::Short(lo)
    } else {
        PrefixBytes::Long([0xFF, lo, hi])
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LengthPrefix(PrefixBytes);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrefixBytes {
    Short(u8),
    Long([u8; 3]),
}

impl LengthPrefix {
    pub fn as_bytes(&self) -> &[u8] {
        match &self.0 {
            PrefixBytes::Short(byte) => core::slice::from_ref(byte),
            PrefixBytes::Long(bytes) => bytes,
        }
    }
}

/// Parse a whole datagram sent in `direction` on a `table` connection.
/// `mask_bytes` is the ED/EE player mask size (0 when unknown or not a
/// match).
///
/// The caller enforces its receive-size policy. As in the original server
/// parser, MAX_DATAGRAM describes native buffers rather than a rejection here.
/// This matters to packet logs and the patched snapshot-upload carrier.
pub fn parse_into<'data, 'buffer>(
    table: Table,
    direction: Direction,
    datagram: &'data [u8],
    mask_bytes: usize,
    buffer: &'buffer mut MessageBuffer,
) -> Result<Datagram<'data, 'buffer>, ParseError> {
    let acks = ack::decode(datagram).ok_or(ParseError::Header)?;
    let end = datagram.len() - acks.tail;
    if end <= HEADER {
        return Err(ParseError::EmptyMessageArea);
    }
    let mut count = 0;
    let mut at = HEADER;
    loop {
        if count == MAX_MESSAGES {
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
        buffer.slots[count] = Some(message);
        count += 1;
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
        data: datagram,
        messages: &buffer.slots[..count],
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
) -> Result<(Descriptor, usize), ParseError> {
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
        let message = Descriptor {
            kind: Kind::LowLevel { id },
            start: at,
            end: at,
        };
        return Ok((message, at));
    }
    let info = match table.lookup(direction, id) {
        Lookup::Info(info) => info,
        Lookup::OutOfRange => return Err(ParseError::InvalidId(id)),
        Lookup::Null => return Err(ParseError::NullId(id)),
    };
    let delivery = match info.class {
        Class::Plain => {
            if multipart {
                return Err(ParseError::PlainMultipart(id));
            }
            Delivery::Plain
        }
        Class::Unique | Class::Ordered => {
            let sequence = take(&mut at)?;
            let fragment = if multipart {
                match core::num::NonZeroU8::new(take(&mut at)?) {
                    None => Fragment::First {
                        count: take(&mut at)?,
                    },
                    Some(index) => Fragment::Following { index },
                }
            } else {
                Fragment::Whole
            };
            match info.class {
                Class::Unique => Delivery::Unique { sequence, fragment },
                Class::Ordered => Delivery::Ordered { sequence, fragment },
                Class::Plain => unreachable!("plain messages handled above"),
            }
        }
    };
    let first = !matches!(
        delivery,
        Delivery::Unique {
            fragment: Fragment::Following { .. },
            ..
        } | Delivery::Ordered {
            fragment: Fragment::Following { .. },
            ..
        }
    );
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
    let message = Descriptor {
        kind: Kind::Application { id, delivery },
        start: at,
        end: at + len,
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
    if let Some(len) = srp_validate::executable::carrier_len(bytes) {
        return Some(len);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuse_after_a_failed_parse_exposes_only_the_new_packet() {
        let mut buffer = MessageBuffer::new();
        let mut bytes = [0xE1; HEADER + MAX_MESSAGES + 1];
        bytes[..HEADER].copy_from_slice(&[255, 0, 1]);
        let full = parse_into(
            Table::Match,
            Direction::ToServer,
            &bytes[..HEADER + MAX_MESSAGES],
            3,
            &mut buffer,
        )
        .unwrap();
        assert_eq!(full.messages().len(), MAX_MESSAGES);
        assert_eq!(
            parse_into(Table::Match, Direction::ToServer, &bytes, 3, &mut buffer).unwrap_err(),
            ParseError::TooManyMessages
        );
        // Failure after one valid application message must expose no result.
        assert_eq!(
            parse_into(
                Table::Match,
                Direction::ToServer,
                &[0, 0, 1, 0xE1, 0xDA, 1],
                3,
                &mut buffer
            )
            .unwrap_err(),
            ParseError::InvalidId(1)
        );
        let parsed = parse_into(
            Table::Match,
            Direction::ToServer,
            &[1, 255, 0, 0xFC],
            0,
            &mut buffer,
        )
        .unwrap();
        assert_eq!(parsed.messages().len(), 1);
        assert_eq!(
            parsed.messages().next(),
            Some(Message::LowLevel {
                id: 0xFC,
                offset: 4
            })
        );
    }

    #[test]
    fn fragments_have_only_the_metadata_the_wire_carries() {
        let mut buffer = MessageBuffer::new();
        for (index, count) in [(0, Some(0)), (0, Some(3)), (1, None), (255, None)] {
            let mut bytes = [0, 0, 0, 0xFF, 0x89, 7, index, 0, 0xAB, 0xCD];
            let data = if let Some(count) = count {
                bytes[7] = count;
                &bytes[..]
            } else {
                &bytes[..9]
            };
            let parsed =
                parse_into(Table::Lobby, Direction::ToClient, data, 0, &mut buffer).unwrap();
            let fragment = match count {
                Some(count) => Fragment::First { count },
                None => Fragment::Following {
                    index: core::num::NonZeroU8::new(index).unwrap(),
                },
            };
            assert_eq!(
                parsed.messages().next(),
                Some(Message::Application {
                    id: 0x89,
                    delivery: Delivery::Ordered {
                        sequence: 7,
                        fragment
                    },
                    payload: &data[if count.is_some() { 8 } else { 7 }..],
                    offset: if count.is_some() { 8 } else { 7 },
                })
            );
        }
    }

    #[test]
    fn arbitrary_mask_sizes_do_not_overflow_the_parser() {
        let mut buffer = MessageBuffer::new();
        for mask in [usize::MAX, usize::MAX - 1, usize::MAX - 16] {
            assert_eq!(
                parse_into(
                    Table::Match,
                    Direction::ToClient,
                    &[0, 0, 0, 0xED, 0],
                    mask,
                    &mut buffer
                )
                .unwrap_err(),
                ParseError::BadLength(0xED)
            );
        }
    }
}

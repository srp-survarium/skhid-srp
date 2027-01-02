//! Allocating compatibility API for the shared datagram codec.
//! The borrowed core parser has caller-owned bounded storage and typed delivery
//! metadata. These original public structs keep existing server callers intact.

use crate::ack::Acks;
use crate::table::{Class, Direction, Table};
pub use net_protocol::wire::{
    HEADER, MAX_DATAGRAM, MAX_MESSAGES, MAX_SNAPSHOT_TOTAL, MULTIPART, ParseError, UPLOAD_CARRIER,
    low_level, prefix_len,
};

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

/// Append the length prefix of a variable payload.
pub fn push_prefix(buffer: &mut Vec<u8>, payload: usize) {
    if payload <= 0xFE {
        buffer.push(payload as u8);
    } else {
        buffer.push(0xFF);
        buffer.extend((payload as u16).to_le_bytes());
    }
}

/// Parse the whole datagram before making any ACK or message visible.
pub fn parse(
    table: Table,
    direction: Direction,
    datagram: &[u8],
    mask_bytes: usize,
) -> Result<Datagram<'_>, ParseError> {
    let mut buffer = net_protocol::wire::MessageBuffer::new();
    let parsed =
        net_protocol::wire::parse_into(table, direction, datagram, mask_bytes, &mut buffer)?;
    Ok(Datagram {
        seq: parsed.seq,
        rseq: parsed.rseq,
        acks: parsed.acks,
        messages: parsed.messages().map(from_shared).collect(),
    })
}

fn from_shared(message: net_protocol::wire::Message<'_>) -> Message<'_> {
    use net_protocol::wire::{Delivery, Fragment, Message as Shared};
    match message {
        Shared::LowLevel { id, offset } => Message {
            id,
            low_level: true,
            class: Class::Plain,
            x: None,
            part: None,
            payload: &[],
            offset,
        },
        Shared::Application {
            id,
            delivery,
            payload,
            offset,
        } => {
            let (class, x, fragment) = match delivery {
                Delivery::Plain => (Class::Plain, None, Fragment::Whole),
                Delivery::Unique { sequence, fragment } => {
                    (Class::Unique, Some(sequence), fragment)
                }
                Delivery::Ordered { sequence, fragment } => {
                    (Class::Ordered, Some(sequence), fragment)
                }
            };
            let part = match fragment {
                Fragment::Whole => None,
                Fragment::First { count } => Some(Part {
                    index: 0,
                    count: Some(count),
                }),
                Fragment::Following { index } => Some(Part {
                    index: index.get(),
                    count: None,
                }),
            };
            Message {
                id,
                low_level: false,
                class,
                x,
                part,
                payload,
                offset,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_match(direction: Direction, datagram: &[u8]) -> Result<Datagram<'_>, ParseError> {
        parse(Table::Match, direction, datagram, 3)
    }

    #[test]
    fn the_first_client_datagram_is_the_connect() {
        // transport.md §7: `00 FF 00 D8 <u32 session> 00`.
        let datagram = [0x00, 0xFF, 0x00, 0xD8, 0x78, 0x56, 0x34, 0x12, 0x00];
        let parsed = parse_match(Direction::ToServer, &datagram).unwrap();
        assert_eq!((parsed.seq, parsed.rseq), (0, 0xFF));
        assert!(!parsed.acks.multi);
        assert_eq!(parsed.acks.bits, 1 << 127);
        assert_eq!(parsed.messages.len(), 1);
        let connect = parsed.messages[0];
        assert_eq!(connect.id, 0xD8);
        assert_eq!(connect.x, None);
        assert_eq!(connect.payload, [0x78, 0x56, 0x34, 0x12, 0x00]);
        assert_eq!(connect.offset, 4);
    }

    #[test]
    fn resource_ack_in_a_multi_datagram_preserves_following_messages_and_tail_acks() {
        let ack = [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 9, 0, 0, 0x80, 1, 0, 0, 0, 2, 0, 1, 0,
        ];
        for before in [false, true] {
            for after in [false, true] {
                let mut bytes = vec![7, 3, 0x81];
                if before {
                    bytes.push(0xe1);
                }
                bytes.push(0xe0);
                bytes.extend(ack);
                if after {
                    bytes.push(0xe1);
                }
                bytes.push(1);
                let parsed = parse_match(Direction::ToServer, &bytes).unwrap();
                assert_eq!(
                    parsed.messages.len(),
                    1 + usize::from(before) + usize::from(after)
                );
                assert_eq!(parsed.messages[usize::from(before)].payload, ack);
            }
        }
        for len in 1..ack.len() {
            let mut bytes = vec![7, 3, 1, 0xe0];
            bytes.extend(&ack[..len]);
            assert!(parse_match(Direction::ToServer, &bytes).is_err());
        }
        // Native client: resource ACK followed by a world-hash report.
        let captured = [
            0x72, 0x84, 0x7f, 0xe0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0x64, 0xbb, 0xf2,
            0xc0, 1, 0, 0, 0, 2, 0, 1, 0, 0xdf, 0x25, 0x16, 0x14, 0xe1, 0x15,
        ];
        let parsed = parse_match(Direction::ToServer, &captured).unwrap();
        assert_eq!(parsed.messages.len(), 2);
        assert_eq!(parsed.messages[0].payload, &captured[4..24]);
        assert_eq!(parsed.messages[1].id, 0xdf);
        assert_eq!(parsed.messages[1].payload, &captured[25..]);
    }
    #[test]
    fn a_client_report_in_a_multi_datagram_preserves_the_messages_around_it() {
        use srp_validate::memory::{Arena, Moment, Name, Process, Report as Memory, Usage};
        let mut memory = Memory::new(
            Moment::Loaded,
            Process {
                free: 9,
                largest_free: 3,
                video_budget: 1,
            },
        );
        for n in 0..12 {
            memory.add(Arena {
                name: Name::of_c(b"render"),
                size: n,
                usage: Usage::Heap {
                    used: n,
                    largest_free: 1,
                },
            });
        }
        let report = srp_validate::report::Report::Memory(memory);
        for part in 0..report.parts() {
            let (carrier, len) = report.part(0x8000_0001, part).unwrap();
            let carrier = &carrier[..len];
            for before in [false, true] {
                for after in [false, true] {
                    let mut bytes = vec![7, 3, 0x81];
                    if before {
                        bytes.push(0xe1);
                    }
                    bytes.push(0xe0);
                    bytes.extend(carrier);
                    if after {
                        bytes.push(0xe1);
                    }
                    bytes.push(1);
                    let parsed = parse_match(Direction::ToServer, &bytes).unwrap();
                    assert_eq!(
                        parsed.messages.len(),
                        1 + usize::from(before) + usize::from(after)
                    );
                    let message = parsed.messages[usize::from(before)];
                    assert_eq!((message.id, message.payload), (0xe0, carrier));
                    assert!(srp_validate::report::Carrier::parse(message.payload).is_some());
                }
            }
            // alone in its datagram, the whole rest is the carrier
            let mut single = vec![7, 3, 0, 0xe0];
            single.extend(carrier);
            let parsed = parse_match(Direction::ToServer, &single).unwrap();
            assert_eq!(parsed.messages[0].payload, carrier);
            // cut short, with or without a message after it: refused, never a
            // leave (a message's byte that makes up the length is the carrier's)
            for cut in 1..len {
                for tail in [&[][..], &[0xe1][..]]
                    .into_iter()
                    .filter(|tail| cut + tail.len() < len)
                {
                    let mut bytes = vec![7, 3, 0x81, 0xe0];
                    bytes.extend(&carrier[..cut]);
                    bytes.extend(tail);
                    bytes.push(1);
                    assert!(
                        parse_match(Direction::ToServer, &bytes).is_err(),
                        "cut {cut}"
                    );
                }
            }
        }
    }

    #[test]
    fn world_receipt_in_a_multi_datagram_preserves_following_messages_and_tail_acks() {
        let ack = [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 1, 0, 9, 0, 0, 0x80, 1, 0, 0, 0, 2, 0, 1, 0,
        ];
        for before in [false, true] {
            for after in [false, true] {
                let mut bytes = vec![7, 3, 0x81];
                if before {
                    bytes.push(0xe1);
                }
                bytes.push(0xe0);
                bytes.extend(ack);
                if after {
                    bytes.push(0xe1);
                }
                bytes.push(1);
                let parsed = parse_match(Direction::ToServer, &bytes).unwrap();
                assert_eq!(
                    parsed.messages.len(),
                    1 + usize::from(before) + usize::from(after)
                );
                assert_eq!(parsed.messages[usize::from(before)].payload, ack);
            }
        }
        for len in 1..ack.len() {
            let mut bytes = vec![7, 3, 1, 0xe0];
            bytes.extend(&ack[..len]);
            assert!(parse_match(Direction::ToServer, &bytes).is_err());
        }
        // Native client: resource ACK followed by a world-hash report.
        let captured = [
            0x72, 0x84, 0x7f, 0xe0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0x64, 0xbb, 0xf2,
            0xc0, 1, 0, 0, 0, 2, 0, 1, 0, 0xdf, 0x25, 0x16, 0x14, 0xe1, 0x15,
        ];
        let parsed = parse_match(Direction::ToServer, &captured).unwrap();
        assert_eq!(parsed.messages.len(), 2);
        assert_eq!(parsed.messages[0].payload, &captured[4..24]);
        assert_eq!(parsed.messages[1].id, 0xdf);
        assert_eq!(parsed.messages[1].payload, &captured[25..]);
    }

    #[test]
    fn a_leave_with_a_payload_is_a_snapshot_chunk_alone_in_its_datagram() {
        // client_patch.md §3.4: `seq rseq ack0 E0 <payload> [tail acks]`.
        let mut datagram = vec![7, 3, 0x80, 0xE0];
        datagram.extend([0x32, 0, 0, 0, 0, 0, 2, 0, 0xAA, 0xBB]);
        datagram.push(0x00); // one tail ack byte
        let parsed = parse_match(Direction::ToServer, &datagram).unwrap();
        assert_eq!(parsed.messages.len(), 1);
        assert_eq!(parsed.messages[0].id, 0xE0);
        assert_eq!(
            parsed.messages[0].payload,
            [0x32, 0, 0, 0, 0, 0, 2, 0, 0xAA, 0xBB]
        );
        // Joined with the ready message (0xDA) and a keep-alive in a multi
        // datagram: the chunk's header gives its length.
        let mut datagram = vec![7, 3, 0x01, 0xE0];
        datagram.extend([0x32, 0, 0, 0, 0, 0, 2, 0, 0xAA, 0xBB]);
        datagram.extend([0xDA, 0xE1]);
        let parsed = parse_match(Direction::ToServer, &datagram).unwrap();
        let ids: Vec<u8> = parsed.messages.iter().map(|message| message.id).collect();
        assert_eq!(ids, [0xE0, 0xDA, 0xE1]);
        assert_eq!(
            parsed.messages[0].payload,
            [0x32, 0, 0, 0, 0, 0, 2, 0, 0xAA, 0xBB]
        );
        // Behind another message too; a last chunk cut short is no chunk
        // (and then no datagram: 0xAA is no id).
        let mut datagram = vec![7, 3, 0x01, 0xDA, 0xE0];
        datagram.extend([0x32, 0, 0, 0, 0, 0, 2, 0, 0xAA, 0xBB]);
        let parsed = parse_match(Direction::ToServer, &datagram).unwrap();
        assert_eq!(parsed.messages[1].payload.len(), 10);
        datagram.pop();
        assert!(parse_match(Direction::ToServer, &datagram).is_err());
        // The real leave is empty, single or in a multi datagram.
        let parsed = parse_match(Direction::ToServer, &[8, 3, 0x00, 0xE0]).unwrap();
        assert!(parsed.messages[0].payload.is_empty());
        let parsed = parse_match(Direction::ToServer, &[9, 3, 0x01, 0xE0, 0xE1]).unwrap();
        assert_eq!(parsed.messages.len(), 2);
        assert!(parsed.messages[0].payload.is_empty());
        // No other fixed id may carry more than its length, and the server
        // never sends such a thing.
        assert!(parse_match(Direction::ToServer, &[9, 3, 0x00, 0xDA, 1]).is_err());
        assert!(parse_match(Direction::ToClient, &[9, 3, 0x00, 0xE0, 1]).is_err());
    }

    #[test]
    fn a_joined_chunk_of_the_largest_world_has_its_length() {
        // The 128th chunk of a 0xF000-byte world: offset 0xEE20, 480 bytes,
        // joined with the ready message; one byte more in the total is none.
        let chunk = |total: u16| {
            let mut datagram = vec![7, 3, 0x01, 0xE0, 0x32, 0, 0, 0];
            datagram.extend(0xEE20u16.to_le_bytes());
            datagram.extend(total.to_le_bytes());
            datagram.extend([0xAB; 480]);
            datagram.push(0xDA);
            datagram
        };
        let largest = chunk(MAX_SNAPSHOT_TOTAL as u16);
        let parsed = parse_match(Direction::ToServer, &largest).unwrap();
        assert_eq!(parsed.messages.len(), 2);
        assert_eq!(parsed.messages[0].payload.len(), 8 + 480);
        assert!(parse_match(Direction::ToServer, &chunk(MAX_SNAPSHOT_TOTAL as u16 + 1)).is_err());
    }

    #[test]
    fn the_lobby_sign_in_is_the_first_message() {
        // `2E <x> <u32 session> <bool>` in a single datagram.
        let datagram = [0x00, 0xFF, 0x00, 0x2E, 0x00, 0x44, 0x33, 0x22, 0x11, 0x01];
        let parsed = parse(Table::Lobby, Direction::ToServer, &datagram, 0).unwrap();
        let sign_in = parsed.messages[0];
        assert_eq!(sign_in.id, 0x2E);
        assert_eq!(sign_in.class, Class::Unique);
        assert_eq!(sign_in.x, Some(0));
        assert_eq!(sign_in.payload, [0x44, 0x33, 0x22, 0x11, 0x01]);
    }

    #[test]
    fn fixed_ids_in_a_multi_datagram_have_no_length_bytes() {
        // DC (9 B) + DF (5 B) + E1 (0 B) + FC, multi (ack0 bit 0).
        let mut datagram = vec![3, 2, 0x01, 0xDC];
        datagram.extend(1..=9);
        datagram.push(0xDF);
        datagram.extend([5, 4, 3, 2, 1]);
        datagram.extend([0xE1, 0xFC]);
        let parsed = parse_match(Direction::ToServer, &datagram).unwrap();
        let ids: Vec<u8> = parsed.messages.iter().map(|message| message.id).collect();
        assert_eq!(ids, [0xDC, 0xDF, 0xE1, 0xFC]);
        assert_eq!(parsed.messages[0].payload.len(), 9);
        assert_eq!(parsed.messages[1].payload, [5, 4, 3, 2, 1]);
        assert!(parsed.messages[2].payload.is_empty());
        assert!(parsed.messages[3].low_level);
    }

    #[test]
    fn variable_ids_in_a_multi_datagram_have_a_payload_length() {
        // Lobby: 2F x=1 (3 B) and 30 x=2 (300 B, `FF u16`), one tail byte.
        let mut datagram = vec![
            7, 6, 0x80, 0x2F, 1, 3, 0xA, 0xB, 0xC, 0x30, 2, 0xFF, 0x2C, 0x01,
        ];
        datagram.extend([0x55; 300]);
        datagram.push(0x01);
        let parsed = parse(Table::Lobby, Direction::ToServer, &datagram, 0).unwrap();
        assert_eq!(parsed.acks.tail, 1);
        assert_eq!(parsed.messages.len(), 2);
        assert_eq!(parsed.messages[0].payload, [0xA, 0xB, 0xC]);
        assert_eq!(parsed.messages[1].x, Some(2));
        assert_eq!(parsed.messages[1].payload, [0x55; 300]);
    }

    #[test]
    fn what_the_client_drops_is_an_error() {
        use ParseError::*;
        let to_client = |datagram: &[u8]| parse_match(Direction::ToClient, datagram).unwrap_err();
        assert_eq!(to_client(&[0, 0]), Header);
        assert_eq!(to_client(&[0, 0, 0]), EmptyMessageArea);
        assert_eq!(to_client(&[0, 0, 0x80, 0x00]), EmptyMessageArea);
        assert_eq!(to_client(&[0, 0, 0, 0xE2]), InvalidId(0xE2));
        assert_eq!(to_client(&[0, 0, 0, 0xD8, 0, 0, 0, 0, 0]), InvalidId(0xD8));
        assert_eq!(
            to_client(&[0, 0, 0, 0xE3, 1, 2, 3]),
            FixedMismatch {
                id: 0xE3,
                expected: 4,
                got: 3
            }
        );
        assert_eq!(
            to_client(&[0, 0, 0, 0xE3, 1, 2, 3, 4, 5]),
            FixedMismatch {
                id: 0xE3,
                expected: 4,
                got: 5
            }
        );
        assert_eq!(to_client(&[0, 0, 0, 0xFC, 0]), LowLevelNotLast);
        assert_eq!(to_client(&[0, 0, 1, 0xFC, 0xE9, 1, 2]), LowLevelNotLast);
        assert_eq!(to_client(&[0, 0, 1, 0xE9, 1]), Truncated);
        // E4 needs a byte, E8 more than two.
        assert_eq!(to_client(&[0, 0, 0, 0xE4, 0]), BadLength(0xE4));
        assert_eq!(to_client(&[0, 0, 0, 0xE8, 0, 1, 2]), BadLength(0xE8));
        assert!(parse_match(Direction::ToClient, &[0, 0, 0, 0xE8, 0, 1, 2, 3]).is_ok());
        // `FF u16` for a length that fits a byte.
        let mut short = vec![0, 0, 1, 0xF6, 0, 0xFF, 0x05, 0x00];
        short.extend([0; 5]);
        assert_eq!(to_client(&short), LongPrefixForShort);
        // The lobby's null entries.
        let lobby =
            |datagram: &[u8]| parse(Table::Lobby, Direction::ToClient, datagram, 0).unwrap_err();
        assert_eq!(lobby(&[0, 0, 0, 0xA7, 0]), NullId(0xA7));
        assert_eq!(lobby(&[0, 0, 0, 0x86, 0]), NullId(0x86));
        assert_eq!(lobby(&[0, 0, 0, 0x7F, 0]), InvalidId(0x7F));
        assert_eq!(lobby(&[0, 0, 0, 0xFF, 0x9F, 0, 1, 2]), PlainMultipart(0x9F));
        // 253 messages.
        let mut many = vec![0, 0, 1];
        many.extend([0xE1; 253]);
        assert_eq!(
            parse_match(Direction::ToServer, &many).unwrap_err(),
            TooManyMessages
        );
        many.pop();
        assert_eq!(
            parse_match(Direction::ToServer, &many)
                .unwrap()
                .messages
                .len(),
            252
        );
    }

    #[test]
    fn parts_carry_their_index_and_part_0_the_count() {
        let first = [0, 0, 0, 0xFF, 0x89, 4, 0, 3, 0xAA, 0xBB];
        let parsed = parse(Table::Lobby, Direction::ToClient, &first, 0).unwrap();
        let part = parsed.messages[0];
        assert_eq!(
            (part.id, part.class, part.x),
            (0x89, Class::Ordered, Some(4))
        );
        assert_eq!(
            part.part,
            Some(Part {
                index: 0,
                count: Some(3)
            })
        );
        assert_eq!(part.payload, [0xAA, 0xBB]);
        // A later part in a multi datagram has a length prefix.
        let later = [0, 0, 1, 0xFF, 0x89, 4, 2, 2, 0xCC, 0xDD, 0x9F, 1, 0x05];
        let parsed = parse(Table::Lobby, Direction::ToClient, &later, 0).unwrap();
        assert_eq!(
            parsed.messages[0].part,
            Some(Part {
                index: 2,
                count: None
            })
        );
        assert_eq!(parsed.messages[0].payload, [0xCC, 0xDD]);
        assert_eq!(parsed.messages[1].id, 0x9F);
        assert_eq!(parsed.messages[1].x, None);
        assert_eq!(parsed.messages[1].payload, [0x05]);
    }
}

#[cfg(test)]
mod executable_tests {
    use super::*;
    #[test]
    fn executable_data_preserves_adjacent_messages_and_reply_framing() {
        use srp_validate::executable::{Answer, Carrier, Identity, Reply, Upload, CHUNK};
        let identity = Identity::new(4096, [5; 32]).unwrap();
        for upload in [Upload::Offer(identity), Upload::Data { sha256: identity.sha256, offset: 400, bytes: &[0x55; CHUNK] }] {
            let (bytes, len) = Carrier { match_id: 7, upload }.encode().unwrap();
            let mut datagram = vec![7, 3, 0x81, 0xe1, 0xe0];
            datagram.extend_from_slice(&bytes[..len]); datagram.extend([0xe1, 1]);
            let parsed = parse(Table::Match, Direction::ToServer, &datagram, 3).unwrap();
            assert_eq!(parsed.messages.len(), 3);
            assert_eq!(Carrier::parse(parsed.messages[1].payload).unwrap().upload, upload);
        }
        let reply = Reply { match_id: 7, sha256: identity.sha256, answer: Answer::Need(0) };
        // E4's unique id precedes its payload, just as for ordinary options.
        let mut datagram = vec![7, 3, 0, 0xe4, 1]; datagram.extend(reply.encode());
        let parsed = parse(Table::Match, Direction::ToClient, &datagram, 3).unwrap();
        assert_eq!(Reply::parse(parsed.messages[0].payload), Some(reply));
    }
}

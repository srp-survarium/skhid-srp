//! Temporary T3 equivalence gate against the saved pre-extraction codec.
//! Keep the independent native-client model in src/tests after retiring this
//! snapshot at T7. The snapshots are test inputs, never production dependencies.

#[path = "protocol_baseline/ack.rs"]
pub mod baseline_ack;
#[path = "protocol_baseline/wire.rs"]
pub mod baseline_wire;

use udp_transport::table::{Class, Direction, Length, Lookup, Table};
use udp_transport::{ack, wire};

fn compare(table: Table, direction: Direction, bytes: &[u8], mask: usize) {
    // These public compatibility structs and error variants have identical
    // Debug representations. Compare every field, including offsets, errors
    // and ACK count, not just success or delivered payloads.
    let old = baseline_wire::parse(table, direction, bytes, mask);
    let new = wire::parse(table, direction, bytes, mask);
    assert_eq!(
        format!("{new:?}"),
        format!("{old:?}"),
        "{table:?} {direction:?} mask={mask} bytes={bytes:02x?}"
    );
}

fn contexts() -> impl Iterator<Item = (Table, Direction)> {
    [Table::Match, Table::Lobby].into_iter().flat_map(|table| {
        [Direction::ToClient, Direction::ToServer]
            .into_iter()
            .map(move |dir| (table, dir))
    })
}

#[test]
fn ack_bytes_and_decoding_match_before_extraction() {
    for bit in 0..128 {
        for bits in [1u128 << bit, !(1u128 << bit)] {
            for n in 0..=ack::MAX_TAIL {
                for multi in [false, true] {
                    let old = baseline_ack::encode(bits, n, multi);
                    let new = ack::encode(bits, n, multi);
                    assert_eq!(new, old);
                    let mut packet = vec![255, 0, new.0, 0xFC];
                    packet.extend(new.1);
                    assert_eq!(
                        format!("{:?}", ack::decode(&packet)),
                        format!("{:?}", baseline_ack::decode(&packet))
                    );
                }
            }
        }
    }
    for byte in 0..=255 {
        for len in 0..=40 {
            let packet = vec![byte; len];
            assert_eq!(
                format!("{:?}", ack::decode(&packet)),
                format!("{:?}", baseline_ack::decode(&packet))
            );
        }
    }
}

#[test]
fn every_representable_length_prefix_matches() {
    for len in 0..=u16::MAX {
        let mut old = Vec::new();
        baseline_wire::push_prefix(&mut old, usize::from(len));
        let prefix = net_protocol::wire::encode_prefix(len);
        assert_eq!(prefix.as_bytes(), old);
        assert_eq!(prefix.as_bytes().len(), wire::prefix_len(usize::from(len)));
    }
}

#[test]
fn every_id_and_fragment_shape_matches() {
    for (table, direction) in contexts() {
        for id in 0..=255 {
            for multi in [false, true] {
                for part in [None, Some(0), Some(1), Some(255)] {
                    for len in [0, 1, 2, 3, 4, 8, 16, 254, 255, 508] {
                        let mut bytes = vec![255, 0, u8::from(multi)];
                        if part.is_some() {
                            bytes.push(0xFF);
                        }
                        bytes.push(id);
                        if let Lookup::Info(info) = table.lookup(direction, id) {
                            if info.class != Class::Plain {
                                bytes.push(255);
                            }
                            if let Some(index) = part {
                                bytes.push(index);
                                if index == 0 {
                                    bytes.push(3);
                                }
                            }
                            if multi && matches!(info.length, Length::Variable { .. }) {
                                baseline_wire::push_prefix(&mut bytes, len);
                            }
                        }
                        bytes.extend(std::iter::repeat_n(0xA5, len));
                        compare(table, direction, &bytes, 3);
                    }
                }
            }
        }
    }
}

#[test]
fn malformed_and_mutated_datagrams_match() {
    // Fixed seed keeps any differential reproducible without a fuzzing runtime.
    let mut random = 0x69d0_26a5u32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random
    };
    for (table, direction) in contexts() {
        for case in 0..16_384 {
            let len = next() as usize % 600;
            let mut bytes: Vec<u8> = (0..len).map(|_| next() as u8).collect();
            if len > 2 && case % 2 == 0 {
                bytes[2] &= 1;
            }
            let mask = [0, 1, 3, 32][case % 4];
            compare(table, direction, &bytes, mask);
        }
    }
    // Reach deeper than random invalid IDs: mutate/truncate known valid shapes
    // with joins, multipart, player masks, both patched E0 extensions and tails.
    let seeds: &[&[u8]] = &[
        &[0, 255, 0, 0xD8, 0x78, 0x56, 0x34, 0x12, 0],
        &[
            7, 3, 1, 0xE0, 50, 0, 0, 0, 0, 0, 2, 0, 0xAA, 0xBB, 0xDA, 0xE1,
        ],
        &[0, 0, 1, 0xFF, 0x89, 4, 2, 2, 0xCC, 0xDD, 0x9F, 1, 5],
        &[0, 0, 0, 0xFF, 0x89, 4, 0, 3, 0xAA, 0xBB],
        &[
            0, 0, 0, 0xED, 3, 3, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 1, 2, 3, 4, 5, 6, 7, 8,
        ],
        &[
            0, 0, 0x80, 0xE0, 255, 255, 255, 255, 255, 255, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0,
            0, 0xDA, 0xE1, 1,
        ],
    ];
    for (table, direction) in contexts() {
        for seed in seeds {
            for end in 0..=seed.len() {
                compare(table, direction, &seed[..end], 3);
            }
            for at in 0..seed.len() {
                for byte in 0..=255 {
                    let mut bytes = seed.to_vec();
                    bytes[at] = byte;
                    compare(table, direction, &bytes, 3);
                }
            }
        }
    }
}

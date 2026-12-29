use std::format;
use std::vec;
use std::vec::Vec;

use super::animation::{Bits, CLIP_ID_BITS, finite_floats};
use super::*;

/// A body of `blocks` (a slot and its state, not animated) and `sections`.
fn body(blocks: &[(u8, &[u8])], sections: [&[u8]; 6]) -> Vec<u8> {
    let mask = blocks.iter().fold(0u32, |mask, (slot, _)| mask | 1 << slot);
    let mut body = mask.to_le_bytes().to_vec();
    for (_, state) in blocks {
        body.extend(u16::try_from(state.len()).unwrap().to_le_bytes());
        body.extend_from_slice(state);
        body.push(0);
    }
    for section in sections {
        body.extend(u16::try_from(section.len()).unwrap().to_le_bytes());
        body.extend_from_slice(section);
    }
    body
}

const STATE: &[u8] = &[0xAB; 33];

/// What a tree of no node names.
const NO_NODE: Tree = Tree { highest_clip: None };

fn world() -> Vec<u8> {
    body(
        &[(0, STATE), (1, STATE)],
        [&[1; 7], &[2; 9], &[3; 3], &[], &[5; 11], &[6; 2]],
    )
}

#[test]
fn a_world_reads_into_its_slots_and_sections() {
    let world = world();
    let frame = Frame::parse(&world, Places::of(2)).unwrap();
    assert_eq!(frame.slots().mask(), 0b11);
    assert_eq!(
        frame.slots().iter().map(Slot::index).collect::<Vec<_>>(),
        [0, 1]
    );
    let rules = frame.section(Section::Rules);
    assert_eq!(rules.bytes, &[5; 11]);
    assert_eq!(
        frame.states().map(|(slot, state)| (slot.index(), state)).collect::<Vec<_>>(),
        [(0, STATE), (1, STATE)]
    );
    assert_eq!(&world[rules.at..rules.at + 11], rules.bytes);
    assert!(frame.section(Section::Physics).bytes.is_empty());
    // The game's state has the world's time first.
    let mut state = 4500u32.to_le_bytes().to_vec();
    state.extend(&world);
    assert_eq!(Frame::parse_state(&state, Places::ALL), Ok(frame));
    assert_eq!(
        Frame::parse_state(&[1, 2, 3], Places::ALL),
        Err(Refusal::NoTime)
    );
    // Without the time it does not read: the mask would be the time.
    assert!(Frame::parse_state(&world, Places::ALL).is_err());
}

#[test]
fn a_state_at_its_cap_and_sections_past_the_old_inline_buffers_go() {
    let state = vec![0; PLAYER_STATE_CAP];
    // Each section over the inline buffer the original game had for it
    // (0x2400, 0xC00, 0x2000, 0x4000, 0x800, 0xC00): patch 98 grows them.
    let sections = [0x2401, 0xC01, 0x2001, 0x4001, 0x801, 0xC01].map(|len| vec![0; len]);
    let full = body(&[(19, &state)], sections.each_ref().map(Vec::as_slice));
    assert!(full.len() < MAX_BODY);
    assert!(Frame::parse(&full, Places::ALL).is_ok());
}

#[test]
fn a_body_over_the_world_buffer_is_refused() {
    // 300 bullets in flight and twenty players fit; the bullets alone at
    // the world buffer do not.
    let state = vec![0; 0x3A8];
    let blocks: Vec<(u8, &[u8])> = (0..20).map(|slot| (slot, &state[..])).collect();
    let bullets = vec![0; 300 * 69];
    let world = body(&blocks, [&bullets, &[], &[], &[], &[], &[]]);
    assert!(Frame::parse(&world, Places::ALL).is_ok());
    let fill = |len: usize| body(&[], [&vec![0; len], &[], &[], &[], &[], &[]]);
    // mask 4, six u16 lengths 12.
    let at = fill(MAX_BODY - 16);
    assert_eq!(at.len(), MAX_BODY);
    assert!(Frame::parse(&at, Places::ALL).is_ok());
    assert_eq!(
        Frame::parse(&fill(MAX_BODY - 15), Places::ALL),
        Err(Refusal::OverBuffer { len: MAX_BODY + 1 })
    );
}

#[test]
fn a_state_over_its_buffer_is_refused() {
    let state = vec![0; PLAYER_STATE_CAP + 1];
    let world = body(&[(0, STATE), (3, &state)], [&[]; 6]);
    assert_eq!(
        Frame::parse(&world, Places::ALL),
        Err(Refusal::StateOverCap {
            slot: Slot(3),
            at: 4 + 2 + 33 + 1 + 2,
            len: PLAYER_STATE_CAP + 1
        })
    );
}

#[test]
fn a_slot_past_the_places_is_refused() {
    let world = body(&[(0, STATE), (2, STATE)], [&[]; 6]);
    assert!(Frame::parse(&world, Places::of(3)).is_ok());
    assert_eq!(
        Frame::parse(&world, Places::of(2)),
        Err(Refusal::SlotPastPlaces {
            bit: 2,
            places: Places(2)
        })
    );
    // Past the 20 slots of any game; a roster over 20 is 20.
    let mut high = world.clone();
    high[..4].copy_from_slice(&(1u32 << 31 | 1).to_le_bytes());
    assert_eq!(
        Frame::parse(&high, Places::of(64)),
        Err(Refusal::SlotPastPlaces {
            bit: 31,
            places: Places::ALL
        })
    );
}

#[test]
fn a_body_that_does_not_walk_to_its_end_is_refused() {
    let world = world();
    // A mask naming a block that is not there: a section's length read as
    // a state's.
    let mut torn = world.clone();
    torn[..4].copy_from_slice(&0b111u32.to_le_bytes());
    assert!(Frame::parse(&torn, Places::ALL).is_err());
    // Cut anywhere.
    for len in 0..world.len() {
        assert!(
            matches!(
                Frame::parse(&world[..len], Places::ALL),
                Err(Refusal::Short { .. })
            ),
            "cut at {len}"
        );
    }
    let mut longer = world.clone();
    longer.extend([0, 0, 0]);
    assert_eq!(
        Frame::parse(&longer, Places::ALL),
        Err(Refusal::Trailing {
            at: world.len(),
            len: 3
        })
    );
    assert_eq!(
        Frame::parse(&[0xEE; 777], Places::ALL).map(|_| ()),
        Err(Refusal::SlotPastPlaces {
            bit: 21,
            places: Places::ALL
        })
    );
}

#[test]
fn an_animated_block_ends_where_its_bits_do() {
    // T = 0 (no tree), no times, floats: not indexed, one: 16 + 10 + 1 +
    // 10 + 32 = 69 bits, 9 bytes.
    let mut animation = [0u8; 9];
    // bits 27..36: the floats' count, 1 (bit 36 set).
    animation[36 / 8] |= 0x80 >> (36 % 8);
    assert_eq!(animation_len(&animation), Some(9));
    assert_eq!(animation_len(&animation[..8]), None);
    let mut world = 1u32.to_le_bytes().to_vec();
    world.extend(33u16.to_le_bytes());
    world.extend(STATE);
    world.push(1);
    world.extend(animation);
    world.extend([0; 12]);
    // The length walk ends the block here, but a set animation flag means a
    // real tree: `T` = 0 cannot be one, so the content validator refuses it.
    assert_eq!(
        Frame::parse(&world, Places::of(1)),
        Err(Refusal::Animation {
            slot: Slot(0),
            at: 40,
            fault: AnimFault::TreeLength,
        })
    );
}

/// Writes bits most significant first, like the animation encoder, to test
/// [`animation_validate`] against hand-built streams.
struct BitW {
    bytes: Vec<u8>,
    at: usize,
}

impl BitW {
    fn new() -> Self {
        BitW { bytes: Vec::new(), at: 0 }
    }

    fn put(&mut self, value: u32, bits: usize) -> &mut Self {
        for i in (0..bits).rev() {
            if self.at.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let bit = (value.wrapping_shr(i as u32) & 1) as u8;
            let shift = (7 ^ (self.at % 8)) as u32;
            *self.bytes.last_mut().unwrap() |= bit.wrapping_shl(shift);
            self.at = self.at.wrapping_add(1);
        }
        self
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// The header of a tree with `nodes` nodes and `channels_mask` set channel
/// bits, behind a `tree`-bit length.
fn tree_header(w: &mut BitW, tree: u32, nodes: u32, channels_mask: u32) {
    w.put(tree, 16).put(nodes, 6).put(0, 1).put(channels_mask, 4);
}

#[test]
fn animation_validate_accepts_a_minimal_tree() {
    // No nodes (the 11-bit header is the whole tree), one time (the native's
    // unconditional duration pop at 0x3A9A64 reads it off the times buffer),
    // and the 12 floats the matrix init always pops, written plainly.
    let mut w = BitW::new();
    tree_header(&mut w, 11, 0, 0);
    w.put(1, 10).put(0, 1).put(0, 32); // times: count 1, the duration time
    w.put(0, 1).put(12, 10); // floats: not indexed, 12 of them
    for _ in 0..12 {
        w.put(0, 32);
    }
    assert_eq!(animation_validate(w.bytes()), Ok(NO_NODE));
}

#[test]
fn animation_validate_counts_the_native_duration_time_pop() {
    // The native decode unconditionally pops one "duration" time (0x3A9A64)
    // before any node pass. The same minimal tree with an empty times table is
    // read one entry below the buffer by the native client, so the seal must
    // refuse it even though nothing in the tree itself pops a time.
    let mut w = BitW::new();
    tree_header(&mut w, 11, 0, 0);
    w.put(0, 10); // times: count 0 -- no duration time for the native to pop
    w.put(0, 1).put(12, 10); // floats: not indexed, 12 of them
    for _ in 0..12 {
        w.put(0, 32);
    }
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::TableUnderrun));
}

#[test]
fn animation_validate_rejects_a_non_finite_float() {
    // The twelve matrix floats, but one is +infinity (exponent all ones).
    let mut w = BitW::new();
    tree_header(&mut w, 11, 0, 0);
    w.put(1, 10).put(0, 1).put(0, 32); // times: count 1, the duration time
    w.put(0, 1).put(12, 10); // floats: not indexed, 12
    for i in 0..12 {
        w.put(if i == 5 { 0x7F80_0000 } else { 0 }, 32);
    }
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::FloatNotNumber));
}

#[test]
fn float_check_reads_the_whole_value_at_each_bit_alignment() {
    for start in 0..8 {
        for value in [0u32, 0xff7f_ffff, 0x7f80_0000, 0xffc0_0000] {
            let mut w = BitW::new();
            w.put(0, start).put(value, 32);
            let bytes = w.bytes();
            let mut b = Bits { bytes, at: start };
            let expected = if f32::from_bits(value).is_finite() {
                Ok(())
            } else {
                Err(AnimFault::FloatNotNumber)
            };
            assert_eq!(finite_floats(&mut b, 1), expected);
            assert_eq!(b.at, start + 32);
            let mut missing_next = Bits { bytes, at: start };
            assert_eq!(finite_floats(&mut missing_next, 2), expected.and(Err(AnimFault::Short)));
            let mut short = Bits { bytes: &bytes[..bytes.len() - 1], at: start };
            assert_eq!(finite_floats(&mut short, 1), Err(AnimFault::Short));
        }
    }
}

#[test]
fn float_scan_checks_each_lane_and_stops_before_the_next_field() {
    for start in 0..8 {
        for invalid_at in 0..=17 {
            let mut w = BitW::new();
            w.put(0, start);
            for i in 0..18 {
                w.put(if i == invalid_at { f32::NAN.to_bits() } else { 0xff7f_ffff }, 32);
            }
            let mut b = Bits { bytes: w.bytes(), at: start };
            assert_eq!(finite_floats(&mut b, 0), Ok(()));
            assert_eq!(b.at, start);
            let expected = if invalid_at < 17 { Err(AnimFault::FloatNotNumber) } else { Ok(()) };
            assert_eq!(finite_floats(&mut b, 17), expected);
            assert_eq!(b.at, start + 17 * 32);
        }
    }
}

#[test]
fn animation_validate_rejects_a_wrong_tree_length() {
    // The same 11-bit tree, but `T` claims 10: the structure outruns it.
    let mut w = BitW::new();
    tree_header(&mut w, 10, 0, 0);
    w.put(1, 10).put(0, 1).put(0, 32);
    w.put(0, 1).put(12, 10);
    for _ in 0..12 {
        w.put(0, 32);
    }
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::TreeLength));
}

#[test]
fn animation_validate_rejects_a_table_under_run() {
    // No floats, but the matrix init pops 12 (the duration time is there, so
    // only the floats run short).
    let mut w = BitW::new();
    tree_header(&mut w, 11, 0, 0);
    w.put(1, 10).put(0, 1).put(0, 32); // times: count 1, the duration time
    w.put(0, 1).put(0, 10); // floats: not indexed, count 0
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::TableUnderrun));
}

/// The minimal tree's 12 floats as a table of two unique ones, the last
/// float's index `last` (in width(2) = 2 bits).
fn indexed_floats(last: u32) -> Vec<u8> {
    let mut w = BitW::new();
    tree_header(&mut w, 11, 0, 0);
    w.put(1, 10).put(0, 1).put(0, 32); // times: count 1, the duration time
    w.put(1, 1).put(12, 10); // floats: indexed, count 12
    w.put(2, 4); // unique = 2, in width(12) = 4 bits
    w.put(0, 32).put(0x3F80_0000, 32); // the two table floats
    for _ in 0..11 {
        w.put(1, 2);
    }
    w.put(last, 2);
    w.bytes().to_vec()
}

#[test]
fn animation_validate_bounds_a_floats_index_below_the_unique_count() {
    assert_eq!(animation_validate(&indexed_floats(0)), Ok(NO_NODE));
    assert_eq!(animation_validate(&indexed_floats(1)), Ok(NO_NODE));
    // The unique count: the index `save_floats` (0x397040) wrote for a NaN,
    // which its `find` never matches (rec026g_20261106-211841_03439962, a
    // revision-50 game); a game with exe patch 117 has no NaN to save.
    assert_eq!(
        animation_validate(&indexed_floats(2)),
        Err(AnimFault::FloatsIndex)
    );
    assert_eq!(
        animation_validate(&indexed_floats(3)),
        Err(AnimFault::FloatsIndex)
    );
}

#[test]
fn animation_validate_refuses_a_nan_entry_named_or_not() {
    // A revision-50 game's stream for a NaN value: the entry kept, no index
    // naming it, the value's index the count (place 12 of
    // rec026g_20261106-211841_03439962); and a crafted one naming it.
    let stream = |named: bool| {
        let mut w = BitW::new();
        tree_header(&mut w, 11, 0, 0);
        w.put(0, 10); // times: count 0
        w.put(1, 1).put(12, 10); // floats: indexed, count 12
        w.put(2, 4); // unique = 2
        w.put(0x3F80_0000, 32).put(0xFFC0_0000, 32); // 1.0 and a NaN
        for _ in 0..11 {
            w.put(0, 2);
        }
        w.put(if named { 1 } else { 2 }, 2);
        w.bytes().to_vec()
    };
    for named in [false, true] {
        assert_eq!(
            animation_validate(&stream(named)),
            Err(AnimFault::FloatNotNumber)
        );
    }
}

#[test]
fn animation_validate_rejects_a_times_index_at_the_unique_count() {
    // A time is a u32, always found by the encoder's search: an index at the
    // count is no stream the game writes.
    let mut w = BitW::new();
    tree_header(&mut w, 11, 0, 0);
    w.put(2, 10); // times: count 2
    w.put(1, 1).put(0, 32); // indexed, base 0
    w.put(0, 5); // each delta 0 bits
    w.put(1, 2); // unique = 1, in width(2) = 2 bits
    w.put(0, 1).put(1, 1); // indexes in width(1) = 1 bit: 0, then 1
    w.put(0, 1).put(12, 10); // floats: not indexed, 12 of them
    for _ in 0..12 {
        w.put(0, 32);
    }
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::TimesIndex));
}

#[test]
fn animation_validate_rejects_a_channel_index() {
    // A node that picks a channel from an empty channel set.
    let mut w = BitW::new();
    tree_header(&mut w, 0, 1, 0); // 1 node, 0 channels
    // Base tracks (0x3A8C10): four bits, a zero time track, a flag track.
    w.put(0, 1).put(0, 1).put(0, 1).put(0, 1);
    w.put(0, 6); // time-track count 0
    w.put(0, 1).put(0, 1); // flag track
    // Node record (0x3A8F40) up to its first channel pick.
    w.put(0, 4).put(0, 1).put(0, 1); // the record head, M = 1
    w.put(0, 10).put(0, 1); // the one M entry
    w.put(0, 1); // before the first pick
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::ChannelIndex));
}

#[test]
fn animation_validate_rejects_runaway_recursion() {
    // One node with one expression root, then only internal ops: the tree
    // never closes, and the node cap stops it before a stack would.
    let mut w = BitW::new();
    tree_header(&mut w, 0, 1, 1); // 1 node, 1 channel (a pick reads 0 bits)
    w.put(0, 1).put(0, 1).put(0, 1).put(0, 1);
    w.put(0, 6);
    w.put(0, 1).put(0, 1);
    // Node record, M = 1, then the fixed fields and exprs = 1.
    w.put(0, 4).put(0, 1).put(0, 1);
    w.put(0, 10).put(0, 1);
    w.put(0, 1);
    for width in [1, 5, 2, 1, 3, 3, 2, 1, 1] {
        w.put(0, width);
    }
    w.put(1, 2); // exprs = 1
    for _ in 0..70_000 {
        w.put(2, 2); // op 2: two children, forever -- past the node cap
    }
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::TooLarge));
}

/// A tree of one node, one channel and no operand whose intervals are the
/// clips `ids`, behind its exact length, and the tables it pops: the
/// duration time, the node's two base floats, the matrix's 12 and where the node's clip stood.
fn one_node_tree(ids: &[u32]) -> Vec<u8> {
    let mut tree = BitW::new();
    tree.put(1, 6).put(0, 1).put(0b0001, 4); // one node, one matrix, one channel
    tree.put(0, 4); // its base bits
    tree.put(0, 6).put(0, 2); // no animation event, no weight event
    tree.put(0, 4).put(0, 1).put(ids.len() as u32 - 1, 1); // the record's head, its intervals less one
    for (interval, &id) in ids.iter().enumerate() {
        tree.put(id, CLIP_ID_BITS).put(interval as u32, 1); // its clip id, which of the clip's intervals
    }
    tree.put(0, 1); // the list's flag (the picks read no bits)
    for width in [1, 5, 2, 1, 3, 3, 2, 1, 1] {
        tree.put(0, width);
    }
    tree.put(0, 2); // no operand
    let mut w = BitW::new();
    w.put(tree.at as u32, 16);
    for i in 0..tree.at {
        w.put(u32::from(tree.bytes[i / 8] >> (7 - i % 8) & 1), 1);
    }
    w.put(1, 10).put(0, 1).put(0, 32); // times: count 1, the duration time
    w.put(0, 1).put(17, 10); // floats: not indexed, 17 of them
    for _ in 0..17 {
        w.put(0, 32);
    }
    w.bytes
}

#[test]
fn animation_validate_keeps_the_highest_clip_id() {
    assert_eq!(animation_validate(&one_node_tree(&[5])), Ok(Tree { highest_clip: Some(5) }));
    assert_eq!(
        animation_validate(&one_node_tree(&[812, 1023])),
        Ok(Tree { highest_clip: Some(1023) })
    );
}

#[test]
fn a_clip_id_is_bounded_by_the_registered_pairs() {
    // Slot 0 animated with clip 3, slot 1 with clips 700 and 12.
    let mut animated = 0b11u32.to_le_bytes().to_vec();
    let mut trees = std::vec![];
    for ids in [&[3][..], &[700, 12]] {
        animated.extend(u16::try_from(STATE.len()).unwrap().to_le_bytes());
        animated.extend_from_slice(STATE);
        animated.push(1);
        trees.push(animated.len());
        animated.extend(one_node_tree(ids));
    }
    for _ in 0..6 {
        animated.extend(0u16.to_le_bytes());
    }
    let frame = Frame::parse(&animated, Places::of(2)).unwrap();
    let named = NamedClip { id: 700, slot: Slot(1), at: trees[1] };
    assert_eq!(frame.highest_clip(), Some(named));
    // An index is bounded by its table: 701 pairs hold id 700, 700 do not.
    assert_eq!(frame.clips_within(Clips::registered(701)), Ok(()));
    let past = frame.clips_within(Clips::registered(700));
    assert_eq!(
        past,
        Err(Refusal::ClipPastRegistry { slot: Slot(1), at: trees[1], id: 700, clips: Clips::registered(700) })
    );
    assert_eq!(
        format!("{}", past.unwrap_err()),
        format!("player 1 at {:#x}: clip id 700, past the 700 pairs the match registered", trees[1])
    );
    // A world whose trees have no node names no clip: any registry holds it.
    let still = world();
    let frame = Frame::parse(&still, Places::of(2)).unwrap();
    assert_eq!(frame.highest_clip(), None);
    assert_eq!(frame.clips_within(Clips::registered(0)), Ok(()));
}

#[test]
fn a_refusal_says_part_offset_and_reason() {
    let line = |refusal: Refusal| format!("{refusal}");
    assert_eq!(
        line(Refusal::OverBuffer { len: 0xF001 }),
        "body at 0x0: 0xf001 bytes, over 0xf000"
    );
    assert_eq!(
        line(Refusal::StateOverCap {
            slot: Slot(3),
            at: 6,
            len: 0x1001
        }),
        "player 3 at 0x6: a state of 0x1001 bytes, over 0x1000"
    );
    assert_eq!(
        line(Refusal::SlotPastPlaces {
            bit: 2,
            places: Places(2)
        }),
        "mask at 0x0: a player in slot 2, past the 2 places"
    );
    assert_eq!(
        line(Refusal::Short {
            part: Part::Section(Section::Rules),
            at: 0x40
        }),
        "rules at 0x40: the bytes end inside it"
    );
    assert_eq!(
        line(Refusal::Trailing { at: 0x50, len: 3 }),
        "end at 0x50: 3 bytes after the effects"
    );
}

#[test]
fn bits_read_as_one_bit_at_a_time_would() {
    // The reference: most significant first, one bit a step.
    fn one_at_a_time(bytes: &[u8], at: usize, bits: usize) -> Option<u32> {
        if bits > 32 || at + bits > bytes.len() * 8 {
            return None;
        }
        Some((at..at + bits).fold(0u32, |value, bit| {
            value.wrapping_shl(1) | u32::from(bytes[bit / 8] >> (7 - bit % 8) & 1)
        }))
    }
    let bytes = [0xA5, 0x3C, 0xFF, 0x00, 0x96, 0x71, 0xE8, 0x0F, 0x5A];
    for at in 0..=bytes.len() * 8 {
        for bits in 0..=33 {
            let mut reader = Bits { bytes: &bytes, at };
            let read = reader.read(bits);
            assert_eq!(read, one_at_a_time(&bytes, at, bits), "at {at}, {bits} bits");
            let after = if read.is_some() { at + bits } else { at };
            assert_eq!(reader.at, after, "at {at}, {bits} bits");
        }
    }
}

#[test]
fn animation_validate_accepts_the_world_check_fixture() {
    // check_world_check_026g.py's ANIMATION, the smallest tree the i686 check
    // is driven with: the host build must take the same bytes.
    let mut bytes = std::vec![0x00, 0x0b, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x06];
    bytes.extend_from_slice(&[0; 49]);
    assert_eq!(animation_validate(&bytes), Ok(NO_NODE));
    // The fixture before the duration time was counted is refused now.
    let mut old = std::vec![0x00, 0x0b, 0x00, 0x00, 0x00, 0x0c];
    old.extend_from_slice(&[0; 48]);
    assert_eq!(animation_validate(&old), Err(AnimFault::TableUnderrun));
}

/// A tree's parts.
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    head: animation::Head,
    states: Vec<animation::State>,
    events: Vec<animation::Events>,
    stands: [f32; 12],
    nodes: Vec<animation::Node>,
    operands: Vec<animation::Operand>,
    moved: Vec<[f32; 3]>,
}

/// Told by a reader.
impl animation::Parted for Kept {
    fn set_head(&mut self, head: animation::Head) {
        self.head = head;
    }
    fn set_state(&mut self, _: usize, state: animation::State) {
        self.states.push(state);
    }
    fn set_events(&mut self, _: usize, events: animation::Events) {
        self.events.push(events);
    }
    fn set_stands(&mut self, stands: [f32; 12]) {
        self.stands = stands;
    }
    fn set_node(&mut self, _: usize, node: animation::Node) {
        self.nodes.push(node);
    }
    fn set_operand(&mut self, operand: animation::Operand) {
        self.operands.push(operand);
    }
    fn set_moved(&mut self, _: usize, moved: [f32; 3]) {
        self.moved.push(moved);
    }
}

/// Said to a writer.
struct Said<'a> {
    tree: &'a Kept,
    operands: std::slice::Iter<'a, animation::Operand>,
}

impl animation::Parted for Said<'_> {
    fn head(&mut self) -> animation::Head {
        self.tree.head
    }
    fn state(&mut self, lexeme: usize) -> animation::State {
        self.tree.states[lexeme]
    }
    fn events(&mut self, lexeme: usize) -> animation::Events {
        self.tree.events[lexeme]
    }
    fn stands(&mut self) -> [f32; 12] {
        self.tree.stands
    }
    fn node(&mut self, lexeme: usize) -> animation::Node {
        self.tree.nodes[lexeme]
    }
    fn operand(&mut self) -> animation::Operand {
        *self.operands.next().unwrap()
    }
    fn moved(&mut self, lexeme: usize) -> [f32; 3] {
        self.tree.moved[lexeme]
    }
}

fn written(tree: &Kept) -> Result<Vec<u8>, AnimFault> {
    let mut bytes = std::vec![0xEE; animation::MAX_BYTES];
    let len = animation::write(&mut Said { tree, operands: tree.operands.iter() }, &mut bytes)?;
    bytes.truncate(len);
    Ok(bytes)
}

/// Numbers that come out the same in every run.
struct Numbers(u32);

impl Numbers {
    fn next(&mut self, below: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x915F_77F5).wrapping_add(0x1234_5677);
        ((u64::from(self.0) * u64::from(below)) >> 32) as u32
    }

    fn is(&mut self) -> bool {
        self.next(2) != 0
    }

    /// Few different ones or many, so that both kinds of table come up.
    fn float(&mut self) -> f32 {
        if self.is() { self.next(3) as f32 } else { self.next(1 << 24) as f32 / 999.0 - 8000.0 }
    }

    fn time(&mut self) -> u32 {
        1_000_000_000 - if self.is() { self.next(3) } else { self.next(1 << 22) }
    }

    fn operand(&mut self, fades: &[animation::Fade], of_speed: bool, depth: u32, out: &mut Vec<animation::Operand>) {
        use animation::Operand;
        let fade = fades[self.next(fades.len() as u32) as usize];
        if depth > 0 && self.is() {
            let starts = self.time();
            out.push(if of_speed { Operand::SpeedChange { fade, starts } } else { Operand::WeightChange { fade, starts } });
            self.operand(fades, of_speed, depth - 1, out);
            self.operand(fades, of_speed, depth - 1, out);
        } else if of_speed {
            out.push(Operand::Speed { fade, speed: self.float(), at: self.float(), since: self.time() });
        } else {
            out.push(Operand::Weight { fade, weight: self.float() });
        }
    }

    fn tree(&mut self) -> Kept {
        use animation::{ClipEvent, Events, Fade, Head, Interval, Node, Optional, Parts, Small, State, WeightEvent};
        let of = |number: &mut Self| {
            let all = [Fade::AtOnce, Fade::JumpPrepares, Fade::ShortJump, Fade::Slow];
            let mut fades: Vec<_> = all.into_iter().filter(|_| number.is()).collect();
            if fades.is_empty() {
                fades.push(all[number.next(4) as usize]);
            }
            fades
        };
        let fades = of(self);
        let count = self.next(18);
        let mut tree = Kept {
            head: Head {
                clock: self.time(),
                lexemes: Small::low(count),
                second_object: self.is(),
                fades: fades.iter().fold(Default::default(), |all: animation::Fades, &fade| all.with(fade)),
            },
            stands: std::array::from_fn(|_| self.float()),
            ..Kept::default()
        };
        for _ in 0..count {
            let second = self.is();
            let which = |number: &mut Self| Small::low(if second { number.next(2) } else { 0 });
            tree.states.push(State {
                interval: which(self),
                before: which(self),
                seconds: self.float(),
                weight: self.float(),
                past: self.is(),
                stays: self.is(),
            });
            let clips = self.is().then(|| ClipEvent {
                what: Small::low(1 + self.next(63)),
                time: self.time(),
                interval: which(self),
                seconds: self.float(),
                lists: Small::low(self.next(256)),
                mark: Optional::low(Some(self.next(16))),
            });
            let weights = [(true, false), (true, true), (false, true)][self.next(3) as usize];
            let weights = self.is().then(|| WeightEvent { time: self.time(), rests: weights.0, ends: weights.1 });
            tree.events.push(Events { clips, weights });
            tree.moved.push(std::array::from_fn(|_| self.float()));
            let interval = |number: &mut Self| Interval { clip: Small::low(number.next(1024)), nth: Small::low(number.next(2)) };
            let operands = self.next(4);
            let speed_first = self.is();
            for nth in 0..operands {
                self.operand(&fades, speed_first && nth == 0, 3, &mut tree.operands);
            }
            tree.nodes.push(Node {
                time_driver: Small::low(self.next(16)),
                weight_driver: Small::low(self.next(2)),
                first: interval(self),
                second: second.then(|| interval(self)),
                leads: self.is(),
                weight_fade: fades[self.next(fades.len() as u32) as usize],
                speed_fade: fades[self.next(fades.len() as u32) as usize],
                of_second_object: tree.head.second_object && self.is(),
                group: Optional::low(Some(self.next(32))),
                weight_group: Optional::low(Some(self.next(4))),
                stays_at_end: self.is(),
                layer: Small::low(self.next(8)),
                parts: [Parts::All, Parts::Second, Parts::AllButSecond, Parts::FirstTwo, Parts::Third][self.next(5) as usize],
                unique_id: Optional::low(Some(self.next(4))),
                is_heard: self.is(),
                moves_object: self.is(),
                operands: Small::low(operands),
            });
        }
        tree
    }
}

#[test]
fn a_tree_that_is_written_is_read_again() {
    let mut numbers = Numbers(7);
    let (mut plain, mut picked) = (0, 0);
    for _ in 0..2000 {
        let tree = numbers.tree();
        let bytes = written(&tree).unwrap();
        assert_eq!(animation_len(&bytes), Some(bytes.len()));
        let highest_clip = tree.nodes.iter().flat_map(|node| node.intervals()).map(|one| one.clip.get() as u16).max();
        assert_eq!(animation_validate(&bytes), Ok(Tree { highest_clip }));
        let mut read = Kept::default();
        assert_eq!(animation::read(&bytes, &mut read), Ok(bytes.len()));
        assert_eq!(read, tree);
        // the bit after the tree's end and its times' count says which kind of table they are
        let at = 16 + usize::from(u16::from_be_bytes([bytes[0], bytes[1]])) + 10;
        if bytes[at / 8] >> (7 - at % 8) & 1 == 0 { plain += 1 } else { picked += 1 }
    }
    assert!(plain > 100 && picked > 100, "{plain} {picked}");
}

/// A tree of one lexeme that has these operands.
fn one_lexeme(operands: u32, all: &[animation::Operand]) -> Kept {
    Kept {
        head: animation::Head {
            lexemes: animation::Small::low(1),
            fades: animation::Fades::default().with(animation::Fade::AtOnce),
            ..Default::default()
        },
        states: std::vec![Default::default()],
        events: std::vec![Default::default()],
        nodes: std::vec![animation::Node { operands: animation::Small::low(operands), ..Default::default() }],
        operands: all.to_vec(),
        moved: std::vec![[0.0; 3]],
        ..Kept::default()
    }
}

#[test]
fn a_lexemes_operands_are_a_speed_and_then_weights() {
    use animation::{Fade::AtOnce as fade, Operand::*};
    let (speed, weight) = (Speed { fade, speed: 1.0, at: 0.0, since: 0 }, Weight { fade, weight: 1.0 });
    let (speeds, weights) = (SpeedChange { fade, starts: 0 }, WeightChange { fade, starts: 0 });
    for (count, fine) in [
        (2, &[speed, weight][..]),
        (2, &[weight, weight]),
        (2, &[speeds, speeds, speed, speed, speed, weights, weight, weight]),
        (0, &[]),
    ] {
        assert_eq!(written(&one_lexeme(count, fine)).err(), None);
    }
    for (count, wrong) in [
        (2, &[weight, speed][..]),
        (2, &[speed, speed]),
        (1, &[weights, speed, weight]),
        (1, &[speeds, speed, weight]),
        (1, &[speeds, speeds, speed, weight, speed]),
    ] {
        assert_eq!(written(&one_lexeme(count, wrong)).err(), Some(AnimFault::OperandKind));
    }
}

#[test]
fn a_lexeme_names_only_intervals_it_has() {
    use animation::{ClipEvent, Interval, Small};
    let named = |name: fn(&mut Kept)| {
        let mut tree = one_lexeme(0, &[]);
        name(&mut tree);
        assert_eq!(written(&tree).err(), Some(AnimFault::Interval));
        tree.nodes[0].second = Some(Interval::default());
        assert_eq!(written(&tree).err(), None);
    };
    named(|tree| tree.states[0].interval = Small::low(1));
    named(|tree| tree.states[0].before = Small::low(1));
    named(|tree| {
        tree.events[0].clips = Some(ClipEvent { what: Small::low(2), interval: Small::low(1), ..Default::default() });
    });
}

#[test]
fn a_lexeme_poses_an_object_the_tree_has() {
    let mut tree = one_lexeme(0, &[]);
    tree.nodes[0].of_second_object = true;
    assert_eq!(written(&tree).err(), Some(AnimFault::Object));
    tree.head.second_object = true;
    assert_eq!(written(&tree).err(), None);
}

#[test]
fn a_tree_takes_no_more_than_a_game_has_for_it() {
    use animation::{Fade::AtOnce as fade, Operand};
    // a chain of changes from a change, each with what it goes to
    let chain = |changes: usize| {
        let mut all = std::vec![Operand::WeightChange { fade, starts: 0 }; changes];
        all.extend(std::vec![Operand::Weight { fade, weight: 0.0 }; changes + 1]);
        written(&one_lexeme(1, &all))
    };
    let own = 8 + 0x34 + 8 + 0xB0 + 4 + 0x68 + 0x88 + 0x14 + 4 + 0xC;
    let most = (0x7000 - own) / (0x14 + 0xC);
    assert_eq!(chain(most).err(), None);
    assert_eq!(chain(most + 1).err(), Some(AnimFault::TooLarge));
}

#[test]
fn a_tree_has_where_its_clips_stood_in_its_table() {
    // one float too few: the last lexeme's place, which is the last the reader asks for
    let mut w = BitW::new();
    let bytes = one_node_tree(&[5]);
    assert!(animation_validate(&bytes).is_ok());
    let tree = 16 + usize::from(u16::from_be_bytes([bytes[0], bytes[1]]));
    let at = tree + 10 + 1 + 32 + 1;
    let mut bits = Bits { bytes: &bytes, at: 0 };
    for bit in 0..bytes.len() * 8 {
        let value = bits.read(1).unwrap();
        if bit == at {
            w.put(16, 10);
        }
        if !(at..at + 10).contains(&bit) {
            w.put(value, 1);
        }
    }
    assert_eq!(animation_validate(w.bytes()), Err(AnimFault::TableUnderrun));
}

/// Every tree in the folder TREES names is written again as it was.
#[test]
#[ignore]
fn kept_trees_are_written_as_they_were() {
    let mut count = 0;
    for path in std::fs::read_dir(std::env::var("TREES").unwrap()).unwrap() {
        let bytes = std::fs::read(path.unwrap().path()).unwrap();
        assert!(animation_validate(&bytes).is_ok());
        let mut tree = Kept::default();
        assert_eq!(animation::read(&bytes, &mut tree), Ok(bytes.len()));
        assert_eq!(written(&tree).unwrap(), bytes);
        count += 1;
    }
    std::println!("{count} trees");
}

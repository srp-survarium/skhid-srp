use super::*;

#[test]
fn every_half_pattern_is_preserved_and_admitted_like_the_existing_server() {
    for half in 0..=u16::MAX {
        let [lo, hi] = half.to_le_bytes();
        let bytes = [lo, hi, lo, hi, 0x81, 0, 0, 0x84];
        let value = Value::decode(bytes);
        assert_eq!(value.encode(), bytes);
        // Ignore sign; magnitude bits below binary16 1024.0 are admitted.
        assert_eq!(value.rotation_is_sane(), half & 0x7FFF < 0x6400);
    }
}

#[test]
fn sparse_batch_columns_are_read_in_player_order_without_transcoding() {
    let bytes = [
        255, 49, 0x01, 0x01, 0x08, // precise time; players 0, 8, 19
        1, 0, 0, 0x80, 2, 0, 0, 0x84, 3, 0, 0, 0, // actions
        0, 0x7C, 1, 0xFC, 2, 0x7E, // X half bits
        3, 0x80, 4, 0, 5, 0xFC, // Y half bits
    ];
    let Event::Batch { time, inputs } =
        decode_event(0xEE, &bytes, Roster::new(20).unwrap()).unwrap()
    else {
        panic!("batch");
    };
    assert_eq!(time.tick().get(), 255);
    assert_eq!(time.offset().unwrap().get(), 49);
    assert_eq!(inputs.len(), 3);
    let actual: std::vec::Vec<_> = inputs
        .iter()
        .map(|item| (item.player.index(), item.value))
        .collect();
    assert_eq!(
        actual,
        [
            (
                0,
                Value {
                    rotation: [0, 0x7C, 3, 0x80],
                    actions: 0x8000_0001
                }
            ),
            (
                8,
                Value {
                    rotation: [1, 0xFC, 4, 0],
                    actions: 0x8400_0002
                }
            ),
            (
                19,
                Value {
                    rotation: [2, 0x7E, 5, 0xFC],
                    actions: 3
                }
            ),
        ]
    );
    assert_eq!(inputs.iter().nth(1).unwrap().player.index(), 8);
}

#[test]
fn invalid_rosters_lengths_indices_and_times_never_expose_partial_events() {
    assert_eq!(Roster::new(0), None);
    assert_eq!(Roster::new(21), None);
    assert_eq!(Roster::new(255), None);
    let roster = Roster::new(9).unwrap();
    for id in 0..=255 {
        if !(0xE9..=0xF5).contains(&id) {
            assert_eq!(
                decode_event(id, &[], roster),
                Err(EventError::UnknownId(id))
            );
        } else {
            assert_eq!(
                decode_event(id, &[], roster),
                Err(EventError::Length { id, got: 0 })
            );
        }
    }
    assert_eq!(
        decode_event(0xF0, &[1, 49, 2, 50], roster),
        Err(EventError::Milliseconds(50))
    );
    assert_eq!(
        decode_event(0xE9, &[1, 9], roster),
        Err(EventError::Player {
            player: 9,
            roster: 9
        })
    );
    // Mask says two players but the second lies past the roster, even though
    // the columns have the correct length and the payload otherwise parses.
    let mut bytes = [0; 1 + 2 + 16];
    bytes[1] = 1;
    bytes[2] = 2;
    assert_eq!(
        decode_event(0xED, &bytes, roster),
        Err(EventError::Player {
            player: 9,
            roster: 9
        })
    );
    bytes[2] = 1;
    assert!(decode_event(0xED, &bytes, roster).is_ok());
    assert_eq!(
        decode_event(0xED, &bytes[..bytes.len() - 1], roster),
        Err(EventError::Length {
            id: 0xED,
            got: bytes.len() - 1
        })
    );
}

//! T3 shared input decoder versus the existing independent client model.
use net_protocol::{input as shared, time};
use survarium::v026g::match_msgs::{
    self as old,
    client_model::{self, ModelError},
};

fn legacy_time(time: time::WireTime) -> old::WireTime {
    old::WireTime {
        tick: time.tick().get(),
        ms: time.offset().map(|ms| ms.get()),
    }
}

fn legacy_input(input: shared::PlayerInput) -> old::PlayerInput {
    old::PlayerInput {
        time: legacy_time(input.time),
        rotation: input.value.rotation,
        actions: input.value.actions,
    }
}

fn legacy_event(event: shared::Event<'_>, roster: u8) -> old::ServerMessage {
    use old::ServerMessage as M;
    use shared::Event;
    match event {
        Event::Entered { tick, player } => M::PlayerEntered {
            tick: tick.get(),
            player: player.index(),
        },
        Event::Left { tick, player } => M::PlayerLeft {
            tick: tick.get(),
            player: player.index(),
        },
        Event::Relay { player, input } => M::InputRelay {
            player: player.index(),
            input: legacy_input(input),
        },
        Event::Batch { time, inputs } => M::InputsRelay {
            time: legacy_time(time),
            roster,
            inputs: inputs
                .iter()
                .map(|input| old::BatchInput {
                    player: input.player.index(),
                    actions: input.value.actions,
                    rotation: input.value.rotation,
                })
                .collect(),
        },
        Event::Move { from, to } => M::MoveInput {
            from: legacy_time(from),
            to: legacy_time(to),
        },
        Event::Discard { time } => M::DiscardInput {
            time: legacy_time(time),
        },
        Event::Profile {
            tick,
            player,
            value,
        } => M::ProfileInputRelay {
            tick: tick.get(),
            player: player.index(),
            value,
        },
        Event::MoveProfile { from, to } => M::MoveProfileInput {
            from_tick: from.get(),
            to_tick: to.get(),
        },
        Event::DiscardProfile { tick } => M::DiscardProfileInput { tick: tick.get() },
    }
}

fn legacy_error(error: shared::EventError) -> ModelError {
    match error {
        shared::EventError::UnknownId(id) => ModelError::UnknownId(id),
        shared::EventError::Length { id, got } => ModelError::Length { id, got },
        shared::EventError::Milliseconds(ms) => ModelError::Milliseconds(ms),
        shared::EventError::Player { player, roster } => ModelError::Player { player, roster },
    }
}

fn compare(id: u8, bytes: &[u8], count: u8) {
    let roster = shared::Roster::new(count).unwrap();
    let expected = client_model::decode_server(id, bytes, count);
    let actual = shared::decode_event(id, bytes, roster)
        .map(|event| legacy_event(event, count))
        .map_err(legacy_error);
    assert_eq!(
        actual, expected,
        "id={id:02x} roster={count} bytes={bytes:02x?}"
    );
}

#[test]
fn timeline_decoding_agrees_with_the_independent_model_on_fields_and_errors() {
    for roster in [1, 8, 9, 20] {
        for id in 0xE9..=0xF5 {
            // Include too-short, too-long and invalid-index/millisecond cases.
            let len = match old::server_length(id).unwrap() {
                old::Length::Fixed(len) => len,
                old::Length::PlayerInputs { head } => head + old::mask_bytes(roster) + 16,
                _ => unreachable!(),
            };
            let mut seed = vec![0; len];
            seed[0] = 255;
            if id == 0xED || id == 0xEE {
                seed[if id == 0xED { 1 } else { 2 }] = 3;
            }
            for end in 0..=len {
                compare(id, &seed[..end], roster);
            }
            let mut extra = seed.clone();
            extra.push(0);
            compare(id, &extra, roster);
            for at in 0..len {
                for byte in 0..=255 {
                    let mut bytes = seed.clone();
                    bytes[at] = byte;
                    compare(id, &bytes, roster);
                }
            }
        }
    }
}

#[test]
fn batch_columns_from_the_server_writer_preserve_player_order_and_half_bits() {
    for roster in 2..=20 {
        for ms in [None, Some(0), Some(49)] {
            let time = old::WireTime { tick: 255, ms };
            let inputs: Vec<_> = (0..roster)
                .rev()
                .map(|player| old::BatchInput {
                    player,
                    actions: 0x8000_0001u32.rotate_left(u32::from(player)),
                    // Deliberately include non-finite halves: codecs do not sanitize.
                    rotation: [player, 0x7C, 255 - player, 0xFC],
                })
                .collect();
            let message = old::ServerMessage::inputs_relay(time, roster, inputs).unwrap();
            compare(message.id(), &message.payload(), roster);
            let payload = message.payload();
            let shared::Event::Batch { inputs, .. } =
                shared::decode_event(message.id(), &payload, shared::Roster::new(roster).unwrap())
                    .unwrap()
            else {
                panic!("batch");
            };
            assert_eq!(inputs.len(), usize::from(roster));
            assert_eq!(
                inputs
                    .iter()
                    .nth(usize::from(roster - 1))
                    .unwrap()
                    .player
                    .index(),
                roster - 1
            );
        }
    }
}

#[test]
fn client_input_acceptance_and_values_match_the_pre_extraction_contract() {
    // The old parser's DC/DD contract: fixed length first, then ms < 50,
    // rotation copied verbatim and little-endian actions. Keep this oracle
    // independent of both the shared codec and the production compatibility API.
    for precise in [false, true] {
        let id = if precise { 0xDD } else { 0xDC };
        let head = if precise { 2 } else { 1 };
        for tick in 0..=255 {
            for ms in 0..=255 {
                let mut bytes = vec![tick];
                if precise {
                    bytes.push(ms);
                }
                let rotation = [tick, ms, 0x7C, 0xFC];
                bytes.extend(rotation);
                bytes.extend(0x8400_0081u32.to_le_bytes());
                let expected = if precise && ms >= 50 {
                    Err(old::ParseError::Milliseconds(ms))
                } else {
                    Ok(old::ClientMessage::Input(old::PlayerInput {
                        time: old::WireTime {
                            tick,
                            ms: precise.then_some(ms),
                        },
                        rotation,
                        actions: 0x8400_0081,
                    }))
                };
                assert_eq!(old::parse_client(id, &bytes), expected);
                if let Ok(old::ClientMessage::Input(input)) = expected {
                    let time = match input.time.ms {
                        None => time::WireTime::Grid(time::TickByte::new(tick)),
                        Some(ms) => time::WireTime::Precise {
                            tick: time::TickByte::new(tick),
                            offset: time::TickOffset::new(ms).unwrap(),
                        },
                    };
                    let encoded = shared::PlayerInput {
                        time,
                        value: shared::Value {
                            rotation,
                            actions: input.actions,
                        },
                    }
                    .encode();
                    assert_eq!(encoded.as_bytes(), bytes);
                    assert_eq!(encoded.id(), id);
                }
            }
        }
        for len in 0..20 {
            if len == head + 8 {
                continue;
            }
            assert_eq!(
                old::parse_client(id, &vec![255; len]),
                Err(old::ParseError::Length {
                    id,
                    expected: head + 8,
                    got: len
                })
            );
        }
    }
}

#[test]
fn time_resolution_matches_the_original_signed_distance_for_all_tick_bytes() {
    for clock in [
        0,
        49,
        50,
        6_400,
        12_799,
        12_800,
        539_650,
        u32::MAX - 50,
        u32::MAX,
    ] {
        for byte in 0u8..=255 {
            // Frozen arithmetic from match_msgs before extraction.
            let current = i64::from(clock / 50);
            let tick = current + i64::from(i32::from(byte.wrapping_sub(current as u8) as i8));
            assert_eq!(old::tick_time(byte, clock), u32::try_from(tick * 50).ok());
        }
    }
}

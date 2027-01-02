//! Input payloads and server timeline events. These codecs preserve rotation
//! half-float bytes and all action bits. Admission/sanity policy belongs to the
//! connection owner, not to a byte-preserving decoder.

use crate::time::{TickByte, TickOffset, WireTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Value {
    pub rotation: [u8; 4],
    pub actions: u32,
}

impl Value {
    pub fn decode(bytes: [u8; 8]) -> Self {
        Self {
            rotation: [bytes[0], bytes[1], bytes[2], bytes[3]],
            actions: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        }
    }

    pub fn encode(self) -> [u8; 8] {
        let [a, b, c, d] = self.actions.to_le_bytes();
        let [x0, x1, y0, y1] = self.rotation;
        [x0, x1, y0, y1, a, b, c, d]
    }

    /// The existing server admission check: both halves finite and magnitude
    /// below 1024 radians. Encoding/decoding does not apply this policy.
    pub fn rotation_is_sane(self) -> bool {
        self.rotation
            .chunks_exact(2)
            .all(|half| u16::from_le_bytes([half[0], half[1]]) & 0x7C00 < 25 << 10)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerInput {
    pub time: WireTime,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Grid,
    Precise,
}

impl InputKind {
    pub const fn time_len(self) -> usize {
        match self {
            Self::Grid => 1,
            Self::Precise => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputError {
    Length { expected: usize, got: usize },
    Milliseconds(u8),
}

fn read_time(kind: InputKind, bytes: &[u8]) -> Result<WireTime, InputError> {
    let tick = TickByte::new(bytes[0]);
    Ok(match kind {
        InputKind::Grid => WireTime::Grid(tick),
        InputKind::Precise => WireTime::Precise {
            tick,
            offset: TickOffset::new(bytes[1]).ok_or(InputError::Milliseconds(bytes[1]))?,
        },
    })
}

/// DC/DD payloads, exactly 9 or 10 bytes. A short payload is rejected before
/// any time or value field is accessed.
pub fn decode_client(kind: InputKind, bytes: &[u8]) -> Result<PlayerInput, InputError> {
    let head = kind.time_len();
    if bytes.len() != head + 8 {
        return Err(InputError::Length {
            expected: head + 8,
            got: bytes.len(),
        });
    }
    Ok(PlayerInput {
        time: read_time(kind, bytes)?,
        value: Value::decode(bytes[head..].try_into().expect("length checked above")),
    })
}

/// Inline output storage, with no unused bytes exposed to the sender.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodedInput {
    Grid([u8; 9]),
    Precise([u8; 10]),
}

impl EncodedInput {
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Grid(bytes) => bytes,
            Self::Precise(bytes) => bytes,
        }
    }
    pub const fn id(&self) -> u8 {
        match self {
            Self::Grid(_) => 0xDC,
            Self::Precise(_) => 0xDD,
        }
    }
}

impl PlayerInput {
    pub fn encode(self) -> EncodedInput {
        match self.time {
            WireTime::Grid(tick) => {
                let mut bytes = [0; 9];
                bytes[0] = tick.get();
                bytes[1..].copy_from_slice(&self.value.encode());
                EncodedInput::Grid(bytes)
            }
            WireTime::Precise { tick, offset } => {
                let mut bytes = [0; 10];
                bytes[..2].copy_from_slice(&[tick.get(), offset.get()]);
                bytes[2..].copy_from_slice(&self.value.encode());
                EncodedInput::Precise(bytes)
            }
        }
    }
}

/// An initialized 0.26g roster. The native match options hold 20 profiles.
/// No input event is decoded before static info supplies a valid roster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roster(u8);

impl Roster {
    pub const fn new(players: u8) -> Option<Self> {
        if players >= 1 && players <= 20 {
            Some(Self(players))
        } else {
            None
        }
    }
    pub const fn count(self) -> u8 {
        self.0
    }
    pub fn player(self, index: u8) -> Result<PlayerId, EventError> {
        if index < self.0 {
            Ok(PlayerId(index))
        } else {
            Err(EventError::Player {
                player: index,
                roster: self.0,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerId(u8);

impl PlayerId {
    pub const fn index(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventError {
    UnknownId(u8),
    Length { id: u8, got: usize },
    Milliseconds(u8),
    Player { player: u8, roster: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchInput {
    pub player: PlayerId,
    pub value: Value,
}

/// Validated borrowed ED/EE columns. No allocation or payload revalidation when
/// iterating, and no player outside the parsed roster can appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Batch<'a> {
    mask: u32,
    count: usize,
    columns: &'a [u8],
}

impl Batch<'_> {
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    pub fn iter(&self) -> impl Iterator<Item = BatchInput> + '_ {
        (0..20)
            .filter(|player| self.mask & (1 << player) != 0)
            .enumerate()
            .map(|(i, player)| {
                let x = self.count * 4 + i * 2;
                let y = self.count * 6 + i * 2;
                BatchInput {
                    player: PlayerId(player),
                    value: Value {
                        actions: u32::from_le_bytes(
                            self.columns[i * 4..i * 4 + 4]
                                .try_into()
                                .expect("validated columns"),
                        ),
                        rotation: [
                            self.columns[x],
                            self.columns[x + 1],
                            self.columns[y],
                            self.columns[y + 1],
                        ],
                    },
                }
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<'a> {
    Entered {
        tick: TickByte,
        player: PlayerId,
    },
    Left {
        tick: TickByte,
        player: PlayerId,
    },
    Relay {
        player: PlayerId,
        input: PlayerInput,
    },
    Batch {
        time: WireTime,
        inputs: Batch<'a>,
    },
    Move {
        from: WireTime,
        to: WireTime,
    },
    Discard {
        time: WireTime,
    },
    Profile {
        tick: TickByte,
        player: PlayerId,
        value: u8,
    },
    MoveProfile {
        from: TickByte,
        to: TickByte,
    },
    DiscardProfile {
        tick: TickByte,
    },
}

/// E9..F5 input/history events after transport framing/reassembly. Like the
/// existing client model, rejects invalid player indices and precise offsets.
pub fn decode_event(id: u8, bytes: &[u8], roster: Roster) -> Result<Event<'_>, EventError> {
    use crate::table::{Direction, Length, Table, mask_bytes, player_inputs_len};
    if !(0xE9..=0xF5).contains(&id) {
        return Err(EventError::UnknownId(id));
    }
    let bad_length = EventError::Length {
        id,
        got: bytes.len(),
    };
    let mask_len = mask_bytes(roster.0);
    let info = Table::Match
        .info(Direction::ToClient, id)
        .expect("E9..F5 have table entries");
    match info.length {
        Length::Fixed(n) if n != bytes.len() => return Err(bad_length),
        Length::PlayerInputs { head }
            if player_inputs_len(head, mask_len, bytes) != Some(bytes.len()) =>
        {
            return Err(bad_length);
        }
        _ => {}
    }
    let time = |kind, bytes: &[u8]| {
        read_time(kind, bytes).map_err(|error| match error {
            InputError::Milliseconds(ms) => EventError::Milliseconds(ms),
            InputError::Length { .. } => bad_length,
        })
    };
    let tick = || TickByte::new(bytes[0]);
    Ok(match id {
        0xE9 => Event::Entered {
            tick: tick(),
            player: roster.player(bytes[1])?,
        },
        0xEA => Event::Left {
            tick: tick(),
            player: roster.player(bytes[1])?,
        },
        0xEB | 0xEC => {
            let kind = if id == 0xEB {
                InputKind::Grid
            } else {
                InputKind::Precise
            };
            let head = kind.time_len();
            // Preserve the model's error precedence: player before time.
            let player = roster.player(bytes[head])?;
            Event::Relay {
                player,
                input: PlayerInput {
                    time: time(kind, bytes)?,
                    value: Value::decode(bytes[head + 1..].try_into().expect("fixed length")),
                },
            }
        }
        0xED | 0xEE => {
            let kind = if id == 0xED {
                InputKind::Grid
            } else {
                InputKind::Precise
            };
            let head = kind.time_len();
            let time = time(kind, bytes)?;
            let mut mask = 0u32;
            for (i, byte) in bytes[head..head + mask_len].iter().enumerate() {
                mask |= u32::from(*byte) << (8 * i);
            }
            let invalid = mask & !((1u32 << roster.0) - 1);
            if invalid != 0 {
                return Err(EventError::Player {
                    player: invalid.trailing_zeros() as u8,
                    roster: roster.0,
                });
            }
            Event::Batch {
                time,
                inputs: Batch {
                    mask,
                    count: mask.count_ones() as usize,
                    columns: &bytes[head + mask_len..],
                },
            }
        }
        0xEF => Event::Move {
            from: time(InputKind::Grid, bytes)?,
            to: time(InputKind::Grid, &bytes[1..])?,
        },
        0xF0 => Event::Move {
            from: time(InputKind::Precise, bytes)?,
            to: time(InputKind::Precise, &bytes[2..])?,
        },
        0xF1 => Event::Discard {
            time: time(InputKind::Grid, bytes)?,
        },
        0xF2 => Event::Discard {
            time: time(InputKind::Precise, bytes)?,
        },
        0xF3 => Event::Profile {
            tick: tick(),
            player: roster.player(bytes[1])?,
            value: bytes[2],
        },
        0xF4 => Event::MoveProfile {
            from: tick(),
            to: TickByte::new(bytes[1]),
        },
        0xF5 => Event::DiscardProfile { tick: tick() },
        _ => unreachable!("range checked above"),
    })
}

#[cfg(test)]
mod tests;

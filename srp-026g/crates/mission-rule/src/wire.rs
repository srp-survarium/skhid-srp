//! The state's bytes in the world's rules section: the one definition of them.
//!
//! | bytes | what | values |
//! |---|---|---|
//! | 1 | the version of this layout | 2 |
//! | 1 | the verdict | 0 none, 1 won, 2 lost |
//! | 20 x 3 | each place: what it is (1), its life (2, little-endian) | 0 no body and a zero life, 1 a body, 2 a body held dead; the point in the life's lowest 10 bits, the character above |
//! | 24 x 2 | each of the mission's traps (little-endian) | 0 not laid, else the point in the lowest 10 bits and above it whom it spares: 1 nobody, 2 side 0, 3 side 1 |
//! | 20 x 5 | each lane: the commands done (1), the command coming (1), its data so far (3) | the values as they came on the wire, zero for those that have not; no data without a code |
//!
//! Every state has one writing: [`State::decode`] takes no bytes that [`State::encode`] does not
//! write.

use weapon_pickup::PLACES;

use crate::command::{Life, Verdict};
use crate::state::{Body, Coming, Lane, State};
use crate::traps::{Laid, TRAPS};
use crate::value::{MOST_DATA, Value};

const VERSION: u8 = 2;
const HEAD: usize = 2;
const BODY: usize = 3;
const TRAP: usize = 2;
const LANE: usize = 2 + MOST_DATA;

const NO_BODY: u8 = 0;
const FREE: u8 = 1;
const HELD: u8 = 2;

impl State {
    pub const BYTES: usize = HEAD + PLACES as usize * (BODY + LANE) + TRAPS as usize * TRAP;

    pub fn encode(&self) -> [u8; Self::BYTES] {
        let mut out = [0; Self::BYTES];
        let (head, rest) = out.split_at_mut(HEAD);
        let (bodies, rest) = rest.split_at_mut(PLACES as usize * BODY);
        let (traps, lanes) = rest.split_at_mut(TRAPS as usize * TRAP);
        head.copy_from_slice(&[VERSION, self.verdict.map_or(0, Verdict::number)]);
        for (out, body) in bodies.chunks_exact_mut(BODY).zip(&self.bodies) {
            out.copy_from_slice(&encode_body(body));
        }
        for (out, trap) in traps.chunks_exact_mut(TRAP).zip(&self.traps) {
            out.copy_from_slice(&trap.map_or(0, Laid::bits).to_le_bytes());
        }
        for (out, lane) in lanes.chunks_exact_mut(LANE).zip(&self.lanes) {
            out.copy_from_slice(&encode_lane(lane));
        }
        out
    }

    /// The state of the bytes [`encode`](Self::encode) writes; none for any other.
    pub fn decode(bytes: &[u8; Self::BYTES]) -> Option<State> {
        let (head, rest) = bytes.split_at(HEAD);
        let (bodies, rest) = rest.split_at(PLACES as usize * BODY);
        let (traps, lanes) = rest.split_at(TRAPS as usize * TRAP);
        let mut state = State::EMPTY;
        state.verdict = match *head {
            [VERSION, 0] => None,
            [VERSION, number] => Some(Verdict::of(number)?),
            _ => return None,
        };
        for (body, bytes) in state.bodies.iter_mut().zip(bodies.chunks_exact(BODY)) {
            *body = match *bytes {
                [NO_BODY, 0, 0] => None,
                [tag @ (FREE | HELD), low, high] => {
                    let life = Life::of(u16::from_le_bytes([low, high]));
                    Some(Body {
                        life,
                        held: tag == HELD,
                    })
                }
                _ => return None,
            };
        }
        for (trap, bytes) in state.traps.iter_mut().zip(traps.chunks_exact(TRAP)) {
            *trap = match u16::from_le_bytes([bytes[0], bytes[1]]) {
                0 => None,
                bits => Some(Laid::of(bits)?),
            };
        }
        for (lane, bytes) in state.lanes.iter_mut().zip(lanes.chunks_exact(LANE)) {
            *lane = decode_lane(bytes)?;
        }
        Some(state)
    }
}

fn encode_body(body: &Option<Body>) -> [u8; BODY] {
    let Some(Body { life, held }) = body else {
        return [NO_BODY, 0, 0];
    };
    let [low, high] = life.bits().to_le_bytes();
    [if *held { HELD } else { FREE }, low, high]
}

fn encode_lane(lane: &Lane) -> [u8; LANE] {
    let mut out = [0; LANE];
    out[0] = lane.done;
    if let Some(Coming { code, got, payload }) = lane.coming {
        out[1] = Value::Code(code).byte();
        for (out, value) in out[2..].iter_mut().zip(payload.values(got)) {
            *out = value.byte();
        }
    }
    out
}

fn decode_lane(bytes: &[u8]) -> Option<Lane> {
    let [done, code, data @ ..] = bytes else {
        return None;
    };
    let got = data.iter().take_while(|&&byte| byte != 0).count();
    let (came, missing) = data.split_at(got);
    if missing.iter().any(|&byte| byte != 0) {
        return None;
    }
    let coming = match (Value::parse(*code), code) {
        (Some(Value::Code(code)), _) => {
            let mut coming = Coming::begun(code);
            for &byte in came {
                let Some(Value::Data(bits)) = Value::parse(byte) else {
                    return None;
                };
                coming = coming.with(bits);
            }
            if coming.is_whole() {
                return None;
            }
            Some(coming)
        }
        (None, 0) if came.is_empty() => None,
        _ => return None,
    };
    Some(Lane {
        done: *done,
        coming,
    })
}

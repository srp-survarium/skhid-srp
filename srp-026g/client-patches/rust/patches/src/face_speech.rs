//! TRIAL ONLY, not for a players' exe: what a moving face says, until a mission's lines carry their
//! mouth curves. A man whose face moves says one line when the player comes to talking distance
//! before him, and again every ten seconds while the player stays.
#![forbid(unsafe_code)]

use crate::vostok::log::{self, Piece};
use crate::vostok::{GameCell, Thread, clock};

/// The jaw through the line "Hawk. I scout for the loners east of here.", tenths of a degree,
/// 50 values a second (from the test voice's recording).
const LINE: [u8; 156] = [
    11, 6, 1, 1, 5, 17, 35, 52, 63, 69, 68, 63, 56, 45, 31, 16, 6, 1, 0, 0, 0, 2, 6, 13, 20, 23,
    24, 25, 30, 35, 40, 43, 42, 38, 33, 28, 25, 23, 22, 20, 18, 20, 24, 30, 36, 41, 49, 60, 75, 85,
    86, 80, 70, 56, 38, 22, 11, 6, 5, 5, 5, 4, 5, 5, 5, 8, 14, 21, 29, 36, 43, 49, 53, 53, 47, 35,
    20, 8, 2, 0, 1, 6, 14, 22, 26, 26, 25, 22, 20, 18, 17, 18, 18, 20, 22, 24, 23, 21, 19, 18, 16,
    15, 13, 10, 6, 3, 1, 0, 1, 3, 6, 7, 7, 7, 8, 12, 16, 19, 22, 24, 27, 29, 30, 29, 25, 17, 9, 3,
    0, 1, 3, 9, 16, 21, 23, 24, 23, 19, 12, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
];
const VALUE_MS: u32 = 20;
/// The line begins this long after the player arrives, and again after this long.
const HEARD_AFTER_MS: u32 = 900;
const AGAIN_AFTER_MS: u32 = 10_000;
/// Talking distance, and how far he must go before he counts as gone, metres.
const NEAR: f32 = 2.8;
const GONE: f32 = 3.6;

/// What the mouth and the brows do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Said {
    /// Radians.
    pub jaw: f32,
    /// Up is positive, 1 the whole way.
    pub brow: f32,
}

/// The man who is being talked to, and since when.
static HEARD: GameCell<Option<(u32, u32)>> = GameCell::new(None);

fn degrees(at: i32) -> f32 {
    usize::try_from(at).ok().and_then(|at| LINE.get(at)).map_or(0.0, |&v| f32::from(v) / 10.0)
}

fn line(ms: u32) -> Said {
    let at = (ms / VALUE_MS) as i32;
    let part = (ms % VALUE_MS) as f32 / VALUE_MS as f32;
    let jaw = degrees(at) * (1.0 - part) + degrees(at + 1) * part;
    // The brows go up with the stressed part of the line: the jaw over a third of a second.
    let stress: f32 = (-8..=8).map(|k| degrees(at + k)).sum::<f32>() / 17.0;
    Said { jaw: jaw.to_radians(), brow: (stress / 5.0).min(1.0) * 0.6 }
}

/// What the man at `place` says at `ms`; `seen`: where the player is from between his eyes, in his
/// head's rest space.
pub fn said(thread: &Thread, place: u32, ms: u32, seen: Option<[f32; 3]>) -> Said {
    let heard = HEARD.get(thread).filter(|&(who, since)| who == place && ms >= since);
    let Some([x, y, z]) = seen else { return Said::default() };
    let far = core::f32::math::sqrt(x * x + y * y + z * z);
    match heard {
        None if z > 0.0 && far < NEAR => HEARD.set(thread, Some((place, ms))),
        Some(_) if far > GONE => HEARD.set(thread, None),
        _ => {}
    }
    heard.map_or_else(Said::default, |(_, since)| match ((ms - since) % AGAIN_AFTER_MS).checked_sub(HEARD_AFTER_MS) {
        Some(into) => {
            // For laying the voice on a film of the trial: which frame shows which part of the line.
            if into < VALUE_MS * LINE.len() as u32 {
                log::line(&[Piece::Text("faces: trial: line "), Piece::Dec(into), Piece::Text(" ms "), Piece::Dec(clock::milliseconds(thread))]);
            }
            line(into)
        }
        None => Said::default(),
    })
}

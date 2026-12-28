//! `srp_demo crumble` (#5080): inside the zone the picture is not made at once. The one shown is kept, and each frame
//! renews only a share of its grains, so a turn or a run crumbles the old view while the new one comes in grain by
//! grain; whoever holds still sees clearly once every grain has had its turn.
//!
//! Each grain has a fixed place in the renewal's order (demo/crumble_order.py), and a frame renews the next
//! stretch of that order, as long as the time since the frame before asks for. So at every frame rate a grain is
//! renewed exactly once in the renewal's time and none is forgotten. A grain only ever shows a picture the game made: no
//! blend, no light of its own. The whole picture never changes at once, and a flash in the world is spread
//! over the renewal's time instead of being made stronger.

#![forbid(unsafe_code)]

use crate::vostok::Thread;
use crate::vostok::demo_zone::{Layer, Onto, Painting, Program};

/// Seconds in which every grain is renewed once, in the middle of a zone of strength 1. It is in proportion to the
/// zone's amount where the eye is: at the edge every grain is renewed each frame, which is the game's own picture.
const RENEWAL: f32 = 0.6;
/// The order's tile, grains a side.
const TILE: u32 = 64;
/// Grains in the picture's height: 4 pixels a grain at 1440, 3 at 1080. Of one pixel a turn looks blurred, not crumbled.
const GRAINS: u32 = 360;

pub(super) struct Crumble {
    keep: Program,
    show: Program,
    order: Layer,
    /// The picture as shown, with 0 in its alpha where the hands were: from the first frame on.
    kept: Option<Layer>,
    /// Where in the order the renewal is, 0 to 1.
    at: f32,
}

impl Crumble {
    pub(super) fn make(thread: &Thread) -> Option<Crumble> {
        Some(Crumble {
            keep: Program::make(thread, include_bytes!("crumble_keep.ps.dxbc"))?,
            show: Program::make(thread, include_bytes!("crumble.ps.dxbc"))?,
            order: Layer::of_fractions(thread, TILE, include_bytes!("crumble_order.u16"))?,
            kept: None,
            at: 0.0,
        })
    }

    /// The frame's stretch of the order, as crumble_keep.ps reads it: `amount` the zone's where the eye is, `seconds`
    /// since the frame before. A picture that was not kept before is whole at once.
    pub(super) fn step(&mut self, thread: &Thread, painting: &Painting<'_>, amount: f32, seconds: f32) -> Option<[f32; 4]> {
        let size = painting.size();
        let known = self.kept.as_ref().is_some_and(|kept| kept.size() == size);
        if !known {
            self.kept = None;
            self.kept = Some(painting.layer(thread)?);
        }
        let share = if known { share(amount, seconds) } else { 1.0 };
        let from = self.at;
        self.at = after(from, share);
        Some([from, share, grain(size[1]) as f32, 0.0])
    }

    pub(super) fn paint(&self, painting: &Painting<'_>) {
        let kept = self.kept.as_ref().expect("the step made it");
        painting.draw(&self.keep, Onto::Layer(kept), &[self.order.view()]);
        painting.draw(&self.show, Onto::Picture, &[kept.view()]);
    }
}

/// The share of the grains renewed in a frame.
fn share(amount: f32, seconds: f32) -> f32 {
    let renewal = RENEWAL * amount;
    if renewal > seconds { seconds.max(0.0) / renewal } else { 1.0 }
}

fn after(from: f32, share: f32) -> f32 {
    let to = from + share;
    if to >= 1.0 { to - 1.0 } else { to }
}

/// A grain's side, pixels.
fn grain(height: u32) -> u32 {
    ((height + GRAINS / 2) / GRAINS).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_grain_is_renewed_once_in_the_renewals_time() {
        for (rate, amount) in [(30.0, 1.0), (60.0, 1.0), (144.0, 2.5), (144.0, 5.0)] {
            let share = share(amount, 1.0 / rate);
            let frames = (RENEWAL * amount * rate).round() as usize;
            let mut at = 0.37;
            let mut renewed = [0u32; 4096];
            for _ in 0..frames {
                for (rank, count) in renewed.iter_mut().enumerate() {
                    let turn = (rank as f32 + 0.5) / 4096.0;
                    // crumble_keep.ps's test
                    if share >= (turn - at + 1.0).fract() {
                        *count += 1;
                    }
                }
                at = after(at, share);
            }
            // The last stretch may meet the first by a rounding.
            assert!(renewed.iter().all(|&count| (1..=2).contains(&count)), "{rate}");
            assert!(renewed.iter().filter(|&&count| count == 2).count() <= 2, "{rate}");
        }
    }

    #[test]
    fn at_the_edge_and_after_a_long_frame_the_picture_is_the_games() {
        assert_eq!([share(0.0, 0.01), share(0.01, 0.01), share(1.0, 0.7)], [1.0; 3]);
        // A clock that stands still renews nothing.
        assert_eq!([share(1.0, 0.0), share(1.0, -1.0)], [0.0; 2]);
    }

    #[test]
    fn a_grain_is_as_large_on_the_screen_at_every_size() {
        assert_eq!([480, 720, 1080, 1440, 2160].map(grain), [1, 2, 3, 4, 6]);
    }

    #[test]
    fn the_order_has_every_rank_once() {
        let bytes = include_bytes!("crumble_order.u16");
        assert_eq!(bytes.len(), (TILE * TILE * 2) as usize);
        let mut ranks: std::vec::Vec<u16> = bytes.chunks(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        ranks.sort_unstable();
        assert!(ranks.iter().enumerate().all(|(rank, &turn)| usize::from(turn) == rank * 16 + 8));
    }
}

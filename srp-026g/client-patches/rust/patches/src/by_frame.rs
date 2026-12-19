//! A value that belongs to a frame, kept from the logic thread's tick of the
//! frame to the render thread's draw of it: the frame warp's one pairing
//! (docs/notes/frame-warp.md, "Turn at the present stage"; patch 422's
//! measure pairs its polls the same way).
//!
//! The frame the logic ticks as n is the one the render draws and ends as n
//! (pace.rs, patch 349): the logic's frames ticked (engine world +2ECh) go up
//! after each game::tick (logic_tick 0x1A104), so a tick makes frame ticked +
//! 1 ([`ticking`]); the render draws a frame's commands, its Present
//! included, before end_frame_logic counts it ended (0x1F1B3), so it draws
//! the frame after its last ended one ([`drawing`]). The logic is at most two
//! frames past the render's frames ended (its lead of one, and the frame it
//! ticks), so a value waits in one of four slots by its frame's number; the
//! render takes its own frame's, the number checked, so a value of a frame
//! the render never drew is never taken for another (its slot is the frame
//! four later's).
#![forbid(unsafe_code)]

pub use crate::low_latency::Frame;
use crate::vostok::Thread;

/// The frames a value may wait for its draw.
const SLOTS: usize = 4;

/// The logic's frame during its tick, from the engine world's frames ticked
/// (+2ECh) read inside game::tick.
pub fn ticking(frames_ticked: u32) -> Frame {
    Frame(frames_ticked).next()
}

/// The frame the render thread draws now: the one after its last ended
/// (patch 349's record, `render.frame_ended`); None before the first end.
pub fn drawing(thread: &Thread) -> Option<Frame> {
    crate::low_latency::last_ended(thread).map(|ended| ended.frame.next())
}

/// Values by their frame, until the render takes its frame's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByFrame<T> {
    slots: [Option<(Frame, T)>; SLOTS],
}

impl<T: Copy> ByFrame<T> {
    pub const EMPTY: ByFrame<T> = ByFrame { slots: [None; SLOTS] };

    fn slot(&mut self, frame: Frame) -> &mut Option<(Frame, T)> {
        &mut self.slots[frame.0 as usize % SLOTS]
    }

    /// `frame`'s value, in place of any it had (and of an older frame's in
    /// its slot).
    pub fn put(&mut self, frame: Frame, value: T) {
        *self.slot(frame) = Some((frame, value));
    }

    /// `frame`'s value made of the one it has, if any.
    pub fn update(&mut self, frame: Frame, f: impl FnOnce(Option<T>) -> T) {
        let slot = self.slot(frame);
        let had = slot.filter(|(of, _)| *of == frame).map(|(_, value)| value);
        *slot = Some((frame, f(had)));
    }

    /// `frame`'s value, taken out; None when its tick put none.
    pub fn take(&mut self, frame: Frame) -> Option<T> {
        self.slot(frame).take_if(|(of, _)| *of == frame).map(|(_, value)| value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_taken_by_its_own_frame_alone() {
        let mut values = ByFrame::EMPTY;
        // the logic a frame ahead: 7 and 8 put before the render draws 7
        values.put(Frame(7), 'a');
        values.put(Frame(8), 'b');
        assert_eq!(values.take(Frame(7)), Some('a'));
        assert_eq!(values.take(Frame(7)), None);
        // a frame the logic never ticked (no game::tick) has none
        assert_eq!(values.take(Frame(9)), None);
        assert_eq!(values.take(Frame(8)), Some('b'));
        // a frame the render never drew is not taken for the one four later
        values.put(Frame(12), 'c');
        assert_eq!(values.take(Frame(16)), None);
        assert_eq!(values.take(Frame(12)), Some('c'));
    }

    #[test]
    fn a_later_frame_takes_the_slot_and_an_update_starts_anew() {
        let mut values = ByFrame::EMPTY;
        values.put(Frame(3), 1);
        values.put(Frame(7), 2);
        assert_eq!(values.take(Frame(3)), None);
        values.update(Frame(7), |had| had.unwrap_or(0) + 10);
        values.update(Frame(11), |had| had.unwrap_or(100));
        assert_eq!(values.take(Frame(11)), Some(100));
        values.update(Frame(5), |had| had.map_or(1, |v| v + 1));
        values.update(Frame(5), |had| had.map_or(1, |v| v + 1));
        assert_eq!(values.take(Frame(5)), Some(2));
    }

    #[test]
    fn the_numbers_wrap() {
        assert_eq!(ticking(u32::MAX), Frame(0));
        let mut values = ByFrame::EMPTY;
        values.put(ticking(u32::MAX - 1), 'x');
        values.put(ticking(u32::MAX), 'y');
        assert_eq!(values.take(Frame(u32::MAX)), Some('x'));
        assert_eq!(values.take(Frame(0)), Some('y'));
    }
}

//! The record of each picture the present stage drew (docs/notes/frame-warp.md,
//! "Turn at the present stage"): its frame, what it showed (turned to which
//! mouse reading, by which turn, at which look; or unturned), and once its
//! Present returned the stream's newest event then. The click split (patch
//! 421) asks it which picture was on screen at a press: the last one whose
//! Present had returned before the press came into the stream.
//!
//! The render thread writes it (a picture drawn, its Present returned), the
//! logic thread reads it; the owner (frame_warp.rs) keeps it behind a lock.
#![forbid(unsafe_code)]

use super::look::{Look, Turn};
use crate::by_frame::Frame;
use crate::mouse_stream::{Mark, Seq};

/// The pictures kept: at 360 a second, 178 ms of them; the logic asks within
/// a frame of a press.
pub const KEPT: usize = 64;

/// What a picture showed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Showing {
    /// The frame as the game drew it (not first person, no frame values, a
    /// cursor on screen: `frame_warp::Fixed`).
    Unturned,
    /// The frame turned to the stream's `mark`: by `turn` (the halves the
    /// counts since the frame's poll make, `look::turn`) to `look`.
    Turned { mark: Mark, turn: Turn, look: Look },
}

/// A picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub frame: Frame,
    pub showing: Showing,
    pub presented: Presented,
}

/// Where a picture's Present is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presented {
    /// Drawn, its Present not returned yet (or it never returned: the device
    /// lost; the next picture follows it).
    Waiting,
    /// Its Present returned with the stream's newest event `newest`: the
    /// events after it came while the picture was the newest one handed to
    /// the display.
    Returned { newest: Seq },
}

/// The last [`KEPT`] pictures, the newest last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pictures: [Option<Picture>; KEPT],
    /// Where the next picture goes.
    next: usize,
}

impl Shown {
    pub const EMPTY: Shown = Shown { pictures: [None; KEPT], next: 0 };

    /// A picture drawn (before its Present), in place of the oldest kept.
    pub fn drawn(&mut self, frame: Frame, showing: Showing) {
        self.pictures[self.next] = Some(Picture { frame, showing, presented: Presented::Waiting });
        self.next = (self.next + 1) % KEPT;
    }

    /// The newest picture's Present returned, the stream's newest event then
    /// `newest`. Nothing when the newest picture had its return already (a
    /// Present the present stage drew nothing for).
    pub fn presented(&mut self, newest: Seq) {
        let last = (self.next + KEPT - 1) % KEPT;
        if let Some(picture) = &mut self.pictures[last]
            && picture.presented == Presented::Waiting
        {
            picture.presented = Presented::Returned { newest };
        }
    }

    /// The newest first.
    fn newest_first(&self) -> impl Iterator<Item = &Picture> {
        (1..=KEPT).filter_map(move |back| self.pictures[(self.next + KEPT - back) % KEPT].as_ref())
    }

    /// The picture on screen when the stream's event `press` came: the last
    /// whose Present had returned before it (its newest event older than
    /// `press`). None when no picture kept had (the press older than all of
    /// them, or none returned yet).
    pub fn on_screen_at(&self, press: Seq) -> Option<Picture> {
        self.newest_first()
            .find(|picture| matches!(picture.presented, Presented::Returned { newest } if newest < press))
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_warp::half::Half;
    use crate::frame_warp::look::Climb;
    use crate::mouse_stream::testing::{Stream, moved};

    fn turned(mark: Mark, yaw: f32) -> Showing {
        let turn = Turn { yaw: Half::from_f32(yaw), pitch: Half::ZERO };
        Showing::Turned { mark, turn, look: Look { yaw, pitch: 0.0, climb: Climb::Rested(0.0) } }
    }

    #[test]
    fn a_press_is_on_the_picture_whose_present_returned_before_it() {
        let mut stream = Stream::new();
        let mut shown = Shown::EMPTY;
        assert_eq!(shown.on_screen_at(stream.newest().seq()), None);
        // picture 1 turned to the stream after three moves, presented after a fourth
        stream.push(moved(1, 0));
        stream.push(moved(1, 0));
        stream.push(moved(1, 0));
        let first = stream.newest();
        shown.drawn(Frame(1), turned(first, -0.1));
        stream.push(moved(1, 0));
        let after_first = stream.newest().seq();
        shown.presented(after_first);
        // picture 2 drawn unturned, its Present returned after two more moves
        shown.drawn(Frame(2), Showing::Unturned);
        stream.push(moved(2, 0));
        stream.push(moved(2, 0));
        let after_second = stream.newest().seq();
        shown.presented(after_second);
        // a press with the Present of picture 1 returned (its event later than the return's newest)
        let at = |seq: Seq| shown.on_screen_at(seq).map(|picture| picture.frame);
        assert_eq!(at(Seq::of(after_first.get() + 1)), Some(Frame(1)));
        assert_eq!(at(after_second), Some(Frame(1)));
        // a press after picture 2's return
        assert_eq!(at(Seq::of(after_second.get() + 1)), Some(Frame(2)));
        // one before picture 1's return: no picture kept was up
        assert_eq!(at(after_first), None);
        let picture = shown.on_screen_at(Seq::of(after_first.get() + 1)).unwrap();
        assert_eq!(picture.showing, turned(first, -0.1));
        assert_eq!(picture.presented, Presented::Returned { newest: after_first });
    }

    #[test]
    fn a_picture_not_presented_is_never_on_screen() {
        let mut shown = Shown::EMPTY;
        shown.drawn(Frame(1), Showing::Unturned);
        shown.presented(Seq::of(5));
        // drawn, its Present lost (the device removed); the next one presented
        shown.drawn(Frame(2), Showing::Unturned);
        shown.drawn(Frame(3), Showing::Unturned);
        assert_eq!(shown.on_screen_at(Seq::of(100)).map(|p| p.frame), Some(Frame(1)));
        shown.presented(Seq::of(9));
        // a second return for the same picture changes nothing
        shown.presented(Seq::of(50));
        assert_eq!(shown.on_screen_at(Seq::of(100)).map(|p| p.frame), Some(Frame(3)));
        assert_eq!(shown.on_screen_at(Seq::of(9)).map(|p| p.frame), Some(Frame(1)));
    }

    #[test]
    fn the_oldest_pictures_go() {
        let mut shown = Shown::EMPTY;
        for n in 0..KEPT as u32 + 5 {
            shown.drawn(Frame(n), Showing::Unturned);
            shown.presented(Seq::of(u64::from(n) * 10));
        }
        // the newest kept is the last drawn; the first five are gone
        assert_eq!(shown.on_screen_at(Seq::of(1000)).map(|p| p.frame), Some(Frame(KEPT as u32 + 4)));
        assert_eq!(shown.on_screen_at(Seq::of(51)).map(|p| p.frame), Some(Frame(5)));
        assert_eq!(shown.on_screen_at(Seq::of(41)), None);
    }
}

//! The seek bar: how long the replay is, and where its thumb stands.
use ui_abi::Position;

/// The replay's length in milliseconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Length(u32);

impl Length {
    pub fn from_millis(ms: u32) -> Self {
        Self(ms)
    }
}

/// A place along the bar, from 0 at its start to 1 at its end.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Along(f64);

impl Along {
    /// The nearest place on the bar: a drag goes on past both ends.
    pub fn nearest(share: f64) -> Self {
        Self(share.clamp(0., 1.))
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

/// Milliseconds from the replay's start, never past its end. What the
/// pointer chose keeps its fraction, and the game is asked in whole ones.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Moment(f64);

impl Moment {
    const START: Self = Self(0.);

    fn asked(self) -> Position {
        Position::from_millis(self.0 as u32)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Playhead {
    /// The game says where it is, every frame.
    Following(Moment),
    /// The viewer holds the thumb: the game is not listened to and not
    /// asked until it is let go. The buttons at the bar's ends keep the look
    /// they had when it was taken at `from`.
    Held { from: Moment, thumb: Moment },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct SeekBar {
    length: Length,
    playhead: Playhead,
}

impl SeekBar {
    pub fn at_start_of(length: Length) -> Self {
        Self {
            length,
            playhead: Playhead::Following(Moment::START),
        }
    }

    fn end(&self) -> Moment {
        Moment(self.length.0.into())
    }

    fn moment(&self, ms: f64) -> Moment {
        Moment(ms.clamp(0., self.end().0))
    }

    fn thumb(&self) -> Moment {
        match self.playhead {
            Playhead::Following(thumb) | Playhead::Held { thumb, .. } => thumb,
        }
    }

    /// Where the thumb is drawn. An empty replay has it at the start.
    pub fn along(&self) -> Along {
        match self.length {
            Length(0) => Along(0.),
            _ => Along(self.thumb().0 / self.end().0),
        }
    }

    fn settled(&self) -> Moment {
        match self.playhead {
            Playhead::Following(at) | Playhead::Held { from: at, .. } => at,
        }
    }

    pub fn can_go_back(&self) -> bool {
        self.settled() != Moment::START
    }

    pub fn can_go_on(&self) -> bool {
        self.settled() != self.end()
    }

    pub fn set_length(&mut self, length: Length) {
        self.length = length;
        self.playhead = match self.playhead {
            Playhead::Following(at) => Playhead::Following(self.moment(at.0)),
            Playhead::Held { from, thumb } => Playhead::Held {
                from: self.moment(from.0),
                thumb: self.moment(thumb.0),
            },
        };
    }

    /// The game's own position.
    pub fn follow(&mut self, position: Position) {
        if let Playhead::Following(_) = self.playhead {
            self.playhead = Playhead::Following(self.moment(position.millis().into()));
        }
    }

    /// A seek asked for at once. There is none to where the thumb is. It
    /// ends a drag: the rest of that drag does nothing.
    fn seek(&mut self, to: Moment) -> Option<Position> {
        (to != self.thumb()).then(|| {
            self.playhead = Playhead::Following(to);
            to.asked()
        })
    }

    pub fn seek_by(&mut self, ms: f64) -> Option<Position> {
        self.seek(self.moment(self.thumb().0 + ms))
    }

    pub fn seek_to_start(&mut self) -> Option<Position> {
        self.seek(Moment::START)
    }

    pub fn seek_to_end(&mut self) -> Option<Position> {
        self.seek(self.end())
    }

    fn moment_along(&self, along: Along) -> Moment {
        Moment(along.0 * self.end().0)
    }

    pub fn seek_along(&mut self, along: Along) -> Option<Position> {
        self.seek(self.moment_along(along))
    }

    pub fn grab(&mut self) {
        let at = self.thumb();
        self.playhead = Playhead::Held {
            from: at,
            thumb: at,
        };
    }

    pub fn drag(&mut self, along: Along) {
        if let Playhead::Held { from, .. } = self.playhead {
            self.playhead = Playhead::Held {
                from,
                thumb: self.moment_along(along),
            };
        }
    }

    /// Asks even when the thumb was not moved: the game has played on since
    /// it was taken.
    pub fn release(&mut self) -> Option<Position> {
        match self.playhead {
            Playhead::Following(_) => None,
            Playhead::Held { thumb, .. } => {
                self.playhead = Playhead::Following(thumb);
                Some(thumb.asked())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u32) -> Position {
        Position::from_millis(ms)
    }

    fn bar(length: u32, position: u32) -> SeekBar {
        let mut bar = SeekBar::at_start_of(Length::from_millis(length));
        bar.follow(at(position));
        bar
    }

    #[test]
    fn the_game_moves_the_thumb_within_the_bar() {
        // Slider.lockValue, MainTimeline.checkFrameButtons.
        let ends = |bar: SeekBar| (bar.can_go_back(), bar.can_go_on());
        assert_eq!(ends(bar(1000, 0)), (false, true));
        assert_eq!(ends(bar(1000, 500)), (true, true));
        assert_eq!(ends(bar(1000, 1000)), (true, false));
        assert_eq!(bar(1000, 1200), bar(1000, 1000));
        assert_eq!(bar(1000, 250).along(), Along(0.25));
        assert_eq!(ends(bar(0, 0)), (false, false));
        assert_eq!(bar(0, 0).along(), Along(0.));
        let mut shorter = bar(1000, 900);
        shorter.set_length(Length::from_millis(600));
        assert_eq!(shorter, bar(600, 600));
    }

    #[test]
    fn a_held_thumb_does_not_listen_to_the_game_and_asks_once_on_release() {
        // MainTimeline.set_position returns while inDrag, Slider.doDrag
        // sends nothing (liveDragging is false), Slider.endDrag always does.
        let mut bar = bar(1000, 0);
        bar.grab();
        bar.drag(Along::nearest(0.5));
        bar.follow(at(40));
        assert_eq!(bar.along(), Along(0.5));
        // No checkFrameButtons before the release.
        assert!(!bar.can_go_back());
        bar.drag(Along::nearest(1.5));
        assert_eq!(bar.along(), Along(1.));
        assert!(bar.can_go_on());
        assert_eq!(bar.release(), Some(at(1000)));
        assert!(!bar.can_go_on() && bar.can_go_back());
        assert_eq!(bar.release(), None);
        bar.follow(at(80));
        bar.grab();
        bar.follow(at(120));
        assert_eq!(bar.release(), Some(at(80)));
    }

    #[test]
    fn the_track_seeks_in_whole_milliseconds_and_keeps_the_fraction() {
        let mut bar = bar(3, 0);
        assert_eq!(bar.seek_along(Along::nearest(0.5)), Some(at(1)));
        assert_eq!(bar.along(), Along(0.5));
        // Slider.trackPress returns when the value is the one it has.
        assert_eq!(bar.seek_along(Along::nearest(0.5)), None);
        // 1.5 and one is 2.5.
        assert_eq!(bar.seek_by(1.), Some(at(2)));
        assert_eq!(bar.along(), Along(2.5 / 3.));
    }

    #[test]
    fn a_seek_ends_the_drag() {
        let mut bar = bar(10_000, 2000);
        bar.grab();
        bar.drag(Along::nearest(0.4));
        assert_eq!(bar.seek_by(5000.), Some(at(9000)));
        bar.drag(Along::nearest(0.1));
        assert_eq!(bar.along(), Along(0.9));
        assert_eq!(bar.release(), None);
        // One that goes nowhere does not: MainTimeline.srp_key.
        bar.follow(at(10_000));
        bar.grab();
        assert_eq!(bar.seek_by(5000.), None);
        assert_eq!(bar.release(), Some(at(10_000)));
    }
}

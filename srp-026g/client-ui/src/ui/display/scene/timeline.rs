//! The movie's frames as a screen sees them: the time its tweens count by,
//! and clips that play a part of their own frames.
#![allow(dead_code, reason = "the screens in work take their pieces from here")]
use super::*;

/// A time of the view's clock in whole milliseconds, what the movies read
/// with `getTimer`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub(crate) struct Moment(u64);

impl Moment {
    #[cfg(test)]
    pub const fn at(millis: u64) -> Self {
        Self(millis)
    }

    /// Milliseconds gone since an earlier moment.
    pub fn since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }

    pub fn after(self, millis: u64) -> Self {
        Self(self.0.saturating_add(millis))
    }

    pub fn millis(self) -> f64 {
        self.0 as f64
    }
}

impl From<Duration> for Moment {
    fn from(clock: Duration) -> Self {
        Self(clock.as_millis() as u64)
    }
}

/// Where a tween counted in seconds begins. Only `Scene::tween_start`
/// makes one, because the first one of a movie is where they all count
/// from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct TweenStart {
    pub origin: Moment,
    pub at: Moment,
}

/// When the movie's last frame was, and since when its tweens count.
#[derive(Clone, Copy, Default)]
pub(in crate::ui) struct FrameClock {
    last: Moment,
    origin: Option<Moment>,
}

impl FrameClock {
    pub fn frame(self, now: Moment) -> Self {
        Self { last: now, ..self }
    }

    /// Tweens begin at the last frame, so the next one already moves them.
    /// The first of a movie has no frame behind it and begins now.
    fn start(&mut self, now: Moment) -> TweenStart {
        let origin = *self.origin.get_or_insert(now);
        TweenStart {
            origin,
            at: self.last.max(origin),
        }
    }
}

/// Frames of a clip played as one run, counted from 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Section {
    first: usize,
    last: usize,
}

impl Section {
    /// For a run the art has no label for. Past the clip's last frame is
    /// the last.
    pub const fn new(first: usize, last: usize) -> Self {
        assert!(first <= last);
        Self { first, last }
    }

    pub fn first(self) -> usize {
        self.first
    }

    pub fn last(self) -> usize {
        self.last
    }
}

/// What a clip does when it arrives at the last frame of its section, as
/// the script on that frame did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Then {
    Stay,
    /// Stands at the clip's first frame. The section's last is not seen.
    Rewind,
    /// Plays the section again. Its last frame is not seen.
    Repeat,
}

/// A section being played, until the clip arrives at its last frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui) struct Playing {
    section: Section,
    then: Then,
}

impl Playing {
    /// Where a clip goes on from the frame it came to, if that is the end.
    fn arrived(self, frame: usize) -> Option<(usize, Motion)> {
        (frame == self.section.last).then_some(match self.then {
            Then::Stay => (frame, Motion::Stop),
            Then::Rewind => (0, Motion::Stop),
            Then::Repeat => (self.section.first, Motion::Section(self)),
        })
    }
}

impl Scene<'_> {
    pub fn moment(&self) -> Moment {
        self.now().into()
    }

    /// The last frame of the movie. CLIK's tweens begin there: each frame
    /// moves them by the time since the one before.
    pub fn last_frame(&self) -> Moment {
        self.0.timeline.clock.get().last
    }

    /// The same for `TweenLite` and its delayed calls.
    pub fn tween_start(&self) -> TweenStart {
        let mut clock = self.0.timeline.clock.get();
        let start = clock.start(self.moment());
        self.0.timeline.clock.set(clock);
        start
    }

    fn sprite(&self, clip: Clip) -> Option<&art::Sprite> {
        let (symbol, ..) = self.0.clip(clip.0.0)?;
        self.0.art.sprite(symbol?).ok()
    }

    /// The frame a label of the clip's own timeline stands at, from 0. As
    /// in the movies' scripts, capitals make no difference.
    pub fn frame_named(&self, clip: Clip, label: &str) -> Option<usize> {
        self.sprite(clip)?
            .labels
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(label))
            .map(|&(frame, _)| frame)
    }

    /// From a label to the frame before the next one.
    pub fn section(&self, clip: Clip, label: &str) -> Option<Section> {
        let sprite = self.sprite(clip)?;
        let first = self.frame_named(clip, label)?;
        let next = sprite.labels.iter().map(|&(frame, _)| frame);
        let end = next.filter(|&frame| frame > first).min();
        Some(Section {
            first,
            last: end.unwrap_or(sprite.frames()).checked_sub(1)?,
        })
    }

    /// Shows a section's first frame and plays on from it. A section of one
    /// frame is over at once.
    pub fn play(&self, clip: Clip, section: Section, then: Then) -> Reply<()> {
        let end = self.last(clip)?;
        let section = Section {
            first: section.first.min(end),
            last: section.last.min(end),
        };
        let playing = Playing { section, then };
        self.0
            .set_frame(clip.0.0, section.first, Motion::Section(playing))?;
        self.0.arrive(clip.0.0, playing, section.first)
    }

    /// Plays from this frame over the clip's end and round, with nothing to
    /// stop it: a spinner.
    pub fn play_from(&self, clip: Clip, frame: usize) -> Reply<()> {
        let frame = frame.min(self.last(clip)?);
        self.0.set_frame(clip.0.0, frame, Motion::Play)
    }

    fn last(&self, clip: Clip) -> Reply<usize> {
        self.sprite(clip)
            .and_then(|sprite| sprite.frames().checked_sub(1))
            .ok_or(Fault::Artwork)
    }

    /// The frame shown, from 0.
    pub fn frame(&self, clip: Clip) -> Reply<usize> {
        let (_, frame, _) = self.0.clip(clip.0.0).ok_or(Fault::Target)?;
        Ok(frame)
    }

    /// Whether the next frame of the movie moves the clip. Asked in a
    /// screen's `tick`, a section is over in the advance that showed its
    /// last frame, as the script there ran.
    pub fn playing(&self, clip: Clip) -> Reply<bool> {
        let (_, _, motion) = self.0.clip(clip.0.0).ok_or(Fault::Target)?;
        Ok(motion != Motion::Stop && self.last(clip)? > 0)
    }
}

impl View {
    /// The end of a section, once a clip shows it.
    pub(in crate::ui::display) fn arrive(
        &self,
        clip: Id,
        playing: Playing,
        frame: usize,
    ) -> Reply<()> {
        match playing.arrived(frame) {
            Some((frame, motion)) => self.set_frame(clip, frame, motion),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tweens_count_from_the_first_and_begin_at_the_last_frame() {
        let clock = FrameClock::default().frame(Moment(40));
        let mut clock = clock;
        // No tween before it: the clock now, not the frame behind.
        let first = clock.start(Moment(57));
        assert_eq!((first.origin, first.at), (Moment(57), Moment(57)));
        // Still before the next frame.
        assert_eq!(clock.start(Moment(70)), first);
        let mut clock = clock.frame(Moment(73));
        let later = clock.start(Moment(90));
        assert_eq!((later.origin, later.at), (Moment(57), Moment(73)));
    }

    #[test]
    fn a_section_ends_as_the_script_on_its_last_frame_did() {
        let over = |then| {
            let playing = Playing {
                section: Section::new(10, 19),
                then,
            };
            assert!(playing.arrived(18).is_none());
            playing
                .arrived(19)
                .map(|(frame, motion)| (frame, motion == Motion::Stop))
        };
        assert_eq!(over(Then::Stay), Some((19, true)));
        assert_eq!(over(Then::Rewind), Some((0, true)));
        assert_eq!(over(Then::Repeat), Some((10, false)));
    }
}

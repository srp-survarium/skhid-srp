//! An authored animation played on request. It runs one frame each frame
//! of the movie and starts over after its last one: whoever plays it once
//! asks for its `frame` in `Screen::frame`, which comes before the step.
use super::*;

impl Scene<'_> {
    /// The frame shown, from 0.
    pub fn frame(&self, clip: Clip) -> Reply<usize> {
        let (_, frame, _) = self.0.clip(clip.0.0).ok_or(Fault::Target)?;
        Ok(frame)
    }

    /// Plays from this frame over the clip's end and round.
    pub fn play_from(&self, clip: Clip, frame: usize) -> Reply<()> {
        self.0.set_frame(clip.0.0, frame, Motion::Play)
    }
}

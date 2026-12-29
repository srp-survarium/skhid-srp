//! A clip's frames by the names the art gives them.
use super::*;

impl Scene<'_> {
    /// The frame a label of the clip's own timeline stands at, from 0.
    pub fn frame_named(&self, clip: Clip, label: &str) -> Option<usize> {
        let (symbol, ..) = self.0.clip(clip.0.0)?;
        let sprite = self.0.art.sprite(symbol?).ok()?;
        sprite
            .labels
            .iter()
            .find(|(_, name)| name == label)
            .map(|&(frame, _)| frame)
    }
}

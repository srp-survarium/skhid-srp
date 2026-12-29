//! The runs of frames the art names by its labels.
use super::*;

/// Frames of a clip, from 0, the last one with them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Section {
    pub first: usize,
    pub last: usize,
}

impl Scene<'_> {
    /// From a label to the frame before the next one.
    pub fn section(&self, clip: Clip, label: &str) -> Option<Section> {
        let (symbol, ..) = self.0.clip(clip.0.0)?;
        let sprite = self.0.art.sprite(symbol?).ok()?;
        let labels = || sprite.labels.iter();
        let &(first, _) = labels().find(|(_, name)| name.eq_ignore_ascii_case(label))?;
        let next = labels().map(|&(frame, _)| frame);
        let end = next.filter(|&frame| frame > first).min();
        Some(Section {
            first,
            last: end.unwrap_or(sprite.frames()).checked_sub(1)?,
        })
    }
}

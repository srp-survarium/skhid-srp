//! The paragraph that says what a mode is about, under the match's time or
//! the countdown to its start.
#![forbid(unsafe_code)]
use crate::native::hud::frame::{Frame, Slot};
use crate::ui::{Label, Scene, Shadow};
use ui_model::{Fault, Reply};

pub(super) struct Paragraph {
    words: Label,
}

impl Paragraph {
    const WIDTH: f64 = 600.;
    const SIZE: f64 = 18.;
    /// From what is above it.
    const GAP: f64 = 12.;
    /// It never stands higher.
    const TOP: f64 = 65.;
    /// It is read over any ground.
    const SHADOW: Shadow = Shadow {
        rgb: 0,
        alpha: 1.,
        down: 1.,
        blur: 3.,
        strength: 2.,
    };

    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let slot = frame.slot(Slot::ModeNotice);
        // The countdown's font has the letters of every language.
        let sample = scene.spawn(slot, scene.symbol("SrvContextInfoPregame")?, "sample")?;
        let like = scene.label(sample, "contextText").ok_or(Fault::Artwork)?;
        let letters = scene.letters(like)?.sized(Self::SIZE).coloured(0xFF_FFFF);
        scene.remove(sample)?;
        let words = scene.column(slot, &letters, Self::WIDTH, "words")?;
        scene.cast_shadow(words, Self::SHADOW)?;
        scene.show(words, false)?;
        Ok(Self { words })
    }

    pub fn tell(&self, scene: &Scene<'_>, text: Option<&str>) -> Reply<()> {
        if let Some(text) = text {
            scene.set_text(self.words, text)?;
        }
        scene.show(self.words, text.is_some())
    }

    /// In the middle, under what ends there.
    pub fn place(&self, scene: &Scene<'_>, frame: &Frame, above: f64) -> Reply<()> {
        let (width, _) = frame.metrics().whole_units();
        let y = (above + Self::GAP).max(Self::TOP);
        scene.place(self.words, (width - Self::WIDTH) / 2., y)
    }

    pub fn bottom(&self, scene: &Scene<'_>, frame: &Frame) -> f64 {
        let area = frame.area(scene, self.words);
        area.y + area.height
    }
}

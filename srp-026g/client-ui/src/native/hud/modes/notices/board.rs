//! One short message over the middle of the screen, in the art's clip. The
//! mode's state says how far it has come in or gone.
#![forbid(unsafe_code)]
use crate::native::hud::frame::{Align, Frame, Hang, Slot};
use crate::ui::{Clip, Label, Scene};
use ui_model::{Fault, Reply};

#[derive(Clone, Copy)]
pub(super) struct Board {
    slot: Slot,
    clip: Clip,
    words: Label,
}

impl Board {
    /// The art's frame that holds a message. It fades on the others, by a
    /// time that is not the message's.
    const HELD: usize = 14;

    pub fn new(scene: &Scene<'_>, frame: &Frame, slot: Slot) -> Reply<Self> {
        let art = scene.symbol("SrvContextMessage3")?;
        let clip = scene.spawn(frame.slot(slot), art, "message")?;
        scene.stop_at(clip, Self::HELD)?;
        let ground = scene.clip(clip, "mc_text").ok_or(Fault::Artwork)?;
        let words = scene.label(ground, "contextText").ok_or(Fault::Artwork)?;
        scene.keep_look(words)?;
        scene.fit_from_left(words)?;
        scene.show(clip, false)?;
        Ok(Self { slot, clip, words })
    }

    /// Over every other part, the kits too, from now on.
    pub fn tell(&self, scene: &Scene<'_>, frame: &Frame, text: &str, size: u32) -> Reply<()> {
        scene.write_sized(self.words, size.into(), text)?;
        scene.show(self.clip, true)?;
        frame.raise(scene, self.slot)
    }

    pub fn fade(&self, scene: &Scene<'_>, alpha: f64) -> Reply<()> {
        scene.fade(self.clip, alpha)
    }

    pub fn hide(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.show(self.clip, false)
    }

    /// With the end of its first line so many per cent down the screen, or
    /// all of it lower, `from` there on. Answers where its words end.
    pub fn place(
        &self,
        scene: &Scene<'_>,
        frame: &mut Frame,
        percent: u32,
        from: Option<f64>,
    ) -> Reply<f64> {
        let (_, height) = frame.metrics().whole_units();
        let line = scene.line_height(self.words)?;
        // In whole units, as the movie's layout had them.
        let top = (height / 100. * f64::from(percent) - line).trunc();
        self.hang(scene, frame, top)?;
        let words = frame.area(scene, self.words);
        let lower = from.map_or(0., |from| (from - words.y).max(0.));
        self.hang(scene, frame, (top + lower).trunc())?;
        Ok(words.y + words.height + lower)
    }

    fn hang(&self, scene: &Scene<'_>, frame: &mut Frame, top: f64) -> Reply<()> {
        let (across, down) = (Align::Centre(0.), Align::Start(top));
        frame.hang(scene, self.slot, Hang::Box { across, down })
    }
}

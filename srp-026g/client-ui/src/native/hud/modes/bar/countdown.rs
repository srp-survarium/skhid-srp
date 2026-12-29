//! The countdown to the match's start, under the bar. In Faction Wars the
//! own faction's name is a line above it.
#![forbid(unsafe_code)]
use crate::native::hud::frame::{Frame, Slot};
use crate::ui::{Clip, Label, Scene};
use ui_model::{Fault, Reply};

pub(super) struct Countdown {
    clip: Clip,
    words: Label,
}

impl Countdown {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let clip = scene.spawn(
            frame.slot(Slot::Countdown),
            scene.symbol("SrvContextInfoPregame")?,
            "text",
        )?;
        scene.stop(clip)?;
        // The game's box about the premium players of a match: Skhid has
        // none.
        scene.remove(scene.clip(clip, "premiumMembers").ok_or(Fault::Artwork)?)?;
        let words = scene.label(clip, "contextText").ok_or(Fault::Artwork)?;
        scene.show(clip, false)?;
        Ok(Self { clip, words })
    }

    pub fn clip(&self) -> Clip {
        self.clip
    }

    pub fn show(&self, scene: &Scene<'_>, shown: bool) -> Reply<()> {
        scene.show(self.clip, shown)
    }

    pub fn tell(&self, scene: &Scene<'_>, text: &str) -> Reply<()> {
        /// The width of the art's empty box, which hangs in the middle of
        /// the screen.
        const ROOM: f64 = 400.;
        scene.fit_from_left(self.words)?;
        scene.set_text(self.words, text)?;
        let spare = if scene.size(self.words).0 > ROOM {
            0.
        } else {
            ROOM - scene.text_width(self.words)?
        };
        scene.place_x(self.words, spare / 2.)
    }
}

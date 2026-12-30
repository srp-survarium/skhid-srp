//! The countdown to the match's start, under the bar or under a mode's row.
//! In Faction Wars the own faction's name is a line above it.
#![forbid(unsafe_code)]
use super::rows::{DARK_EDGE, stand};
use crate::native::hud::frame::{Frame, Hang, Slot};
use crate::ui::{Clip, Label, Letters, Scene, Shadows};
use ui_model::{Fault, Reply};

/// Where it stands, which decides how it looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Place {
    /// Of its own on the screen, as the art has it.
    Own,
    /// Smaller and with a dark edge.
    UnderRow,
}

/// How it writes in its own place.
struct Look {
    letters: Letters,
    edge: Shadows,
}

pub(super) struct Countdown {
    clip: Clip,
    words: Label,
    own: Look,
    place: Place,
}

impl Countdown {
    /// The size of its letters under a row, and of the respawn line's.
    pub const SIZE_UNDER_ROW: f64 = 18.;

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
        Ok(Self {
            clip,
            words,
            own: Look {
                letters: scene.letters(words)?.centred(),
                edge: scene.shadows(words)?,
            },
            place: Place::Own,
        })
    }

    /// Goes under a row, or back. Its text is told again after that.
    pub fn go(&mut self, scene: &Scene<'_>, frame: &mut Frame, place: Place) -> Reply<()> {
        if self.place == place {
            return Ok(());
        }
        self.place = place;
        match place {
            Place::Own => {
                scene.write_in(self.words, &self.own.letters)?;
                scene.set_shadows(self.words, &self.own.edge)?;
                scene.place(self.clip, 0., 0.)?;
                frame.hang(scene, Slot::Countdown, Slot::Countdown.hangs())
            }
            Place::UnderRow => {
                let small = self.own.letters.clone().sized(Self::SIZE_UNDER_ROW);
                scene.write_in(self.words, &small)?;
                scene.surround(self.words, DARK_EDGE)?;
                frame.hang(scene, Slot::Countdown, Hang::Screen)
            }
        }
    }

    /// Under a row: with the middle of its text's upper edge here. Says how
    /// high the text is.
    pub fn stand(&self, scene: &Scene<'_>, (x, y): (f64, f64)) -> Reply<f64> {
        let text = scene.area_in(self.words, self.clip);
        let corner = (x - text.x - text.width / 2., y - text.y);
        stand(scene, self.clip, corner)?;
        Ok(text.height)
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
            ROOM - scene.text_size(self.words)?.0
        };
        scene.place_x(self.words, spare / 2.)?;
        match self.place {
            Place::Own => Ok(()),
            Place::UnderRow => scene.center_text(self.words),
        }
    }
}

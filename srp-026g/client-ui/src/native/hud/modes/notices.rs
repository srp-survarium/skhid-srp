//! What a mode says over the match: its own paragraph under the times, the
//! game's short message and Freeze Tag's, and the black between two rounds.
//! All of it is drawn from the modes' state.
//!
//! The paragraph and the two messages share the middle of the screen, so one
//! owner places them. A message is placed when one is told and when the
//! paragraph reaches lower than it did then. Nothing moves up when another
//! ends.
#![forbid(unsafe_code)]

mod black;
mod board;
mod paragraph;
mod words;

pub(in crate::native::hud) use words::line;

use super::bar::MatchBar;
use super::freeze::FreezeTag;
use super::values::Moment;
use super::{Modes, Said};
use crate::native::hud::frame::{Frame, Slot};
use crate::ui::Scene;
use black::Black;
use board::Board;
use paragraph::Paragraph;
use ui_model::Reply;

/// Between the paragraph, the game's message and Freeze Tag's.
const GAP: f64 = 6.;

/// Freeze Tag's messages have the size and the place the game gives its own.
const FREEZE_SIZE: u32 = 33;
const FREEZE_DOWN: u32 = 20;

pub(in crate::native::hud) struct Notices {
    paragraph: Paragraph,
    said: Board,
    freeze: Board,
    /// Where the paragraph left room when the messages were last placed.
    /// Without one they had all of it.
    room_from: Option<f64>,
    black: Black,
}

impl Notices {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        Ok(Self {
            paragraph: Paragraph::new(scene, frame)?,
            said: Board::new(scene, frame, Slot::Announcement)?,
            freeze: Board::new(scene, frame, Slot::FreezeResult)?,
            room_from: None,
            black: Black::new(scene, frame)?,
        })
    }

    /// The mode's paragraph came, went, or stands under times that changed.
    pub fn explain(
        &mut self,
        scene: &Scene<'_>,
        frame: &mut Frame,
        modes: &Modes,
        bar: &MatchBar,
    ) -> Reply<()> {
        let text = modes.notice().map(|mode| frame.texts().get(mode.key()));
        self.paragraph.tell(scene, text.as_deref())?;
        self.follow(scene, frame, modes, bar)
    }

    /// The game told its message, or that is over.
    pub fn say(&mut self, scene: &Scene<'_>, frame: &mut Frame, modes: &Modes) -> Reply<()> {
        let Some(said) = modes.said() else {
            return self.said.hide(scene);
        };
        let Said { text, size, .. } = said.content();
        self.said.tell(scene, frame, text, *size)?;
        self.said.fade(scene, said.alpha(Moment::at(scene.now())))?;
        self.place(scene, frame, modes)
    }

    /// Freeze Tag told its own, or that is over.
    pub fn say_freeze(&mut self, scene: &Scene<'_>, frame: &mut Frame, modes: &Modes) -> Reply<()> {
        let Some(message) = modes.freeze_tag().and_then(FreezeTag::message) else {
            return self.freeze.hide(scene);
        };
        let text = words::message(frame.texts(), message.content());
        self.freeze.tell(scene, frame, &text, FREEZE_SIZE)?;
        self.freeze
            .fade(scene, message.alpha(Moment::at(scene.now())))?;
        self.place(scene, frame, modes)
    }

    pub fn darken(&mut self, scene: &Scene<'_>, modes: &Modes) -> Reply<()> {
        self.black.draw(scene, modes.black(scene.now()))
    }

    /// The messages that show, the upper one first, and how far down the
    /// screen each wants to be, in per cent.
    fn shown(&self, modes: &Modes) -> Vec<(Board, u32)> {
        let said = modes.said().map(|said| (self.said, said.content().down));
        let freeze = modes.freeze_tag().and_then(FreezeTag::message);
        let freeze = freeze.map(|_| (self.freeze, FREEZE_DOWN));
        said.into_iter().chain(freeze).collect()
    }

    /// Each message at its own place, or under what is above it.
    fn place(&mut self, scene: &Scene<'_>, frame: &mut Frame, modes: &Modes) -> Reply<()> {
        self.room_from = self.under_paragraph(scene, frame, modes);
        let mut from = self.room_from;
        for (board, down) in self.shown(modes) {
            from = Some(board.place(scene, frame, down, from)? + GAP);
        }
        // The movie's layout placed every part with them.
        frame.reflow(scene)
    }

    fn under_paragraph(&self, scene: &Scene<'_>, frame: &Frame, modes: &Modes) -> Option<f64> {
        modes
            .notice()
            .map(|_| self.paragraph.bottom(scene, frame) + GAP)
    }

    /// The paragraph stands under the times, which come, go and move.
    fn follow(
        &mut self,
        scene: &Scene<'_>,
        frame: &mut Frame,
        modes: &Modes,
        bar: &MatchBar,
    ) -> Reply<()> {
        if modes.notice().is_none() {
            return Ok(());
        }
        let times = bar.bottom(scene, frame, modes.times());
        self.paragraph.place(scene, frame, times)?;
        let lower = self.under_paragraph(scene, frame, modes) > self.room_from;
        if lower && !self.shown(modes).is_empty() {
            self.place(scene, frame, modes)?;
        }
        Ok(())
    }

    pub fn frame(
        &mut self,
        scene: &Scene<'_>,
        frame: &mut Frame,
        modes: &Modes,
        bar: &MatchBar,
    ) -> Reply<()> {
        self.follow(scene, frame, modes, bar)?;
        let now = Moment::at(scene.now());
        if let Some(said) = modes.said() {
            self.said.fade(scene, said.alpha(now))?;
        }
        if let Some(message) = modes.freeze_tag().and_then(FreezeTag::message) {
            self.freeze.fade(scene, message.alpha(now))?;
        }
        // Artifact Hunt's runs on between the game's words.
        self.darken(scene, modes)
    }

    /// The black covers another screen. The rest is in the HUD's units, and
    /// the paragraph finds the middle at the next frame.
    pub fn resize(&self, scene: &Scene<'_>) -> Reply<()> {
        self.black.fill(scene)
    }
}

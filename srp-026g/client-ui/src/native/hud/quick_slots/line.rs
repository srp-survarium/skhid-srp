//! A text of a cell on one line, whatever its length: a key's name, a count.
#![forbid(unsafe_code)]
use super::QuickSlots;
use crate::ui::{Label, Scene};
use ui_model::Reply;

/// The side of its box the text starts from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    Left,
    Right,
}

/// A text that does not fit the art's box gets a wider one, away from the
/// side it starts from and inside the cell's own column. What does not fit
/// there either gets smaller.
pub(super) struct Line {
    label: Label,
    side: Side,
    x: f64,
    width: f64,
    size: f64,
}

impl Line {
    /// The next cell begins two units after it.
    const ROOM: f64 = QuickSlots::STEP - 2.;
    const SMALLEST: f64 = 8.;
    /// What a box has around its text.
    const EDGES: f64 = 4.;

    pub fn new(scene: &Scene<'_>, label: Label, side: Side) -> Reply<Self> {
        scene.keep_look(label)?;
        scene.one_line(label)?;
        Ok(Self {
            label,
            side,
            x: scene.position(label)?.0,
            width: scene.size(label).0,
            size: scene.letter_size(label)?,
        })
    }

    pub fn write(&self, scene: &Scene<'_>, text: &str) -> Reply<()> {
        let label = self.label;
        let sized = |size: f64| -> Reply<f64> {
            scene.resize_letters(label, size)?;
            Ok(scene.text_width(label)? + Self::EDGES)
        };
        scene.set_text(label, text)?;
        let mut size = self.size;
        let mut needs = sized(size)?;
        if text.is_empty() || needs <= self.width {
            return self.lay(scene, self.x, self.width);
        }
        while needs > Self::ROOM && size > Self::SMALLEST {
            size -= 1.;
            needs = sized(size)?;
        }
        let width = needs.ceil().min(Self::ROOM);
        let x = match self.side {
            Side::Left => self.x,
            Side::Right => self.x + self.width - width,
        };
        self.lay(scene, x.min(Self::ROOM - width).max(0.), width)
    }

    fn lay(&self, scene: &Scene<'_>, x: f64, width: f64) -> Reply<()> {
        scene.place_x(self.label, x)?;
        scene.set_field_width(self.label, width)
    }
}

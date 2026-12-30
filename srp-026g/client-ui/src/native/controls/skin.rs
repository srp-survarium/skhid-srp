//! A control's clip: a state is a labelled frame, and the label is the
//! text field the art names `textField` on it.
//!
//! A clip the art or the screen stretches keeps its label unstretched:
//! the margins around it stay, and its box takes the rest. Another child of
//! a stretched clip is the control's to hold (`layout::Held`).
use crate::native::layout::{Margins, Resizing};
use crate::ui::{Clip, Label, Scene};
use ui_model::{Fault, Reply};

/// Which margins of the label a stretch keeps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Keep {
    /// Left and right. Each state's frame places its label up or down.
    Sides,
    All,
}

/// A label's place in the clip as authored.
struct Authored {
    across: Margins,
    down: Margins,
    scale: (f64, f64),
}

pub(crate) struct Skin {
    pub clip: Clip,
    /// What it covers as authored, before its own scale.
    art: (f64, f64),
    /// What it covers in its parent. Every state keeps it.
    size: (f64, f64),
    keep: Keep,
    authored: Option<Authored>,
}

impl Skin {
    /// Reads the clip as the art placed it, on its first frame.
    pub fn read(scene: &Scene<'_>, clip: Clip, keep: Keep) -> Reply<Self> {
        let size = scene.size(clip);
        let scale = scene.scales(clip)?;
        let art = (size.0 / scale.0, size.1 / scale.1);
        let mut skin = Self {
            clip,
            art,
            size,
            keep,
            authored: None,
        };
        if let Some(label) = skin.label(scene) {
            let at = scene.position(label)?;
            let (width, height) = scene.size(label);
            let (x, y) = skin.stretched();
            skin.authored = Some(Authored {
                across: Margins::new(at.x, width, size.0 / x),
                down: Margins::new(at.y, height, size.1 / y),
                scale: scene.scales(label)?,
            });
        }
        Ok(skin)
    }

    /// The frame of a state the art must have.
    pub fn frame(&self, scene: &Scene<'_>, state: &str) -> Reply<usize> {
        scene.frame_named(self.clip, state).ok_or(Fault::Artwork)
    }

    pub fn size(&self) -> (f64, f64) {
        self.size
    }

    fn stretched(&self) -> (f64, f64) {
        (self.size.0 / self.art.0, self.size.1 / self.art.1)
    }

    fn label(&self, scene: &Scene<'_>) -> Option<Label> {
        scene.label(self.clip, "textField")
    }

    /// Shows a state. Its label may be another field than the last one's,
    /// with the art's own text in it.
    pub fn show(&self, scene: &Scene<'_>, frame: usize) -> Reply<Option<Label>> {
        scene.stop_at(self.clip, frame)?;
        self.fit(scene)
    }

    pub fn resize(&mut self, scene: &Scene<'_>, size: (f64, f64)) -> Reply<()> {
        self.size = size;
        self.fit(scene).map(drop)
    }

    /// The width its label's text needs.
    pub fn width_of_text(&self, scene: &Scene<'_>, label: Label) -> Reply<f64> {
        let margins = self.authored.as_ref().ok_or(Fault::Artwork)?.across;
        let (text, _) = scene.text_size(label)?;
        Ok((text + margins.start + margins.end + 5.).ceil())
    }

    fn fit(&self, scene: &Scene<'_>) -> Reply<Option<Label>> {
        let (width, height) = self.size;
        let now = scene.size(self.clip);
        if now.0 != width {
            scene.widen(self.clip, width)?;
        }
        if now.1 != height {
            scene.heighten(self.clip, height)?;
        }
        let Some(label) = self.label(scene) else {
            return Ok(None);
        };
        let authored = self.authored.as_ref().ok_or(Fault::Artwork)?;
        let (x, y) = self.stretched();
        let (x, y) = (Resizing::Scaled(x).back(), Resizing::Scaled(y).back());
        scene.stretch(label, (authored.scale.0 * x, authored.scale.1 * y))?;
        scene.place_x(label, authored.across.start * x)?;
        scene.widen(label, authored.across.between(width))?;
        if self.keep == Keep::All {
            scene.place_y(label, authored.down.start * y)?;
            scene.heighten(label, authored.down.between(height))?;
        }
        Ok(Some(label))
    }
}

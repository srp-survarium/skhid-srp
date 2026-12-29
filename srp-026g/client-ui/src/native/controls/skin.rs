//! A control's clip: a state is a labelled frame, and the label is the
//! text field the art names `textField` on it.
//!
//! A clip the art or the screen stretches keeps its label unstretched:
//! the margins around it stay, and its box takes the rest. What the CLIK
//! constraints did beyond that (nested scales, centring, other children)
//! no skin needs.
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
struct Margins {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    scale: (f64, f64),
}

pub(crate) struct Skin {
    pub clip: Clip,
    /// What it covers as authored, before its own scale.
    art: (f64, f64),
    /// What it covers in its parent. Every state keeps it.
    size: (f64, f64),
    keep: Keep,
    margins: Option<Margins>,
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
            margins: None,
        };
        if let Some(label) = skin.label(scene) {
            let at = scene.position(label)?;
            let (width, height) = scene.size(label);
            let (x, y) = skin.stretched();
            skin.margins = Some(Margins {
                left: at.x,
                top: at.y,
                right: size.0 / x - (at.x + width),
                bottom: size.1 / y - (at.y + height),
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
        let margins = self.margins.as_ref().ok_or(Fault::Artwork)?;
        let (text, _) = scene.text_size(label)?;
        Ok((text + margins.left + margins.right + 5.).ceil())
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
        let margins = self.margins.as_ref().ok_or(Fault::Artwork)?;
        let (x, y) = self.stretched();
        let (x, y) = (1. / x, 1. / y);
        scene.stretch(label, (margins.scale.0 * x, margins.scale.1 * y))?;
        scene.place_x(label, margins.left * x)?;
        scene.set_text_width(label, width - margins.left - margins.right)?;
        if self.keep == Keep::All {
            scene.place_y(label, margins.top * y)?;
            scene.set_text_height(label, height - margins.top - margins.bottom)?;
        }
        Ok(Some(label))
    }
}

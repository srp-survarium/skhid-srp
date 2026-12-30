//! The name in a row.
#![forbid(unsafe_code)]
use crate::ui::{Clip, Label, Scene};
use ui_model::{Fault, Reply};

/// A name on one line. One longer than its room ends in two dots.
pub(super) struct Name {
    clip: Clip,
    field: Label,
    /// The clip's width unscaled.
    unit: f64,
    /// Its width in the art, beside the scores.
    pub width: f64,
}

impl Name {
    pub fn new(scene: &Scene<'_>, row: Clip) -> Reply<Self> {
        let clip = scene.clip(row, "ui_name").ok_or(Fault::Artwork)?;
        let field = scene.label(clip, "textField").ok_or(Fault::Artwork)?;
        scene.keep_look(field)?;
        let (width, _) = scene.size(clip);
        let name = Self {
            clip,
            field,
            unit: width / scene.scale_now(clip)?.0,
            width,
        };
        name.widen(scene, width)?;
        Ok(name)
    }

    /// From its left edge. The letters keep their own width: the art squeezed
    /// them with the clip.
    fn widen(&self, scene: &Scene<'_>, width: f64) -> Reply<()> {
        scene.stretch(self.field, (self.unit / width, 1.))?;
        scene.place_x(self.field, 0.)?;
        scene.set_field_width(self.field, width)?;
        // Last: the field is in the width that is stretched.
        scene.set_width(self.clip, width)
    }

    pub fn write(&self, scene: &Scene<'_>, name: &str, width: f64, rgb: u32) -> Reply<()> {
        /// Free at the right end.
        const REST: f64 = 3.;
        self.widen(scene, width)?;
        scene.set_text_color(self.field, rgb)?;
        scene.set_text_within(self.field, name, width - REST)
    }

    pub fn clear(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.set_text(self.field, "")
    }
}
